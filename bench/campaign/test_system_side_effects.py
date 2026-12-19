#!/usr/bin/env python3
"""
W9 (val-system-se): System Side-Effects, Reliability & Provider Fault-Injection Suite.

Runs entirely locally against `target/release/unspine serve` (127.0.0.1:18799)
and a local mock OpenAI + Liquid HTTP server (127.0.0.1:18801).
Zero remote API calls. Zero real secrets.

All temporary runtime directories, logs, fixtures, and raw JSON outputs go into:
  bench/campaign/raw/system_se/
"""

from __future__ import annotations

import base64
import concurrent.futures
import hashlib
import io
import json
import os
import shutil
import signal
import socket
import subprocess
import sys
import threading
import time
import zipfile
from collections import deque
from dataclasses import dataclass, field
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import Any, Callable

import requests
from reportlab.lib.pagesizes import letter
from reportlab.lib.utils import ImageReader
from reportlab.pdfgen import canvas

REPO_ROOT = Path(__file__).resolve().parents[2]
UNSPINE_BIN = REPO_ROOT / "target" / "release" / "unspine"
RAW_DIR = REPO_ROOT / "bench" / "campaign" / "raw" / "system_se"
FIXTURES_DIR = RAW_DIR / "fixtures"

SERVER_HOST = "127.0.0.1"
SERVER_PORT = 18799
MOCK_HOST = "127.0.0.1"
MOCK_PORT = 18801

SERVER_BASE = f"http://{SERVER_HOST}:{SERVER_PORT}"
MOCK_BASE = f"http://{MOCK_HOST}:{MOCK_PORT}"

DUMMY_VISION_KEY = "mock-local-vision-token"
DUMMY_DECISIONS_KEY = "mock-local-decisions-token"


# ---------------------------------------------------------------------------
# Deterministic PDF fixtures (zero external assets)
# ---------------------------------------------------------------------------


