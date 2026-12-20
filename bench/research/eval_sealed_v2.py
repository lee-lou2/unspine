#!/usr/bin/env python3
"""Guarded one-shot evaluator for unspine Sealed Corpus v2 (`corpus/v2/test/`).

Guarantees & Anti-Leak Safeguards:
  1. Verifies `corpus/v2/FROZEN_V2.1.sha256` (48 sealed test files) via `shasum -a 256 -c`
     before every evaluation; aborts immediately on any checksum drift or missing file.
  2. Enforces BOTH a global HARD MAXIMUM of 3 total sealed evaluations across all candidate IDs
     (`sealed_v2_eval_log.jsonl` line count >= 3 -> refused) AND a HARD MAXIMUM of 2 evaluations
     per `candidate_id` via atomic file-locked `bench/research/sealed_v2_eval_log.jsonl`.
     Exceeding either cap is unconditionally refused (exit code 2).
  3. NEVER invokes `unspine convert` on `corpus/v2/test/*.pdf` — scores already-generated
     EPUB3 outputs deterministically against `corpus/v2/test/*.truth.json`.
  4. ALWAYS reports:
     - Track A (`synthetic_exact`) subtotal (16 books)
     - Track B (`real_public`) subtotal (8 books, incl. authentic real Korean scans sub-row)
     - Combined Sealed v2 score (24 books)
     - Explicit numerical Sim-to-Real Gap (`synthetic_exact - real_public`, overall & per-metric)
     - Per-language (`ko`, `en`, `ja`, `zh_hans`, `zh_hant`) and digital vs. scanned breakdowns
     - Paired Bootstrap 95% CI (10,000 deterministic resamples, tie band |Delta| < 0.5) + W-T-L
       against a baseline score JSON (for Combined, Track A, Track B, and Korean subsets).

Usage:
  # Verify seal integrity & inspect eval log without consuming an evaluation slot:
  python3 bench/research/eval_sealed_v2.py --verify-only

  # Run guarded evaluation (consumes 1 of max 2 slots for --candidate):
  python3 bench/research/eval_sealed_v2.py \
      --candidate cand-arch-b-v1 \
      --results bench/research/raw/cand_arch_b_test \
      --baseline bench/research/raw/base_test_scores.json \
      --out-dir bench/research/raw/sealed_v2_cand_arch_b

  # Self-test seal check, 2-eval lock, track subtotals, sim-to-real gap & bootstrap CI:
  python3 bench/research/eval_sealed_v2.py --self-test
"""

from __future__ import annotations

import argparse
import datetime as dt
import difflib
import fcntl
import hashlib
import html as html_lib
import json
import math
import os
import random
import re
import shutil
import subprocess
import sys
import tempfile
import unicodedata
import xml.etree.ElementTree as ET
import zipfile
from html.parser import HTMLParser
from pathlib import Path
from typing import Any

REPO_ROOT = Path(__file__).resolve().parents[2]
CORPUS_V2_DIR = REPO_ROOT / "corpus" / "v2"
TEST_DIR = CORPUS_V2_DIR / "test"
FROZEN_V2_PATH = CORPUS_V2_DIR / "FROZEN_V2.1.sha256"
EVAL_LOG_PATH = Path(__file__).resolve().parent / "sealed_v2_eval_log.jsonl"
EVAL_LOCK_PATH = Path(__file__).resolve().parent / ".sealed_v2_eval.lock"

MAX_TOTAL_EVALS = 3
MAX_EVALS_PER_CANDIDATE = 2
TIE_BAND = 0.5
BOOTSTRAP_RESAMPLES = 10_000
STITCH_MAX_GAP_CHARS = 24
STITCH_POS_WEIGHT = 0.65
STITCH_NEG_WEIGHT = 0.35

RULER_VERSION = "eval-ruler-v2.1"
# Informational summary of v2.1 scoring weights & rules; ruler_sha256()/rust_ruler_sha256()
# hash the actual Python and Rust scoring implementation source files directly.
RULER_SPEC_CANONICAL = r'{"cjk_short_heading_bonus":0.8,"cjk_short_heading_max_extra_chars":6,"cjk_short_heading_max_len":3,"cjk_short_heading_min_len":2,"empty_gt_policy":"exclude_from_denominator_and_cer_macro","heading_prefix_regex":"(?i)^(?:(?:chapter|ch\\.?|part|section)\\s+[0-9ivxlcdm]+[\\s.:：\\-–—]*|제\\s*[0-9일이삼사오육칠팔구십]+\\s*[장절편부관항][\\s.:：\\-–—]*|第\\s*[0-9〇零一二三四五六七八九十百千壹貳參肆伍陸柒捌玖拾]+\\s*[章節节講讲篇部回款項项條条][\\s.:：\\-–—]*|[壹貳參肆伍陸柒捌玖拾一二三四五六七八九十]+[、.．]\\s*|\\d{1,3}(?:\\.\\d{1,3})*(?:[.)、:：\\-–—]+\\s*|\\s+))","kangxi_eval_fold":"U+2F00..=U+2FD5,U+2E9F->U+6BCD,U+2EF3->U+9F9F","list_marker_prefix_regex":"^\\d{1,3}[.)．]\\s+","punct_fold":{"＆":"&","（":"(","）":")","，":",","．":".","：":":","；":";"},"stitch_max_gap_chars":24,"stitch_neg_weight":0.35,"stitch_pos_weight":0.65,"toc_full_weight":0.5,"toc_h1_weight":0.5,"toc_level_off_by_one_credit":0.5,"toc_match_threshold":0.65,"version":"eval-ruler-v2.1","weights":{"epub_validity":10,"hf_clean":15,"media":15,"stitch":20,"text_nes":20,"toc_f1":20}}'


def python_ruler_sha256() -> str:
    """Deterministic SHA-256 of the actual eval_sealed_v2.py source file."""
    return hashlib.sha256(Path(__file__).read_bytes()).hexdigest()


def rust_ruler_sha256() -> str | None:
    """Deterministic SHA-256 matching crates/unspine-eval/src/metrics.rs::ruler_sha256()."""
    src_dir = REPO_ROOT / "crates" / "unspine-eval" / "src"
    files = ("book.rs", "metrics.rs", "adapter.rs")
    if not all((src_dir / name).is_file() for name in files):
        return None
    h = hashlib.sha256()
    for name in files:
        data = (src_dir / name).read_bytes()
        h.update(name.encode("utf-8"))
        h.update(b"\x00")
        h.update(len(data).to_bytes(8, "big"))
        h.update(data)
        h.update(b"\x00")
    return h.hexdigest()


def ruler_sha256() -> str:
    return python_ruler_sha256()


CHAPTER_PREFIX_RE = re.compile(
    r"^(?:(?:chapter|ch\.?|part|section)\s+[0-9ivxlcdm]+[\s.:：\-–—]*|제\s*[0-9일이삼사오육칠팔구십]+\s*[장절편부관항][\s.:：\-–—]*|第\s*[0-9〇零一二三四五六七八九十百千壹貳參肆伍陸柒捌玖拾]+\s*[章節节講讲篇部回款項项條条][\s.:：\-–—]*|[壹貳參肆伍陸柒捌玖拾一二三四五六七八九十]+[、.．]\s*|\d{1,3}(?:\.\d{1,3})*(?:[.)、:：\-–—]+\s*|\s+))",
    re.I,
)
LIST_MARKER_PREFIX_RE = re.compile(r"^\d{1,3}[.)．]\s+")
STANDALONE_PAGE_RE = re.compile(r"^\s*[-–—]?\s*\d{1,4}\s*[-–—]?\s*$")
PUNCT_FOLD_TABLE = str.maketrans(
    {
        "．": ".",
        "，": ",",
        "；": ";",
        "：": ":",
        "（": "(",
        "）": ")",
        "＆": "&",
    }
)


def utc_now_iso() -> str:
    return dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def resolve_truth_dir(test_dir: Path) -> Path:
    """Return `<test_dir>/truth` for split A5 archive layouts, else `<test_dir>`."""
    split_truth = test_dir / "truth"
    return split_truth if split_truth.is_dir() else test_dir


def verify_frozen_v2(
    test_dir: Path = TEST_DIR,
    frozen_sha_path: Path = FROZEN_V2_PATH,
) -> tuple[str, int]:
    """Strictly verify FROZEN_V2.1.sha256 via shasum -a 256 -c against split (pdfs/+truth/) or flat test_dir."""
    frozen_path = frozen_sha_path.resolve()
    tdir = test_dir.resolve()
    if not frozen_path.is_file():
        raise SystemExit(f"FATAL: missing sealed lockfile {frozen_path}")
    entries = [ln.strip() for ln in frozen_path.read_text(encoding="utf-8").splitlines() if ln.strip()]
    if not entries:
        raise SystemExit(f"FATAL: empty lockfile {frozen_path}")

    locked_rel = {ln.split("  ", 1)[1] for ln in entries if "  " in ln}
    is_split_layout = any(p.startswith(("pdfs/", "truth/")) for p in locked_rel)

    if is_split_layout:
        check_cwd = tdir
        pdfs_dir = tdir / "pdfs"
        truth_dir = tdir / "truth"
        if not pdfs_dir.is_dir() or not truth_dir.is_dir():
            raise SystemExit(
                f"FATAL: expected unpacked split directories {pdfs_dir} and {truth_dir} "
                f"(pass --test-dir pointing to the directory containing pdfs/ and truth/)."
            )
        actual_rel = {f"pdfs/{p.name}" for p in pdfs_dir.iterdir() if p.is_file() and p.name.endswith(".pdf")} | {
            f"truth/{p.name}" for p in truth_dir.iterdir() if p.is_file() and p.name.endswith(".truth.json")
        }
    else:
        check_cwd = tdir.parent
        if not tdir.is_dir():
            raise SystemExit(f"FATAL: sealed test directory not found: {tdir}")
        prefix = tdir.name
        actual_rel = {
            f"{prefix}/{p.name}"
            for p in tdir.iterdir()
            if p.is_file() and (p.name.endswith(".pdf") or p.name.endswith(".truth.json"))
        }

    r = subprocess.run(
        ["shasum", "-a", "256", "-c", str(frozen_path)],
        cwd=str(check_cwd),
        capture_output=True,
        text=True,
        check=False,
    )
    if r.returncode != 0:
        raise SystemExit(
            f"FATAL: {frozen_path.name} integrity verification FAILED!\n{r.stderr or r.stdout}"
        )
    if locked_rel != actual_rel:
        diff_missing = sorted(locked_rel - actual_rel)
        diff_extra = sorted(actual_rel - locked_rel)
        raise SystemExit(
            f"FATAL: {tdir} file set differs from {frozen_path.name}! missing={diff_missing} extra={diff_extra}"
        )
    return sha256_file(frozen_path), len(entries)


def read_eval_log(log_path: Path = EVAL_LOG_PATH) -> list[dict[str, Any]]:
    if not log_path.is_file():
        return []
    rows: list[dict[str, Any]] = []
    for raw in log_path.read_text(encoding="utf-8", errors="ignore").splitlines():
        s = raw.strip()
        if not s:
            continue
        try:
            rows.append(json.loads(s))
        except json.JSONDecodeError:
            continue
    return rows


