#!/usr/bin/env python3
"""Wave C Aged-Scan Trigger & Targeted Escalation Validation (Layer B + dev-A).

Evaluates:
1. Deterministic pixel-statistics aged-scan detector calibration across Layer B
   Wikisource Korean scanned docs (dev split only) and v2/dev scanned docs
   (both authentic aged scans and crisp flatbed/synthetic/rasterized scans).
2. Stratified 15-page validation slice:
   - 10 Layer B Wikisource KO dev aged-scan pages across 3 distinct books
     (disjoint from v2d_real_ko_butterfly_ws_scan pages 4-12)
   - 5 dev-A silent-defect pages from Wave B (butterfly_ws p1, p3;
     hanzi1956 p4, p8, p13)
3. Three sequential VLM conditions via bench/research/api_client.py:
   - ember-1_1_150dpi  : muse-ember-1.1  @ 150 DPI (max_long_edge=1600)
   - ember-1_1_300dpi  : muse-ember-1.1  @ 300 DPI (max_long_edge=3200)
   - wonder-1_0_200dpi : muse-wonder-1.0 @ 200 DPI (max_long_edge=2400)

Guardrails:
- Hard local spend cap: $0.52 USD (strictly under $0.55 USD cap)
- Dynamic model prefix resolved from UNSPINE_VISION_MODEL env (bare names only)
- Sequential concurrency=1, 0.4s pacing, reasoning_effort=low, max_tokens=16384
- Never touches any test/ split
- Raw responses/images/JSON summaries stay under gitignored bench/research/raw/wavec_aged_scans/
"""

from __future__ import annotations

import argparse
import difflib
import json
import re
import subprocess
import sys
import unicodedata
from collections import Counter
from pathlib import Path
from typing import Any

import numpy as np
from PIL import Image

REPO_ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO_ROOT / "bench" / "research"))
import api_client  # noqa: E402
import run_a4_ko_scans as a4  # noqa: E402
import run_t1_bakeoff as tb  # noqa: E402

RAW_DIR = REPO_ROOT / "bench" / "research" / "raw" / "wavec_aged_scans"
CALIB_DIR = RAW_DIR / "calib_pngs"
IMAGES_DIR = RAW_DIR / "images"
JPEG_DIR = RAW_DIR / "jpegs"
RESULTS_DIR = RAW_DIR / "results"
SUMMARY_JSON = RAW_DIR / "wavec_aged_scans_summary.json"
CALIB_SUMMARY_JSON = RAW_DIR / "pixel_calibration_summary.json"

EXP_ID = "WAVEC-LAYERB-AGED-SCANS"
EFFORT = "low"
MAX_TOKENS = 16384
TEMPERATURE = 0.0
MIN_INTERVAL_S = 0.4
JPEG_QUALITY = 88
LOCAL_CAP_USD = 0.52
HARD_CAP_USD = 0.55

CONDITIONS: list[dict[str, Any]] = [
    {
        "id": "ember-1_1_150dpi",
        "model": "muse-ember-1.1",
        "effort": EFFORT,
        "dpi": 150,
        "max_long_edge": 1600,
    },
    {
        "id": "ember-1_1_300dpi",
        "model": "muse-ember-1.1",
        "effort": EFFORT,
        "dpi": 300,
        "max_long_edge": 3200,
    },
    {
        "id": "wonder-1_0_200dpi",
        "model": "muse-wonder-1.0",
        "effort": EFFORT,
        "dpi": 200,
        "max_long_edge": 2400,
    },
]
BASELINE_COND_ID = "ember-1_1_150dpi"