def make_tiny_png_bytes(width: int = 240, height: int = 160, rgb: tuple[int, int, int] = (40, 80, 140)) -> bytes:
    """Create a valid uncompressed RGB PNG using stdlib zlib/struct."""
    import struct
    import zlib

    def chunk(tag: bytes, data: bytes) -> bytes:
        crc = zlib.crc32(tag + data) & 0xFFFFFFFF
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", crc)

    raw_rows = bytearray()
    for y in range(height):
        raw_rows.append(0)  # filter type None
        for x in range(width):
            if 20 < x < width - 20 and 20 < y < height - 20 and (y // 16) % 2 == 0:
                raw_rows.extend((220, 225, 235))
            else:
                raw_rows.extend(rgb)

    ihdr = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    idat = zlib.compress(bytes(raw_rows), level=6)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", idat) + chunk(b"IEND", b"")


def generate_fixtures() -> dict[str, Path]:
    FIXTURES_DIR.mkdir(parents=True, exist_ok=True)
    img_bytes = make_tiny_png_bytes(320, 200)
    img_reader = ImageReader(io.BytesIO(img_bytes))
    fixtures: dict[str, Path] = {}

    # 1. Clean born-digital 2-page English prose PDF (triggers local fast-path on fast/balanced)
    prose_2p = FIXTURES_DIR / "prose_2p.pdf"
    c = canvas.Canvas(str(prose_2p), pagesize=letter)
    for p in range(1, 3):
        c.setFont("Helvetica", 11)
        y = 740
        for i in range(1, 13):
            c.drawString(
                72,
                y,
                f"Page {p} line {i}: Clean born digital prose paragraph for deterministic unspine validation testing.",
            )
            y -= 24
        c.showPage()
    c.save()
    fixtures["prose_2p"] = prose_2p

    # 2. Image-only 1-page PDF (<30 chars text -> ALWAYS VlmImageOnly)
    vlm_1p = FIXTURES_DIR / "vlm_1p.pdf"
    c = canvas.Canvas(str(vlm_1p), pagesize=letter)
    c.drawImage(img_reader, 72, 220, width=468, height=460)
    c.showPage()
    c.save()
    fixtures["vlm_1p"] = vlm_1p

    # 3. Image-only 4-page PDF (<30 chars text -> ALWAYS VlmImageOnly on every page)
    vlm_4p = FIXTURES_DIR / "vlm_4p.pdf"
    c = canvas.Canvas(str(vlm_4p), pagesize=letter)
    for p in range(1, 5):
        c.drawImage(make_tiny_png_reader(p), 72, 200, width=468, height=480)
        c.showPage()
    c.save()
    fixtures["vlm_4p"] = vlm_4p

    # 4. Complex anchored 1-page PDF (>200 clean chars + Table 1 grid -> VlmAnchored with High anchor trust)
    anchored_1p = FIXTURES_DIR / "complex_anchored_1p.pdf"
    c = canvas.Canvas(str(anchored_1p), pagesize=letter)
    c.setFont("Helvetica", 11)
    y = 740
    c.drawString(72, y, "Table 1. Latency comparison for anchored fallback validation.")
    y -= 28
    for i in range(1, 8):
        c.drawString(
            72,
            y,
            f"Anchored prose line {i}: This clean native text layer ensures Rung 3 native fallback preserves words.",
        )
        y -= 22
    # Draw a table grid of lines (looks_like_table_grid)
    tx0, ty0, tw, th = 72, 340, 420, 140
    for r in range(5):
        yy = ty0 + r * (th / 4)
        c.line(tx0, yy, tx0 + tw, yy)
    for col in range(5):
        xx = tx0 + col * (tw / 4)
        c.line(xx, ty0, xx, ty0 + th)
    c.drawString(82, 445, "Metric")
    c.drawString(190, 445, "Baseline")
    c.drawString(295, 445, "Candidate")
    c.drawString(400, 445, "Delta")
    c.drawString(82, 410, "CER")
    c.drawString(190, 410, "0.021")
    c.drawString(295, 410, "0.012")
    c.drawString(400, 410, "-43%")
    c.showPage()
    c.save()
    fixtures["complex_anchored_1p"] = anchored_1p

    # 5. Vertical-candidate 1-page PDF (Decisions mock returns vertical_rl)
    vertical_1p = FIXTURES_DIR / "vertical_1p.pdf"
    c = canvas.Canvas(str(vertical_1p), pagesize=letter)
    c.drawImage(img_reader, 90, 220, width=420, height=420)
    c.showPage()
    c.save()
    fixtures["vertical_1p"] = vertical_1p

    # 6. Mixed 2-page PDF (prose + figure caption + image -> not spotless fast-path, hits Decisions)
    mixed_2p = FIXTURES_DIR / "mixed_2p.pdf"
    c = canvas.Canvas(str(mixed_2p), pagesize=letter)
    for p in range(1, 3):
        c.setFont("Helvetica", 11)
        c.drawString(72, 740, f"Figure {p}. Sample diagram for mixed layout cache isolation test.")
        y = 710
        for i in range(1, 7):
            c.drawString(
                72,
                y,
                f"Mixed page {p} line {i}: Digital text combined with an embedded chart image and structured table.",
            )
            y -= 20
        c.drawImage(make_tiny_png_reader(p + 10), 72, 340, width=280, height=160)
        c.showPage()
    c.save()
    fixtures["mixed_2p"] = mixed_2p

    return fixtures


def make_tiny_png_reader(seed: int) -> ImageReader:
    r = (40 + seed * 37) % 200
    g = (70 + seed * 29) % 200
    b = (110 + seed * 53) % 200
    return ImageReader(io.BytesIO(make_tiny_png_bytes(220, 140, (r, g, b))))


# ---------------------------------------------------------------------------
# Local mock OpenAI + Liquid HTTP server (deterministic fault injection)
# ---------------------------------------------------------------------------


@dataclass
class MockState:
    lock: threading.Lock = field(default_factory=threading.Lock)
    requests_log: list[dict[str, Any]] = field(default_factory=list)
    vlm_delay_ms: int = 0
    vlm_usage: dict[str, Any] = field(
        default_factory=lambda: {"prompt_tokens": 2000, "completion_tokens": 500}
    )
    vlm_queue: deque[dict[str, Any]] = field(default_factory=deque)
    vlm_default: dict[str, Any] = field(default_factory=lambda: {"mode": "ok"})
    decisions_delay_ms: int = 0
    decisions_cost: float | None = 0.00005
    decisions_queue: deque[dict[str, Any]] = field(default_factory=deque)
    decisions_default: dict[str, Any] = field(
        default_factory=lambda: {
            "mode": "ok",
            "layout_type": "mixed_text_figures",
            "writing_direction": "ltr_horizontal",
            "native_text_trust": 2.0,
            "human_review_risk": 2.0,
            "has_readable_text": 0.95,
            "has_tables": 0.1,
            "has_figures": 0.1,
        }
    )
    seq: int = 0

    def reset(self) -> None:
        with self.lock:
            self.requests_log.clear()
            self.vlm_delay_ms = 0
            self.vlm_usage = {"prompt_tokens": 2000, "completion_tokens": 500}
            self.vlm_queue.clear()
            self.vlm_default = {"mode": "ok"}
            self.decisions_delay_ms = 0
            self.decisions_cost = 0.00005
            self.decisions_queue.clear()
            self.decisions_default = {
                "mode": "ok",
                "layout_type": "mixed_text_figures",
                "writing_direction": "ltr_horizontal",
                "native_text_trust": 2.0,
                "human_review_risk": 2.0,
                "has_readable_text": 0.95,
                "has_tables": 0.1,
                "has_figures": 0.1,
            }

    def snapshot_log(self) -> list[dict[str, Any]]:
        with self.lock:
            return list(self.requests_log)

    def vlm_calls(self) -> list[dict[str, Any]]:
        with self.lock:
            return [r for r in self.requests_log if r["path"].endswith("/chat/completions")]

    def decisions_calls(self) -> list[dict[str, Any]]:
        with self.lock:
            return [
                r
                for r in self.requests_log
                if r["path"].endswith("/systemone") or r["path"].endswith("/decisions")
            ]

    def count_calls(self) -> dict[str, int]:
        with self.lock:
            return {
                "total": len(self.requests_log),
                "vlm": sum(1 for r in self.requests_log if r["path"].endswith("/chat/completions")),
                "decisions": sum(
                    1
                    for r in self.requests_log
                    if r["path"].endswith("/systemone") or r["path"].endswith("/decisions")
                ),
            }


MOCK_STATE = MockState()


def build_valid_transcription_json(
    model: str,
    page_num: Any,
    tile: Any,
    expected_slots: list[dict[str, Any]] | None = None,
    writing_dir: str | None = None,
) -> str:
    tag = f"mock_model={model} page={page_num} tile={tile}"
    blocks: list[dict[str, Any]] = [
        {"type": "heading", "level": 2, "content": [f"Mock Heading p.{page_num}"]},
        {
            "type": "paragraph",
            "content": [
                f"Deterministic mock transcription ({tag}). This page confirms end to end processing and EPUB assembly."
            ],
        },
    ]
    slot_accounting: list[dict[str, Any]] = []
    for slot in expected_slots or []:
        sid = slot.get("id")
        if not sid:
            continue
        blocks.append(
            {
                "type": "figure",
                "slot": sid,
                "placeholder": f"{{{{FIGURE:{sid}}}}}",
                "alt": f"Mock figure {sid}",
                "caption": [f"Caption for {sid}"],
                "status": "keep",
                "discard_reason": None,
            }
        )
        slot_accounting.append({"slot": sid, "action": "placed", "reason": None})

    payload: dict[str, Any] = {
        "schema_version": "1.0",
        "blocks": blocks,
        "slot_accounting": slot_accounting,
        "dropped_elements": [],
        "anchor_discrepancies": [],
        "uncertainty_flags": [],
        "continues_prev_page": False,
        "continues_next_page": False,
        "is_chapter_break": False,
        "chapter_title": None,
        "printed_folio": str(page_num) if page_num else None,
    }
    if writing_dir:
        payload["writing_direction"] = writing_dir
    return json.dumps(payload, ensure_ascii=False)


def parse_vlm_meta(body: dict[str, Any]) -> dict[str, Any]:
    out: dict[str, Any] = {"page_num": None, "mode": None, "tile": None, "expected_slots": []}
    msgs = body.get("messages") or []
    for m in msgs:
        if m.get("role") == "user":
            content = m.get("content")
            if isinstance(content, list):
                for part in content:
                    if part.get("type") == "text":
                        txt = part.get("text", "")
                        if txt.startswith("Page metadata:\n"):
                            try:
                                meta = json.loads(txt[len("Page metadata:\n") :])
                                out["page_num"] = meta.get("page_num")
                                out["mode"] = meta.get("mode")
                                out["tile"] = meta.get("tile")
                                out["writing_direction"] = meta.get("writing_direction")
                                out["expected_slots"] = meta.get("expected_slots") or []
                            except Exception:
                                pass
    return out


def build_liquid_answers(questions: dict[str, Any], cfg: dict[str, Any]) -> dict[str, Any]:
    answers: dict[str, Any] = {}
    wdir = cfg.get("writing_direction", "ltr_horizontal")
    layout = cfg.get("layout_type", "mixed_text_figures")
    trust = float(cfg.get("native_text_trust", 2.0))
    risk = float(cfg.get("human_review_risk", 2.0))
    for k, q in questions.items():
        qtype = q.get("type")
        if qtype == "noul":
            if k == "has_readable_text":
                p = float(cfg.get("has_readable_text", 0.95))
            elif k == "has_tables":
                p = float(cfg.get("has_tables", 0.1))
            elif k == "has_figures":
                p = float(cfg.get("has_figures", 0.1))
            elif k in ("transcription_complete", "reading_order_correct"):
                p = 0.98
            elif k in ("header_footer_leaked", "any_unboxed_visual", "needs_human_review", "crop_clips_content", "crop_is_decorative", "crop_includes_body_or_caption"):
                p = 0.02
            else:
                p = 0.05
            answers[k] = {"type": "noul", "noul": p}
        elif qtype == "choice":
            if k == "layout_type":
                answers[k] = {
                    "type": "choice",
                    "choice": layout,
                    "probabilities": {layout: 0.95},
                    "confidence": 0.95,
                }
            elif k == "column_layout":
                answers[k] = {
                    "type": "choice",
                    "choice": "single",
                    "probabilities": {"single": 0.98},
                    "confidence": 0.98,
                }
            elif k == "writing_direction":
                answers[k] = {
                    "type": "choice",
                    "choice": wdir,
                    "probabilities": {wdir: 0.98},
                    "confidence": 0.98,
                }
            else:
                answers[k] = {
                    "type": "choice",
                    "choice": "none",
                    "probabilities": {"none": 0.98},
                    "confidence": 0.98,
                }
        elif qtype == "score":
            if k == "native_text_trust":
                s = trust
            elif k == "human_review_risk":
                s = risk
            elif k == "overall_fidelity":
                s = 3.8
            else:
                s = 2.0
            answers[k] = {"type": "score", "score": s, "confidence": 0.95}
        elif qtype == "boxes":
            answers[k] = {"type": "boxes", "boxes": [], "count": 0, "at_least": False, "presence": []}
    return answers


def build_openai_decisions_answers(questions: list[dict[str, Any]], cfg: dict[str, Any]) -> list[dict[str, Any]]:
    wdir = cfg.get("writing_direction", "ltr_horizontal")
    layout = cfg.get("layout_type", "mixed_text_figures")
    trust = float(cfg.get("native_text_trust", 2.0))
    risk = float(cfg.get("human_review_risk", 2.0))
    out: list[dict[str, Any]] = []
    for q in questions:
        qtype = q.get("type")
        name = q.get("name", "")
        if qtype == "predicate":
            if name == "has_readable_text":
                p = float(cfg.get("has_readable_text", 0.95))
            elif name == "has_tables":
                p = float(cfg.get("has_tables", 0.1))
            elif name in ("transcription_complete", "reading_order_correct"):
                p = 0.98
            else:
                p = 0.05
            out.append({"type": "predicate", "name": name, "probability": p})
        elif qtype == "choice":
            if name == "layout_type":
                val = layout
            elif name == "column_layout":
                val = "single"
            elif name == "writing_direction":
                val = wdir
            else:
                val = "none"
            out.append(
                {
                    "type": "choice",
                    "name": name,
                    "choice": val,
                    "probabilities": {val: 0.96},
                    "confidence": 0.96,
                }
            )
        elif qtype == "score":
            if name == "native_text_trust":
                s = trust
            elif name == "human_review_risk":
                s = risk
            elif name == "overall_fidelity":
                s = 3.8
            else:
                s = 2.0
            out.append({"type": "score", "name": name, "score": s, "confidence": 0.95})
    return out


class MockHandler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, format: str, *args: Any) -> None:
        return  # Keep stdout tidy; all requests are structured in MOCK_STATE.

    def _send(self, status: int, body: bytes, content_type: str = "application/json", extra_headers: dict[str, str] | None = None) -> None:
        self.send_response(status)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Connection", "close")
        if extra_headers:
            for k, v in extra_headers.items():
                self.send_header(k, v)
        self.end_headers()
        try:
            self.wfile.write(body)
        except BrokenPipeError:
            pass

    def do_GET(self) -> None:
        t0 = time.monotonic()
        if self.path.endswith("/models"):
            if "/decisions/" in self.path:
                body = json.dumps(
                    {
                        "data": [
                            {"id": "d1.3-ultra", "input_modalities": ["text", "image"]},
                            {"id": "d1.3", "input_modalities": ["text", "image"]},
                        ]
                    }
                ).encode()
            else:
                body = json.dumps(
                    {
                        "object": "list",
                        "data": [{"id": "mock-model-a"}, {"id": "mock-model-b"}],
                    }
                ).encode()
            self._send(200, body)
            return
        self._send(404, b'{"error":{"message":"not found"}}')

    def do_POST(self) -> None:
        t0 = time.monotonic()
        ts_wall = time.time()
        length = int(self.headers.get("Content-Length", "0"))
        raw = self.rfile.read(length) if length > 0 else b""
        body_sha = hashlib.sha256(raw).hexdigest()[:16]
        try:
            payload = json.loads(raw.decode("utf-8")) if raw else {}
        except Exception:
            payload = {}

        if self.path.endswith("/chat/completions"):
            self._handle_vlm(payload, body_sha, t0, ts_wall)
        elif self.path.endswith("/systemone"):
            self._handle_liquid_decisions(payload, body_sha, t0, ts_wall)
        elif self.path.endswith("/decisions"):
            self._handle_openai_decisions(payload, body_sha, t0, ts_wall)
        else:
            self._send(404, b'{"error":{"message":"unknown mock route"}}')

    def _record_start(self, rec: dict[str, Any]) -> dict[str, Any]:
        with MOCK_STATE.lock:
            MOCK_STATE.seq += 1
            rec["seq"] = MOCK_STATE.seq
            MOCK_STATE.requests_log.append(rec)
            return rec

    def _record_finish(self, rec: dict[str, Any], status: int, latency_ms: float) -> None:
        with MOCK_STATE.lock:
            rec["response_status"] = status
            rec["latency_ms"] = latency_ms

    def _handle_vlm(self, payload: dict[str, Any], body_sha: str, t0: float, ts_wall: float) -> None:
        meta = parse_vlm_meta(payload)
        model = payload.get("model", "unknown")
        with MOCK_STATE.lock:
            delay_ms = MOCK_STATE.vlm_delay_ms
            usage = dict(MOCK_STATE.vlm_usage)
            action = MOCK_STATE.vlm_queue.popleft() if MOCK_STATE.vlm_queue else dict(MOCK_STATE.vlm_default)

        mode = action.get("mode", "ok")
        extra_headers: dict[str, str] = {}
        if mode == "http_error" and "retry_after" in action:
            extra_headers["Retry-After"] = str(action["retry_after"])

        rec = self._record_start(
            {
                "ts_mono": t0,
                "ts_wall": ts_wall,
                "method": "POST",
                "path": self.path,
                "model": model,
                "page_num": meta["page_num"],
                "req_mode": meta["mode"],
                "tile": meta["tile"],
                "max_tokens": payload.get("max_tokens"),
                "reasoning_effort": payload.get("reasoning_effort"),
                "body_sha16": body_sha,
                "action": mode if "sleep_secs" not in action else f"sleep_{action['sleep_secs']}s",
                "response_status": "in_flight",
                "retry_after": extra_headers.get("Retry-After"),
                "latency_ms": None,
            }
        )

        if delay_ms > 0:
            time.sleep(delay_ms / 1000.0)

        status = int(action.get("status", 200))
        if "sleep_secs" in action:
            time.sleep(float(action["sleep_secs"]))
            if mode == "sleep_then_ok":
                mode = "ok"

        if mode == "http_error":
            resp_bytes = json.dumps({"error": {"message": action.get("message", f"injected HTTP {status}")}}).encode()
        elif mode == "raw_malformed":
            status = 200
            resp_bytes = action.get("raw_body", '{"blocks": [').encode()
        elif mode == "empty_choices":
            status = 200
            resp_bytes = json.dumps({"model": model, "choices": [], "usage": usage}).encode()
        elif mode == "empty_content":
            status = 200
            resp_bytes = json.dumps(
                {"model": model, "choices": [{"finish_reason": "stop", "message": {"content": "   "}}], "usage": usage}
            ).encode()
        elif mode == "repetition_loop":
            status = 200
            loop_str = ("Repeating prose phrase for loop detection! " * 6)
            bad_json = json.dumps(
                {
                    "schema_version": "1.0",
                    "blocks": [{"type": "paragraph", "content": [loop_str]}],
                }
            )
            resp_bytes = json.dumps(
                {"model": model, "choices": [{"finish_reason": "stop", "message": {"content": bad_json}}], "usage": usage}
            ).encode()
        elif mode == "length_exhausted":
            status = 200
            partial = '{"schema_version":"1.0","blocks":[{"type":"paragraph","content":["truncated'
            resp_bytes = json.dumps(
                {
                    "model": model,
                    "choices": [{"finish_reason": "length", "message": {"content": partial}}],
                    "usage": {
                        "prompt_tokens": usage.get("prompt_tokens", 2000),
                        "completion_tokens": payload.get("max_tokens", 6144),
                        "completion_tokens_details": {"reasoning_tokens": 2000},
                    },
                }
            ).encode()
        else:
            status = 200
            wdir = action.get("writing_direction")
            content = build_valid_transcription_json(
                model,
                meta["page_num"],
                meta["tile"],
                expected_slots=meta.get("expected_slots"),
                writing_dir=wdir,
            )
            resp_bytes = json.dumps(
                {
                    "model": model,
                    "choices": [{"finish_reason": "stop", "message": {"content": content}}],
                    "usage": usage,
                },
                ensure_ascii=False,
            ).encode()

        self._record_finish(rec, status, round((time.monotonic() - t0) * 1000, 1))
        self._send(status, resp_bytes, extra_headers=extra_headers)

    def _handle_liquid_decisions(self, payload: dict[str, Any], body_sha: str, t0: float, ts_wall: float) -> None:
        model = payload.get("model", "unknown")
        questions = payload.get("questions") or {}
        stage_hint = ",".join(sorted(questions.keys()))[:80]
        with MOCK_STATE.lock:
            delay_ms = MOCK_STATE.decisions_delay_ms
            cost = MOCK_STATE.decisions_cost
            action = (
                MOCK_STATE.decisions_queue.popleft()
                if MOCK_STATE.decisions_queue
                else dict(MOCK_STATE.decisions_default)
            )

        mode = action.get("mode", "ok")
        extra_headers: dict[str, str] = {}
        if mode == "http_error" and "retry_after" in action:
            extra_headers["Retry-After"] = str(action["retry_after"])

        rec = self._record_start(
            {
                "ts_mono": t0,
                "ts_wall": ts_wall,
                "method": "POST",
                "path": self.path,
                "model": model,
                "page_num": (payload.get("state") or {}).get("page_num") if isinstance(payload.get("state"), dict) else None,
                "stage_hint": stage_hint,
                "body_sha16": body_sha,
                "action": mode if "sleep_secs" not in action else f"sleep_{action['sleep_secs']}s",
                "response_status": "in_flight",
                "retry_after": extra_headers.get("Retry-After"),
                "latency_ms": None,
            }
        )

        if delay_ms > 0:
            time.sleep(delay_ms / 1000.0)
        if "sleep_secs" in action:
            time.sleep(float(action["sleep_secs"]))

        status = int(action.get("status", 200))
        if mode == "http_error":
            resp_bytes = json.dumps({"error": {"message": action.get("message", f"injected HTTP {status}")}}).encode()
        else:
            status = 200
            answers = build_liquid_answers(questions, action)
            usage: dict[str, Any] = {"input_tokens": 1000, "output_tokens": 0}
            if cost is not None:
                usage["cost"] = cost
            resp_bytes = json.dumps({"model": model, "answers": answers, "usage": usage}).encode()

        self._record_finish(rec, status, round((time.monotonic() - t0) * 1000, 1))
        self._send(status, resp_bytes, extra_headers=extra_headers)

    def _handle_openai_decisions(self, payload: dict[str, Any], body_sha: str, t0: float, ts_wall: float) -> None:
        model = payload.get("model", "unknown")
        questions = payload.get("questions") or []
        stage_hint = ",".join(sorted(q.get("name", "") for q in questions))[:80]
        with MOCK_STATE.lock:
            delay_ms = MOCK_STATE.decisions_delay_ms
            action = (
                MOCK_STATE.decisions_queue.popleft()
                if MOCK_STATE.decisions_queue
                else dict(MOCK_STATE.decisions_default)
            )
        mode = action.get("mode", "ok")
        extra_headers: dict[str, str] = {}
        if mode == "http_error" and "retry_after" in action:
            extra_headers["Retry-After"] = str(action["retry_after"])
        rec = self._record_start(
            {
                "ts_mono": t0,
                "ts_wall": ts_wall,
                "method": "POST",
                "path": self.path,
                "model": model,
                "page_num": None,
                "stage_hint": stage_hint,
                "body_sha16": body_sha,
                "action": mode,
                "response_status": "in_flight",
                "retry_after": extra_headers.get("Retry-After"),
                "latency_ms": None,
            }
        )
        if delay_ms > 0:
            time.sleep(delay_ms / 1000.0)
        status = int(action.get("status", 200))
        if mode == "http_error":
            resp_bytes = json.dumps({"error": {"message": action.get("message", f"injected HTTP {status}")}}).encode()
        else:
            status = 200
            answers = build_openai_decisions_answers(questions, action)
            resp_bytes = json.dumps(
                {
                    "model": model,
                    "answers": answers,
                    "usage": {"input_tokens": 1000, "cached_tokens": 0, "output_tokens": 0},
                }
            ).encode()

        self._record_finish(rec, status, round((time.monotonic() - t0) * 1000, 1))
        self._send(status, resp_bytes, extra_headers=extra_headers)