def reserve_candidate_slot(
    candidate_id: str,
    frozen_sha: str,
    results_desc: str,
    log_path: Path = EVAL_LOG_PATH,
    lock_path: Path = EVAL_LOCK_PATH,
) -> int:
    """Atomically check & reserve 1 sealed eval slot (global cap=3, per-candidate cap=2)."""
    log_path.parent.mkdir(parents=True, exist_ok=True)
    with lock_path.open("a+", encoding="utf-8") as lf:
        fcntl.flock(lf.fileno(), fcntl.LOCK_EX)
        try:
            all_rows = read_eval_log(log_path)
            if len(all_rows) >= MAX_TOTAL_EVALS:
                prior = [f"{r.get('candidate_id', '?')}@{r.get('ts_utc', '?')}" for r in all_rows]
                raise PermissionError(
                    f"HARD STOP: global sealed v2 evaluation budget exhausted "
                    f"({len(all_rows)}/{MAX_TOTAL_EVALS} total runs across all candidate IDs: {prior}). "
                    f"Further sealed evaluations are unconditionally forbidden."
                )
            existing = [r for r in all_rows if r.get("candidate_id") == candidate_id]
            if len(existing) >= MAX_EVALS_PER_CANDIDATE:
                prior_ts = [str(r.get("ts_utc", "?")) for r in existing]
                raise PermissionError(
                    f"HARD STOP: candidate_id='{candidate_id}' already used "
                    f"{len(existing)}/{MAX_EVALS_PER_CANDIDATE} sealed v2 evaluations "
                    f"(timestamps={prior_ts}). Further sealed evaluations are forbidden."
                )
            attempt_num = len(existing) + 1
            entry = {
                "ts_utc": utc_now_iso(),
                "candidate_id": candidate_id,
                "attempt": attempt_num,
                "max_attempts": MAX_EVALS_PER_CANDIDATE,
                "frozen_v2_sha256": frozen_sha,
                "results_ref": results_desc,
                "status": "started",
            }
            with log_path.open("a", encoding="utf-8") as f:
                f.write(json.dumps(entry, ensure_ascii=False) + "\n")
                f.flush()
            return attempt_num
        finally:
            fcntl.flock(lf.fileno(), fcntl.LOCK_UN)


def update_eval_log_summary(
    candidate_id: str,
    attempt_num: int,
    summary: dict[str, Any],
    log_path: Path = EVAL_LOG_PATH,
    lock_path: Path = EVAL_LOCK_PATH,
) -> None:
    """Update the last matching candidate/attempt entry with final scores (atomic rewrite)."""
    with lock_path.open("a+", encoding="utf-8") as lf:
        fcntl.flock(lf.fileno(), fcntl.LOCK_EX)
        try:
            rows = read_eval_log(log_path)
            for row in reversed(rows):
                if row.get("candidate_id") == candidate_id and row.get("attempt") == attempt_num:
                    row["status"] = "completed"
                    row["completed_ts_utc"] = utc_now_iso()
                    row["combined_book_100"] = summary["combined"]["book_composite_100"]
                    row["synthetic_exact_book_100"] = summary["synthetic_exact"]["book_composite_100"]
                    row["real_public_book_100"] = summary["real_public"]["book_composite_100"]
                    row["sim_to_real_gap_book_100"] = summary["sim_to_real_gap"]["book_composite_100"]
                    break
            tmp = log_path.with_suffix(".jsonl.tmp")
            tmp.write_text(
                "\n".join(json.dumps(r, ensure_ascii=False) for r in rows) + "\n",
                encoding="utf-8",
            )
            tmp.replace(log_path)
        finally:
            fcntl.flock(lf.fileno(), fcntl.LOCK_UN)


# ===================== EPUB3 PARSING & BOOK.RS-PARITY SCORING =====================

def _is_han(ch: str) -> bool:
    cp = ord(ch)
    return (0x3400 <= cp <= 0x4DBF) or (0x4E00 <= cp <= 0x9FFF) or (0xF900 <= cp <= 0xFAFF) or (0x20000 <= cp <= 0x2A6DF)


def _is_kana(ch: str) -> bool:
    cp = ord(ch)
    return (0x3040 <= cp <= 0x30FF) or (0x31F0 <= cp <= 0x31FF)


def _is_cjk_script_char(ch: str) -> bool:
    cp = ord(ch)
    return _is_han(ch) or _is_kana(ch) or (0xAC00 <= cp <= 0xD7AF) or (0x1100 <= cp <= 0x11FF) or (0x3130 <= cp <= 0x318F)


def _is_cjk_open_punct(ch: str) -> bool:
    return ch in "（「『【《〈［"


def _is_cjk_close_punct(ch: str) -> bool:
    return ch in "。，、；：！？）」』】》〉］"


def _is_cjk_no_space_char(ch: str) -> bool:
    return _is_han(ch) or _is_kana(ch) or _is_cjk_open_punct(ch) or _is_cjk_close_punct(ch)


def _is_ivs_or_svs(ch: str) -> bool:
    cp = ord(ch)
    return (0xFE00 <= cp <= 0xFE0F) or (0xE0100 <= cp <= 0xE01EF)


def fold_kangxi_radicals_eval(text: str) -> str:
    """Fold Kangxi Radicals (U+2F00..=U+2FD5) + U+2E9F/U+2EF3 for eval comparison only."""
    out: list[str] = []
    for ch in text:
        cp = ord(ch)
        if 0x2F00 <= cp <= 0x2FD5:
            out.append(unicodedata.normalize("NFKC", ch))
        elif cp == 0x2E9F:
            out.append("\u6bcd")
        elif cp == 0x2EF3:
            out.append("\u9f9f")
        else:
            out.append(ch)
    return "".join(out)


def fold_match_punctuation(text: str) -> str:
    return text.translate(PUNCT_FOLD_TABLE)


def canonicalize_text(text: str, lang: str) -> str:
    """Mirror crates/unspine-eval/src/metrics.rs::canonicalize_cjk_text (no blind NFKC)."""
    folded = fold_kangxi_radicals_eval(text)
    nfc = unicodedata.normalize("NFC", folded)
    cleaned: list[str] = []
    prev_non_ws: str | None = None
    for ch in nfc:
        if ch in ("\u200b", "\ufeff", "\u00ad"):
            continue
        if _is_ivs_or_svs(ch):
            if prev_non_ws is not None and _is_han(prev_non_ws):
                cleaned.append(ch)
            continue
        if ch.isspace() or ch in ("\u00a0", "\u3000"):
            if cleaned and cleaned[-1] != " ":
                cleaned.append(" ")
            continue
        cleaned.append(ch)
        prev_non_ws = ch
    chars = "".join(cleaned).strip()
    out: list[str] = []
    n = len(chars)
    is_cjk_lang = lang in ("ja", "zh_hans", "zh_hant")
    for i, ch in enumerate(chars):
        if ch == " ":
            p = chars[i - 1] if i > 0 else None
            nxt = chars[i + 1] if i + 1 < n else None
            if p is not None and nxt is not None:
                drop = (
                    _is_cjk_open_punct(p)
                    or _is_cjk_close_punct(nxt)
                    or (_is_cjk_no_space_char(p) and _is_cjk_no_space_char(nxt))
                    or (
                        is_cjk_lang
                        and (_is_cjk_no_space_char(p) or _is_cjk_no_space_char(nxt))
                        and not (p.isascii() and p.isalnum() and nxt.isascii() and nxt.isalnum())
                    )
                )
            else:
                drop = True
            if not drop:
                out.append(" ")
        else:
            out.append(ch)
    return "".join(out)


def canonicalize_for_match(text: str, lang: str) -> str:
    return fold_match_punctuation(canonicalize_text(text, lang))


def compact_text(s: str) -> str:
    return "".join(ch for ch in s if not ch.isspace() and ch not in ("\u00ad", "-"))


def normalized_edit_similarity(a: str, b: str) -> float:
    if not a and not b:
        return 1.0
    if not a or not b:
        return 0.0
    if a == b:
        return 1.0
    # Fast Levenshtein via SequenceMatcher ratio approximation for very long strings,
    # exact Levenshtein for <= 600 chars
    la, lb = len(a), len(b)
    if max(la, lb) > 600:
        return difflib.SequenceMatcher(None, a, b, autojunk=False).ratio()
    prev = list(range(lb + 1))
    for i, ca in enumerate(a, 1):
        curr = [i] + [0] * lb
        for j, cb in enumerate(b, 1):
            cost = 0 if ca == cb else 1
            curr[j] = min(prev[j] + 1, curr[j - 1] + 1, prev[j - 1] + cost)
        prev = curr
    dist = prev[lb]
    return max(0.0, 1.0 - dist / max(la, lb))


class _SimpleXhtmlExtractor(HTMLParser):
    """Extract headings, paragraphs, tables, figures, images, and EPUB3 noteref/footnote links."""

    def __init__(self, doc_dir: str, cover_hrefs: set[str]) -> None:
        super().__init__(convert_charrefs=True)
        self.doc_dir = doc_dir
        self.cover_hrefs = cover_hrefs
        self.headings: list[tuple[int, str]] = []
        self.paragraphs: list[str] = []
        self.table_count = 0
        self.figure_count = 0
        self.figure_with_caption = 0
        self.body_img_total = 0
        self.body_img_with_alt = 0
        self.noteref_targets: list[str] = []
        self.footnote_ids: set[str] = set()
        self.footnote_texts: list[str] = []

        self._tag_stack: list[str] = []
        self._buf: list[str] = []
        self._in_heading: int | None = None
        self._in_p = False
        self._in_aside_fn = False
        self._aside_buf: list[str] = []
        self._in_figure = False
        self._fig_is_cover = False
        self._fig_has_caption = False
        self._in_figcaption = False
        self._figcap_buf: list[str] = []
        self._in_table = False
        self._in_rt = False

    def _resolve(self, src: str) -> str:
        clean = src.split("#", 1)[0].split("?", 1)[0]
        joined = clean.lstrip("/") if (clean.startswith("/") or not self.doc_dir) else f"{self.doc_dir}/{clean}"
        parts: list[str] = []
        for seg in joined.split("/"):
            if seg in ("", "."):
                continue
            if seg == "..":
                if parts:
                    parts.pop()
            else:
                parts.append(seg)
        return "/".join(parts)

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        t = tag.lower()
        amap = {k.lower(): (v or "") for k, v in attrs}
        self._tag_stack.append(t)

        if t == "rt":
            self._in_rt = True
            return

        if t in ("h1", "h2", "h3", "h4", "h5", "h6"):
            self._in_heading = int(t[1])
            self._buf = []
        elif t == "p" and not self._in_table and not self._in_aside_fn:
            self._in_p = True
            self._buf = []
        elif t == "table":
            self.table_count += 1
            self._in_table = True
        elif t == "figure":
            self._in_figure = True
            self._fig_is_cover = False
            self._fig_has_caption = False
        elif t == "figcaption" and self._in_figure:
            self._in_figcaption = True
            self._figcap_buf = []
        elif t == "img":
            resolved = self._resolve(amap.get("src", ""))
            if resolved in self.cover_hrefs:
                if self._in_figure:
                    self._fig_is_cover = True
            else:
                self.body_img_total += 1
                if amap.get("alt", "").strip():
                    self.body_img_with_alt += 1
        elif t == "aside":
            et = amap.get("epub:type", "")
            role = amap.get("role", "")
            if any(x in ("footnote", "endnote", "rearnote") for x in et.split()) or role in (
                "doc-footnote",
                "doc-endnote",
            ):
                aid = amap.get("id", "").strip()
                if aid:
                    self.footnote_ids.add(aid)
                self._in_aside_fn = True
                self._aside_buf = []
        elif t == "a":
            et = amap.get("epub:type", "")
            role = amap.get("role", "")
            if "noteref" in et.split() or role == "doc-noteref":
                href = amap.get("href", "")
                frag = href.rsplit("#", 1)[1] if "#" in href else ""
                self.noteref_targets.append(frag)

    def handle_endtag(self, tag: str) -> None:
        t = tag.lower()
        if self._tag_stack:
            self._tag_stack.pop()
        if t == "rt":
            self._in_rt = False
            return
        if t in ("h1", "h2", "h3", "h4", "h5", "h6") and self._in_heading is not None:
            txt = " ".join("".join(self._buf).split())
            if txt:
                self.headings.append((self._in_heading, txt))
            self._in_heading = None
            self._buf = []
        elif t == "p" and self._in_p:
            txt = " ".join("".join(self._buf).split())
            if txt:
                self.paragraphs.append(txt)
            self._in_p = False
            self._buf = []
        elif t == "table":
            self._in_table = False
        elif t == "figcaption" and self._in_figcaption:
            if "".join(self._figcap_buf).strip():
                self._fig_has_caption = True
            self._in_figcaption = False
        elif t == "figure" and self._in_figure:
            if not self._fig_is_cover:
                self.figure_count += 1
                if self._fig_has_caption:
                    self.figure_with_caption += 1
            self._in_figure = False
        elif t == "aside" and self._in_aside_fn:
            ft = " ".join("".join(self._aside_buf).split())
            if ft:
                self.footnote_texts.append(ft)
            self._in_aside_fn = False

    def handle_data(self, data: str) -> None:
        if self._in_rt:
            return
        if self._in_heading is not None or self._in_p:
            self._buf.append(data)
        if self._in_figcaption:
            self._figcap_buf.append(data)
        if self._in_aside_fn:
            self._aside_buf.append(data)