# Stratified 15-page slice (dev splits ONLY; zero overlap with test/ or butterfly_ws pp.4-12)
PAGES_SPEC: list[dict[str, Any]] = [
    # --- Layer B Wikisource KO aged scans (10 pages, 3 distinct books) ---
    # 1. 1938 vertical Korean poetry (bitonal uq=16)
    {
        "page_id": "lb_sanhorym_p2",
        "slice": "layer_b_ws_ko",
        "book_group": "sanhorym_1938",
        "source_rel": "campaign/data/layer_b/dev/ws_ko_2330785d95_p6_14.pdf",
        "gt_rel": "campaign/data/layer_b/dev/ws_ko_2330785d95_p6_14.ground_truth.json",
        "gt_kind": "layer_b_blocks",
        "page_num": 2,
        "lang": "ko",
        "writing_dir": "vertical-rl",
        "scan_class": "aged_bitonal_bw",
    },
    {
        "page_id": "lb_sanhorym_p3",
        "slice": "layer_b_ws_ko",
        "book_group": "sanhorym_1938",
        "source_rel": "campaign/data/layer_b/dev/ws_ko_2330785d95_p6_14.pdf",
        "gt_rel": "campaign/data/layer_b/dev/ws_ko_2330785d95_p6_14.ground_truth.json",
        "gt_kind": "layer_b_blocks",
        "page_num": 3,
        "lang": "ko",
        "writing_dir": "vertical-rl",
        "scan_class": "aged_bitonal_bw",
    },
    {
        "page_id": "lb_sanhorym_p5",
        "slice": "layer_b_ws_ko",
        "book_group": "sanhorym_1938",
        "source_rel": "campaign/data/layer_b/dev/ws_ko_2330785d95_p6_14.pdf",
        "gt_rel": "campaign/data/layer_b/dev/ws_ko_2330785d95_p6_14.ground_truth.json",
        "gt_kind": "layer_b_blocks",
        "page_num": 5,
        "lang": "ko",
        "writing_dir": "vertical-rl",
        "scan_class": "aged_bitonal_bw",
    },
    # 2. 1537 Samguk Sagi woodblock vertical Hanja (color yellowed, dark paper)
    {
        "page_id": "lb_samguk_p1",
        "slice": "layer_b_ws_ko",
        "book_group": "samguk_1537",
        "source_rel": "campaign/data/layer_b/dev/ws_ko_2feada0848_p29_36.pdf",
        "gt_rel": "campaign/data/layer_b/dev/ws_ko_2feada0848_p29_36.ground_truth.json",
        "gt_kind": "layer_b_hanja_only",
        "page_num": 1,
        "lang": "zh_hant",
        "writing_dir": "vertical-rl",
        "scan_class": "aged_color_woodblock",
    },
    {
        "page_id": "lb_samguk_p3",
        "slice": "layer_b_ws_ko",
        "book_group": "samguk_1537",
        "source_rel": "campaign/data/layer_b/dev/ws_ko_2feada0848_p29_36.pdf",
        "gt_rel": "campaign/data/layer_b/dev/ws_ko_2feada0848_p29_36.ground_truth.json",
        "gt_kind": "layer_b_hanja_only",
        "page_num": 3,
        "lang": "zh_hant",
        "writing_dir": "vertical-rl",
        "scan_class": "aged_color_woodblock",
    },
    {
        "page_id": "lb_samguk_p7",
        "slice": "layer_b_ws_ko",
        "book_group": "samguk_1537",
        "source_rel": "campaign/data/layer_b/dev/ws_ko_2feada0848_p29_36.pdf",
        "gt_rel": "campaign/data/layer_b/dev/ws_ko_2feada0848_p29_36.ground_truth.json",
        "gt_kind": "layer_b_hanja_only",
        "page_num": 7,
        "lang": "zh_hant",
        "writing_dir": "vertical-rl",
        "scan_class": "aged_color_woodblock",
    },
    # 3. 1947 Butterfly monograph (disjoint pages from v2d_real_ko_butterfly_ws_scan pp.4-12)
    {
        "page_id": "lb_butterfly_p13_21_p1",
        "slice": "layer_b_ws_ko",
        "book_group": "butterfly_1947_lb",
        "source_rel": "campaign/data/layer_b/dev/ws_ko_6a5bd912e0_p13_21.pdf",
        "gt_rel": "campaign/data/layer_b/dev/ws_ko_6a5bd912e0_p13_21.ground_truth.json",
        "gt_kind": "layer_b_blocks",
        "page_num": 1,
        "lang": "ko",
        "writing_dir": "horizontal-tb",
        "scan_class": "aged_bitonal_bw",
    },
    {
        "page_id": "lb_butterfly_p13_21_p4",
        "slice": "layer_b_ws_ko",
        "book_group": "butterfly_1947_lb",
        "source_rel": "campaign/data/layer_b/dev/ws_ko_6a5bd912e0_p13_21.pdf",
        "gt_rel": "campaign/data/layer_b/dev/ws_ko_6a5bd912e0_p13_21.ground_truth.json",
        "gt_kind": "layer_b_blocks",
        "page_num": 4,
        "lang": "ko",
        "writing_dir": "horizontal-tb",
        "scan_class": "aged_bitonal_bw",
    },
    {
        "page_id": "lb_butterfly_p22_30_p5",
        "slice": "layer_b_ws_ko",
        "book_group": "butterfly_1947_lb",
        "source_rel": "campaign/data/layer_b/dev/ws_ko_6a5bd912e0_p22_30.pdf",
        "gt_rel": "campaign/data/layer_b/dev/ws_ko_6a5bd912e0_p22_30.ground_truth.json",
        "gt_kind": "layer_b_blocks",
        "page_num": 5,
        "lang": "ko",
        "writing_dir": "horizontal-tb",
        "scan_class": "aged_bitonal_bw",
    },
    {
        "page_id": "lb_butterfly_p31_39_p9",
        "slice": "layer_b_ws_ko",
        "book_group": "butterfly_1947_lb",
        "source_rel": "campaign/data/layer_b/dev/ws_ko_6a5bd912e0_p31_39.pdf",
        "gt_rel": "campaign/data/layer_b/dev/ws_ko_6a5bd912e0_p31_39.ground_truth.json",
        "gt_kind": "layer_b_blocks",
        "page_num": 9,
        "lang": "ko",
        "writing_dir": "horizontal-tb",
        "scan_class": "aged_bitonal_bw",
    },
    # --- 5 dev-A silent-defect pages from Wave B ---
    {
        "page_id": "deva_butterfly_p1",
        "slice": "deva_silent_defect",
        "book_group": "v2d_real_ko_butterfly_ws_scan",
        "source_rel": "v2/dev/v2d_real_ko_butterfly_ws_scan.pdf",
        "gt_rel": "v2/dev/v2d_real_ko_butterfly_ws_scan.truth.json",
        "gt_kind": "v2_ref_page",
        "page_num": 1,
        "lang": "ko",
        "writing_dir": "horizontal-tb",
        "scan_class": "aged_bitonal_bw",
    },
    {
        "page_id": "deva_butterfly_p3",
        "slice": "deva_silent_defect",
        "book_group": "v2d_real_ko_butterfly_ws_scan",
        "source_rel": "v2/dev/v2d_real_ko_butterfly_ws_scan.pdf",
        "gt_rel": "v2/dev/v2d_real_ko_butterfly_ws_scan.truth.json",
        "gt_kind": "v2_ref_page",
        "page_num": 3,
        "lang": "ko",
        "writing_dir": "horizontal-tb",
        "scan_class": "aged_bitonal_bw",
    },
    {
        "page_id": "deva_hanzi1956_p4",
        "slice": "deva_silent_defect",
        "book_group": "v2d_real_zhs_hanzi1956_scan",
        "source_rel": "v2/dev/v2d_real_zhs_hanzi1956_scan.pdf",
        "gt_rel": "v2/dev/v2d_real_zhs_hanzi1956_scan.truth.json",
        "gt_kind": "v2_ref_caption_plus_table",
        "page_num": 4,
        "lang": "zh_hans",
        "writing_dir": "horizontal-tb",
        "scan_class": "aged_color_bleed",
    },
    {
        "page_id": "deva_hanzi1956_p8",
        "slice": "deva_silent_defect",
        "book_group": "v2d_real_zhs_hanzi1956_scan",
        "source_rel": "v2/dev/v2d_real_zhs_hanzi1956_scan.pdf",
        "gt_rel": "v2/dev/v2d_real_zhs_hanzi1956_scan.truth.json",
        "gt_kind": "v2_ref_caption_plus_table",
        "page_num": 8,
        "lang": "zh_hans",
        "writing_dir": "horizontal-tb",
        "scan_class": "aged_color_bleed",
    },
    {
        "page_id": "deva_hanzi1956_p13",
        "slice": "deva_silent_defect",
        "book_group": "v2d_real_zhs_hanzi1956_scan",
        "source_rel": "v2/dev/v2d_real_zhs_hanzi1956_scan.pdf",
        "gt_rel": "v2/dev/v2d_real_zhs_hanzi1956_scan.truth.json",
        "gt_kind": "v2_ref_caption_plus_table",
        "page_num": 13,
        "lang": "zh_hans",
        "writing_dir": "horizontal-tb",
        "scan_class": "aged_color_bleed",
    },
]

# Calibration corpus ground-truth labels (aged vs crisp) for pixel detector evaluation
CALIB_LABELS: dict[str, tuple[str, str]] = {
    # Aged archival scans
    "ws_ko_2330785d95_p6_14": ("aged", "aged_bitonal_bw"),
    "ws_ko_2330785d95_p69_77": ("aged", "aged_bitonal_bw"),
    "ws_ko_2330785d95_p97_105": ("aged", "aged_bitonal_bw"),
    "ws_ko_2feada0848_p29_36": ("aged", "aged_color_woodblock"),
    "ws_ko_6a5bd912e0_p13_21": ("aged", "aged_bitonal_bw"),
    "ws_ko_6a5bd912e0_p22_30": ("aged", "aged_bitonal_bw"),
    "ws_ko_6a5bd912e0_p31_39": ("aged", "aged_bitonal_bw"),
    "v2d_real_ko_butterfly_ws_scan": ("aged", "aged_bitonal_bw"),
    "v2d_real_zhs_hanzi1956_scan": ("aged", "aged_color_bleed"),
    "v2d_real_ko_althusius_scan": ("aged", "aged_bitonal_bw"),
    "v2d_real_en_genzh_scan": ("aged", "aged_bitonal_bw"),
    # Crisp scans (authentic modern flatbed + real_layout_rasterized + synthetic)
    "v2d_real_ko_pm_whitepaper_scan": ("crisp", "crisp_bitonal_flatbed"),
    "v2d_real_ko_healing_agri_scan": ("crisp", "crisp_layout_raster"),
    "v2d_real_ko_phwr_walk_scan": ("crisp", "crisp_layout_raster"),
    "v2d_ja_tategaki_scan": ("crisp", "crisp_synthetic"),
    "v2d_ko_monograph_scan": ("crisp", "crisp_synthetic"),
    "v2d_ko_twoup_scan": ("crisp", "crisp_synthetic"),
    "v2d_zhs_mono_scan": ("crisp", "crisp_synthetic"),
    "v2d_zht_mono_scan": ("crisp", "crisp_synthetic"),
    # Excluded from crisp/aged binary denominator by default; reported separately
    "v2d_en_degraded_scan": ("synth_degraded", "synthetic_degraded"),
}