def start_mock_server() -> ThreadingHTTPServer:
    srv = ThreadingHTTPServer((MOCK_HOST, MOCK_PORT), MockHandler)
    t = threading.Thread(target=srv.serve_forever, daemon=True)
    t.start()
    return srv


# ---------------------------------------------------------------------------
# `unspine serve` process lifecycle helpers
# ---------------------------------------------------------------------------


class UnspineServer:
    def __init__(
        self,
        scenario: str,
        data_dir: Path,
        cache_dir: Path,
        env_overrides: dict[str, str] | None = None,
        toml_config: str | None = None,
        log_suffix: str = "",
    ) -> None:
        self.scenario = scenario
        self.data_dir = data_dir
        self.cache_dir = cache_dir
        self.cwd = RAW_DIR / scenario / f"cwd{log_suffix}"
        self.cwd.mkdir(parents=True, exist_ok=True)
        self.data_dir.mkdir(parents=True, exist_ok=True)
        self.cache_dir.mkdir(parents=True, exist_ok=True)
        self.log_path = RAW_DIR / scenario / f"server{log_suffix}.log"
        self.toml_path: Path | None = None
        if toml_config is not None:
            self.toml_path = RAW_DIR / scenario / f"unspine{log_suffix}.toml"
            self.toml_path.write_text(toml_config, encoding="utf-8")

        env = {
            "PATH": os.environ.get("PATH", "/usr/bin:/bin:/opt/homebrew/bin"),
            "HOME": str(self.cwd),
            "TMPDIR": str(self.cwd),
            "RUST_LOG": "unspine=debug,tower_http=info",
            "UNSPINE_HOST": SERVER_HOST,
            "UNSPINE_PORT": str(SERVER_PORT),
            "UNSPINE_DATA_DIR": str(self.data_dir),
            "UNSPINE_CACHE_DIR": str(self.cache_dir),
            "UNSPINE_VISION_API_BASE": f"{MOCK_BASE}/v1",
            "UNSPINE_VISION_API_KEY": DUMMY_VISION_KEY,
            "UNSPINE_VISION_MODEL": "mock-model-a",
            "UNSPINE_DECISIONS_PROVIDER": "liquid",
            "UNSPINE_DECISIONS_API_BASE": f"{MOCK_BASE}/decisions/v1",
            "UNSPINE_DECISIONS_API_KEY": DUMMY_DECISIONS_KEY,
            "UNSPINE_DECISIONS_MODEL": "d1.3-ultra",
            "UNSPINE_HITL_MODE": "auto",
            "UNSPINE_MAX_COST_USD": "2.0",
            "UNSPINE_MAX_COST_USD_CAP": "2.0",
            "UNSPINE_DAILY_BUDGET_USD": "10.0",
            "UNSPINE_JOB_TTL_SECS": "3600",
            "UNSPINE_PUBLIC_MODE": "false",
        }
        if env_overrides:
            env.update(env_overrides)
        self.env = env
        self.proc: subprocess.Popen[bytes] | None = None
        self.log_fp: io.BufferedWriter | None = None

    def start(self, timeout_secs: float = 15.0) -> None:
        cmd = [str(UNSPINE_BIN)]
        if self.toml_path is not None:
            cmd.extend(["--config", str(self.toml_path)])
        cmd.extend(["serve", "--host", SERVER_HOST, "--port", str(SERVER_PORT)])
        self.log_fp = open(self.log_path, "wb")
        self.proc = subprocess.Popen(
            cmd,
            cwd=str(self.cwd),
            env=self.env,
            stdout=self.log_fp,
            stderr=subprocess.STDOUT,
        )
        deadline = time.monotonic() + timeout_secs
        while time.monotonic() < deadline:
            if self.proc.poll() is not None:
                self.log_fp.flush()
                txt = self.log_path.read_text(encoding="utf-8", errors="replace")
                raise RuntimeError(f"unspine serve exited early ({self.proc.returncode}):\n{txt}")
            try:
                r = requests.get(f"{SERVER_BASE}/api/health", timeout=1.0)
                if r.status_code == 200:
                    return
            except Exception:
                pass
            time.sleep(0.1)
        raise RuntimeError(f"unspine serve failed to listen within {timeout_secs}s")

    def rss_kb(self) -> int:
        if self.proc is None or self.proc.poll() is not None:
            return 0
        try:
            out = subprocess.check_output(["ps", "-o", "rss=", "-p", str(self.proc.pid)], text=True).strip()
            return int(out)
        except Exception:
            return 0

    def kill_sigkill(self) -> None:
        if self.proc is not None and self.proc.poll() is None:
            self.proc.send_signal(signal.SIGKILL)
            self.proc.wait(timeout=5)
        if self.log_fp is not None:
            self.log_fp.close()
            self.log_fp = None
        wait_port_closed(SERVER_HOST, SERVER_PORT, 5.0)

    def stop(self) -> None:
        if self.proc is not None and self.proc.poll() is None:
            self.proc.terminate()
            try:
                self.proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                self.proc.send_signal(signal.SIGKILL)
                self.proc.wait(timeout=5)
        if self.log_fp is not None:
            self.log_fp.close()
            self.log_fp = None
        wait_port_closed(SERVER_HOST, SERVER_PORT, 5.0)

    def __enter__(self) -> "UnspineServer":
        self.start()
        return self

    def __exit__(self, exc_type, exc, tb) -> None:
        self.stop()


def wait_port_closed(host: str, port: int, timeout: float = 5.0) -> None:
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
            s.settimeout(0.2)
            if s.connect_ex((host, port)) != 0:
                return
        time.sleep(0.1)


def upload_pdf(pdf_path: Path, query: dict[str, Any] | None = None, timeout: float = 15.0) -> requests.Response:
    with open(pdf_path, "rb") as f:
        return requests.post(
            f"{SERVER_BASE}/api/jobs",
            params=query or {},
            files=[("files[]", (pdf_path.name, f.read(), "application/pdf"))],
            timeout=timeout,
        )


def wait_job_terminal(job_id: str, timeout: float = 60.0) -> dict[str, Any]:
    deadline = time.monotonic() + timeout
    last: dict[str, Any] = {}
    while time.monotonic() < deadline:
        r = requests.get(f"{SERVER_BASE}/api/jobs/{job_id}", timeout=5.0)
        if r.status_code == 200:
            last = r.json()
            if last.get("status") in ("completed", "failed", "cancelled", "waiting_review"):
                return last
        time.sleep(0.15)
    raise TimeoutError(f"job {job_id} did not reach terminal state within {timeout}s; last={last}")


def collect_sse_events(job_id: str, max_secs: float = 3.0) -> list[dict[str, Any]]:
    events: list[dict[str, Any]] = []
    try:
        with requests.get(
            f"{SERVER_BASE}/api/jobs/{job_id}/events",
            stream=True,
            timeout=(2.0, max_secs),
        ) as r:
            cur_event = None
            cur_data: list[str] = []
            start = time.monotonic()
            for raw_line in r.iter_lines(decode_unicode=True):
                if time.monotonic() - start > max_secs:
                    break
                if raw_line is None:
                    continue
                if raw_line.startswith("event:"):
                    cur_event = raw_line[6:].strip()
                elif raw_line.startswith("data:"):
                    cur_data.append(raw_line[5:].strip())
                elif raw_line == "" and cur_event:
                    raw_d = "\n".join(cur_data)
                    try:
                        parsed = json.loads(raw_d)
                    except Exception:
                        parsed = raw_d
                    events.append({"event": cur_event, "data": parsed})
                    cur_event = None
                    cur_data = []
                    if events[-1]["event"] in ("job_completed", "job_failed"):
                        break
    except requests.exceptions.RequestException:
        pass
    return events


def find_tmp_files(root: Path) -> list[str]:
    if not root.exists():
        return []
    return sorted(str(p.relative_to(root)) for p in root.rglob("*.tmp"))


def count_cache_files(cache_dir: Path) -> list[str]:
    if not cache_dir.exists():
        return []
    return sorted(str(p.relative_to(cache_dir)) for p in cache_dir.rglob("*.json"))


def inspect_epub_zip(epub_bytes: bytes) -> dict[str, Any]:
    info: dict[str, Any] = {"size": len(epub_bytes), "files": [], "css": "", "opf": "", "xhtml_texts": []}
    with zipfile.ZipFile(io.BytesIO(epub_bytes), "r") as zf:
        names = sorted(zf.namelist())
        info["files"] = names
        for n in names:
            if n.endswith(".css"):
                info["css"] += zf.read(n).decode("utf-8", errors="replace")
            elif n.endswith(".opf"):
                info["opf"] += zf.read(n).decode("utf-8", errors="replace")
            elif n.endswith(".xhtml") and "nav" not in n:
                info["xhtml_texts"].append(zf.read(n).decode("utf-8", errors="replace"))
    return info