def _collect_nav_toc_hierarchy(el: ET.Element, ol_depth: int, out: list[dict[str, Any]]) -> None:
    """Recursively collect (level, title) pairs from nested <ol>/<li> inside toc <nav>."""
    for child in el:
        tag = child.tag.rsplit("}", 1)[-1].lower()
        if tag == "ol":
            _collect_nav_toc_hierarchy(child, max(1, ol_depth + 1), out)
        elif tag == "a":
            lbl = " ".join("".join(child.itertext()).split())
            if lbl:
                out.append({"level": max(1, ol_depth), "title": lbl})
        else:
            _collect_nav_toc_hierarchy(child, ol_depth, out)


def parse_epub_for_eval(epub_path: Path) -> dict[str, Any]:
    """Parse an EPUB3 archive into structured evaluation observables."""
    with zipfile.ZipFile(epub_path, "r") as zf:
        names = set(zf.namelist())
        tier_a_valid = (
            "mimetype" in names
            and zf.read("mimetype").strip() == b"application/epub+zip"
            and "META-INF/container.xml" in names
        )
        container = ET.fromstring(zf.read("META-INF/container.xml"))
        rootfile = next((el for el in container.iter() if el.tag.endswith("rootfile")), None)
        if rootfile is None or not rootfile.attrib.get("full-path"):
            raise ValueError(f"Invalid EPUB container.xml in {epub_path}")
        opf_path = rootfile.attrib["full-path"]
        opf_dir = opf_path.rsplit("/", 1)[0] if "/" in opf_path else ""
        opf = ET.fromstring(zf.read(opf_path))

        def _resolve(base: str, rel: str) -> str:
            rel = rel.split("#", 1)[0].split("?", 1)[0]
            joined = rel.lstrip("/") if (rel.startswith("/") or not base) else f"{base}/{rel}"
            parts: list[str] = []
            for seg in joined.split("/"):
                if seg in ("", "."):
                    continue
                if seg == "..":
                    if parts:
                        parts.pop()
                else:
                    parts.append(seg)
            return "/".join(parts)

        cover_meta_id = None
        for el in opf.iter():
            if el.tag.endswith("meta") and el.attrib.get("name") == "cover":
                cover_meta_id = el.attrib.get("content")

        manifest: dict[str, tuple[str, str]] = {}
        cover_hrefs: set[str] = set()
        nav_hrefs: list[str] = []
        for el in opf.iter():
            if el.tag.endswith("item") and el.attrib.get("id") and el.attrib.get("href"):
                iid = el.attrib["id"]
                href = _resolve(opf_dir, el.attrib["href"])
                props = el.attrib.get("properties", "")
                manifest[iid] = (href, props)
                if "cover-image" in props.split() or iid == cover_meta_id:
                    cover_hrefs.add(href)
                if "nav" in props.split():
                    nav_hrefs.append(href)

        toc_hierarchy: list[dict[str, Any]] = []
        for nh in nav_hrefs:
            if nh in names:
                nav_txt = zf.read(nh).decode("utf-8", errors="ignore")
                try:
                    nav_xml = ET.fromstring(nav_txt)
                    navs = [el for el in nav_xml.iter() if el.tag.rsplit("}", 1)[-1].lower() == "nav"]
                    toc_navs = [
                        el
                        for el in navs
                        if "toc" in next((v for k, v in el.attrib.items() if k.endswith("type")), "").split()
                        or el.attrib.get("role") == "doc-toc"
                    ]
                    if toc_navs:
                        chosen = toc_navs
                    else:
                        any_typed = any(
                            any(k.endswith("type") for k in el.attrib) or "role" in el.attrib
                            for el in navs
                        )
                        chosen = [] if any_typed else navs[:1]
                    for nav in chosen:
                        _collect_nav_toc_hierarchy(nav, 0, toc_hierarchy)
                except ET.ParseError:
                    for m in re.findall(r"<a\b[^>]*>(.*?)</a>", nav_txt, re.S):
                        lbl = " ".join(re.sub(r"<[^>]+>", "", html_lib.unescape(m)).split())
                        if lbl:
                            toc_hierarchy.append({"level": 1, "title": lbl})
        toc_entries: list[str] = [e["title"] for e in toc_hierarchy]

        spine_hrefs: list[str] = []
        for el in opf.iter():
            if el.tag.endswith("itemref") and el.attrib.get("idref"):
                rec = manifest.get(el.attrib["idref"])
                if rec and "nav" not in rec[1].split():
                    spine_hrefs.append(rec[0])

        headings: list[tuple[int, str]] = []
        paragraphs: list[str] = []
        tables = 0
        figures = 0
        fig_caps = 0
        body_imgs = 0
        body_imgs_alt = 0
        noteref_targets: list[str] = []
        footnote_ids: set[str] = set()
        footnote_texts: list[str] = []
        all_raw_text: list[str] = []

        for sh in spine_hrefs:
            if sh not in names:
                continue
            xhtml = zf.read(sh).decode("utf-8", errors="ignore")
            doc_dir = sh.rsplit("/", 1)[0] if "/" in sh else ""
            parser = _SimpleXhtmlExtractor(doc_dir, cover_hrefs)
            parser.feed(xhtml)
            headings.extend(parser.headings)
            paragraphs.extend(parser.paragraphs)
            tables += parser.table_count
            figures += parser.figure_count
            fig_caps += parser.figure_with_caption
            body_imgs += parser.body_img_total
            body_imgs_alt += parser.body_img_with_alt
            noteref_targets.extend(parser.noteref_targets)
            footnote_ids.update(parser.footnote_ids)
            footnote_texts.extend(parser.footnote_texts)
            all_raw_text.append(re.sub(r"<[^>]+>", " ", html_lib.unescape(xhtml)))

        # If EPUB had inline <img> outside <figure>, count non-cover images toward figures
        effective_figures = max(figures, body_imgs)
        noteref_resolved = sum(1 for t in noteref_targets if t and t in footnote_ids)

        return {
            "tier_a_valid": tier_a_valid,
            "toc_entries": toc_entries,
            "toc_hierarchy": toc_hierarchy,
            "headings": headings,
            "paragraphs": paragraphs,
            "tables": tables,
            "figures": effective_figures,
            "fig_caps": fig_caps,
            "body_imgs": body_imgs,
            "body_imgs_alt": body_imgs_alt,
            "noteref_total": len(noteref_targets),
            "noteref_resolved": noteref_resolved,
            "footnote_texts": footnote_texts,
            "all_raw_text": " ".join(" ".join(all_raw_text).split()),
        }


def find_epubcheck_jar() -> Path | None:
    if os.environ.get("EPUBCHECK_JAR"):
        p = Path(os.environ["EPUBCHECK_JAR"])
        if p.is_file():
            return p
    for base in (REPO_ROOT / "bench" / ".tools", REPO_ROOT.parent / "unspine" / "bench" / ".tools"):
        cand = base / "epubcheck" / "epubcheck.jar"
        if cand.is_file():
            return cand
    return None


def run_epubcheck(epub_path: Path, jar: Path | None) -> tuple[str, bool, int, int]:
    if jar is None or shutil.which("java") is None:
        return "skipped_not_installed", False, 0, 0
    r = subprocess.run(
        ["java", "-jar", str(jar), str(epub_path)],
        capture_output=True,
        text=True,
        check=False,
    )
    out = (r.stdout or "") + "\n" + (r.stderr or "")
    errs = len(re.findall(r"^(?:ERROR|FATAL)\(", out, re.M))
    warns = len(re.findall(r"^WARNING\(", out, re.M))
    if r.returncode == 0 and errs == 0:
        return "passed", True, 0, warns
    return "failed", False, max(errs, 1 if r.returncode != 0 else 0), warns


def _normalize_chapter_label(raw: str, lang: str) -> str:
    c = canonicalize_for_match(raw, lang)
    stripped = CHAPTER_PREFIX_RE.sub("", c).strip()
    return (stripped if stripped else c).lower()


def _max_weight_bipartite_pairs(weights: list[list[float]], min_weight: float = 0.0) -> list[tuple[int, int]]:
    """Return optimal matched (row, col) pairs with weight > min_weight (or >= when > 0)."""
    if not weights or not weights[0]:
        return []
    try:
        from scipy.optimize import linear_sum_assignment
        import numpy as np

        mat = np.array(weights, dtype=np.float64)
        rows, cols = linear_sum_assignment(-mat)
        return [
            (int(r), int(c))
            for r, c in zip(rows, cols)
            if (mat[r, c] >= min_weight if min_weight > 0.0 else mat[r, c] > 0.0)
        ]
    except Exception:
        used_c: set[int] = set()
        used_r: set[int] = set()
        triples = [
            (weights[r][c], r, c)
            for r in range(len(weights))
            for c in range(len(weights[0]))
            if (weights[r][c] >= min_weight if min_weight > 0.0 else weights[r][c] > 0.0)
        ]
        triples.sort(key=lambda t: (t[0], -t[1], -t[2]), reverse=True)
        out: list[tuple[int, int]] = []
        for _, r, c in triples:
            if r not in used_r and c not in used_c:
                used_r.add(r)
                used_c.add(c)
                out.append((r, c))
        return out