def _assert_not_test_split(rel_path: str) -> None:
    norm = rel_path.replace("\\", "/")
    if "/test/" in norm or norm.startswith("test/") or "v2/test" in norm:
        raise RuntimeError(f"Refusing sealed test split path: {rel_path}")


def load_gt_text(page: dict[str, Any], corpus_root: Path) -> str:
    _assert_not_test_split(page["gt_rel"])
    gt_path = corpus_root / page["gt_rel"]
    data = json.loads(gt_path.read_text(encoding="utf-8"))
    kind = page["gt_kind"]
    if kind == "layer_b_blocks":
        return "\n".join(b["text"] for b in data["blocks"] if b["page"] == page["page_num"])
    if kind == "layer_b_hanja_only":
        # Woodblock images only contain the classical Hanja lines (not modern KO translations).
        return "\n".join(
            b["text"]
            for b in data["blocks"]
            if b["page"] == page["page_num"] and not any("\uac00" <= ch <= "\ud7a3" for ch in b["text"])
        )
    if kind in ("v2_ref_page", "v2_ref_caption_plus_table"):
        for r in data["reference_text_pages"]:
            if r["page_num"] == page["page_num"]:
                return r["text"]
        raise KeyError(f"Missing reference_text_pages entry for {page['page_id']}")
    raise ValueError(f"Unknown gt_kind: {kind}")


def exp_spend_usd() -> float:
    log = api_client.SPEND_LOG
    if not log.is_file():
        return 0.0
    total = 0.0
    for line in log.read_text(encoding="utf-8", errors="ignore").splitlines():
        line = line.strip()
        if not line:
            continue
        try:
            row = json.loads(line)
        except Exception:
            continue
        if row.get("exp_id") == EXP_ID:
            total += float(row.get("cost_usd", 0.0) or 0.0)
    return total


def exp_call_stats() -> dict[str, Any]:
    log = api_client.SPEND_LOG
    total = 0.0
    calls = 0
    errors = 0
    by_model: dict[str, dict[str, Any]] = {}
    if log.is_file():
        for line in log.read_text(encoding="utf-8", errors="ignore").splitlines():
            line = line.strip()
            if not line:
                continue
            try:
                row = json.loads(line)
            except Exception:
                continue
            if row.get("exp_id") != EXP_ID:
                continue
            c = float(row.get("cost_usd", 0.0) or 0.0)
            m = str(row.get("model", "?"))
            st = int(row.get("status") or 0)
            total += c
            calls += 1
            if st != 200:
                errors += 1
            bm = by_model.setdefault(m, {"calls": 0, "cost_usd": 0.0, "errors": 0})
            bm["calls"] += 1
            bm["cost_usd"] = round(bm["cost_usd"] + c, 6)
            if st != 200:
                bm["errors"] += 1
    return {
        "total_usd": round(total, 6),
        "calls": calls,
        "errors": errors,
        "by_model": by_model,
    }


def ensure_rendered_jpeg(page: dict[str, Any], cond: dict[str, Any], corpus_root: Path) -> tuple[Path, tuple[int, int], tuple[int, int]]:
    """Render page at cond['dpi'] and cap long edge at cond['max_long_edge'] (JPEG q=88)."""
    _assert_not_test_split(page["source_rel"])
    IMAGES_DIR.mkdir(parents=True, exist_ok=True)
    JPEG_DIR.mkdir(parents=True, exist_ok=True)

    pdf = corpus_root / page["source_rel"]
    if not pdf.is_file():
        raise FileNotFoundError(f"Missing PDF: {pdf.name}")

    dpi = cond["dpi"]
    max_edge = cond["max_long_edge"]
    prefix = IMAGES_DIR / f"{page['page_id']}_{dpi}dpi"
    png_path = Path(f"{prefix}.png")
    if not png_path.is_file() or png_path.stat().st_size < 1024:
        subprocess.run(
            [
                "pdftoppm",
                "-png",
                "-r",
                str(dpi),
                "-f",
                str(page["page_num"]),
                "-l",
                str(page["page_num"]),
                "-singlefile",
                str(pdf),
                str(prefix),
            ],
            check=True,
            capture_output=True,
        )

    jpg_path = JPEG_DIR / f"{page['page_id']}_{dpi}dpi_{max_edge}px.jpg"
    with Image.open(png_path) as im:
        orig_wh = im.size
        long_edge = max(orig_wh)
        if long_edge > max_edge:
            scale = max_edge / float(long_edge)
            new_wh = (max(1, int(round(orig_wh[0] * scale))), max(1, int(round(orig_wh[1] * scale))))
            if not jpg_path.is_file() or jpg_path.stat().st_size < 1024:
                im.convert("RGB").resize(new_wh, Image.Resampling.LANCZOS).save(
                    jpg_path, "JPEG", quality=JPEG_QUALITY
                )
        else:
            new_wh = orig_wh
            if not jpg_path.is_file() or jpg_path.stat().st_size < 1024:
                im.convert("RGB").save(jpg_path, "JPEG", quality=JPEG_QUALITY)
    return jpg_path, orig_wh, new_wh