def build_toml_config(data_dir: Path, cache_dir: Path, vision_timeout: int = 10, decisions_timeout: int = 2) -> str:
    return f"""
preset = "balanced"
hitl_mode = "auto"
max_cost_usd = 2.0
cache_dir = "{cache_dir}"

[vision]
base_url = "{MOCK_BASE}/v1"
model = "mock-model-a"
max_tokens = 6144
max_tokens_ceiling = 24576
concurrency = 2
timeout_secs = {vision_timeout}
input_usd_per_1m = 0.15
output_usd_per_1m = 0.60

[decisions]
provider = "liquid"
base_url = "{MOCK_BASE}/decisions/v1"
model = "d1.3-ultra"
concurrency = 4
timeout_secs = {decisions_timeout}
input_usd_per_1m = 0.042

[epub]
reader_profile = "universal"
horizontalize_vertical = false
photo_codec = "jpeg"
emit_page_list = true
emit_ncx = true
emit_ruby_rb = true

[server]
host = "{SERVER_HOST}"
port = {SERVER_PORT}
data_dir = "{data_dir}"
max_cost_usd_cap = 2.0
daily_budget_usd = 10.0
ip_max_jobs_per_day = 10
ip_max_concurrent_jobs = 1
max_concurrent_jobs = 2
max_upload_mb = 25
max_pages_per_pdf = 80
max_files_per_upload = 3
job_ttl_secs = 3600
trust_proxy_headers = false
public_mode = false
""".lstrip()


# ---------------------------------------------------------------------------
# Scenarios 1 - 8
# ---------------------------------------------------------------------------


def scenario_1_admission_control(fx: dict[str, Path]) -> dict[str, Any]:
    print("=== Scenario 1: Concurrent Multi-Client Uploads & Admission Control ===", flush=True)
    res: dict[str, Any] = {}

    # 1a: Default ip_max_concurrent_jobs=1 with 8 simultaneous uploads from 127.0.0.1
    MOCK_STATE.reset()
    MOCK_STATE.vlm_delay_ms = 500
    base = RAW_DIR / "s1_default_ip_conc"
    with UnspineServer(
        "s1_default_ip_conc",
        base / "data",
        base / "cache",
        env_overrides={
            "UNSPINE_MAX_CONCURRENT_JOBS": "2",
            "UNSPINE_IP_MAX_JOBS_PER_DAY": "5",
            "UNSPINE_VISION_CONCURRENCY": "1",
            "UNSPINE_DECISIONS_PROVIDER": "none",
        },
    ):
        with concurrent.futures.ThreadPoolExecutor(max_workers=8) as ex:
            futs = [ex.submit(upload_pdf, fx["vlm_1p"]) for _ in range(8)]
            responses = [f.result() for f in futs]
        statuses = [r.status_code for r in responses]
        codes = [r.json().get("error", {}).get("message", "")[:40] for r in responses if r.status_code != 201]
        job_ids = [r.json()["jobs"][0]["job_id"] for r in responses if r.status_code == 201]
        for jid in job_ids:
            wait_job_terminal(jid, 30.0)
        cfg_after = requests.get(f"{SERVER_BASE}/api/config", timeout=5).json()
        res["s1a_default_ip_conc_1"] = {
            "count_201": statuses.count(201),
            "count_429": statuses.count(429),
            "other_statuses": [s for s in statuses if s not in (201, 429)],
            "reject_prefixes": codes,
            "active_jobs_after": cfg_after["limits"]["active_jobs"],
            "ip_max_concurrent_jobs": cfg_after["limits"]["ip_max_concurrent_jobs"],
        }

    # 1b: UNSPINE_IP_MAX_CONCURRENT_JOBS=2, UNSPINE_MAX_CONCURRENT_JOBS=2, UNSPINE_IP_MAX_JOBS_PER_DAY=5
    MOCK_STATE.reset()
    MOCK_STATE.vlm_delay_ms = 500
    base = RAW_DIR / "s1_global_conc_2"
    with UnspineServer(
        "s1_global_conc_2",
        base / "data",
        base / "cache",
        env_overrides={
            "UNSPINE_MAX_CONCURRENT_JOBS": "2",
            "UNSPINE_IP_MAX_CONCURRENT_JOBS": "2",
            "UNSPINE_IP_MAX_JOBS_PER_DAY": "5",
            "UNSPINE_VISION_CONCURRENCY": "1",
            "UNSPINE_DECISIONS_PROVIDER": "none",
        },
    ):
        with concurrent.futures.ThreadPoolExecutor(max_workers=8) as ex:
            futs = [ex.submit(upload_pdf, fx["vlm_1p"]) for _ in range(8)]
            responses = [f.result() for f in futs]
        statuses = [r.status_code for r in responses]
        reasons = [r.json().get("error", {}).get("message", "").split(":")[0] for r in responses if r.status_code != 201]
        job_ids = [r.json()["jobs"][0]["job_id"] for r in responses if r.status_code == 201]
        cfg_mid = requests.get(f"{SERVER_BASE}/api/config", timeout=5).json()
        for jid in job_ids:
            wait_job_terminal(jid, 30.0)
        cfg_after_wave1 = requests.get(f"{SERVER_BASE}/api/config", timeout=5).json()

        # Submit 4 more sequentially to hit ip_max_jobs_per_day=5 (2 already used -> 3 more succeed, 4th rejected)
        seq_statuses = []
        seq_reasons = []
        for _ in range(4):
            r = upload_pdf(fx["vlm_1p"])
            seq_statuses.append(r.status_code)
            if r.status_code == 201:
                jid = r.json()["jobs"][0]["job_id"]
                wait_job_terminal(jid, 30.0)
            else:
                seq_reasons.append(r.json().get("error", {}).get("message", "").split(":")[0])
        cfg_after_daily = requests.get(f"{SERVER_BASE}/api/config", timeout=5).json()

        # Submit 1 failing job (401) and verify active_jobs returns to 0
        res["s1b_max_conc_2_daily_5"] = {
            "wave1_count_201": statuses.count(201),
            "wave1_count_429": statuses.count(429),
            "wave1_reject_reasons": reasons,
            "active_jobs_during_wave1": cfg_mid["limits"]["active_jobs"],
            "active_jobs_after_wave1": cfg_after_wave1["limits"]["active_jobs"],
            "seq_statuses": seq_statuses,
            "seq_reject_reasons": seq_reasons,
            "active_jobs_final": cfg_after_daily["limits"]["active_jobs"],
            "pass": (
                statuses.count(201) == 2
                and statuses.count(429) == 6
                and seq_statuses == [201, 201, 201, 429]
                and cfg_after_daily["limits"]["active_jobs"] == 0
            ),
        }

    # 1c: Slot release after 401 failure & cancel
    MOCK_STATE.reset()
    MOCK_STATE.vlm_default = {"mode": "http_error", "status": 401, "message": "invalid api key"}
    base = RAW_DIR / "s1_slot_release_fail"
    with UnspineServer(
        "s1_slot_release_fail",
        base / "data",
        base / "cache",
        env_overrides={
            "UNSPINE_MAX_CONCURRENT_JOBS": "1",
            "UNSPINE_IP_MAX_CONCURRENT_JOBS": "1",
            "UNSPINE_IP_MAX_JOBS_PER_DAY": "10",
            "UNSPINE_DECISIONS_PROVIDER": "none",
        },
    ):
        r = upload_pdf(fx["vlm_1p"])
        jid = r.json()["jobs"][0]["job_id"]
        st = wait_job_terminal(jid, 15.0)
        cfg_fail = requests.get(f"{SERVER_BASE}/api/config", timeout=5).json()
        # Next upload must be admitted (no leaked slot!)
        MOCK_STATE.vlm_default = {"mode": "ok"}
        r2 = upload_pdf(fx["vlm_1p"])
        if r2.status_code == 201:
            wait_job_terminal(r2.json()["jobs"][0]["job_id"], 15.0)
        cfg_after = requests.get(f"{SERVER_BASE}/api/config", timeout=5).json()
        res["s1c_slot_release_on_401"] = {
            "job1_status": st["status"],
            "job1_error": st.get("error"),
            "active_jobs_after_401": cfg_fail["limits"]["active_jobs"],
            "job2_upload_status": r2.status_code,
            "active_jobs_after_job2": cfg_after["limits"]["active_jobs"],
        }

    # 1d: Verify env var name mismatch (UNSPINE_MAX_JOBS_PER_IP_PER_DAY ignored vs UNSPINE_IP_MAX_JOBS_PER_DAY)
    base = RAW_DIR / "s1_env_mismatch"
    with UnspineServer(
        "s1_env_mismatch",
        base / "data",
        base / "cache",
        env_overrides={"UNSPINE_MAX_JOBS_PER_IP_PER_DAY": "5"},
    ):
        cfg = requests.get(f"{SERVER_BASE}/api/config", timeout=5).json()
        res["s1d_env_var_name_check"] = {
            "passed_env": "UNSPINE_MAX_JOBS_PER_IP_PER_DAY=5",
            "observed_ip_max_jobs_per_day": cfg["limits"]["ip_max_jobs_per_day"],
            "actual_env_var": "UNSPINE_IP_MAX_JOBS_PER_DAY",
            "mismatch_confirmed": cfg["limits"]["ip_max_jobs_per_day"] == 10,
        }

    return res