def _toc_title_similarity(e_norm: str, a_norm: str) -> float:
    sim = normalized_edit_similarity(e_norm, a_norm)
    short, long_s = (e_norm, a_norm) if len(e_norm) <= len(a_norm) else (a_norm, e_norm)
    is_cjk_short = (2 <= len(short) <= 3) and all(_is_cjk_script_char(c) for c in short)
    if len(short) >= 4 and short in long_s:
        bonus = 0.80
    elif is_cjk_short and (
        short == long_s
        or ((long_s.startswith(short) or long_s.endswith(short)) and len(long_s) <= len(short) + 6)
    ):
        bonus = 0.80
    else:
        bonus = 0.0
    return max(sim, bonus)


def compute_toc_f1(expected: list[str], actual: list[str], lang: str) -> float | None:
    if not expected:
        return None
    if not actual:
        return 0.0
    exp_n = [_normalize_chapter_label(x, lang) for x in expected]
    act_n = [_normalize_chapter_label(x, lang) for x in actual]
    weights: list[list[float]] = []
    for e in exp_n:
        row: list[float] = []
        for a in act_n:
            best = _toc_title_similarity(e, a)
            row.append(best if best >= 0.65 else 0.0)
        weights.append(row)
    pairs = _max_weight_bipartite_pairs(weights, min_weight=0.65)
    return (2.0 * len(pairs)) / (len(expected) + len(actual))


def compute_toc_hierarchy_f1(
    expected: list[dict[str, Any]], actual: list[dict[str, Any]], lang: str
) -> float | None:
    """Level-aware TOC F1: exact title+level=1.0, off-by-1=0.5, wrong/extra=0.0."""
    if not expected:
        return None
    if not actual:
        return 0.0
    exp_n = [(int(e["level"]), _normalize_chapter_label(str(e["title"]), lang)) for e in expected]
    act_n = [(int(a["level"]), _normalize_chapter_label(str(a["title"]), lang)) for a in actual]
    weights = [[0.0] * len(act_n) for _ in range(len(exp_n))]
    credits = [[0.0] * len(act_n) for _ in range(len(exp_n))]
    for ei, (elvl, et) in enumerate(exp_n):
        for ai, (alvl, at) in enumerate(act_n):
            sim = _toc_title_similarity(et, at)
            diff = abs(elvl - alvl)
            credit = 1.0 if diff == 0 else (0.5 if diff == 1 else 0.0)
            if sim >= 0.65 and credit > 0.0:
                credits[ei][ai] = credit
                weights[ei][ai] = credit + 1e-4 * sim
    pairs = _max_weight_bipartite_pairs(weights, min_weight=0.0)
    tp_credit = sum(credits[ei][ai] for ei, ai in pairs)
    return (2.0 * tp_credit) / (len(expected) + len(actual))


def compute_toc_scores(
    expected_chapters: list[str],
    toc_hierarchy: list[dict[str, Any]],
    actual_entries: list[dict[str, Any]],
    lang: str,
) -> tuple[float | None, float | None, float | None]:
    """Return (toc_score, toc_h1_f1, toc_full_f1) matching book.rs identically."""
    if not toc_hierarchy:
        h1 = compute_toc_f1(expected_chapters, [e["title"] for e in actual_entries], lang)
        return h1, h1, None

    gt_l1 = [str(e["title"]) for e in toc_hierarchy if int(e["level"]) == 1]
    if not gt_l1:
        gt_l1 = list(expected_chapters)
    act_l1 = [str(a["title"]) for a in actual_entries if int(a["level"]) == 1]
    toc_h1 = compute_toc_f1(gt_l1, act_l1, lang)
    toc_full = compute_toc_hierarchy_f1(toc_hierarchy, actual_entries, lang)
    has_multilevel = any(int(e["level"]) > 1 for e in toc_hierarchy)
    if has_multilevel:
        if toc_h1 is not None and toc_full is not None:
            toc_score: float | None = 0.5 * toc_h1 + 0.5 * toc_full
        else:
            toc_score = toc_full if toc_full is not None else toc_h1
    else:
        toc_score = toc_h1 if toc_h1 is not None else toc_full
    return toc_score, toc_h1, toc_full


def compute_stitch_scores(
    pos_seams: list[dict[str, Any]],
    neg_seams: list[dict[str, Any]],
    para_canons: list[tuple[str, str]],
    lang: str,
) -> tuple[float | None, float | None, float | None]:
    """Return (pos_stitch_rate, neg_non_stitch_acc, stitch_score) matching book.rs."""
    pos_rate: float | None = None
    if pos_seams:
        pos_hits = sum(1 for s in pos_seams if _seam_is_stitched(s, para_canons, lang))
        pos_rate = pos_hits / len(pos_seams)
    neg_acc: float | None = None
    if neg_seams:
        neg_over = sum(1 for s in neg_seams if _seam_is_stitched(s, para_canons, lang))
        neg_acc = max(0.0, min(1.0, 1.0 - neg_over / len(neg_seams)))
    if pos_rate is not None and neg_acc is not None:
        combined: float | None = STITCH_POS_WEIGHT * pos_rate + STITCH_NEG_WEIGHT * neg_acc
    elif pos_rate is not None:
        combined = pos_rate
    elif neg_acc is not None:
        combined = neg_acc
    else:
        combined = None
    return pos_rate, neg_acc, combined


def _strip_leading_list_marker(s: str) -> str:
    m = LIST_MARKER_PREFIX_RE.match(s)
    if not m:
        return s
    stripped = s[m.end() :].lstrip()
    return stripped if stripped else s


def _grapheme_len_approx(s: str) -> int:
    # For NFC text, skip trailing variation selectors so IVS sequences count as 1 unit.
    return sum(1 for ch in s if not _is_ivs_or_svs(ch) and unicodedata.category(ch) != "Mn")


def _find_min_char_gap(haystack: str, tail: str, head: str) -> int | None:
    if not tail or not head:
        return None
    best: int | None = None
    start = 0
    while True:
        ti = haystack.find(tail, start)
        if ti == -1:
            break
        after = haystack[ti + len(tail) :]
        hi = after.find(head)
        if hi != -1:
            gap = _grapheme_len_approx(after[:hi])
            if best is None or gap < best:
                best = gap
            if gap == 0:
                return 0
        start = ti + 1
    return best


def _seam_is_stitched(seam: dict[str, Any], para_canons: list[tuple[str, str]], lang: str) -> bool:
    tail_c = canonicalize_for_match(seam["tail"], lang)
    head_c = _strip_leading_list_marker(canonicalize_for_match(seam["head"], lang))
    if not tail_c or not head_c:
        return False
    tail_cmp = compact_text(tail_c)
    head_cmp = compact_text(head_c)
    for pc, pcmp in para_canons:
        g1 = _find_min_char_gap(pc, tail_c, head_c)
        if g1 is not None and g1 <= STITCH_MAX_GAP_CHARS:
            return True
        g2 = _find_min_char_gap(pcmp, tail_cmp, head_cmp)
        if g2 is not None and g2 <= STITCH_MAX_GAP_CHARS:
            return True
    return False


def _looks_like_regex(pat: str) -> bool:
    return any(tok in pat for tok in (r"\.", r"\d", r"\s", r"\w", "^", "$", "|", "[", "(", ".*", ".+"))


def compute_hf_leak_rate(
    patterns: list[str], body_paragraphs: list[str], pages: int
) -> tuple[int, float | None]:
    if not patterns:
        return 0, None
    hits = 0
    for raw in patterns:
        pat = raw.strip()
        if not pat:
            continue
        if pat in (r"\d+", r"^\d+$"):
            hits += sum(1 for p in body_paragraphs if STANDALONE_PAGE_RE.match(p))
        elif _looks_like_regex(pat):
            try:
                rx = re.compile(pat)
                hits += sum(1 for p in body_paragraphs if rx.search(p))
            except re.error:
                needle = pat.lower()
                hits += sum(1 for p in body_paragraphs if needle in p.lower())
        else:
            needle = pat.lower()
            hits += sum(1 for p in body_paragraphs if needle in p.lower())
    return hits, min(1.0, max(0.0, hits / max(pages, 1)))


def compute_sampled_text_nes(
    ref_pages: list[dict[str, Any]], body_paragraphs: list[str], lang: str
) -> float | None:
    para_canons = [canonicalize_text(p, lang) for p in body_paragraphs]
    para_canons = [p for p in para_canons if p]
    if not para_canons:
        return 0.0
    full_book = " ".join(para_canons)
    page_scores: list[float] = []
    for rp in ref_pages:
        segs = [canonicalize_text(ln, lang) for ln in rp["text"].splitlines()]
        segs = [s for s in segs if len(s) >= 4]
        if not segs:
            whole = canonicalize_text(rp["text"], lang)
            if not whole:
                continue
            segs = [whole]
        w_sum = 0.0
        w_tot = 0.0
        for seg in segs:
            w = float(max(len(seg), 1))
            if seg in full_book:
                best = 1.0
            else:
                sl = len(seg)
                best = 0.0
                for p in para_canons:
                    pl = len(p)
                    if pl * 4 < sl or sl * 6 < pl:
                        continue
                    sim = normalized_edit_similarity(seg, p)
                    if sim > best:
                        best = sim
            w_sum += best * w
            w_tot += w
        if w_tot > 0:
            page_scores.append(w_sum / w_tot)
    return sum(page_scores) / len(page_scores) if page_scores else None