def run_single(
    cond: dict[str, Any],
    page: dict[str, Any],
    system_prompt: str,
    prefix: str,
    corpus_root: Path,
    force: bool = False,
) -> tuple[dict[str, Any], bool]:
    out_path = RESULTS_DIR / cond["id"] / f"{page['page_id']}.json"
    if out_path.is_file() and not force:
        return json.loads(out_path.read_text(encoding="utf-8")), True

    cur = exp_spend_usd()
    if cur >= LOCAL_CAP_USD:
        raise RuntimeError(
            f"Local {EXP_ID} cap reached: ${cur:.4f} >= ${LOCAL_CAP_USD:.2f} (hard ${HARD_CAP_USD:.2f})"
        )

    jpg_path, orig_wh, sent_wh = ensure_rendered_jpeg(page, cond, corpus_root)
    jpg_bytes = jpg_path.read_bytes()
    messages = tb.build_messages(system_prompt, page, jpg_bytes)
    _ = a4.resolve_prefixed_model(cond["model"], prefix)

    res = api_client.chat_completion(
        exp_id=EXP_ID,
        model=cond["model"],
        messages=messages,
        reasoning_effort=cond["effort"],
        max_tokens=MAX_TOKENS,
        temperature=TEMPERATURE,
        response_format={"type": "json_object"},
        timeout_s=300,
        min_interval_s=MIN_INTERVAL_S,
        max_retries=3,
    )
    record = {
        "cond_id": cond["id"],
        "model": cond["model"],
        "effort": cond["effort"],
        "dpi": cond["dpi"],
        "max_long_edge": cond["max_long_edge"],
        "page_id": page["page_id"],
        "orig_wh": list(orig_wh),
        "sent_wh": list(sent_wh),
        "jpeg_bytes": len(jpg_bytes),
        "finish_reason": res["finish_reason"],
        "prompt_tokens": res["prompt_tokens"],
        "completion_tokens": res["completion_tokens"],
        "reasoning_tokens": res["reasoning_tokens"],
        "cost_usd": res["cost_usd"],
        "latency_ms": res["latency_ms"],
        "content": res["content"],
    }
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(json.dumps(record, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    return record, False


# ---------------- Text flattening & scoring ----------------

def flatten_runs_with_ref(runs: Any) -> str:
    """Flatten VLM inline runs while keeping inline footnote ref labels cleanly."""
    if isinstance(runs, str):
        return runs
    if not isinstance(runs, list):
        return ""
    out: list[str] = []
    for r in runs:
        if isinstance(r, str):
            out.append(r)
        elif isinstance(r, dict):
            if "ruby" in r:
                rb = r["ruby"]
                if isinstance(rb, str):
                    out.append(rb)
                elif isinstance(rb, list):
                    for pair in rb:
                        if isinstance(pair, dict):
                            out.append(str(pair.get("base", "")))
            elif "tcy" in r:
                out.append(str(r["tcy"]))
            elif "em_dot" in r:
                out.append(str(r["em_dot"]))
            elif "ref" in r:
                lbl = str(r.get("label", "")).strip()
                if lbl:
                    out.append(f"({lbl})")
            elif "link" in r:
                out.append(str(r["link"]))
            elif "math" in r:
                out.append(str(r["math"]))
            elif "fig" in r:
                pass
            else:
                for k in ("b", "i", "u", "s", "code", "sup", "sub", "text"):
                    if k in r:
                        out.append(str(r[k]))
                        break
    return "".join(out)


def extract_pred_prose_and_all(obj: dict[str, Any]) -> tuple[str, str, int]:
    """Return (prose_text, full_text_incl_tables, table_count)."""
    prose_parts: list[str] = []
    all_parts: list[str] = []
    table_count = 0

    def walk(blocks: list[Any]) -> None:
        nonlocal table_count
        for b in blocks:
            if not isinstance(b, dict):
                continue
            bt = str(b.get("type", "")).lower()
            if bt in ("heading", "paragraph"):
                t = flatten_runs_with_ref(b.get("content", [])).strip()
                if t:
                    prose_parts.append(t)
                    all_parts.append(t)
            elif bt == "footnote":
                t = flatten_runs_with_ref(b.get("content", [])).strip()
                if t:
                    all_parts.append(t)
            elif bt == "list":
                for item in b.get("items", []):
                    runs = item.get("runs", item.get("content", [])) if isinstance(item, dict) else item
                    t = flatten_runs_with_ref(runs).strip()
                    if t:
                        prose_parts.append(t)
                        all_parts.append(t)
            elif bt in ("blockquote", "callout"):
                if b.get("title"):
                    t = str(b["title"]).strip()
                    prose_parts.append(t)
                    all_parts.append(t)
                if isinstance(b.get("blocks"), list):
                    walk(b["blocks"])
                elif isinstance(b.get("runs"), list):
                    t = flatten_runs_with_ref(b["runs"]).strip()
                    if t:
                        prose_parts.append(t)
                        all_parts.append(t)
            elif bt == "table":
                table_count += 1
                cap = flatten_runs_with_ref(b.get("caption", [])).strip()
                if cap:
                    prose_parts.append(cap)
                    all_parts.append(cap)
                for key in ("headers", "rows"):
                    for row in b.get(key) or []:
                        cells = row.get("cells", []) if isinstance(row, dict) else (row if isinstance(row, list) else [])
                        for cell in cells:
                            if isinstance(cell, dict):
                                ct = flatten_runs_with_ref(cell.get("content", cell.get("runs", []))).strip()
                            else:
                                ct = str(cell).strip()
                            if ct:
                                all_parts.append(ct)
            elif bt == "code":
                c = str(b.get("code", "")).strip()
                if c:
                    all_parts.append(c)
            elif bt == "figure":
                cap = flatten_runs_with_ref(b.get("caption", [])).strip()
                if cap:
                    all_parts.append(cap)

    walk(obj.get("blocks") or [])
    return "\n".join(prose_parts), "\n".join(all_parts), table_count


def fold_punct_and_variants(s: str) -> str:
    """Fold purely typographic punctuation/width differences without folding TC/SC."""
    t = unicodedata.normalize("NFC", s)
    trans = str.maketrans({
        "\uFF0E": ".",   # fullwidth period
        "\u3002": ".",   # ideographic period
        "\uFF08": "(",
        "\uFF09": ")",
        "\uFF0C": ",",
        "\u3001": ",",
        "\uFF1A": ":",
        "\uFF1B": ";",
        "\uFF1F": "?",
        "\uFF01": "!",
        "\u2018": "'",
        "\u2019": "'",
        "\u201C": '"',
        "\u201D": '"',
        "\uFF0D": "-",
        "\u2212": "-",
        "\u2013": "-",
        "\u2014": "-",
        "\u2015": "-",
        "\u2500": "-",
        "\u318D": "\u00B7",  # Korean araea vs middle dot
        "\u2027": "\u00B7",
        "\u25CB": "\u3007",  # circle zero
        "\uFF5E": "~",
        "\u223C": "~",
        "\uFF05": "%",
        "\u3000": " ",
        "\u00A0": " ",
    })
    t = t.translate(trans)
    t = re.sub(r"-{2,}", "--", t)
    t = re.sub(r"\.{3,}", "...", t)
    t = re.sub(r"\s+", "", t)
    return t


def best_window_recall_and_cer(gt_folded: str, pred_folded: str) -> tuple[float, float, float]:
    """Return (true_content_recall, window_cer, window_nes) for GT inside pred."""
    if not gt_folded:
        return 1.0, 0.0, 1.0
    if not pred_folded:
        return 0.0, 1.0, 0.0
    if gt_folded in pred_folded:
        return 1.0, 0.0, 1.0

    # If pred is substantially longer than GT (e.g. hanzi1956 caption + full 3-col table),
    # find the best-matching contiguous substring window in pred via SequenceMatcher blocks.
    gl = len(gt_folded)
    if len(pred_folded) > int(gl * 1.35):
        sm = difflib.SequenceMatcher(None, gt_folded, pred_folded, autojunk=False)
        best_span: tuple[int, int] | None = None
        best_score = -1.0
        step = max(1, gl // 6)
        win_min = max(1, int(gl * 0.7))
        win_max = min(len(pred_folded), int(gl * 1.35))
        # Seed candidates from matching blocks >= 3 chars
        seeds = {0}
        for blk in sm.get_matching_blocks():
            if blk.size >= 3:
                seeds.add(max(0, blk.b - blk.a))
        for start in sorted(seeds):
            for end in (min(len(pred_folded), start + gl), min(len(pred_folded), start + win_max), min(len(pred_folded), start + win_min)):
                if end <= start:
                    continue
                cand = pred_folded[start:end]
                r = difflib.SequenceMatcher(None, gt_folded, cand, autojunk=False).ratio()
                if r > best_score:
                    best_score = r
                    best_span = (start, end)
        pred_cmp = pred_folded[best_span[0]:best_span[1]] if best_span else pred_folded[:gl]
        # Refine boundaries locally
        if best_span:
            s0, e0 = best_span
            for ds in range(-min(12, s0), 13):
                ns = s0 + ds
                if ns < 0 or ns >= e0:
                    continue
                r = difflib.SequenceMatcher(None, gt_folded, pred_folded[ns:e0], autojunk=False).ratio()
                if r > best_score:
                    best_score = r
                    s0 = ns
            for de in range(-12, min(13, len(pred_folded) - e0) + 1):
                ne = e0 + de
                if ne <= s0:
                    continue
                r = difflib.SequenceMatcher(None, gt_folded, pred_folded[s0:ne], autojunk=False).ratio()
                if r > best_score:
                    best_score = r
                    e0 = ne
            pred_cmp = pred_folded[s0:e0]
        _ = step
    else:
        pred_cmp = pred_folded

    # Character recall from matching blocks (order-preserving, matches p1_wavec_error_diagnosis.md)
    sm_final = difflib.SequenceMatcher(None, gt_folded, pred_cmp, autojunk=False)
    matched = sum(b.size for b in sm_final.get_matching_blocks())
    recall = matched / max(1, gl)
    cer, nes = tb.compute_cer_nes(gt_folded, pred_cmp)
    return recall, cer, nes


# Distinct Simplified-only vs Traditional-only Han pairs for hanzi1956 script-drift check
TC_ONLY_SAMPLE = set("漢字簡化表裡邊原來繁體點畫對說發開關問機實業無與從長門現債資內兌萬國學書經會過這為")
SC_ONLY_SAMPLE = set("汉字简化表里边原来繁体点画对说发开关问机实业无与从长门现债资内兑万国学书经会过这为")


def score_record(record: dict[str, Any], page: dict[str, Any], corpus_root: Path) -> dict[str, Any]:
    gt_raw = load_gt_text(page, corpus_root)
    obj, parse_status, repair_info = a4.parse_vlm_json_audited(record.get("content", ""))
    length_exhausted = record.get("finish_reason") == "length"
    raw_json_ok = parse_status == "strict"
    repaired_json_ok = parse_status in ("strict", "fenced_repaired", "brace_repaired")

    if obj is None:
        return {
            "page_id": page["page_id"],
            "slice": page["slice"],
            "book_group": page["book_group"],
            "scan_class": page["scan_class"],
            "lang": page["lang"],
            "parse_status": parse_status,
            "raw_json_ok": False,
            "repaired_json_ok": False,
            "repair_info": repair_info,
            "length_exhausted": length_exhausted,
            "strict_cer": 1.0,
            "strict_nes": 0.0,
            "true_recall": 0.0,
            "folded_cer": 1.0,
            "folded_nes": 0.0,
            "crit_tok_f1": 0.0,
            "table_count": 0,
            "uncertainty_flags": [],
            "illegible_flag": False,
            "tc_chars_in_pred": 0,
            "sc_chars_in_pred": 0,
            "tc_sc_mixed": False,
            "gt_chars": len(fold_punct_and_variants(gt_raw)),
            "pred_chars": 0,
            "orig_wh": record.get("orig_wh"),
            "sent_wh": record.get("sent_wh"),
            "jpeg_bytes": record.get("jpeg_bytes"),
            "prompt_tokens": record.get("prompt_tokens", 0),
            "completion_tokens": record.get("completion_tokens", 0),
            "reasoning_tokens": record.get("reasoning_tokens", 0),
            "latency_ms": record.get("latency_ms", 0),
            "cost_usd": record.get("cost_usd", 0.0),
        }

    prose_text, all_text, table_count = extract_pred_prose_and_all(obj)
    # For hanzi1956 caption pages, GT is only the prose intro sentence above the 3-col table;
    # evaluate against prose_text (fallback to all_text if model put caption inside table block).
    is_caption_page = page["gt_kind"] == "v2_ref_caption_plus_table"
    pred_for_strict = prose_text if (is_caption_page and prose_text) else (prose_text or all_text)

    gt_canon = tb.canonicalize_cjk_text(gt_raw, page["lang"])
    pred_canon = tb.canonicalize_cjk_text(pred_for_strict, page["lang"])
    if is_caption_page:
        # Compare GT caption against best window inside prose+all so title heading doesn't distort CER
        gt_f = fold_punct_and_variants(gt_raw)
        pred_f_all = fold_punct_and_variants(all_text)
        t_rec, f_cer, f_nes = best_window_recall_and_cer(gt_f, pred_f_all)
        strict_cer, strict_nes = f_cer, f_nes
    else:
        strict_cer, strict_nes = tb.compute_cer_nes(gt_canon, pred_canon)
        gt_f = fold_punct_and_variants(gt_raw)
        pred_f = fold_punct_and_variants(prose_text)
        t_rec, f_cer, f_nes = best_window_recall_and_cer(gt_f, pred_f)
        # On Samguk p1, printed modern photo caption "1537년옥산서원본(보물제525호)" is outside woodblock text.
        if page["gt_kind"] == "layer_b_hanja_only":
            pred_no_hangul = "".join(ch for ch in prose_text if not ("\uac00" <= ch <= "\ud7a3"))
            pred_no_hangul = re.sub(r"1537\s*년?\s*\(?보물\s*제?\s*525\s*호\)?", "", pred_no_hangul)
            pred_no_hangul = pred_no_hangul.replace("()", "")
            t_rec, f_cer, f_nes = best_window_recall_and_cer(gt_f, fold_punct_and_variants(pred_no_hangul))
            strict_cer, strict_nes = tb.compute_cer_nes(
                tb.canonicalize_cjk_text(gt_raw, "zh_hant"),
                tb.canonicalize_cjk_text(pred_no_hangul, "zh_hant"),
            )

    ct_f1 = tb.crit_tok_f1(gt_raw, all_text if is_caption_page else pred_for_strict)
    uflags = [str(u) for u in (obj.get("uncertainty_flags") or [])]
    tc_n = sum(1 for ch in all_text if ch in TC_ONLY_SAMPLE)
    sc_n = sum(1 for ch in all_text if ch in SC_ONLY_SAMPLE)

    return {
        "page_id": page["page_id"],
        "slice": page["slice"],
        "book_group": page["book_group"],
        "scan_class": page["scan_class"],
        "lang": page["lang"],
        "parse_status": parse_status,
        "raw_json_ok": raw_json_ok,
        "repaired_json_ok": repaired_json_ok,
        "repair_info": repair_info,
        "length_exhausted": length_exhausted,
        "strict_cer": round(strict_cer, 5),
        "strict_nes": round(strict_nes, 5),
        "true_recall": round(t_rec, 5),
        "folded_cer": round(f_cer, 5),
        "folded_nes": round(f_nes, 5),
        "crit_tok_f1": round(ct_f1, 5),
        "table_count": table_count,
        "uncertainty_flags": uflags,
        "illegible_flag": "illegible_scan" in uflags,
        "tc_chars_in_pred": tc_n,
        "sc_chars_in_pred": sc_n,
        "tc_sc_mixed": tc_n >= 2 and sc_n >= 2,
        "gt_chars": len(gt_f),
        "pred_chars": len(fold_punct_and_variants(pred_for_strict)),
        "orig_wh": record.get("orig_wh"),
        "sent_wh": record.get("sent_wh"),
        "jpeg_bytes": record.get("jpeg_bytes"),
        "prompt_tokens": record.get("prompt_tokens", 0),
        "completion_tokens": record.get("completion_tokens", 0),
        "reasoning_tokens": record.get("reasoning_tokens", 0),
        "latency_ms": record.get("latency_ms", 0),
        "cost_usd": record.get("cost_usd", 0.0),
    }


# ---------------- Pixel Calibration ----------------

def compute_page_pixel_features(png_path: Path) -> dict[str, float]:
    arr = np.asarray(Image.open(png_path).convert("RGB"), dtype=np.float32)
    h, w, _ = arr.shape
    my, mx = int(h * 0.05), int(w * 0.05)
    c = arr[my : h - my, mx : w - mx] if h > 40 and w > 40 else arr
    r, g, b = c[:, :, 0], c[:, :, 1], c[:, :, 2]
    lum = 0.299 * r + 0.587 * g + 0.114 * b

    p01, p05, p50, p75, p90 = np.percentile(lum, [1, 5, 50, 75, 90])
    gap = float(p90 - p05)
    bg = lum >= p75
    rb_bg = float(np.mean(np.abs(r[bg] - b[bg]))) if np.any(bg) else 0.0
    rb_all = float(np.mean(np.abs(r - b)))
    offw = (lum >= 160.0) & (lum <= 248.0)
    offw_f = float(np.mean(offw))
    rb_offw = float(np.mean(np.abs(r[offw] - b[offw]))) if offw_f > 0.01 else 0.0
    yel_bg = float(np.mean(r[lum >= 160.0] - b[lum >= 160.0])) if np.any(lum >= 160.0) else 0.0
    mid_abs = float(np.mean((lum >= 80.0) & (lum <= 215.0)))
    bleed_rel = float(np.mean((lum >= 0.55 * p90) & (lum <= 0.92 * p90))) if p90 > 0 else 0.0
    n_uniq = int(len(np.unique(np.round(lum).astype(np.uint8))))
    black_f = float(np.mean(lum <= 10.0))

    dy = np.abs(lum[1:, :] - lum[:-1, :])
    dx = np.abs(lum[:, 1:] - lum[:, :-1])
    bg_y = (lum[1:, :] >= p50) & (lum[:-1, :] >= p50)
    bg_x = (lum[:, 1:] >= p50) & (lum[:, :-1] >= p50)
    grain_bg = 0.5 * (float(np.mean(dy[bg_y])) if np.any(bg_y) else 0.0) + 0.5 * (
        float(np.mean(dx[bg_x])) if np.any(bg_x) else 0.0
    )

    ink = (lum < 0.72 * p90).astype(np.uint8)
    ink_area = int(ink.sum())
    if ink_area > 0 and ink.shape[0] > 11 and ink.shape[1] > 11:
        ii = np.pad(ink.astype(np.int32), ((1, 0), (1, 0))).cumsum(0).cumsum(1)
        b11 = ii[11:, 11:] - ii[:-11, 11:] - ii[11:, :-11] + ii[:-11, :-11]
        b3 = (ii[3:, 3:] - ii[:-3, 3:] - ii[3:, :-3] + ii[:-3, :-3])[4:-4, 4:-4]
        ctr = ink[5:-5, 5:-5]
        dust = int(np.sum((ctr == 1) & (b3 <= 4) & (b11 <= 8)))
        dust_mp = float(dust) / ((ctr.shape[0] * ctr.shape[1]) / 1e6)
    else:
        dust_mp = 0.0

    return {
        "w": float(w),
        "h": float(h),
        "p01": round(float(p01), 2),
        "p05": round(float(p05), 2),
        "p50": round(float(p50), 2),
        "p90": round(float(p90), 2),
        "gap": round(gap, 2),
        "rb_bg": round(rb_bg, 2),
        "rb_all": round(rb_all, 2),
        "rb_offw": round(rb_offw, 2),
        "offw_f": round(offw_f, 4),
        "yel_bg": round(yel_bg, 2),
        "mid_abs": round(mid_abs, 4),
        "bleed_rel": round(bleed_rel, 4),
        "grain_bg": round(grain_bg, 3),
        "n_uniq": float(n_uniq),
        "black_f": round(black_f, 4),
        "dust_mp": round(dust_mp, 1),
    }


def calibrate_pixel_detectors() -> dict[str, Any]:
    if not CALIB_DIR.is_dir():
        return {}
    # Reuse calib_stats_v2.json if available to avoid redundant recompute; else compute fresh.
    per_page: list[dict[str, Any]] = []
    cached_v2 = RAW_DIR / "calib_stats_v2.json"
    if cached_v2.is_file():
        raw_rows = json.loads(cached_v2.read_text(encoding="utf-8"))
        # Augment with missing fields (yel_bg/dust_mp) from PNGs only once via compute_page_pixel_features if absent
        if raw_rows and "dust_mp" in raw_rows[0]:
            per_page = raw_rows
    if not per_page:
        for ddir in sorted(CALIB_DIR.iterdir()):
            if not ddir.is_dir() or ddir.name not in CALIB_LABELS:
                continue
            for idx, png in enumerate(sorted(ddir.glob("p-*.png")), 1):
                f = compute_page_pixel_features(png)
                f["doc_id"] = ddir.name
                f["page"] = idx
                per_page.append(f)

    # Ensure doc_id labels attached
    doc_medians: dict[str, dict[str, Any]] = {}
    by_doc: dict[str, list[dict[str, Any]]] = {}
    for r in per_page:
        did = r["doc_id"]
        if did not in CALIB_LABELS:
            continue
        by_doc.setdefault(did, []).append(r)

    keys = ["p05", "p50", "p90", "gap", "rb_bg", "rb_offw", "offw_f", "mid_abs", "bleed_rel", "grain_bg", "n_uniq", "black_f", "dust_mp"]
    for did, lst in sorted(by_doc.items()):
        lbl, scls = CALIB_LABELS[did]
        med = {k: round(float(np.median([x[k] for x in lst])), 4) for k in keys if k in lst[0]}
        doc_medians[did] = {"label": lbl, "scan_class": scls, "n_pages": len(lst), "median": med}

    # Candidate deterministic rules evaluated at both PAGE level and DOC level
    rules: dict[str, Any] = {
        "R1_dark_or_yellow": lambda r: (r["p90"] < 235.0) or (r["rb_bg"] >= 4.0) or (r["rb_offw"] >= 4.0),
        "R2_dark_yellow_or_bleed": lambda r: (r["p90"] < 235.0) or (r["rb_bg"] >= 4.0) or (r["rb_offw"] >= 4.0) or (r["bleed_rel"] >= 0.12),
        "R3_gap_or_yellow_or_grain": lambda r: (r["p90"] < 235.0) or (r["rb_offw"] >= 4.0) or (r["gap"] < 120.0 and r["grain_bg"] >= 0.8),
        "R4_aged_color_or_bitonal": lambda r: (r["p90"] < 235.0) or (r["rb_bg"] >= 4.0) or (r["rb_offw"] >= 4.0) or (r["n_uniq"] <= 16),
    }

    eval_out: dict[str, Any] = {}
    for rname, fn in rules.items():
        aged_p = [r for r in per_page if CALIB_LABELS.get(r["doc_id"], ("?", ""))[0] == "aged"]
        crisp_p = [r for r in per_page if CALIB_LABELS.get(r["doc_id"], ("?", ""))[0] == "crisp"]
        sdeg_p = [r for r in per_page if CALIB_LABELS.get(r["doc_id"], ("?", ""))[0] == "synth_degraded"]

        aged_hits = sum(1 for r in aged_p if fn(r))
        crisp_fp = sum(1 for r in crisp_p if fn(r))
        sdeg_hits = sum(1 for r in sdeg_p if fn(r))

        aged_docs = [d for d, v in doc_medians.items() if v["label"] == "aged"]
        crisp_docs = [d for d, v in doc_medians.items() if v["label"] == "crisp"]
        aged_doc_hit = [d for d in aged_docs if fn(doc_medians[d]["median"])]
        crisp_doc_fp = [d for d in crisp_docs if fn(doc_medians[d]["median"])]

        eval_out[rname] = {
            "page_recall_aged": f"{aged_hits}/{len(aged_p)} ({100*aged_hits/max(1,len(aged_p)):.1f}%)",
            "page_fpr_crisp": f"{crisp_fp}/{len(crisp_p)} ({100*crisp_fp/max(1,len(crisp_p)):.1f}%)",
            "page_hit_synth_degraded": f"{sdeg_hits}/{len(sdeg_p)} ({100*sdeg_hits/max(1,len(sdeg_p)):.1f}%)",
            "doc_recall_aged": f"{len(aged_doc_hit)}/{len(aged_docs)} ({100*len(aged_doc_hit)/max(1,len(aged_docs)):.1f}%)",
            "doc_fpr_crisp": f"{len(crisp_doc_fp)}/{len(crisp_docs)} ({100*len(crisp_doc_fp)/max(1,len(crisp_docs)):.1f}%)",
            "crisp_fp_docs": crisp_doc_fp,
            "missed_aged_docs": [d for d in aged_docs if d not in aged_doc_hit],
        }

    out = {"doc_medians": doc_medians, "rules": eval_out, "n_pages_total": len(per_page)}
    CALIB_SUMMARY_JSON.write_text(json.dumps(out, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    return out


# ---------------- Analysis ----------------

def summarize_subset(scores: list[dict[str, Any]]) -> dict[str, Any]:
    n = len(scores)
    if n == 0:
        return {"n": 0}
    lats = [s["latency_ms"] / 1000.0 for s in scores]
    costs = [s["cost_usd"] for s in scores]
    return {
        "n": n,
        "mean_true_recall": round(sum(s["true_recall"] for s in scores) / n, 4),
        "mean_folded_cer": round(sum(s["folded_cer"] for s in scores) / n, 4),
        "median_folded_cer": round(tb.percentile([s["folded_cer"] for s in scores], 50), 4),
        "mean_folded_nes": round(sum(s["folded_nes"] for s in scores) / n, 4),
        "mean_strict_cer": round(sum(s["strict_cer"] for s in scores) / n, 4),
        "mean_strict_nes": round(sum(s["strict_nes"] for s in scores) / n, 4),
        "mean_crit_tok_f1": round(sum(s["crit_tok_f1"] for s in scores) / n, 4),
        "raw_json_ok_rate": round(sum(1 for s in scores if s["raw_json_ok"]) / n, 4),
        "repaired_json_ok_rate": round(sum(1 for s in scores if s["repaired_json_ok"]) / n, 4),
        "length_exhausted_n": sum(1 for s in scores if s["length_exhausted"]),
        "illegible_flag_n": sum(1 for s in scores if s["illegible_flag"]),
        "tc_sc_mixed_n": sum(1 for s in scores if s["tc_sc_mixed"]),
        "recall_lt_095_n": sum(1 for s in scores if s["true_recall"] < 0.95),
        "total_cost_usd": round(sum(costs), 6),
        "cost_per_page_usd": round(sum(costs) / n, 6),
        "latency_p50_s": round(tb.percentile(lats, 50), 2),
        "latency_p95_s": round(tb.percentile(lats, 95), 2),
        "mean_prompt_tokens": round(sum(s["prompt_tokens"] for s in scores) / n, 1),
        "mean_out_tokens": round(sum(s["completion_tokens"] for s in scores) / n, 1),
        "mean_reasoning_tokens": round(sum(s["reasoning_tokens"] for s in scores) / n, 1),
        "mean_jpeg_kb": round(sum((s.get("jpeg_bytes") or 0) for s in scores) / n / 1024.0, 1),
    }


def paired_boot_subset(
    a_map: dict[str, dict[str, Any]],
    b_map: dict[str, dict[str, Any]],
    pids: list[str],
    metric: str,
    tie_band: float = 0.005,
) -> dict[str, Any]:
    common = [p for p in pids if p in a_map and p in b_map]
    if not common:
        return {"n": 0}
    av = [float(a_map[p][metric]) for p in common]
    bv = [float(b_map[p][metric]) for p in common]
    out = tb.paired_bootstrap_ci(av, bv, n_boot=10000, seed=42, tie_band=tie_band)
    out["mean_a"] = round(sum(av) / len(av), 4)
    out["mean_b"] = round(sum(bv) / len(bv), 4)
    return out


def analyze_all(corpus_root: Path) -> dict[str, Any]:
    calib = calibrate_pixel_detectors()
    per_cond: dict[str, dict[str, dict[str, Any]]] = {}
    for cond in CONDITIONS:
        cid = cond["id"]
        smap: dict[str, dict[str, Any]] = {}
        for page in PAGES_SPEC:
            rp = RESULTS_DIR / cid / f"{page['page_id']}.json"
            if rp.is_file():
                rec = json.loads(rp.read_text(encoding="utf-8"))
                smap[page["page_id"]] = score_record(rec, page, corpus_root)
        if smap:
            per_cond[cid] = smap

    subsets: dict[str, list[str]] = {
        "all_15": [p["page_id"] for p in PAGES_SPEC],
        "layer_b_ws_ko_10": [p["page_id"] for p in PAGES_SPEC if p["slice"] == "layer_b_ws_ko"],
        "sanhorym_3": [p["page_id"] for p in PAGES_SPEC if p["book_group"] == "sanhorym_1938"],
        "samguk_3": [p["page_id"] for p in PAGES_SPEC if p["book_group"] == "samguk_1537"],
        "butterfly_lb_4": [p["page_id"] for p in PAGES_SPEC if p["book_group"] == "butterfly_1947_lb"],
        "deva_silent_5": [p["page_id"] for p in PAGES_SPEC if p["slice"] == "deva_silent_defect"],
        "deva_butterfly_2": [p["page_id"] for p in PAGES_SPEC if p["book_group"] == "v2d_real_ko_butterfly_ws_scan"],
        "deva_hanzi1956_3": [p["page_id"] for p in PAGES_SPEC if p["book_group"] == "v2d_real_zhs_hanzi1956_scan"],
    }

    summaries: dict[str, dict[str, Any]] = {}
    for sname, pids in subsets.items():
        summaries[sname] = {}
        for cid, smap in per_cond.items():
            vals = [smap[p] for p in pids if p in smap]
            if vals:
                summaries[sname][cid] = summarize_subset(vals)

    # Paired bootstrap contrasts
    boots: dict[str, dict[str, Any]] = {}
    contrasts = [
        ("ember-1_1_300dpi", "ember-1_1_150dpi"),
        ("wonder-1_0_200dpi", "ember-1_1_150dpi"),
        ("wonder-1_0_200dpi", "ember-1_1_300dpi"),
    ]
    for sname in ("all_15", "layer_b_ws_ko_10", "deva_silent_5"):
        pids = subsets[sname]
        boots[sname] = {}
        for a_id, b_id in contrasts:
            if a_id in per_cond and b_id in per_cond:
                boots[sname][f"{a_id}_vs_{b_id}"] = {
                    "true_recall": paired_boot_subset(per_cond[a_id], per_cond[b_id], pids, "true_recall", 0.005),
                    "folded_cer": paired_boot_subset(per_cond[a_id], per_cond[b_id], pids, "folded_cer", 0.005),
                    "folded_nes": paired_boot_subset(per_cond[a_id], per_cond[b_id], pids, "folded_nes", 0.005),
                    "strict_cer": paired_boot_subset(per_cond[a_id], per_cond[b_id], pids, "strict_cer", 0.005),
                }

    # Amortized dev-A (194p) cost delta projection
    # dev-A scans: butterfly_ws (9p), hanzi1956 (13p), pm_whitepaper (12p), healing_agri (12p),
    # en_degraded (6p), ko_monograph (9p), zhs_mono (8p), zht_mono (8p) = 77 scan pages of 194p.
    deva_cost_proj: dict[str, Any] = {}
    if all(c["id"] in per_cond for c in CONDITIONS):
        e150_cp = summaries["all_15"]["ember-1_1_150dpi"]["cost_per_page_usd"]
        e300_cp = summaries["all_15"]["ember-1_1_300dpi"]["cost_per_page_usd"]
        w200_cp = summaries["all_15"]["wonder-1_0_200dpi"]["cost_per_page_usd"]
        d_300 = e300_cp - e150_cp
        d_w200 = w200_cp - e150_cp
        # Exact dev-A triggered page counts per rule:
        # R1 (dark/yellow/rb_offw>=4): hanzi1956 (13p) only
        # R4 (color-aged OR bitonal uq<=16): hanzi1956 (13p) + butterfly_ws (9p) + pm_whitepaper (12p) = 34p
        # R_target_only (hypothetical oracle: aged only): hanzi1956 (13p) + butterfly_ws (9p) = 22p
        for label, trig_p in [
            ("R1_color_aged_only_13p", 13),
            ("R4_color_or_bitonal_34p", 34),
            ("oracle_aged_only_22p", 22),
            ("all_deva_scans_77p", 77),
        ]:
            deva_cost_proj[label] = {
                "triggered_pages_of_194": trig_p,
                "trigger_rate_pct": round(100.0 * trig_p / 194.0, 1),
                "aged_scan_300_total_delta_usd": round(trig_p * d_300, 6),
                "aged_scan_300_per_page_delta_usd": round((trig_p * d_300) / 194.0, 6),
                "aged_scan_wonder_total_delta_usd": round(trig_p * d_w200, 6),
                "aged_scan_wonder_per_page_delta_usd": round((trig_p * d_w200) / 194.0, 6),
            }

    summary = {
        "exp_id": EXP_ID,
        "effort": EFFORT,
        "max_tokens": MAX_TOKENS,
        "spend": exp_call_stats(),
        "pixel_calibration_rules": calib.get("rules", {}),
        "subsets": summaries,
        "paired_bootstrap": boots,
        "deva_194p_cost_projection": deva_cost_proj,
        "per_page_scores": per_cond,
    }
    SUMMARY_JSON.parent.mkdir(parents=True, exist_ok=True)
    SUMMARY_JSON.write_text(json.dumps(summary, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    return summary


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--force", action="store_true")
    parser.add_argument("--analyze-only", action="store_true")
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args()

    system_prompt = tb.load_system_prompt()
    corpus_root = tb.resolve_corpus_root()

    if args.dry_run:
        prefix = a4.get_configured_prefix()
        print(f"System prompt chars: {len(system_prompt)}")
        print(f"Vision prefix configured: {bool(prefix)}")
        print(f"Pages: {len(PAGES_SPEC)} x {len(CONDITIONS)} conditions = {len(PAGES_SPEC) * len(CONDITIONS)} calls")
        for c in CONDITIONS:
            _ = a4.resolve_prefixed_model(c["model"], prefix)
            print(f"  {c['id']:20s} model={c['model']:16s} dpi={c['dpi']} max_long_edge={c['max_long_edge']}")
        for p in PAGES_SPEC:
            gt = load_gt_text(p, corpus_root)
            print(f"  {p['page_id']:24s} {p['slice']:18s} {p['lang']:7s} {p['writing_dir']:13s} gt_chars={len(gt)}")
        print(f"Current {EXP_ID} spend: ${exp_spend_usd():.4f} / ${LOCAL_CAP_USD:.2f} (hard ${HARD_CAP_USD:.2f})")
        return

    if not args.analyze_only:
        prefix = a4.get_configured_prefix()
        total = len(CONDITIONS) * len(PAGES_SPEC)
        idx = 0
        errors: list[str] = []
        print(
            f"Running {total} sequential calls (cap=${LOCAL_CAP_USD:.2f}, interval={MIN_INTERVAL_S}s, "
            f"effort={EFFORT}, max_tokens={MAX_TOKENS})...",
            flush=True,
        )
        for cond in CONDITIONS:
            for page in PAGES_SPEC:
                idx += 1
                try:
                    rec, cached = run_single(cond, page, system_prompt, prefix, corpus_root, force=args.force)
                    tag = "CACHE" if cached else "CALL "
                    print(
                        f"[{idx:2d}/{total}] {tag} {cond['id']:18s} {page['page_id']:23s} "
                        f"wh={rec['sent_wh'][0]}x{rec['sent_wh'][1]} fin={rec['finish_reason']:6s} "
                        f"lat={rec['latency_ms']/1000:5.1f}s pt={rec['prompt_tokens']:4d} "
                        f"out={rec['completion_tokens']:5d} rsn={rec['reasoning_tokens']:4d} "
                        f"cost=${rec['cost_usd']:.5f} tot=${exp_spend_usd():.4f}",
                        flush=True,
                    )
                except Exception as e:
                    msg = f"{cond['id']}/{page['page_id']}: {e}"
                    errors.append(msg)
                    print(f"[{idx:2d}/{total}] ERROR {msg}", flush=True)
                    if "cap reached" in str(e).lower():
                        break
            if any("cap reached" in e.lower() for e in errors):
                break
        if errors:
            print(f"Finished with {len(errors)} error(s).", flush=True)

    summary = analyze_all(corpus_root)
    sp = summary["spend"]
    print(f"\n=== WAVEC AGED-SCAN SUMMARY (calls={sp['calls']}, errors={sp['errors']}, spend=${sp['total_usd']:.4f}) ===")
    for sname in ("all_15", "layer_b_ws_ko_10", "sanhorym_3", "samguk_3", "butterfly_lb_4", "deva_silent_5", "deva_butterfly_2", "deva_hanzi1956_3"):
        print(f"\n--- Subset: {sname} ---")
        for cid, st in summary["subsets"].get(sname, {}).items():
            print(
                f"  {cid:18s} n={st['n']:2d} Rec={st['mean_true_recall']:.4f} "
                f"fCER={st['mean_folded_cer']:.4f} fNES={st['mean_folded_nes']:.4f} "
                f"sCER={st['mean_strict_cer']:.4f} rawJ={st['raw_json_ok_rate']*100:5.1f}% "
                f"repJ={st['repaired_json_ok_rate']*100:5.1f}% ill={st['illegible_flag_n']} "
                f"lt95={st['recall_lt_095_n']} $/p=${st['cost_per_page_usd']:.5f} p50={st['latency_p50_s']:4.1f}s"
            )

    print("\n--- Pixel Calibration Rules ---")
    for rname, rv in summary["pixel_calibration_rules"].items():
        print(f"  {rname}: page_rec={rv['page_recall_aged']} page_fpr={rv['page_fpr_crisp']} doc_rec={rv['doc_recall_aged']} doc_fpr={rv['doc_fpr_crisp']} fp_docs={rv['crisp_fp_docs']}")

    print("\n--- Paired Bootstrap (10k, seed=42) ---")
    for sname, cmap in summary["paired_bootstrap"].items():
        print(f"  [{sname}]")
        for cname, metrics in cmap.items():
            tr = metrics["true_recall"]
            fc = metrics["folded_cer"]
            print(
                f"    {cname}: dRec={tr['mean_delta']:+.4f} [{tr['ci_lo']:+.4f},{tr['ci_hi']:+.4f}] {tr['verdict']:10s} | "
                f"dfCER={fc['mean_delta']:+.4f} [{fc['ci_lo']:+.4f},{fc['ci_hi']:+.4f}] {fc['verdict']:10s}"
            )


if __name__ == "__main__":
    main()