def scenario_2_pause_resume_cancel(fx: dict[str, Path]) -> dict[str, Any]:
    print("=== Scenario 2: Pause, Resume & Cancel Mid-Flight ===", flush=True)
    res: dict[str, Any] = {}

    # 2a: Sequential pages (vision_concurrency=1) with 600ms/page VLM delay
    MOCK_STATE.reset()
    MOCK_STATE.vlm_delay_ms = 600
    base = RAW_DIR / "s2_seq"
    with UnspineServer(
        "s2_seq",
        base / "data",
        base / "cache",
        env_overrides={
            "UNSPINE_VISION_CONCURRENCY": "1",
            "UNSPINE_DECISIONS_PROVIDER": "none",
            "UNSPINE_MAX_CONCURRENT_JOBS": "2",
            "UNSPINE_IP_MAX_CONCURRENT_JOBS": "2",
        },
    ):
        # Pause & Resume Job A
        r = upload_pdf(fx["vlm_4p"])
        jid_a = r.json()["jobs"][0]["job_id"]
        # Wait until at least 1 VLM call has completed so job is mid-flight
        deadline = time.monotonic() + 10
        while len(MOCK_STATE.vlm_calls()) < 1 and time.monotonic() < deadline:
            time.sleep(0.05)
        pause_resp = requests.post(f"{SERVER_BASE}/api/jobs/{jid_a}/pause", timeout=5).json()
        calls_at_pause = len(MOCK_STATE.vlm_calls())
        time.sleep(2.0)
        calls_after_pause_wait = len(MOCK_STATE.vlm_calls())
        job_while_paused = requests.get(f"{SERVER_BASE}/api/jobs/{jid_a}", timeout=5).json()

        resume_resp = requests.post(f"{SERVER_BASE}/api/jobs/{jid_a}/resume", timeout=5).json()
        job_a_done = wait_job_terminal(jid_a, 30.0)
        calls_after_resume = len(MOCK_STATE.vlm_calls())
        cfg_after_a = requests.get(f"{SERVER_BASE}/api/config", timeout=5).json()

        # Cancel Job B mid-flight (clear cache populated by Job A so Job B calls VLM!)
        MOCK_STATE.requests_log.clear()
        if (base / "cache").exists():
            shutil.rmtree(base / "cache")
        (base / "cache").mkdir(parents=True, exist_ok=True)
        r_b = upload_pdf(fx["vlm_4p"])
        jid_b = r_b.json()["jobs"][0]["job_id"]
        deadline = time.monotonic() + 10
        while len(MOCK_STATE.vlm_calls()) < 1 and time.monotonic() < deadline:
            time.sleep(0.05)
        cancel_resp = requests.post(f"{SERVER_BASE}/api/jobs/{jid_b}/cancel", timeout=5).json()
        calls_at_cancel = len(MOCK_STATE.vlm_calls())
        time.sleep(2.5)
        calls_after_cancel_wait = len(MOCK_STATE.vlm_calls())
        job_b_after = requests.get(f"{SERVER_BASE}/api/jobs/{jid_b}", timeout=5).json()
        cfg_after_b = requests.get(f"{SERVER_BASE}/api/config", timeout=5).json()
        events_path = base / "data" / jid_b / "events.jsonl"
        event_kinds = []
        if events_path.exists():
            for line in events_path.read_text().splitlines():
                ev = json.loads(line)
                event_kinds.append(ev.get("type", str(ev)))

        res["s2a_concurrency_1"] = {
            "pause_status": pause_resp["status"],
            "job_while_paused_status": job_while_paused["status"],
            "completed_while_paused": job_while_paused["completed_pages"],
            "calls_at_pause": calls_at_pause,
            "calls_after_2s_paused": calls_after_pause_wait,
            "pause_halted_new_calls": calls_after_pause_wait == calls_at_pause,
            "resume_status": resume_resp["status"],
            "job_a_final_status": job_a_done["status"],
            "job_a_completed_pages": job_a_done["completed_pages"],
            "calls_after_resume": calls_after_resume,
            "active_jobs_after_a": cfg_after_a["limits"]["active_jobs"],
            "cancel_status": cancel_resp["status"],
            "job_b_final_status": job_b_after["status"],
            "job_b_completed_pages": job_b_after["completed_pages"],
            "calls_at_cancel": calls_at_cancel,
            "calls_after_2_5s_cancelled": calls_after_cancel_wait,
            "cancel_stopped_extra_calls": calls_after_cancel_wait == calls_at_cancel,
            "active_jobs_after_b": cfg_after_b["limits"]["active_jobs"],
            "job_b_event_kinds": event_kinds,
            "job_b_emitted_job_failed_on_cancel": "job_failed" in event_kinds,
        }

    # 2b: Default concurrency (vision_concurrency=6) on 4-page PDF
    MOCK_STATE.reset()
    MOCK_STATE.vlm_delay_ms = 600
    base = RAW_DIR / "s2_default_conc"
    with UnspineServer(
        "s2_default_conc",
        base / "data",
        base / "cache",
        env_overrides={
            "UNSPINE_VISION_CONCURRENCY": "6",
            "UNSPINE_DECISIONS_PROVIDER": "none",
        },
    ):
        r = upload_pdf(fx["vlm_4p"])
        jid = r.json()["jobs"][0]["job_id"]
        time.sleep(0.15)  # Try pausing right after job starts!
        pause_resp = requests.post(f"{SERVER_BASE}/api/jobs/{jid}/pause", timeout=5).json()
        time.sleep(2.0)
        calls_during_pause = len(MOCK_STATE.vlm_calls())
        job_paused = requests.get(f"{SERVER_BASE}/api/jobs/{jid}", timeout=5).json()
        requests.post(f"{SERVER_BASE}/api/jobs/{jid}/resume", timeout=5)
        job_done = wait_job_terminal(jid, 15.0)
        res["s2b_concurrency_6_pause_race"] = {
            "pause_status": pause_resp["status"],
            "calls_completed_despite_pause": calls_during_pause,
            "completed_pages_while_paused": job_paused["completed_pages"],
            "final_status": job_done["status"],
        }

    return res


def scenario_3_sigkill_restart(fx: dict[str, Path]) -> dict[str, Any]:
    print("=== Scenario 3: Crash / Restart Mid-Job (SIGKILL) ===", flush=True)
    MOCK_STATE.reset()
    MOCK_STATE.vlm_delay_ms = 700
    base = RAW_DIR / "s3_sigkill"
    data_dir = base / "data"
    cache_dir = base / "cache"

    srv = UnspineServer(
        "s3_sigkill",
        data_dir,
        cache_dir,
        env_overrides={
            "UNSPINE_VISION_CONCURRENCY": "1",
            "UNSPINE_DECISIONS_PROVIDER": "liquid",
            "UNSPINE_MAX_CONCURRENT_JOBS": "2",
        },
        log_suffix="_run1",
    )
    srv.start()
    try:
        r = upload_pdf(fx["vlm_4p"])
        jid = r.json()["jobs"][0]["job_id"]
        # Wait until at least 1 VLM page finished so state.json, events.jsonl, daily_budget.json, and cache are populated
        deadline = time.monotonic() + 15.0
        while len(MOCK_STATE.vlm_calls()) < 1 and time.monotonic() < deadline:
            time.sleep(0.05)
        time.sleep(0.15)  # Catch page 2 mid-flight!
        srv.kill_sigkill()
    except Exception:
        srv.kill_sigkill()
        raise

    # Inspect disk right after SIGKILL
    job_dir = data_dir / jid
    state_json_path = job_dir / "state.json"
    events_path = job_dir / "events.jsonl"
    budget_path = data_dir / "daily_budget.json"

    state_valid = False
    state_obj = None
    if state_json_path.exists():
        try:
            state_obj = json.loads(state_json_path.read_text())
            state_valid = True
        except Exception as e:
            state_obj = f"CORRUPT: {e}"

    events_total = 0
    events_corrupt = 0
    if events_path.exists():
        for line in events_path.read_text().splitlines():
            if not line.strip():
                continue
            events_total += 1
            try:
                json.loads(line)
            except Exception:
                events_corrupt += 1

    budget_valid = False
    budget_obj = None
    if budget_path.exists():
        try:
            budget_obj = json.loads(budget_path.read_text())
            budget_valid = True
        except Exception as e:
            budget_obj = f"CORRUPT: {e}"

    tmp_in_data = find_tmp_files(data_dir)
    tmp_in_cache = find_tmp_files(cache_dir)
    cache_entries_before = count_cache_files(cache_dir)

    # Plant a corrupt cache file to verify self-healing eviction doesn't crash restart
    corrupt_shard = cache_dir / "decisions" / "aa"
    corrupt_shard.mkdir(parents=True, exist_ok=True)
    corrupt_file = corrupt_shard / ("a" * 64 + ".json")
    corrupt_file.write_text("{truncated", encoding="utf-8")

    # Restart against SAME data_dir and cache_dir
    with UnspineServer(
        "s3_sigkill",
        data_dir,
        cache_dir,
        env_overrides={
            "UNSPINE_VISION_CONCURRENCY": "1",
            "UNSPINE_DECISIONS_PROVIDER": "liquid",
            "UNSPINE_MAX_CONCURRENT_JOBS": "2",
        },
        log_suffix="_run2",
    ):
        health = requests.get(f"{SERVER_BASE}/api/health", timeout=5).json()
        cfg = requests.get(f"{SERVER_BASE}/api/config", timeout=5).json()
        jobs_list = requests.get(f"{SERVER_BASE}/api/jobs", timeout=5).json()
        get_killed = requests.get(f"{SERVER_BASE}/api/jobs/{jid}", timeout=5)
        tmp_after_restart_data = find_tmp_files(data_dir)
        tmp_after_restart_cache = find_tmp_files(cache_dir)
        # Verify new job works cleanly after SIGKILL recovery
        MOCK_STATE.vlm_delay_ms = 0
        r_new = upload_pdf(fx["prose_2p"])
        new_done = wait_job_terminal(r_new.json()["jobs"][0]["job_id"], 15.0)

    return {
        "killed_job_id": jid,
        "state_json_valid": state_valid,
        "state_json_status_after_kill": state_obj.get("status") if isinstance(state_obj, dict) else state_obj,
        "state_json_completed_pages": state_obj.get("completed_pages") if isinstance(state_obj, dict) else None,
        "events_total_lines": events_total,
        "events_corrupt_lines": events_corrupt,
        "daily_budget_valid": budget_valid,
        "daily_budget_after_kill": budget_obj,
        "tmp_files_in_data_after_kill": tmp_in_data,
        "tmp_files_in_cache_after_kill": tmp_in_cache,
        "cache_entries_before_restart": len(cache_entries_before),
        "restart_health": health,
        "restart_active_jobs": cfg["limits"]["active_jobs"],
        "restart_daily_spent_usd": cfg["limits"]["daily_spent_usd"],
        "restart_jobs_list_len": len(jobs_list),
        "restart_get_killed_status": get_killed.status_code,
        "orphaned_job_dir_still_on_disk": job_dir.exists(),
        "tmp_after_restart_data": tmp_after_restart_data,
        "tmp_after_restart_cache": tmp_after_restart_cache,
        "new_job_after_restart_status": new_done["status"],
    }


def scenario_4_budget_and_cost_cap(fx: dict[str, Path]) -> dict[str, Any]:
    print("=== Scenario 4: Daily Budget Cap & Per-Job max_cost_usd Enforcement ===", flush=True)
    MOCK_STATE.reset()
    # Vision default pricing: $0.15/1M in, $0.60/1M out
    # 2000 in + 500 out => $0.0003 + $0.0003 = $0.0006 per VLM call
    MOCK_STATE.vlm_usage = {"prompt_tokens": 2000, "completion_tokens": 500}
    base = RAW_DIR / "s4_budget"
    data_dir = base / "data"
    cache_dir = base / "cache"
    res: dict[str, Any] = {}

    env = {
        "UNSPINE_DAILY_BUDGET_USD": "0.001",
        "UNSPINE_MAX_COST_USD": "0.0005",
        "UNSPINE_MAX_COST_USD_CAP": "0.0005",
        "UNSPINE_VISION_CONCURRENCY": "1",
        "UNSPINE_DECISIONS_PROVIDER": "none",
        "UNSPINE_IP_MAX_JOBS_PER_DAY": "20",
    }

    with UnspineServer("s4_budget", data_dir, cache_dir, env_overrides=env, log_suffix="_run1"):
        # Job 1: 4-page VLM PDF ($0.0006/page). After page 1, spent=$0.0006 >= max_cost_usd=$0.0005
        r1 = upload_pdf(fx["vlm_4p"])
        j1 = r1.json()["jobs"][0]["job_id"]
        st1 = wait_job_terminal(j1, 30.0)
        rep1 = requests.get(f"{SERVER_BASE}/api/jobs/{j1}/report", timeout=5).json()
        calls1 = len(MOCK_STATE.vlm_calls())
        cfg1 = requests.get(f"{SERVER_BASE}/api/config", timeout=5).json()

        # Job 2: daily spent is $0.0006 < $0.001, so Job 2 is admitted; page 1 pushes daily spend to $0.0012 >= $0.001
        r2 = upload_pdf(fx["vlm_4p"])
        j2_status = r2.status_code
        st2 = None
        if r2.status_code == 201:
            j2 = r2.json()["jobs"][0]["job_id"]
            st2 = wait_job_terminal(j2, 30.0)
        calls2 = len(MOCK_STATE.vlm_calls())
        cfg2 = requests.get(f"{SERVER_BASE}/api/config", timeout=5).json()

        # Job 3: MUST be rejected because daily_spent_usd ($0.0012) >= daily_budget_usd ($0.001)
        r3 = upload_pdf(fx["vlm_1p"])
        res["run1"] = {
            "job1_status": st1["status"],
            "job1_cost_usd": st1["cost_usd"],
            "job1_vlm_calls": calls1,
            "job1_degraded_pages": rep1.get("degraded_pages", []),
            "after_job1_daily_spent": cfg1["limits"]["daily_spent_usd"],
            "after_job1_exhausted": cfg1["limits"]["daily_budget_exhausted"],
            "job2_upload_http": j2_status,
            "job2_status": st2["status"] if st2 else None,
            "job2_cost_usd": st2["cost_usd"] if st2 else None,
            "total_vlm_calls_after_job2": calls2,
            "after_job2_daily_spent": cfg2["limits"]["daily_spent_usd"],
            "after_job2_exhausted": cfg2["limits"]["daily_budget_exhausted"],
            "job3_upload_http": r3.status_code,
            "job3_error_body": r3.json() if r3.headers.get("content-type", "").startswith("application/json") else r3.text,
        }

    # Restart against SAME data_dir -> verify daily_spent_usd persists and upload is still rejected!
    with UnspineServer("s4_budget", data_dir, cache_dir, env_overrides=env, log_suffix="_run2"):
        cfg_restart = requests.get(f"{SERVER_BASE}/api/config", timeout=5).json()
        r4 = upload_pdf(fx["vlm_1p"])
        res["after_restart"] = {
            "daily_spent_usd": cfg_restart["limits"]["daily_spent_usd"],
            "daily_budget_exhausted": cfg_restart["limits"]["daily_budget_exhausted"],
            "job4_upload_http": r4.status_code,
            "job4_error_body": r4.json() if r4.headers.get("content-type", "").startswith("application/json") else r4.text,
        }

    # 4b: Concurrency overshoot test (vision_concurrency=4, daily_budget=0.001, max_cost=0.0005)
    MOCK_STATE.reset()
    MOCK_STATE.vlm_delay_ms = 200
    MOCK_STATE.vlm_usage = {"prompt_tokens": 2000, "completion_tokens": 500}
    base_o = RAW_DIR / "s4_budget_overshoot"
    with UnspineServer(
        "s4_budget_overshoot",
        base_o / "data",
        base_o / "cache",
        env_overrides={
            "UNSPINE_DAILY_BUDGET_USD": "0.001",
            "UNSPINE_MAX_COST_USD": "0.0005",
            "UNSPINE_MAX_COST_USD_CAP": "0.0005",
            "UNSPINE_VISION_CONCURRENCY": "4",
            "UNSPINE_DECISIONS_PROVIDER": "none",
        },
    ):
        r = upload_pdf(fx["vlm_4p"])
        st = wait_job_terminal(r.json()["jobs"][0]["job_id"], 30.0)
        cfg_o = requests.get(f"{SERVER_BASE}/api/config", timeout=5).json()
        res["concurrency_overshoot"] = {
            "vlm_calls": len(MOCK_STATE.vlm_calls()),
            "job_cost_usd": st["cost_usd"],
            "daily_budget_usd": 0.001,
            "max_cost_usd": 0.0005,
            "daily_spent_usd": cfg_o["limits"]["daily_spent_usd"],
            "overshoot_ratio_vs_per_job_cap": round(st["cost_usd"] / 0.0005, 2),
            "overshoot_ratio_vs_daily_budget": round(cfg_o["limits"]["daily_spent_usd"] / 0.001, 2),
        }

    return res