def score_book_epub_v2(
    truth: dict[str, Any], epub_path: Path, epubcheck_jar: Path | None
) -> dict[str, Any]:
    """Deterministic BookScore matching crates/unspine-eval/src/book.rs + v2 extended metrics."""
    parsed = parse_epub_for_eval(epub_path)
    lang = truth["lang"]
    pages = int(truth["pages"])
    tier_a_valid = parsed["tier_a_valid"]

    # 1. TOC / Chapter F1 (weight 20) — level-aware when `toc_hierarchy` is present
    gt_toc_hier = truth.get("toc_hierarchy", []) or []
    max_gt_toc_level = max([int(e.get("level", 1)) for e in gt_toc_hier], default=2)
    max_gt_toc_level = max(2, max_gt_toc_level)
    if parsed.get("toc_hierarchy"):
        toc_cands = parsed["toc_hierarchy"]
    elif parsed["toc_entries"]:
        toc_cands = [{"level": 1, "title": t} for t in parsed["toc_entries"]]
    else:
        toc_cands = [{"level": lvl, "title": txt} for lvl, txt in parsed["headings"] if lvl <= max_gt_toc_level]
    toc_f1, toc_h1_f1, toc_full_f1 = compute_toc_scores(
        truth.get("expected_chapters", []), gt_toc_hier, toc_cands, lang
    )

    # 2. Cross-page stitch score (weight 20) — balances positive recall + negative non-stitch accuracy
    body_paras = parsed["paragraphs"]
    para_canons = [
        (canonicalize_for_match(p, lang), compact_text(canonicalize_for_match(p, lang)))
        for p in body_paras
    ]
    pos_seams = truth.get("sample_cross_page_seams", [])
    neg_seams = truth.get("negative_non_stitch_seams", [])
    stitch_rate, neg_preserve_rate, stitch_score = compute_stitch_scores(
        pos_seams, neg_seams, para_canons, lang
    )

    # 3. Running header/footer leak rate (weight 15, lower is better)
    hf_hits, hf_leak_rate = compute_hf_leak_rate(
        truth.get("running_hf_patterns", []), body_paras, pages
    )

    # 4. Footnote bijection rate (diagnostic, mirrors book.rs)
    exp_fn = int(truth.get("expected_footnotes", 0))
    if parsed["noteref_total"] == 0:
        fn_bijection = 1.0 if exp_fn == 0 else 0.0
    else:
        fn_bijection = parsed["noteref_resolved"] / parsed["noteref_total"]

    # 5. Figure & Table preservation (weight 15)
    min_fig = int(truth.get("min_expected_figures", 0))
    min_tbl = int(truth.get("min_expected_tables", 0))
    fig_rate = 1.0 if min_fig == 0 else min(parsed["figures"], min_fig) / min_fig
    cap_alt_rate = (
        1.0
        if parsed["body_imgs"] == 0
        else min(1.0, max(parsed["body_imgs_alt"], parsed["fig_caps"]) / parsed["body_imgs"])
    )
    tbl_rate = 1.0 if min_tbl == 0 else min(parsed["tables"], min_tbl) / min_tbl

    if min_fig == 0 and min_tbl == 0:
        media_score = 1.0
    elif min_fig > 0 and min_tbl == 0:
        media_score = 0.85 * fig_rate + 0.15 * cap_alt_rate
    elif min_fig == 0 and min_tbl > 0:
        media_score = tbl_rate
    else:
        media_score = 0.55 * fig_rate + 0.10 * cap_alt_rate + 0.35 * tbl_rate

    # 6. Sampled text fidelity (weight 20)
    ref_pages = truth.get("reference_text_pages", [])
    text_nes: float | None = (
        compute_sampled_text_nes(ref_pages, body_paras, lang) if ref_pages else None
    )

    # 7. EPUB3 validity (weight 10)
    ec_status, ec_passed, ec_errs, ec_warns = run_epubcheck(epub_path, epubcheck_jar)
    if ec_status == "passed":
        epub_score = 1.0 if tier_a_valid else 0.75
    elif ec_status == "skipped_not_installed":
        epub_score = 0.80 if tier_a_valid else 0.0
    else:
        epub_score = 0.25 if tier_a_valid else 0.0

    # Exact book.rs dynamic composite weighting (excludes None optional dimensions proportionally)
    num = 0.0
    den = 0.0
    if toc_f1 is not None:
        num += 20.0 * toc_f1
        den += 20.0
    if stitch_score is not None:
        num += 20.0 * stitch_score
        den += 20.0
    if hf_leak_rate is not None:
        num += 15.0 * max(0.0, min(1.0, 1.0 - hf_leak_rate))
        den += 15.0
    if text_nes is not None:
        num += 20.0 * text_nes
        den += 20.0
    if min_fig > 0 or min_tbl > 0:
        num += 15.0 * media_score
        den += 15.0
    num += 10.0 * epub_score
    den += 10.0
    comp_100 = max(0.0, min(100.0, (num / max(den, 1e-9)) * 100.0))

    # Extended v2 diagnostic: critical numeric token recall
    crit_tokens = truth.get("critical_numeric_tokens", [])
    raw_all_norm = unicodedata.normalize("NFKC", parsed["all_raw_text"])
    crit_hits = sum(1 for tok in crit_tokens if unicodedata.normalize("NFKC", str(tok)) in raw_all_norm)
    crit_recall = (crit_hits / len(crit_tokens)) if crit_tokens else 1.0

    return {
        "book_id": truth["book_id"],
        "track": truth["track"],
        "lang": lang,
        "pages": pages,
        "is_scanned": bool(truth.get("is_scanned", False)),
        "scan_authenticity": truth.get("scan_authenticity", "unknown"),
        "exit_code": 0,
        "book_composite_100": round(comp_100, 4),
        "toc_chapter_f1": round(toc_f1, 4) if toc_f1 is not None else None,
        "toc_h1_f1": round(toc_h1_f1, 4) if toc_h1_f1 is not None else None,
        "toc_full_f1": round(toc_full_f1, 4) if toc_full_f1 is not None else None,
        "cross_page_stitch_rate": round(stitch_rate, 4) if stitch_rate is not None else None,
        "pos_stitch_rate": round(stitch_rate, 4) if stitch_rate is not None else None,
        "neg_stitch_preserve_rate": round(neg_preserve_rate, 4) if neg_preserve_rate is not None else None,
        "neg_non_stitch_acc": round(neg_preserve_rate, 4) if neg_preserve_rate is not None else None,
        "stitch_score": round(stitch_score, 4) if stitch_score is not None else None,
        "hf_leak_rate": round(hf_leak_rate, 4) if hf_leak_rate is not None else None,
        "hf_leak_hits": hf_hits,
        "footnote_bijection_rate": round(fn_bijection, 4),
        "figure_preservation_rate": round(fig_rate, 4),
        "table_preservation_rate": round(tbl_rate, 4),
        "media_score": round(media_score, 4),
        "sampled_text_nes": round(text_nes, 4) if text_nes is not None else None,
        "critical_numeric_recall": round(crit_recall, 4),
        "epubcheck_status": ec_status,
        "epubcheck_passed": ec_passed,
        "tier_a_valid": tier_a_valid,
        "ruler_version": RULER_VERSION,
        "ruler_sha256": python_ruler_sha256(),
        "python_ruler_sha256": python_ruler_sha256(),
        "rust_ruler_sha256": rust_ruler_sha256(),
    }


def zero_score_for_missing(truth: dict[str, Any], exit_code: int = 1) -> dict[str, Any]:
    has_toc = bool(truth.get("expected_chapters") or truth.get("toc_hierarchy"))
    has_pos = bool(truth.get("sample_cross_page_seams"))
    has_neg = bool(truth.get("negative_non_stitch_seams"))
    return {
        "book_id": truth["book_id"],
        "track": truth["track"],
        "lang": truth["lang"],
        "pages": int(truth["pages"]),
        "is_scanned": bool(truth.get("is_scanned", False)),
        "scan_authenticity": truth.get("scan_authenticity", "unknown"),
        "exit_code": exit_code,
        "book_composite_100": 0.0,
        "toc_chapter_f1": 0.0 if has_toc else None,
        "toc_h1_f1": 0.0 if has_toc else None,
        "toc_full_f1": 0.0 if truth.get("toc_hierarchy") else None,
        "cross_page_stitch_rate": 0.0 if has_pos else None,
        "pos_stitch_rate": 0.0 if has_pos else None,
        "neg_stitch_preserve_rate": 0.0 if has_neg else None,
        "neg_non_stitch_acc": 0.0 if has_neg else None,
        "stitch_score": 0.0 if (has_pos or has_neg) else None,
        "hf_leak_rate": 1.0 if truth.get("running_hf_patterns") else None,
        "hf_leak_hits": 0,
        "footnote_bijection_rate": 0.0,
        "figure_preservation_rate": 0.0,
        "table_preservation_rate": 0.0,
        "media_score": 0.0,
        "sampled_text_nes": 0.0 if truth.get("reference_text_pages") else None,
        "critical_numeric_recall": 0.0,
        "epubcheck_status": "missing_or_failed",
        "epubcheck_passed": False,
        "tier_a_valid": False,
        "ruler_version": RULER_VERSION,
        "ruler_sha256": python_ruler_sha256(),
        "python_ruler_sha256": python_ruler_sha256(),
        "rust_ruler_sha256": rust_ruler_sha256(),
    }


def discover_epub_map(results_dir: Path, truths: list[dict[str, Any]]) -> dict[str, tuple[Path | None, int]]:
    """Map each book_id to (epub_path_or_None, exit_code) from runs.jsonl or directory layout."""
    out: dict[str, tuple[Path | None, int]] = {}
    runs_jsonl = results_dir / "runs.jsonl"
    if runs_jsonl.is_file():
        for raw in runs_jsonl.read_text(encoding="utf-8", errors="ignore").splitlines():
            s = raw.strip()
            if not s:
                continue
            row = json.loads(s)
            bid = row.get("doc_id") or row.get("book_id")
            if not bid:
                continue
            rel = row.get("output_path")
            p = (Path(rel) if Path(rel).is_absolute() else results_dir / rel) if rel else None
            if p and p.suffix.lower() == ".md":
                continue
            ec = int(row.get("exit_code", 0))
            out[bid] = (p if (p and p.is_file()) else None, ec)

    for tr in truths:
        bid = tr["book_id"]
        if bid in out:
            continue
        cands = [
            results_dir / f"{bid}.epub",
            results_dir / "test" / bid / "out.epub",
            results_dir / "test" / f"{bid}.epub",
            results_dir / bid / "out.epub",
            results_dir / bid / f"{bid}.epub",
        ]
        found = next((c for c in cands if c.is_file()), None)
        out[bid] = (found, 0 if found else 1)
    return out


# ===================== AGGREGATION, SIM-TO-REAL GAP, PAIRED BOOTSTRAP =====================

def _mean_opt(rows: list[dict[str, Any]], key: str) -> float | None:
    vals = [float(r[key]) for r in rows if r.get(key) is not None]
    return round(sum(vals) / len(vals), 4) if vals else None


def _diff_opt(a: float | None, b: float | None) -> float | None:
    if a is None or b is None:
        return None
    return round(a - b, 4)


def mean_metrics(rows: list[dict[str, Any]]) -> dict[str, Any]:
    n = len(rows)
    if n == 0:
        return {
            "books": 0,
            "ok_books": 0,
            "pages": 0,
            "book_composite_100": 0.0,
            "toc_chapter_f1": None,
            "toc_h1_f1": None,
            "toc_full_f1": None,
            "cross_page_stitch_rate": None,
            "pos_stitch_rate": None,
            "neg_stitch_preserve_rate": None,
            "neg_non_stitch_acc": None,
            "stitch_score": None,
            "hf_leak_rate": None,
            "sampled_text_nes": None,
            "media_score": 0.0,
            "footnote_bijection_rate": 0.0,
            "critical_numeric_recall": 0.0,
            "epubcheck_pass_count": 0,
        }
    return {
        "books": n,
        "ok_books": sum(1 for r in rows if r["exit_code"] == 0),
        "pages": sum(int(r["pages"]) for r in rows),
        "book_composite_100": round(sum(r["book_composite_100"] for r in rows) / n, 3),
        "toc_chapter_f1": _mean_opt(rows, "toc_chapter_f1"),
        "toc_h1_f1": _mean_opt(rows, "toc_h1_f1"),
        "toc_full_f1": _mean_opt(rows, "toc_full_f1"),
        "cross_page_stitch_rate": _mean_opt(rows, "cross_page_stitch_rate"),
        "pos_stitch_rate": _mean_opt(rows, "pos_stitch_rate"),
        "neg_stitch_preserve_rate": _mean_opt(rows, "neg_stitch_preserve_rate"),
        "neg_non_stitch_acc": _mean_opt(rows, "neg_non_stitch_acc"),
        "stitch_score": _mean_opt(rows, "stitch_score"),
        "hf_leak_rate": _mean_opt(rows, "hf_leak_rate"),
        "sampled_text_nes": _mean_opt(rows, "sampled_text_nes"),
        "media_score": round(sum(r["media_score"] for r in rows) / n, 4),
        "footnote_bijection_rate": round(sum(r["footnote_bijection_rate"] for r in rows) / n, 4),
        "critical_numeric_recall": round(sum(r["critical_numeric_recall"] for r in rows) / n, 4),
        "epubcheck_pass_count": sum(1 for r in rows if r["epubcheck_passed"]),
    }