def scenario_5_ttl_reaping(fx: dict[str, Path]) -> dict[str, Any]:
    print("=== Scenario 5: TTL Automatic Reaping (waiting ~65s for 60s reaper tick) ===", flush=True)
    MOCK_STATE.reset()
    base = RAW_DIR / "s5_ttl"
    data_dir = base / "data"
    cache_dir = base / "cache"

    # Plant an orphaned pre-restart job dir to verify whether reaper cleans it up
    orphan_dir = data_dir / "job_orphan_prerestart"
    orphan_dir.mkdir(parents=True, exist_ok=True)
    (orphan_dir / "input.pdf").write_bytes(b"%PDF-1.4\n%%EOF")
    (orphan_dir / "state.json").write_text(
        json.dumps(
            {
                "job_id": "job_orphan_prerestart",
                "filename": "orphan.pdf",
                "status": "completed",
                "total_pages": 1,
                "completed_pages": 1,
                "current_page": 1,
                "pending_reviews": 0,
                "cost_usd": 0.0,
                "epub_ready": True,
                "created_at_ms": 1000,
                "updated_at_ms": 1000,
            }
        )
    )

    t_start = time.monotonic()
    with UnspineServer(
        "s5_ttl",
        data_dir,
        cache_dir,
        env_overrides={
            "UNSPINE_JOB_TTL_SECS": "3",
            "UNSPINE_DECISIONS_PROVIDER": "none",
        },
    ):
        r = upload_pdf(fx["prose_2p"])
        jid = r.json()["jobs"][0]["job_id"]
        st = wait_job_terminal(jid, 15.0)
        job_dir = data_dir / jid

        def snapshot_artifacts() -> dict[str, bool]:
            epubs = list((job_dir / "output").glob("*.epub")) if (job_dir / "output").exists() else []
            return {
                "job_dir": job_dir.exists(),
                "input_pdf": (job_dir / "input.pdf").exists(),
                "output_epub": len(epubs) > 0,
                "pages_dir": (job_dir / "pages").exists(),
                "state_json": (job_dir / "state.json").exists(),
                "orphan_dir": orphan_dir.exists(),
            }

        at_finish = snapshot_artifacts()
        time.sleep(8.0)  # Past TTL=3s, before first 60s reaper tick
        at_8s = snapshot_artifacts()

        # Poll until reaper deletes job_dir or 72s elapsed since server start
        reaped_at_s: float | None = None
        while time.monotonic() - t_start < 72.0:
            if not job_dir.exists():
                reaped_at_s = round(time.monotonic() - t_start, 2)
                break
            time.sleep(1.0)
        at_end = snapshot_artifacts()
        get_after = requests.get(f"{SERVER_BASE}/api/jobs/{jid}", timeout=5)

    return {
        "job_id": jid,
        "job_status": st["status"],
        "ttl_secs": 3,
        "artifacts_at_finish": at_finish,
        "artifacts_at_8s_past_ttl": at_8s,
        "reaped_at_secs_since_server_start": reaped_at_s,
        "artifacts_after_reaper_tick": at_end,
        "get_job_http_after_reap": get_after.status_code,
        "orphan_dir_reaped": not at_end["orphan_dir"],
    }


def scenario_6_cache_key_isolation(fx: dict[str, Path]) -> dict[str, Any]:
    print("=== Scenario 6: Cache Key Isolation Side-Effect ===", flush=True)
    res: dict[str, Any] = {}
    base = RAW_DIR / "s6_cache"
    data_dir = base / "data"
    cache_dir = base / "cache"

    with UnspineServer(
        "s6_cache",
        data_dir,
        cache_dir,
        env_overrides={
            "UNSPINE_DECISIONS_PROVIDER": "liquid",
            "UNSPINE_DECISIONS_MODEL": "d1.3-ultra",
            "UNSPINE_VISION_MODEL": "mock-model-a",
            "UNSPINE_IP_MAX_JOBS_PER_DAY": "50",
        },
    ):
        # 6a: preset=fast vs preset=max_accuracy on prose_2p.pdf
        MOCK_STATE.reset()
        r1 = upload_pdf(fx["prose_2p"], query={"preset": "fast"})
        j1 = wait_job_terminal(r1.json()["jobs"][0]["job_id"], 20.0)
        c1 = MOCK_STATE.count_calls()
        rep1 = requests.get(f"{SERVER_BASE}/api/jobs/{j1['job_id']}/report", timeout=5).json()
        cache_after_fast = len(count_cache_files(cache_dir))

        r2 = upload_pdf(fx["prose_2p"], query={"preset": "max_accuracy"})
        j2 = wait_job_terminal(r2.json()["jobs"][0]["job_id"], 20.0)
        c2 = MOCK_STATE.count_calls()
        rep2 = requests.get(f"{SERVER_BASE}/api/jobs/{j2['job_id']}/report", timeout=5).json()
        cache_after_max = len(count_cache_files(cache_dir))

        r3 = upload_pdf(fx["prose_2p"], query={"preset": "max_accuracy"})
        j3 = wait_job_terminal(r3.json()["jobs"][0]["job_id"], 20.0)
        c3 = MOCK_STATE.count_calls()

        res["s6a_preset_fast_vs_max_accuracy"] = {
            "fast_calls_delta": c1,
            "fast_cost_usd": j1["cost_usd"],
            "fast_cache_files": cache_after_fast,
            "fast_vlm_pages": rep1.get("telemetry", {}).get("vlm_pages"),
            "max_acc_run1_calls_delta": {k: c2[k] - c1[k] for k in c1},
            "max_acc_run1_cost_usd": j2["cost_usd"],
            "max_acc_run1_cache_files": cache_after_max,
            "max_acc_run1_vlm_pages": rep2.get("telemetry", {}).get("vlm_pages"),
            "max_acc_run2_calls_delta": {k: c3[k] - c2[k] for k in c2},
            "max_acc_run2_cost_usd": j3["cost_usd"],
        }

        # 6b: reader_profile=universal vs kindle_friendly on mixed_2p.pdf
        MOCK_STATE.reset()
        r_u = upload_pdf(fx["mixed_2p"], query={"reader_profile": "universal", "preset": "balanced"})
        ju = wait_job_terminal(r_u.json()["jobs"][0]["job_id"], 20.0)
        cu = MOCK_STATE.count_calls()
        ep_u = inspect_epub_zip(requests.get(f"{SERVER_BASE}/api/jobs/{ju['job_id']}/epub", timeout=5).content)

        r_k = upload_pdf(fx["mixed_2p"], query={"reader_profile": "kindle_friendly", "preset": "balanced"})
        jk = wait_job_terminal(r_k.json()["jobs"][0]["job_id"], 20.0)
        ck = MOCK_STATE.count_calls()
        ep_k = inspect_epub_zip(requests.get(f"{SERVER_BASE}/api/jobs/{jk['job_id']}/epub", timeout=5).content)

        res["s6b_reader_profile"] = {
            "universal_calls": cu,
            "kindle_calls_delta": {k: ck[k] - cu[k] for k in cu},
            "universal_epub_size": ep_u["size"],
            "kindle_epub_size": ep_k["size"],
            "css_differs": ep_u["css"] != ep_k["css"],
            "opf_differs": ep_u["opf"] != ep_k["opf"],
            "universal_has_ncx": any(n.endswith(".ncx") for n in ep_u["files"]),
            "kindle_has_ncx": any(n.endswith(".ncx") for n in ep_k["files"]),
            "decisions_hit_cache_on_run2": (ck["decisions"] - cu["decisions"]) == 0,
            "vlm_hit_cache_on_run2": (ck["vlm"] - cu["vlm"]) == 0,
        }

        # 6c: horizontalize_vertical=false vs true on vertical_1p.pdf (mock returns vertical_rl!)
        MOCK_STATE.reset()
        MOCK_STATE.decisions_default["writing_direction"] = "vertical_rl"
        MOCK_STATE.vlm_default = {"mode": "ok", "writing_direction": "vertical_rl"}

        r_vf = upload_pdf(fx["vertical_1p"], query={"horizontalize_vertical": "false"})
        jvf = wait_job_terminal(r_vf.json()["jobs"][0]["job_id"], 20.0)
        cvf = MOCK_STATE.count_calls()
        ep_vf = inspect_epub_zip(requests.get(f"{SERVER_BASE}/api/jobs/{jvf['job_id']}/epub", timeout=5).content)

        r_vt = upload_pdf(fx["vertical_1p"], query={"horizontalize_vertical": "true"})
        jvt = wait_job_terminal(r_vt.json()["jobs"][0]["job_id"], 20.0)
        cvt = MOCK_STATE.count_calls()
        ep_vt = inspect_epub_zip(requests.get(f"{SERVER_BASE}/api/jobs/{jvt['job_id']}/epub", timeout=5).content)

        res["s6c_horizontalize_vertical"] = {
            "false_calls": cvf,
            "true_calls_delta": {k: cvt[k] - cvf[k] for k in cvf},
            "false_has_rtl_or_vertical": ("vertical-rl" in ep_vf["css"] or 'page-progression-direction="rtl"' in ep_vf["opf"]),
            "true_has_rtl_or_vertical": ("vertical-rl" in ep_vt["css"] or 'page-progression-direction="rtl"' in ep_vt["opf"]),
            "opf_differs": ep_vf["opf"] != ep_vt["opf"],
            "css_differs": ep_vf["css"] != ep_vt["css"],
            "decisions_hit_cache_on_run2": (cvt["decisions"] - cvf["decisions"]) == 0,
            "vlm_hit_cache_on_run2": (cvt["vlm"] - cvf["vlm"]) == 0,
        }

        # 6d: VLM model mock-model-a vs mock-model-b (plus repeat mock-model-a)
        MOCK_STATE.reset()
        requests.put(f"{SERVER_BASE}/api/config", json={"vision_model": "mock-model-a"}, timeout=5)
        r_ma1 = upload_pdf(fx["vlm_1p"])
        j_ma1 = wait_job_terminal(r_ma1.json()["jobs"][0]["job_id"], 20.0)
        c_ma1 = MOCK_STATE.count_calls()
        ep_ma1 = inspect_epub_zip(requests.get(f"{SERVER_BASE}/api/jobs/{j_ma1['job_id']}/epub", timeout=5).content)

        r_ma2 = upload_pdf(fx["vlm_1p"])
        j_ma2 = wait_job_terminal(r_ma2.json()["jobs"][0]["job_id"], 20.0)
        c_ma2 = MOCK_STATE.count_calls()

        requests.put(f"{SERVER_BASE}/api/config", json={"vision_model": "mock-model-b"}, timeout=5)
        r_mb = upload_pdf(fx["vlm_1p"])
        j_mb = wait_job_terminal(r_mb.json()["jobs"][0]["job_id"], 20.0)
        c_mb = MOCK_STATE.count_calls()
        ep_mb = inspect_epub_zip(requests.get(f"{SERVER_BASE}/api/jobs/{j_mb['job_id']}/epub", timeout=5).content)
        vlm_models_seen = [r["model"] for r in MOCK_STATE.vlm_calls()]

        res["s6d_vlm_model_isolation"] = {
            "model_a_run1_vlm_calls": c_ma1["vlm"],
            "model_a_run2_vlm_calls_delta": c_ma2["vlm"] - c_ma1["vlm"],
            "model_b_vlm_calls_delta": c_mb["vlm"] - c_ma2["vlm"],
            "vlm_models_seen": vlm_models_seen,
            "model_a_epub_contains_a": any("mock_model=mock-model-a" in t for t in ep_ma1["xhtml_texts"]),
            "model_b_epub_contains_b": any("mock_model=mock-model-b" in t for t in ep_mb["xhtml_texts"]),
            "vlm_is_cached_at_all": (c_ma2["vlm"] - c_ma1["vlm"]) == 0,
        }

        # 6e: Decisions model d1.3-ultra (liquid) vs gpt-6-luna (open_ai) + base_url omission + d1.3
        MOCK_STATE.reset()
        r_put_liq = requests.put(
            f"{SERVER_BASE}/api/config",
            json={
                "decisions_provider": "liquid",
                "decisions_base_url": f"{MOCK_BASE}/decisions/v1",
                "decisions_model": "d1.3-ultra",
                "decisions_api_key": DUMMY_DECISIONS_KEY,
            },
            timeout=5,
        )
        assert r_put_liq.status_code == 200, r_put_liq.text
        r_d1 = upload_pdf(fx["mixed_2p"], query={"preset": "balanced"})
        wait_job_terminal(r_d1.json()["jobs"][0]["job_id"], 20.0)
        c_d1 = MOCK_STATE.count_calls()

        # Test "openai" (what web UI index.html sends!) vs "open_ai" (serde snake_case!)
        r_put_openai_bad = requests.put(
            f"{SERVER_BASE}/api/config",
            json={
                "decisions_provider": "openai",
                "decisions_base_url": f"{MOCK_BASE}/v1",
                "decisions_model": "gpt-6-luna",
                "decisions_api_key": DUMMY_DECISIONS_KEY,
            },
            timeout=5,
        )
        r_put_openai_ok = requests.put(
            f"{SERVER_BASE}/api/config",
            json={
                "decisions_provider": "open_ai",
                "decisions_base_url": f"{MOCK_BASE}/v1",
                "decisions_model": "gpt-6-luna",
                "decisions_api_key": DUMMY_DECISIONS_KEY,
            },
            timeout=5,
        )
        assert r_put_openai_ok.status_code == 200, r_put_openai_ok.text
        r_d2 = upload_pdf(fx["mixed_2p"], query={"preset": "balanced"})
        wait_job_terminal(r_d2.json()["jobs"][0]["job_id"], 20.0)
        c_d2 = MOCK_STATE.count_calls()

        # Repeat gpt-6-luna -> should hit Decisions cache
        r_d2_rep = upload_pdf(fx["mixed_2p"], query={"preset": "balanced"})
        wait_job_terminal(r_d2_rep.json()["jobs"][0]["job_id"], 20.0)
        c_d2_rep = MOCK_STATE.count_calls()

        # Switch back to liquid d1.3-ultra with DIFFERENT base_url (/alt/decisions/v1) to check base_url omission!
        r_put_alt = requests.put(
            f"{SERVER_BASE}/api/config",
            json={
                "decisions_provider": "liquid",
                "decisions_base_url": f"{MOCK_BASE}/alt/decisions/v1",
                "decisions_model": "d1.3-ultra",
                "decisions_api_key": DUMMY_DECISIONS_KEY,
            },
            timeout=5,
        )
        assert r_put_alt.status_code == 200, r_put_alt.text
        r_d3 = upload_pdf(fx["mixed_2p"], query={"preset": "balanced"})
        wait_job_terminal(r_d3.json()["jobs"][0]["job_id"], 20.0)
        c_d3 = MOCK_STATE.count_calls()

        # Switch liquid model d1.3-ultra -> d1.3 (same provider, different model) -> must miss cache
        r_put_d13 = requests.put(
            f"{SERVER_BASE}/api/config",
            json={
                "decisions_provider": "liquid",
                "decisions_base_url": f"{MOCK_BASE}/decisions/v1",
                "decisions_model": "d1.3",
                "decisions_api_key": DUMMY_DECISIONS_KEY,
            },
            timeout=5,
        )
        assert r_put_d13.status_code == 200, r_put_d13.text
        r_d4 = upload_pdf(fx["mixed_2p"], query={"preset": "balanced"})
        wait_job_terminal(r_d4.json()["jobs"][0]["job_id"], 20.0)
        c_d4 = MOCK_STATE.count_calls()

        decisions_trace = [
            {"path": r["path"], "model": r["model"], "stage_hint": r.get("stage_hint")}
            for r in MOCK_STATE.decisions_calls()
        ]

        res["s6e_decisions_model_and_baseurl"] = {
            "put_openai_http_status": r_put_openai_bad.status_code,
            "put_openai_error_body": r_put_openai_bad.text[:240],
            "put_open_ai_http_status": r_put_openai_ok.status_code,
            "liquid_d1_3_ultra_calls": c_d1["decisions"],
            "openai_gpt_6_luna_calls_delta": c_d2["decisions"] - c_d1["decisions"],
            "openai_gpt_6_luna_repeat_calls_delta": c_d2_rep["decisions"] - c_d2["decisions"],
            "liquid_alt_baseurl_calls_delta": c_d3["decisions"] - c_d2_rep["decisions"],
            "liquid_d1_3_calls_delta": c_d4["decisions"] - c_d3["decisions"],
            "cache_hit_across_different_base_url": (c_d3["decisions"] - c_d2_rep["decisions"]) == 0,
            "decisions_trace": decisions_trace,
            "total_decisions_cache_files": len(count_cache_files(cache_dir)),
        }

    return res