def compute_sim_to_real_gap(synth: dict[str, Any], real: dict[str, Any]) -> dict[str, float | None]:
    """Explicit numerical sim-to-real gap = synthetic_exact - real_public."""
    return {
        "book_composite_100": round(synth["book_composite_100"] - real["book_composite_100"], 3),
        "toc_chapter_f1": _diff_opt(synth["toc_chapter_f1"], real["toc_chapter_f1"]),
        "toc_h1_f1": _diff_opt(synth.get("toc_h1_f1"), real.get("toc_h1_f1")),
        "toc_full_f1": _diff_opt(synth.get("toc_full_f1"), real.get("toc_full_f1")),
        "cross_page_stitch_rate": _diff_opt(synth["cross_page_stitch_rate"], real["cross_page_stitch_rate"]),
        "neg_non_stitch_acc": _diff_opt(synth.get("neg_non_stitch_acc"), real.get("neg_non_stitch_acc")),
        "stitch_score": _diff_opt(synth.get("stitch_score"), real.get("stitch_score")),
        "hf_leak_rate": _diff_opt(synth["hf_leak_rate"], real["hf_leak_rate"]),
        "sampled_text_nes": _diff_opt(synth["sampled_text_nes"], real["sampled_text_nes"]),
        "media_score": round(synth["media_score"] - real["media_score"], 4),
    }


def paired_bootstrap_ci_wtl(
    cand_rows: list[dict[str, Any]],
    base_rows: list[dict[str, Any]],
    n_resamples: int = BOOTSTRAP_RESAMPLES,
    seed: int = 20261220,
) -> dict[str, Any]:
    base_map = {r["book_id"]: float(r["book_composite_100"]) for r in base_rows}
    diffs: list[float] = []
    wins = ties = losses = 0
    for r in cand_rows:
        bid = r["book_id"]
        if bid not in base_map:
            continue
        d = float(r["book_composite_100"]) - base_map[bid]
        diffs.append(d)
        if d >= TIE_BAND:
            wins += 1
        elif d <= -TIE_BAND:
            losses += 1
        else:
            ties += 1
    k = len(diffs)
    if k == 0:
        return {"paired_books": 0, "mean_delta": 0.0, "ci_lo": 0.0, "ci_hi": 0.0, "wins": 0, "ties": 0, "losses": 0, "verdict": "No paired books"}
    mean_d = sum(diffs) / k
    rng = random.Random(seed)
    boot_means: list[float] = []
    for _ in range(n_resamples):
        s = 0.0
        for _j in range(k):
            s += diffs[rng.randrange(k)]
        boot_means.append(s / k)
    boot_means.sort()
    lo = boot_means[int(0.025 * n_resamples)]
    hi = boot_means[min(n_resamples - 1, int(0.975 * n_resamples))]
    if lo > 0.0:
        verdict = "Significantly Higher (95% CI > 0)"
    elif hi < 0.0:
        verdict = "Significantly Lower (95% CI < 0)"
    else:
        verdict = "Statistically Tied"
    return {
        "paired_books": k,
        "mean_delta": round(mean_d, 3),
        "ci_lo": round(lo, 3),
        "ci_hi": round(hi, 3),
        "wins": wins,
        "ties": ties,
        "losses": losses,
        "verdict": verdict,
    }


def summarize_evaluation(
    candidate_id: str,
    attempt: int,
    frozen_sha: str,
    book_rows: list[dict[str, Any]],
    baseline_rows: list[dict[str, Any]] | None = None,
    baseline_id: str | None = None,
) -> dict[str, Any]:
    synth_rows = [r for r in book_rows if r["track"] == "synthetic_exact"]
    real_rows = [r for r in book_rows if r["track"] == "real_public"]
    auth_ko_scan_rows = [r for r in real_rows if r["scan_authenticity"] == "authentic_real_scan"]

    synth_agg = mean_metrics(synth_rows)
    real_agg = mean_metrics(real_rows)
    comb_agg = mean_metrics(book_rows)
    auth_scan_agg = mean_metrics(auth_ko_scan_rows)
    gap = compute_sim_to_real_gap(synth_agg, real_agg)

    by_lang = {
        lg: mean_metrics([r for r in book_rows if r["lang"] == lg])
        for lg in ("ko", "en", "ja", "zh_hans", "zh_hant")
    }
    by_mode = {
        "digital_native": mean_metrics([r for r in book_rows if not r["is_scanned"]]),
        "scanned_all": mean_metrics([r for r in book_rows if r["is_scanned"]]),
        "authentic_real_scan": auth_scan_agg,
    }

    paired: dict[str, Any] | None = None
    if baseline_rows is not None:
        paired = {
            "baseline_id": baseline_id or "baseline",
            "combined": paired_bootstrap_ci_wtl(book_rows, baseline_rows, seed=20261220),
            "synthetic_exact": paired_bootstrap_ci_wtl(synth_rows, baseline_rows, seed=20261221),
            "real_public": paired_bootstrap_ci_wtl(real_rows, baseline_rows, seed=20261222),
            "ko_only": paired_bootstrap_ci_wtl(
                [r for r in book_rows if r["lang"] == "ko"], baseline_rows, seed=20261223
            ),
        }

    return {
        "candidate_id": candidate_id,
        "attempt": attempt,
        "max_attempts": MAX_EVALS_PER_CANDIDATE,
        "ts_utc": utc_now_iso(),
        "ruler_version": RULER_VERSION,
        "ruler_sha256": python_ruler_sha256(),
        "python_ruler_sha256": python_ruler_sha256(),
        "rust_ruler_sha256": rust_ruler_sha256(),
        "frozen_v2_sha256": frozen_sha,
        "combined": comb_agg,
        "synthetic_exact": synth_agg,
        "real_public": real_agg,
        "authentic_real_ko_scans": auth_scan_agg,
        "sim_to_real_gap": gap,
        "by_lang": by_lang,
        "by_mode": by_mode,
        "paired_vs_baseline": paired,
        "books": book_rows,
    }


def _fmt_opt3(v: float | None, signed: bool = False) -> str:
    if v is None:
        return "N/A"
    return f"{v:+.3f}" if signed else f"{v:.3f}"


def _fmt_opt_pct(v: float | None, signed: bool = False) -> str:
    if v is None:
        return "N/A"
    return f"{v*100:+.1f}%p" if signed else f"{v*100:.1f}%"


def render_markdown_report(summary: dict[str, Any]) -> str:
    lines: list[str] = []
    lines.append(f"# Sealed Corpus v2 Evaluation Report — `{summary['candidate_id']}`")
    lines.append("")
    lines.append(
        f"- **Evaluated UTC:** `{summary['ts_utc']}` (Attempt **{summary['attempt']}/{summary['max_attempts']}**)"
    )
    lines.append(
        f"- **Ruler:** `{summary.get('ruler_version', RULER_VERSION)}` "
        f"(Python SHA-256: `{summary.get('python_ruler_sha256', summary.get('ruler_sha256', python_ruler_sha256()))}`, "
        f"Rust SHA-256: `{summary.get('rust_ruler_sha256') or 'unavailable'}`)"
    )
    lines.append(f"- **Seal Lockfile SHA-256 (`FROZEN_V2.1.sha256`):** `{summary['frozen_v2_sha256']}`")
    lines.append("")

    # 1. Track Subtotals + Combined + Explicit Sim-to-Real Gap
    lines.append("## 1. Track Subtotals, Combined Score, and Sim-to-Real Gap")
    lines.append("")
    lines.append(
        "| Slice | Books (OK/Tot) | Pages | **Book/100** | TOC F1 | TOC H1 | TOC Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% |"
    )
    lines.append("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    for label, key in [
        ("**Combined (All Sealed v2)**", "combined"),
        ("Track A: `synthetic_exact`", "synthetic_exact"),
        ("Track B: `real_public`", "real_public"),
        ("  ↳ Authentic Real KO Scans", "authentic_real_ko_scans"),
    ]:
        s = summary[key]
        lines.append(
            f"| {label} | {s['ok_books']}/{s['books']} | {s['pages']} | **{s['book_composite_100']:.2f}** | "
            f"{_fmt_opt3(s['toc_chapter_f1'])} | {_fmt_opt3(s.get('toc_h1_f1'))} | {_fmt_opt3(s.get('toc_full_f1'))} | "
            f"{_fmt_opt_pct(s['cross_page_stitch_rate'])} | {_fmt_opt_pct(s.get('neg_non_stitch_acc', s['neg_stitch_preserve_rate']))} | "
            f"{_fmt_opt_pct(s.get('stitch_score'))} | {_fmt_opt_pct(s['hf_leak_rate'])} | "
            f"{_fmt_opt3(s['sampled_text_nes'])} | {s['media_score']*100:.1f}% | {s['critical_numeric_recall']*100:.1f}% |"
        )
    g = summary["sim_to_real_gap"]
    lines.append(
        f"| **Sim-to-Real Gap (`Synth - Real`)** | — | — | **{g['book_composite_100']:+.2f}** | "
        f"{_fmt_opt3(g['toc_chapter_f1'], signed=True)} | {_fmt_opt3(g.get('toc_h1_f1'), signed=True)} | "
        f"{_fmt_opt3(g.get('toc_full_f1'), signed=True)} | {_fmt_opt_pct(g['cross_page_stitch_rate'], signed=True)} | "
        f"{_fmt_opt_pct(g.get('neg_non_stitch_acc'), signed=True)} | {_fmt_opt_pct(g.get('stitch_score'), signed=True)} | "
        f"{_fmt_opt_pct(g['hf_leak_rate'], signed=True)} | {_fmt_opt3(g['sampled_text_nes'], signed=True)} | {g['media_score']*100:+.1f}%p | — |"
    )
    lines.append("")

    # 2. Paired Bootstrap 95% CI + W-T-L (if baseline supplied)
    if summary.get("paired_vs_baseline"):
        pb = summary["paired_vs_baseline"]
        lines.append(f"## 2. Paired Bootstrap 95% CI & W-T-L vs `{pb['baseline_id']}`")
        lines.append("")
        lines.append(
            f"> {BOOTSTRAP_RESAMPLES:,} deterministic resamples; tie band `|Δ| < {TIE_BAND}` Book/100 points."
        )
        lines.append("")
        lines.append("| Slice | Paired Books | Mean Δ | 95% Bootstrap CI | W-T-L | Verdict |")
        lines.append("|---|---:|---:|---:|---:|---|")
        for label, key in [
            ("**Combined (All Sealed v2)**", "combined"),
            ("Track A (`synthetic_exact`)", "synthetic_exact"),
            ("Track B (`real_public`)", "real_public"),
            ("Korean Subset (`ko`)", "ko_only"),
        ]:
            st = pb[key]
            lines.append(
                f"| {label} | {st['paired_books']} | {st['mean_delta']:+.2f} | "
                f"[{st['ci_lo']:+.2f}, {st['ci_hi']:+.2f}] | {st['wins']}-{st['ties']}-{st['losses']} | "
                f"**{st['verdict']}** |"
            )
        lines.append("")

    # 3. Language Breakdown
    lines.append("## 3. Breakdown by Language & Scan Mode")
    lines.append("")
    lines.append("| Slice | Books | Pages | **Book/100** | TOC F1 | Stitch% | HF Leak% | Text NES |")
    lines.append("|---|---:|---:|---:|---:|---:|---:|---:|")
    for lg, st in summary["by_lang"].items():
        lines.append(
            f"| lang=`{lg}` | {st['books']} | {st['pages']} | **{st['book_composite_100']:.2f}** | "
            f"{_fmt_opt3(st['toc_chapter_f1'])} | {_fmt_opt_pct(st['cross_page_stitch_rate'])} | "
            f"{_fmt_opt_pct(st['hf_leak_rate'])} | {_fmt_opt3(st['sampled_text_nes'])} |"
        )
    for mk, st in summary["by_mode"].items():
        lines.append(
            f"| mode=`{mk}` | {st['books']} | {st['pages']} | **{st['book_composite_100']:.2f}** | "
            f"{_fmt_opt3(st['toc_chapter_f1'])} | {_fmt_opt_pct(st['cross_page_stitch_rate'])} | "
            f"{_fmt_opt_pct(st['hf_leak_rate'])} | {_fmt_opt3(st['sampled_text_nes'])} |"
        )
    lines.append("")

    # 4. Per-Book Detail
    lines.append("## 4. Per-Book Detailed Scores")
    lines.append("")
    lines.append(
        "| Book ID | Track | Lang | Pages | Scan | **Book/100** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF% | NES | Media% | EPUBCheck |"
    )
    lines.append("|---|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|")
    for r in summary["books"]:
        lines.append(
            f"| `{r['book_id']}` | `{r['track']}` | `{r['lang']}` | {r['pages']} | "
            f"{'scan' if r['is_scanned'] else 'digital'} | **{r['book_composite_100']:.2f}** | "
            f"{_fmt_opt3(r['toc_chapter_f1'])} | {_fmt_opt3(r.get('toc_h1_f1'))} | {_fmt_opt3(r.get('toc_full_f1'))} | "
            f"{_fmt_opt_pct(r['cross_page_stitch_rate'])} | {_fmt_opt_pct(r.get('neg_non_stitch_acc', r['neg_stitch_preserve_rate']))} | "
            f"{_fmt_opt_pct(r.get('stitch_score'))} | {_fmt_opt_pct(r['hf_leak_rate'])} | "
            f"{_fmt_opt3(r['sampled_text_nes'])} | {r['media_score']*100:.1f}% | `{r['epubcheck_status']}` |"
        )
    lines.append("")
    return "\n".join(lines)