def scenario_7_fault_injection(fx: dict[str, Path]) -> dict[str, Any]:
    print("=== Scenario 7: Provider Fault Injection ===", flush=True)
    res: dict[str, Any] = {}
    base = RAW_DIR / "s7_faults"
    data_dir = base / "data"
    cache_dir = base / "cache"
    toml_cfg = build_toml_config(data_dir, cache_dir, vision_timeout=10, decisions_timeout=2)

    def run_subtest(
        name: str,
        pdf_key: str,
        setup_fn: Callable[[], None],
        use_decisions: bool = False,
        preset: str = "balanced",
        timeout: float = 60.0,
    ) -> dict[str, Any]:
        print(f"  -> {name}", flush=True)
        # Wipe cache dir per subtest to prevent cross-test Decisions cache hits
        if cache_dir.exists():
            shutil.rmtree(cache_dir)
        cache_dir.mkdir(parents=True, exist_ok=True)
        MOCK_STATE.reset()
        requests.put(
            f"{SERVER_BASE}/api/config",
            json={
                "decisions_provider": "liquid" if use_decisions else "none",
                "decisions_base_url": f"{MOCK_BASE}/decisions/v1",
                "decisions_model": "d1.3-ultra",
                "decisions_api_key": DUMMY_DECISIONS_KEY,
                "vision_model": "mock-model-a",
                "vision_concurrency": 2,
            },
            timeout=5,
        )
        setup_fn()
        t0 = time.monotonic()
        r = upload_pdf(fx[pdf_key], query={"preset": preset})
        assert r.status_code == 201, f"{name}: upload failed {r.status_code} {r.text}"
        jid = r.json()["jobs"][0]["job_id"]
        st = wait_job_terminal(jid, timeout=timeout)
        elapsed_ms = round((time.monotonic() - t0) * 1000, 1)
        rep = {}
        rep_r = requests.get(f"{SERVER_BASE}/api/jobs/{jid}/report", timeout=5)
        if rep_r.status_code == 200:
            rep = rep_r.json()
        epub_size = 0
        epub_text_len = 0
        epub_img_count = 0
        epub_r = requests.get(f"{SERVER_BASE}/api/jobs/{jid}/epub", timeout=5)
        if epub_r.status_code == 200:
            ep = inspect_epub_zip(epub_r.content)
            epub_size = ep["size"]
            epub_text_len = sum(len(t) for t in ep["xhtml_texts"])
            epub_img_count = sum(1 for n in ep["files"] if n.endswith((".png", ".jpg", ".jpeg", ".webp")))

        events_path = data_dir / jid / "events.jsonl"
        events = []
        if events_path.exists():
            for line in events_path.read_text().splitlines():
                ev = json.loads(line)
                etype = ev.get("type")
                if etype in ("rate_limit_backoff", "page_repair_started", "page_verified", "job_failed", "job_completed"):
                    events.append({"event": etype, "payload": ev.get("payload")})

        log = MOCK_STATE.snapshot_log()
        trace = []
        for idx, rec in enumerate(log):
            gap_ms = round((rec["ts_mono"] - log[idx - 1]["ts_mono"]) * 1000, 1) if idx > 0 else 0.0
            trace.append(
                {
                    "path": rec["path"],
                    "status": rec["response_status"],
                    "action": rec["action"],
                    "req_mode": rec.get("req_mode"),
                    "tile": rec.get("tile"),
                    "max_tokens": rec.get("max_tokens"),
                    "retry_after": rec.get("retry_after"),
                    "gap_ms": gap_ms,
                    "latency_ms": rec["latency_ms"],
                }
            )
        return {
            "job_status": st["status"],
            "error": st.get("error"),
            "elapsed_ms": elapsed_ms,
            "vlm_call_count": len(MOCK_STATE.vlm_calls()),
            "decisions_call_count": len(MOCK_STATE.decisions_calls()),
            "degraded_pages": rep.get("degraded_pages", []),
            "pages_summary": [
                {"page_num": p["page_num"], "state": p["state"], "proxy_score": p["proxy_score"]}
                for p in rep.get("pages", [])
            ],
            "epub_size": epub_size,
            "epub_xhtml_len": epub_text_len,
            "epub_img_count": epub_img_count,
            "has_rate_limit_backoff_event": any(e.get("event") == "rate_limit_backoff" for e in events),
            "repair_events": [e for e in events if e.get("event") == "page_repair_started"],
            "trace": trace,
        }

    with UnspineServer(
        "s7_faults",
        data_dir,
        cache_dir,
        env_overrides={"UNSPINE_IP_MAX_JOBS_PER_DAY": "50"},
        toml_config=toml_cfg,
    ):
        # 7a: VLM 429 x2 with Retry-After: 1, then 200 OK
        def setup_7a() -> None:
            MOCK_STATE.vlm_queue.append({"mode": "http_error", "status": 429, "retry_after": 1, "message": "rate limit 1"})
            MOCK_STATE.vlm_queue.append({"mode": "http_error", "status": 429, "retry_after": 1, "message": "rate limit 2"})
        res["7a_vlm_429_x2_retry_after_1"] = run_subtest("7a VLM 429x2 Retry-After:1", "vlm_1p", setup_7a)

        # 7b: Decisions 429 x2 with Retry-After: 1, then 200 OK
        def setup_7b() -> None:
            MOCK_STATE.decisions_queue.append({"mode": "http_error", "status": 429, "retry_after": 1, "message": "liq 429 1"})
            MOCK_STATE.decisions_queue.append({"mode": "http_error", "status": 429, "retry_after": 1, "message": "liq 429 2"})
        res["7b_decisions_429_x2_retry_after_1"] = run_subtest(
            "7b Decisions 429x2 Retry-After:1", "mixed_2p", setup_7b, use_decisions=True, preset="fast"
        )

        # 7c: VLM 500 x2, 502 x2, 503 x2 then 200
        for code in (500, 502, 503):
            def make_setup(c: int) -> Callable[[], None]:
                def _s() -> None:
                    MOCK_STATE.vlm_queue.append({"mode": "http_error", "status": c, "message": f"transient {c} #1"})
                    MOCK_STATE.vlm_queue.append({"mode": "http_error", "status": c, "message": f"transient {c} #2"})
                return _s
            res[f"7c_vlm_{code}_x2_then_200"] = run_subtest(f"7c VLM {code}x2 -> 200", "vlm_1p", make_setup(code))

        # 7d: Persistent VLM 503 (anchored -> Rung 3 native; image-only -> Rung 4 raster)
        def setup_503_persist() -> None:
            MOCK_STATE.vlm_default = {"mode": "http_error", "status": 503, "message": "overloaded"}
        res["7d_vlm_503_persist_anchored"] = run_subtest(
            "7d VLM 503 persist (anchored)", "complex_anchored_1p", setup_503_persist, use_decisions=True, preset="max_accuracy"
        )
        res["7d_vlm_503_persist_image_only"] = run_subtest(
            "7d VLM 503 persist (image-only)", "vlm_1p", setup_503_persist
        )

        # 7e: Timeouts (VLM 10s client timeout vs 12s hang; Decisions 2s client timeout vs 4s hang)
        def setup_vlm_hang() -> None:
            MOCK_STATE.vlm_default = {"mode": "http_error", "status": 200, "sleep_secs": 12}
        res["7e_vlm_timeout_hang"] = run_subtest(
            "7e VLM hang/timeout (12s > 10s)", "vlm_1p", setup_vlm_hang, timeout=140.0
        )

        def setup_dec_hang() -> None:
            MOCK_STATE.decisions_default = {"mode": "ok", "sleep_secs": 4}
        res["7e_decisions_timeout_hang"] = run_subtest(
            "7e Decisions hang/timeout (4s > 2s)", "prose_2p", setup_dec_hang, use_decisions=True, preset="max_accuracy", timeout=60.0
        )

        # 7f: Malformed / truncated JSON
        def setup_malformed() -> None:
            MOCK_STATE.vlm_default = {"mode": "raw_malformed", "raw_body": '{"blocks": ['}
        res["7f_vlm_malformed_json_persist"] = run_subtest("7f VLM malformed JSON", "vlm_1p", setup_malformed)

        # 7g: Empty choices: []
        def setup_empty_choices() -> None:
            MOCK_STATE.vlm_default = {"mode": "empty_choices"}
        res["7g_vlm_empty_choices_persist"] = run_subtest("7g VLM empty choices", "vlm_1p", setup_empty_choices)

        # 7h: Repetition loop (Untrusted-200)
        def setup_rep_loop() -> None:
            MOCK_STATE.vlm_default = {"mode": "repetition_loop"}
        res["7h_vlm_repetition_loop_persist"] = run_subtest("7h VLM repetition loop", "vlm_1p", setup_rep_loop)

        # 7i: finish_reason: "length" token exhaustion (2x then ok to verify Rung 1 bump + flip, AND persist!)
        def setup_len_once() -> None:
            MOCK_STATE.vlm_queue.append({"mode": "length_exhausted"})
        res["7i_vlm_length_once_anchored"] = run_subtest(
            "7i VLM finish_reason=length once (anchored)", "complex_anchored_1p", setup_len_once, use_decisions=True, preset="max_accuracy"
        )

        def setup_len_persist() -> None:
            MOCK_STATE.vlm_default = {"mode": "length_exhausted"}
        res["7i_vlm_length_persist_image_only"] = run_subtest(
            "7i VLM finish_reason=length persist (image-only)", "vlm_1p", setup_len_persist
        )

        # 7j: 401 Unauthorized (VLM) -> fail-fast (1 call!)
        def setup_401_vlm() -> None:
            MOCK_STATE.vlm_default = {"mode": "http_error", "status": 401, "message": "bad key"}
        res["7j_vlm_401_fail_fast"] = run_subtest("7j VLM 401 fail-fast", "vlm_1p", setup_401_vlm)

        # 7k: 401 Unauthorized (Decisions) -> fail-fast (1 call!)
        def setup_401_dec() -> None:
            MOCK_STATE.decisions_default = {"mode": "http_error", "status": 401, "message": "bad liquid key"}
        res["7k_decisions_401_fail_fast"] = run_subtest(
            "7k Decisions 401 fail-fast", "prose_2p", setup_401_dec, use_decisions=True, preset="max_accuracy"
        )

    return res


def scenario_8_disk_memory_hygiene(fx: dict[str, Path]) -> dict[str, Any]:
    print("=== Scenario 8: Disk / Memory Hygiene (20 jobs + 80 crops) ===", flush=True)
    MOCK_STATE.reset()
    base = RAW_DIR / "s8_hygiene"
    data_dir = base / "data"
    cache_dir = base / "cache"

    rss_samples: list[dict[str, Any]] = []
    with UnspineServer(
        "s8_hygiene",
        data_dir,
        cache_dir,
        env_overrides={
            "UNSPINE_MAX_CONCURRENT_JOBS": "4",
            "UNSPINE_IP_MAX_CONCURRENT_JOBS": "4",
            "UNSPINE_IP_MAX_JOBS_PER_DAY": "50",
            "UNSPINE_DECISIONS_PROVIDER": "liquid",
            "UNSPINE_JOB_TTL_SECS": "3600",
        },
    ) as srv:
        rss_baseline = srv.rss_kb()
        rss_samples.append({"step": "baseline", "rss_kb": rss_baseline})
        job_ids: list[str] = []

        # 12 sequential jobs (alternating prose_2p and vlm_1p)
        for i in range(1, 13):
            pdf = fx["vlm_1p"] if i % 2 == 0 else fx["prose_2p"]
            r = upload_pdf(pdf, query={"preset": "balanced"})
            assert r.status_code == 201
            jid = r.json()["jobs"][0]["job_id"]
            wait_job_terminal(jid, 20.0)
            job_ids.append(jid)
            if i in (1, 4, 8, 12):
                rss_samples.append({"step": f"seq_{i}", "rss_kb": srv.rss_kb()})

        # 8 concurrent jobs (2 waves of 4)
        for w in range(1, 3):
            with concurrent.futures.ThreadPoolExecutor(max_workers=4) as ex:
                futs = [ex.submit(upload_pdf, fx["vlm_1p"]) for _ in range(4)]
                resps = [f.result() for f in futs]
            for r in resps:
                assert r.status_code == 201
                jid = r.json()["jobs"][0]["job_id"]
                wait_job_terminal(jid, 20.0)
                job_ids.append(jid)
            rss_samples.append({"step": f"conc_wave_{w}", "rss_kb": srv.rss_kb()})

        # Request 80 distinct crop bboxes on the last VLM job to verify crop_cache cap (64)
        target_jid = job_ids[-1]
        crop_ok = 0
        for i in range(80):
            left = round(0.01 + (i % 10) * 0.05, 3)
            top = round(0.01 + (i // 10) * 0.08, 3)
            cr = requests.get(
                f"{SERVER_BASE}/api/jobs/{target_jid}/pages/1/crop",
                params={"top": top, "bottom": round(top + 0.12, 3), "left": left, "right": round(left + 0.15, 3), "halo": 8},
                timeout=10,
            )
            if cr.status_code == 200:
                crop_ok += 1
        rss_after_crops = srv.rss_kb()
        rss_samples.append({"step": "after_80_crops", "rss_kb": rss_after_crops})

        cfg = requests.get(f"{SERVER_BASE}/api/config", timeout=5).json()
        jobs_count = len(requests.get(f"{SERVER_BASE}/api/jobs", timeout=5).json())
        tmp_data = find_tmp_files(data_dir)
        tmp_cache = find_tmp_files(cache_dir)
        data_bytes = sum(p.stat().st_size for p in data_dir.rglob("*") if p.is_file())
        cache_bytes = sum(p.stat().st_size for p in cache_dir.rglob("*") if p.is_file())

    rss_vals = [s["rss_kb"] for s in rss_samples]
    return {
        "jobs_submitted": len(job_ids),
        "jobs_in_memory": jobs_count,
        "active_jobs_after": cfg["limits"]["active_jobs"],
        "crop_requests_ok": crop_ok,
        "rss_samples": rss_samples,
        "rss_baseline_mb": round(rss_baseline / 1024, 2),
        "rss_peak_mb": round(max(rss_vals) / 1024, 2),
        "rss_end_mb": round(rss_vals[-1] / 1024, 2),
        "rss_growth_mb": round((rss_vals[-1] - rss_baseline) / 1024, 2),
        "rss_growth_per_job_kb": round((rss_vals[-1] - rss_baseline) / max(len(job_ids), 1), 1),
        "tmp_files_in_data": tmp_data,
        "tmp_files_in_cache": tmp_cache,
        "data_dir_mb": round(data_bytes / (1024 * 1024), 2),
        "cache_dir_kb": round(cache_bytes / 1024, 2),
    }


def main() -> int:
    if not UNSPINE_BIN.is_file():
        print(f"ERROR: missing binary {UNSPINE_BIN}", file=sys.stderr)
        return 1

    only = set(sys.argv[1:])
    if not only and RAW_DIR.exists():
        shutil.rmtree(RAW_DIR)
    RAW_DIR.mkdir(parents=True, exist_ok=True)

    fx = generate_fixtures()
    mock_srv = start_mock_server()
    results: dict[str, Any] = {
        "meta": {
            "timestamp": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
            "binary": str(UNSPINE_BIN),
            "server_port": SERVER_PORT,
            "mock_port": MOCK_PORT,
            "fixtures": {k: str(v) for k, v in fx.items()},
        }
    }

    try:
        runners = [
            ("s1_admission_control", scenario_1_admission_control),
            ("s2_pause_resume_cancel", scenario_2_pause_resume_cancel),
            ("s3_sigkill_restart", scenario_3_sigkill_restart),
            ("s4_budget_and_cost_cap", scenario_4_budget_and_cost_cap),
            ("s5_ttl_reaping", scenario_5_ttl_reaping),
            ("s6_cache_key_isolation", scenario_6_cache_key_isolation),
            ("s7_fault_injection", scenario_7_fault_injection),
            ("s8_disk_memory_hygiene", scenario_8_disk_memory_hygiene),
        ]
        for key, fn in runners:
            if only and key not in only:
                continue
            t0 = time.monotonic()
            results[key] = fn(fx)
            results[key]["_scenario_elapsed_s"] = round(time.monotonic() - t0, 2)
    finally:
        mock_srv.shutdown()
        mock_srv.server_close()

    out_name = "results.json" if not only else f"results_{'_'.join(sorted(only))}.json"
    out_path = RAW_DIR / out_name
    out_path.write_text(json.dumps(results, indent=2, ensure_ascii=False), encoding="utf-8")
    print(f"\nDONE -> {out_path}", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