def _write_dummy_epub_from_truth(truth: dict[str, Any], out_epub: Path, degrade: bool = False) -> None:
    """Create a minimal valid EPUB3 in a temp dir solely for `--self-test` verification."""
    toc_items = "".join(
        f'<li><a href="ch1.xhtml">{html_lib.escape(c)}</a></li>'
        for c in truth.get("expected_chapters", ["Chapter 1"])[: (1 if degrade else 99)]
    )
    body_parts = []
    for c in truth.get("expected_chapters", ["Chapter 1"]):
        body_parts.append(f"<h1>{html_lib.escape(c)}</h1>")
    for s in truth.get("sample_cross_page_seams", []):
        if degrade:
            body_parts.append(f"<p>{html_lib.escape(s['tail'])}</p><p>{html_lib.escape(s['head'])}</p>")
        else:
            body_parts.append(f"<p>{html_lib.escape(s['tail'])} {html_lib.escape(s['head'])}</p>")
    for rp in truth.get("reference_text_pages", []):
        for ln in rp["text"].splitlines():
            if ln.strip():
                body_parts.append(f"<p>{html_lib.escape(ln)}</p>")
    if degrade and truth.get("running_hf_patterns"):
        # Intentionally leak a header string in degraded baseline dummy
        body_parts.append(f"<p>{html_lib.escape(truth.get('title', 'Running Header'))}</p>")
    for i in range(int(truth.get("min_expected_figures", 0))):
        if not (degrade and i % 2 == 1):
            body_parts.append(f'<figure><img src="images/f{i}.png" alt="Fig {i}"/><figcaption>Fig {i}</figcaption></figure>')
    for i in range(int(truth.get("min_expected_tables", 0))):
        if not (degrade and i % 2 == 1):
            body_parts.append("<table><tr><th>A</th></tr><tr><td>1</td></tr></table>")

    xhtml = (
        '<?xml version="1.0" encoding="utf-8"?>'
        '<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">'
        f'<head><title>{html_lib.escape(truth["book_id"])}</title></head>'
        f'<body>{"".join(body_parts)}</body></html>'
    )
    nav = (
        '<?xml version="1.0" encoding="utf-8"?>'
        '<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">'
        f'<head><title>TOC</title></head><body><nav epub:type="toc"><ol>{toc_items}</ol></nav></body></html>'
    )
    opf = (
        '<?xml version="1.0" encoding="utf-8"?>'
        '<package version="3.0" xmlns="http://www.idpf.org/2007/opf" unique-identifier="uid">'
        '<metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="uid">urn:uuid:selftest</dc:identifier>'
        '<dc:title>SelfTest</dc:title><dc:language>en</dc:language></metadata>'
        '<manifest><item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>'
        '<item id="ch1" href="ch1.xhtml" media-type="application/xhtml+xml"/></manifest>'
        '<spine><itemref idref="ch1"/></spine></package>'
    )
    container = (
        '<?xml version="1.0" encoding="utf-8"?>'
        '<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">'
        '<rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>'
    )
    with zipfile.ZipFile(out_epub, "w") as zf:
        zf.writestr("mimetype", "application/epub+zip", compress_type=zipfile.ZIP_STORED)
        zf.writestr("META-INF/container.xml", container)
        zf.writestr("OEBPS/content.opf", opf)
        zf.writestr("OEBPS/nav.xhtml", nav)
        zf.writestr("OEBPS/ch1.xhtml", xhtml)


def run_self_test(
    test_dir: Path = TEST_DIR,
    frozen_sha_path: Path = FROZEN_V2_PATH,
) -> int:
    """Verify seal integrity (when unpacked), 2-eval/3-total hard lock, ruler v2.1 parity, track subtotals, sim-to-real gap, and bootstrap CI."""
    # 0. Verify ruler v2.1 fairness invariants + source SHA-256 + A1/A2 invariants
    py_sha = python_ruler_sha256()
    assert len(py_sha) == 64 and py_sha == hashlib.sha256(Path(__file__).read_bytes()).hexdigest()
    rs_sha = rust_ruler_sha256()
    assert rs_sha is None or len(rs_sha) == 64
    gap18 = "一二三四五六七八九十一二三四五六七八"
    gap25 = "一二三四五六七八九十一二三四五六七八九十甲乙丙丁戊"
    pc18 = (canonicalize_for_match(f"尾{gap18}頭", "zh_hant"), compact_text(canonicalize_for_match(f"尾{gap18}頭", "zh_hant")))
    pc25 = (canonicalize_for_match(f"尾{gap25}頭", "zh_hant"), compact_text(canonicalize_for_match(f"尾{gap25}頭", "zh_hant")))
    assert _seam_is_stitched({"tail": "尾", "head": "頭"}, [pc18], "zh_hant")
    assert not _seam_is_stitched({"tail": "尾", "head": "頭"}, [pc25], "zh_hant")
    pc_p = (canonicalize_for_match("とした. 詳細(図1: 比較, 2026)を示す。", "ja"), compact_text(canonicalize_for_match("とした. 詳細(図1: 比較, 2026)を示す。", "ja")))
    assert _seam_is_stitched({"tail": "とした．", "head": "詳細（図1：比較，2026）"}, [pc_p], "ja")
    assert compute_toc_f1(["18 结论", "제1장 서론", "第4章 実験"], ["结论", "서론", "実験"], "zh_hans") == 1.0
    assert compute_toc_f1([], ["anything"], "en") is None
    assert canonicalize_text("\u2f00\u2f08\u2f24\u2e9f\u2ef3", "zh_hans") == "一人大母龟"
    assert canonicalize_text("x² + y²", "en") == "x² + y²"

    # A1: Perfect hierarchical TOC (v2d_ko_essay_1col shape: 4 L1 + 8 L2) -> 1.000; stripping drops full
    ko_hier = [
        {"level": 1, "title": "제1장 보도블록 위의 시간"},
        {"level": 2, "title": "1.1 시속 4킬로미터의 풍경"},
        {"level": 2, "title": "1.2 경사로와 계단의 기억"},
        {"level": 1, "title": "제2장 광장의 문법과 머무름의 기술"},
        {"level": 2, "title": "2.1 비어 있음의 역설"},
        {"level": 2, "title": "2.2 그늘과 물소리가 바꾸는 미기후"},
        {"level": 1, "title": "제3장 오래된 시장과 야간의 도시 조명"},
        {"level": 2, "title": "3.1 시장 통로의 리듬과 감각의 밀도"},
        {"level": 2, "title": "3.2 어둠을 존중하는 야간 가로등"},
        {"level": 1, "title": "제4장 도서관과 골목 공원의 공공성"},
        {"level": 2, "title": "4.1 소비 없이 머물 수 있는 실내 광장"},
        {"level": 2, "title": "4.2 300미터 생활권 쌈지공원의 힘"},
    ]
    ko_l1 = [e["title"] for e in ko_hier if e["level"] == 1]
    assert compute_toc_scores(ko_l1, ko_hier, ko_hier, "ko") == (1.0, 1.0, 1.0)
    assert compute_toc_scores(ko_l1, ko_hier, [e for e in ko_hier if e["level"] == 1], "ko") == (0.75, 1.0, 0.5)
    flat_ko = [{"level": 1, "title": e["title"]} for e in ko_hier]
    fc, fh1, ffull = compute_toc_scores(ko_l1, ko_hier, flat_ko, "ko")
    assert fh1 == 0.5 and ffull is not None and abs(ffull - (16.0 / 24.0)) < 1e-9 and fc is not None and fc < 0.6

    # Nested <ol> extraction check
    nav_root = ET.fromstring(
        '<nav xmlns="http://www.w3.org/1999/xhtml"><ol><li><a href="a">Ch 1</a>'
        '<ol><li><a href="b">1.1</a><ol><li><a href="c">1.1.1</a></li></ol></li></ol></li>'
        '<li><a href="d">Ch 2</a></li></ol></nav>'
    )
    nav_out: list[dict[str, Any]] = []
    _collect_nav_toc_hierarchy(nav_root, 0, nav_out)
    assert nav_out == [
        {"level": 1, "title": "Ch 1"},
        {"level": 2, "title": "1.1"},
        {"level": 3, "title": "1.1.1"},
        {"level": 1, "title": "Ch 2"},
    ], nav_out

    # A2: Blind over-merge scores pos=1.0, neg=0.0, combined=0.65 (not 1.0!)
    p_pos = [{"tail": "first tail", "head": "first head"}]
    p_neg = [{"tail": "para end.", "head": "Next paragraph start."}]
    pc_merged = [(canonicalize_for_match("first tail first head para end. Next paragraph start.", "en"),
                  compact_text(canonicalize_for_match("first tail first head para end. Next paragraph start.", "en")))]
    assert compute_stitch_scores(p_pos, p_neg, pc_merged, "en") == (1.0, 0.0, 0.65)
    assert compute_stitch_scores([], p_neg, pc_merged, "en") == (None, 0.0, 0.0)

    truth_dir = resolve_truth_dir(test_dir)
    has_unpacked = truth_dir.is_dir() and any(truth_dir.glob("*.truth.json"))
    if has_unpacked:
        frozen_sha, n_locked = verify_frozen_v2(test_dir, frozen_sha_path)
        truths = [json.loads(p.read_text(encoding="utf-8")) for p in sorted(truth_dir.glob("*.truth.json"))]
        assert len(truths) >= 24, f"Expected >=24 test truth files, got {len(truths)}"
    else:
        frozen_sha = sha256_file(frozen_sha_path) if frozen_sha_path.is_file() else "0" * 64
        n_locked = len([ln for ln in frozen_sha_path.read_text(encoding="utf-8").splitlines() if ln.strip()]) if frozen_sha_path.is_file() else 0
        # Sealed corpus is externally encrypted; use minimal in-memory dummy truths to verify scoring & caps.
        truths = [
            {
                "book_id": "dummy_synth_ko", "lang": "ko", "pages": 6, "is_scanned": False,
                "track": "synthetic_exact", "scan_authenticity": "digital_native",
                "expected_chapters": ["제1장 개요"], "toc_hierarchy": [{"level": 1, "title": "제1장 개요"}],
                "running_hf_patterns": ["^\\s*헤더\\s*$"], "min_expected_figures": 1, "min_expected_tables": 1,
                "expected_footnotes": 0,
                "sample_cross_page_seams": [{"tail": "문장 꼬리", "head": "문장 머리"}],
                "negative_non_stitch_seams": [{"tail": "끝 문장.", "head": "새 문단."}],
                "reference_text_pages": [{"page_num": 1, "text": "표준 본문 문단입니다."}],
            },
            {
                "book_id": "dummy_real_en", "lang": "en", "pages": 10, "is_scanned": False,
                "track": "real_public", "scan_authenticity": "digital_native",
                "expected_chapters": ["1 Introduction"], "toc_hierarchy": [{"level": 1, "title": "1 Introduction"}],
                "running_hf_patterns": ["Running Header"], "min_expected_figures": 1, "min_expected_tables": 1,
                "expected_footnotes": 0,
                "sample_cross_page_seams": [{"tail": "end of page", "head": "start of next"}],
                "negative_non_stitch_seams": [{"tail": "Full stop.", "head": "New section."}],
                "reference_text_pages": [{"page_num": 1, "text": "Reference paragraph text."}],
            },
        ]

    with tempfile.TemporaryDirectory() as tmp:
        td = Path(tmp)
        tmp_log = td / "test_eval_log.jsonl"
        tmp_lock = td / ".test_eval.lock"

        # 1. Verify hard max of 2 evaluations per candidate_id AND global max of 3 across all IDs
        a1 = reserve_candidate_slot("selftest-cand", frozen_sha, "tmp1", tmp_log, tmp_lock)
        a2 = reserve_candidate_slot("selftest-cand", frozen_sha, "tmp2", tmp_log, tmp_lock)
        assert (a1, a2) == (1, 2)
        blocked = False
        try:
            reserve_candidate_slot("selftest-cand", frozen_sha, "tmp3", tmp_log, tmp_lock)
        except PermissionError:
            blocked = True
        assert blocked, "3rd attempt for same candidate_id must be blocked"
        a3 = reserve_candidate_slot("selftest-cand-2", frozen_sha, "tmp3b", tmp_log, tmp_lock)
        assert a3 == 1
        global_blocked = False
        try:
            reserve_candidate_slot("selftest-cand-3", frozen_sha, "tmp4", tmp_log, tmp_lock)
        except PermissionError:
            global_blocked = True
        assert global_blocked, "4th global attempt with new candidate_id must be blocked (cap=3)"

        # 2. Build in-memory dummy EPUBs (never runs unspine on test/*.pdf!)
        cand_dir = td / "cand"
        base_dir = td / "base"
        cand_dir.mkdir()
        base_dir.mkdir()
        for tr in truths:
            # Make real_public slightly degraded in candidate so sim-to-real gap is non-zero & verifiable
            _write_dummy_epub_from_truth(tr, cand_dir / f"{tr['book_id']}.epub", degrade=(tr["track"] == "real_public"))
            _write_dummy_epub_from_truth(tr, base_dir / f"{tr['book_id']}.epub", degrade=True)

        cand_rows = [score_book_epub_v2(tr, cand_dir / f"{tr['book_id']}.epub", None) for tr in truths]
        base_rows = [score_book_epub_v2(tr, base_dir / f"{tr['book_id']}.epub", None) for tr in truths]
        summary = summarize_evaluation("selftest-cand", 1, frozen_sha, cand_rows, base_rows, "selftest-base")
        md = render_markdown_report(summary)

        exp_synth = sum(1 for t in truths if t["track"] == "synthetic_exact")
        exp_real = sum(1 for t in truths if t["track"] == "real_public")
        assert summary["synthetic_exact"]["books"] == exp_synth
        assert summary["real_public"]["books"] == exp_real
        assert summary["combined"]["books"] == len(truths)
        assert summary["sim_to_real_gap"]["book_composite_100"] > 0.0
        assert summary["paired_vs_baseline"]["combined"]["paired_books"] == len(truths)
        assert "Sim-to-Real Gap" in md and "Paired Bootstrap 95% CI" in md

    seal_note = f"{frozen_sha_path.name} verified ({n_locked} files)" if has_unpacked else f"{frozen_sha_path.name} lockfile present ({n_locked} entries; plaintext sealed externally)"
    print(
        f"SELF-TEST PASSED: ruler={RULER_VERSION} py_sha256={python_ruler_sha256()[:16]}... "
        f"rs_sha256={(rust_ruler_sha256() or 'none')[:16]}..., "
        f"{seal_note}, "
        f"hard 2-eval/3-global lock blocked extra attempts, "
        f"synth={summary['synthetic_exact']['book_composite_100']:.2f} "
        f"real={summary['real_public']['book_composite_100']:.2f} "
        f"gap={summary['sim_to_real_gap']['book_composite_100']:+.2f} "
        f"paired_delta={summary['paired_vs_baseline']['combined']['mean_delta']:+.2f} "
        f"CI=[{summary['paired_vs_baseline']['combined']['ci_lo']:+.2f}, {summary['paired_vs_baseline']['combined']['ci_hi']:+.2f}]"
    )
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description="Guarded Sealed Corpus v2 Evaluator (max 3 global / 2 per-candidate).")
    ap.add_argument("--verify-only", action="store_true", help="Verify FROZEN_V2.1.sha256 & print log summary.")
    ap.add_argument("--self-test", action="store_true", help="Run zero-leak self-test in temp dir.")
    ap.add_argument("--test-dir", type=Path, default=TEST_DIR, help="Directory with unpacked pdfs/+truth/ (or flat test files).")
    ap.add_argument("--frozen-sha", type=Path, default=FROZEN_V2_PATH, help="Path to FROZEN_V2.1.sha256 lockfile.")
    ap.add_argument("--candidate", type=str, help="Unique candidate ID (max 2 sealed evals allowed).")
    ap.add_argument("--results", type=Path, help="Directory with candidate EPUB outputs / runs.jsonl.")
    ap.add_argument("--baseline", type=Path, help="Optional baseline eval_sealed_v2 JSON for paired CI + W-T-L.")
    ap.add_argument("--out-dir", type=Path, help="Output directory for JSON + Markdown report.")
    ap.add_argument("--no-epubcheck", action="store_true", help="Skip external Java epubcheck.jar invocation.")
    args = ap.parse_args()

    if args.self_test:
        return run_self_test(args.test_dir, args.frozen_sha)

    frozen_sha, n_locked = verify_frozen_v2(args.test_dir, args.frozen_sha)
    truth_dir = resolve_truth_dir(args.test_dir)
    truth_files = sorted(truth_dir.glob("*.truth.json"))
    truths = [json.loads(p.read_text(encoding="utf-8")) for p in truth_files]

    if args.verify_only:
        rows = read_eval_log()
        counts: dict[str, int] = {}
        for r in rows:
            cid = str(r.get("candidate_id", ""))
            counts[cid] = counts.get(cid, 0) + 1
        synth_n = sum(1 for t in truths if t.get("track") == "synthetic_exact")
        real_n = sum(1 for t in truths if t.get("track") == "real_public")
        print(f"OK: {args.frozen_sha.name} verified ({n_locked} files; sha256={frozen_sha[:16]}...).")
        print(f"    Sealed test split: {len(truths)} books (synthetic_exact={synth_n}, real_public={real_n}).")
        print(f"    Recorded sealed evaluations ({EVAL_LOG_PATH.name}): {len(rows)}/{MAX_TOTAL_EVALS} total; per_candidate={counts}")
        return 0

    if not args.candidate or not args.results:
        ap.error("--candidate and --results are required unless --verify-only or --self-test is set.")

    results_dir = args.results.resolve()
    if not results_dir.is_dir():
        raise SystemExit(f"Results directory not found: {results_dir}")

    try:
        attempt_num = reserve_candidate_slot(args.candidate, frozen_sha, str(args.results))
    except PermissionError as exc:
        print(str(exc), file=sys.stderr)
        return 2

    epubcheck_jar = None if args.no_epubcheck else find_epubcheck_jar()
    epub_map = discover_epub_map(results_dir, truths)

    book_rows: list[dict[str, Any]] = []
    for tr in truths:
        bid = tr["book_id"]
        ep_path, ec = epub_map.get(bid, (None, 1))
        if ec == 0 and ep_path and ep_path.is_file():
            book_rows.append(score_book_epub_v2(tr, ep_path, epubcheck_jar))
        else:
            book_rows.append(zero_score_for_missing(tr, exit_code=ec if ec != 0 else 1))

    baseline_rows = None
    baseline_id = None
    if args.baseline:
        bdata = json.loads(args.baseline.read_text(encoding="utf-8"))
        baseline_rows = bdata.get("books")
        baseline_id = bdata.get("candidate_id", args.baseline.stem)

    summary = summarize_evaluation(
        args.candidate, attempt_num, frozen_sha, book_rows, baseline_rows, baseline_id
    )
    md = render_markdown_report(summary)
    update_eval_log_summary(args.candidate, attempt_num, summary)

    if args.out_dir:
        args.out_dir.mkdir(parents=True, exist_ok=True)
        (args.out_dir / f"{args.candidate}_attempt{attempt_num}_scores.json").write_text(
            json.dumps(summary, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
        )
        (args.out_dir / f"{args.candidate}_attempt{attempt_num}_report.md").write_text(
            md, encoding="utf-8"
        )

    print(md)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
