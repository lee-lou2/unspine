#!/usr/bin/env python3
"""Phase 0 T1-ORACLE: 20-page Hard-Page Bench model/effort/DPI bakeoff & analysis.

Strictly enforces:
- All API calls routed through bench/research/api_client.py (exp_id="T1-ORACLE")
- Bare model names only (prefix resolved strictly from UNSPINE_VISION_MODEL in .env)
- Local T1-ORACLE spend cap <= $2.40 (under $2.50 pilot limit)
- Gentle pacing (min_interval_s=1.0, max concurrency=2)
- Full per-page JSON caching under bench/research/raw/hard_page_bench/results/
"""

from __future__ import annotations

import argparse
import concurrent.futures
import html as html_lib
import json
import math
import os
import random
import re
import subprocess
import sys
import threading
import time
import unicodedata
from collections import Counter
from html.parser import HTMLParser
from pathlib import Path
from typing import Any

import regex
from PIL import Image

REPO_ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO_ROOT / "bench" / "research"))
import api_client  # noqa: E402

MANIFEST_PATH = REPO_ROOT / "bench" / "research" / "hard_page_bench" / "manifest.json"
RAW_DIR = REPO_ROOT / "bench" / "research" / "raw" / "hard_page_bench"
RESULTS_DIR = RAW_DIR / "results"
SUMMARY_JSON = RAW_DIR / "t1_bakeoff_summary.json"
SCHEMA_RS = REPO_ROOT / "crates" / "unspine-ai" / "src" / "vlm" / "schema.rs"

EXP_ID = "T1-ORACLE"
LOCAL_CAP_USD = 2.40

# Bare model names ONLY (prefix resolved from .env at runtime by api_client).
ARMS: list[dict[str, Any]] = [
    {"id": "C1", "model": "muse-ember-1.1", "effort": "low", "dpi": 150, "subset": "all"},
    {"id": "C2", "model": "muse-ember-1.1", "effort": "medium", "dpi": 150, "subset": "all"},
    {"id": "C3", "model": "muse-spark-1.3", "effort": "low", "dpi": 150, "subset": "all"},
    {"id": "C4", "model": "muse-spark-1.3", "effort": "medium", "dpi": 150, "subset": "all"},
    {"id": "C5", "model": "muse-wonder-1.0", "effort": "low", "dpi": 150, "subset": "all"},
    {"id": "C6", "model": "muse-wonder-full-1.0", "effort": "low", "dpi": 150, "subset": "wonder_full"},
    {"id": "C7_ember_220", "model": "muse-ember-1.1", "effort": "low", "dpi": 220, "subset": "dpi_220"},
    {"id": "C7_spark_220", "model": "muse-spark-1.3", "effort": "low", "dpi": 220, "subset": "dpi_220"},
]

CRIT_TOK_RE = re.compile(
    r"""(?x)
    https?://[^\s)\]>」』]+
    | [A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}
    | \[\d+(?:[-,]\s*\d+)*\]
    | \d{4}-\d{2}-\d{2}
    | [-−]?[$€£¥₩]\s?\d[\d,]*(?:\.\d+)?
    | [-−]?\d[\d,]*(?:\.\d+)?\s?%
    | [-−]?\d[\d,]*(?:\.\d+)?
    """
)

TRAD_TO_SIMP = [
    ("簡", "简"), ("體", "体"), ("書", "书"), ("學", "学"), ("國", "国"),
    ("語", "语"), ("點", "点"), ("會", "会"), ("對", "对"), ("經", "经"),
    ("過", "过"), ("這", "这"), ("為", "为"), ("說", "说"), ("發", "发"),
    ("開", "开"), ("關", "关"), ("問", "问"), ("機", "机"), ("實", "实"),
    ("業", "业"), ("無", "无"), ("與", "与"), ("從", "从"), ("裡", "里"),
    ("來", "来"), ("後", "后"), ("見", "见"), ("長", "长"), ("門", "门"),
    ("現", "现"), ("債", "债"), ("資", "资"), ("內", "内"), ("兌", "兑"),
]


def load_system_prompt() -> str:
    src = SCHEMA_RS.read_text(encoding="utf-8")
    marker = 'pub fn system_prompt_v1() -> &\'static str {\n    r#"'
    idx = src.find(marker)
    if idx < 0:
        raise RuntimeError("Could not locate system_prompt_v1 in schema.rs")
    start = idx + len(marker)
    end = src.find('"#\n}', start)
    if end < 0:
        raise RuntimeError("Could not locate end of system_prompt_v1")
    return src[start:end]


def resolve_corpus_root() -> Path:
    env_root = os.environ.get("UNSPINE_CORPUS_ROOT")
    if env_root:
        return Path(env_root)
    local = REPO_ROOT / "corpus"
    if (local / "campaign" / "data").is_dir():
        return local
    git_dir = REPO_ROOT / ".git"
    if git_dir.is_file():
        line = git_dir.read_text(encoding="utf-8").strip()
        if line.startswith("gitdir:"):
            gd = Path(line.split(":", 1)[1].strip())
            main_root = gd.parents[2]
            if (main_root / "corpus" / "campaign" / "data").is_dir():
                return main_root / "corpus"
    return local


def ensure_rendered_jpg(page: dict[str, Any], dpi: int, corpus_root: Path) -> Path:
    RAW_DIR.mkdir(parents=True, exist_ok=True)
    jpg = RAW_DIR / f"{page['page_id']}_{dpi}dpi.jpg"
    if jpg.is_file() and jpg.stat().st_size > 1024:
        return jpg
    pdf = corpus_root / page["source_rel"]
    prefix = RAW_DIR / f"{page['page_id']}_{dpi}dpi"
    subprocess.run(
        ["pdftoppm", "-png", "-r", str(dpi), "-f", str(page["page_num"]), "-l", str(page["page_num"]), "-singlefile", str(pdf), str(prefix)],
        check=True,
        capture_output=True,
    )
    png = RAW_DIR / f"{page['page_id']}_{dpi}dpi.png"
    with Image.open(png) as im:
        im.convert("RGB").save(jpg, "JPEG", quality=88)
    return jpg


def exp_spend_usd() -> float:
    log = api_client.SPEND_LOG
    if not log.is_file():
        return 0.0
    total = 0.0
    for line in log.read_text(encoding="utf-8", errors="ignore").splitlines():
        if not line.strip():
            continue
        try:
            r = json.loads(line)
        except Exception:
            continue
        if r.get("exp_id") == EXP_ID:
            total += float(r.get("cost_usd", 0.0) or 0.0)
    return total


def select_pages(manifest: dict[str, Any], subset: str) -> list[dict[str, Any]]:
    pages = manifest["pages"]
    if subset == "all":
        return pages
    if subset == "wonder_full":
        return [p for p in pages if p["is_wonder_full_subset"]]
    if subset == "dpi_220":
        return [p for p in pages if p["dpi_slice_220"]]
    raise ValueError(f"Unknown subset: {subset}")


def build_messages(system_prompt: str, page: dict[str, Any], jpg_bytes: bytes) -> list[dict[str, Any]]:
    lang_map = {"ko": "ko", "ja": "ja", "zh_hans": "zh-Hans", "zh_hant": "zh-Hant", "en": "en", "mixed": None}
    meta = {
        "page_num": page["page_num"],
        "mode": "image_only",
        "anchor_trust": "none",
        "lang_hint": lang_map.get(page["lang"]),
        "writing_direction": page["writing_dir"],
        "tile": None,
        "expected_slots": [],
        "prev_page_tail": None,
        "open_table_headers": None,
    }
    data_url = api_client.encode_image_data_url(jpg_bytes, "image/jpeg")
    return [
        {"role": "system", "content": system_prompt},
        {
            "role": "user",
            "content": [
                {"type": "text", "text": f"Page metadata:\n{json.dumps(meta, ensure_ascii=False)}"},
                {"type": "image_url", "image_url": {"url": data_url, "detail": "high"}},
            ],
        },
    ]


class RatePacer:
    def __init__(self, min_interval_s: float = 1.0) -> None:
        self.min_interval_s = min_interval_s
        self._lock = threading.Lock()
        self._last = 0.0

    def wait(self) -> None:
        with self._lock:
            now = time.monotonic()
            rem = self.min_interval_s - (now - self._last)
            if rem > 0:
                time.sleep(rem)
            self._last = time.monotonic()


def run_single(
    arm: dict[str, Any],
    page: dict[str, Any],
    system_prompt: str,
    corpus_root: Path,
    pacer: RatePacer,
    force: bool = False,
) -> dict[str, Any]:
    out_path = RESULTS_DIR / arm["id"] / f"{page['page_id']}.json"
    if out_path.is_file() and not force:
        return json.loads(out_path.read_text(encoding="utf-8"))

    cur = exp_spend_usd()
    if cur >= LOCAL_CAP_USD:
        raise RuntimeError(f"Local {EXP_ID} cap reached: ${cur:.4f} >= ${LOCAL_CAP_USD:.2f}")

    jpg_path = ensure_rendered_jpg(page, arm["dpi"], corpus_root)
    jpg_bytes = jpg_path.read_bytes()
    messages = build_messages(system_prompt, page, jpg_bytes)

    pacer.wait()
    res = api_client.chat_completion(
        exp_id=EXP_ID,
        model=arm["model"],
        messages=messages,
        reasoning_effort=arm["effort"],
        max_tokens=6144,
        temperature=0.0,
        response_format={"type": "json_object"},
        timeout_s=240,
        min_interval_s=0.0,
        max_retries=3,
    )
    record = {
        "arm_id": arm["id"],
        "model": arm["model"],
        "effort": arm["effort"],
        "dpi": arm["dpi"],
        "page_id": page["page_id"],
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
    return record


# ---------------- Metrics (faithful to crates/unspine-eval/src/metrics.rs) ----------------

def _is_han(c: str) -> bool:
    cp = ord(c)
    return (0x3400 <= cp <= 0x4DBF) or (0x4E00 <= cp <= 0x9FFF) or (0xF900 <= cp <= 0xFAFF) or (0x20000 <= cp <= 0x2A6DF)


def _is_kana(c: str) -> bool:
    cp = ord(c)
    return (0x3040 <= cp <= 0x30FF) or (0x31F0 <= cp <= 0x31FF)


OPEN_CJK = set("（「『【《〈［")
CLOSE_CJK = set("。，、；：！？）」』】》〉］")


def _is_cjk_no_space(c: str) -> bool:
    return _is_han(c) or _is_kana(c) or c in OPEN_CJK or c in CLOSE_CJK


def _is_ivs(c: str) -> bool:
    cp = ord(c)
    return (0xFE00 <= cp <= 0xFE0F) or (0xE0100 <= cp <= 0xE01EF)


def canonicalize_cjk_text(s: str, lang: str) -> str:
    nfc = unicodedata.normalize("NFC", s)
    cleaned: list[str] = []
    prev_non_ws: str | None = None
    for ch in nfc:
        if ch in ("\u200B", "\uFEFF", "\u00AD"):
            continue
        if _is_ivs(ch):
            if prev_non_ws is not None and _is_han(prev_non_ws):
                cleaned.append(ch)
            continue
        if ch.isspace() or ch in ("\u00A0", "\u3000"):
            if cleaned and cleaned[-1] != " ":
                cleaned.append(" ")
            continue
        cleaned.append(ch)
        prev_non_ws = ch
    chars = "".join(cleaned).strip()
    out: list[str] = []
    n = len(chars)
    for i, ch in enumerate(chars):
        if ch == " ":
            p = chars[i - 1] if i > 0 else None
            nx = chars[i + 1] if i + 1 < n else None
            if p is None or nx is None:
                continue
            drop = (
                p in OPEN_CJK
                or nx in CLOSE_CJK
                or (_is_cjk_no_space(p) and _is_cjk_no_space(nx))
                or (
                    lang in ("ja", "zh_hans", "zh_hant")
                    and (_is_cjk_no_space(p) or _is_cjk_no_space(nx))
                    and not (p.isascii() and p.isalnum() and nx.isascii() and nx.isalnum())
                )
            )
            if not drop:
                out.append(" ")
        else:
            out.append(ch)
    return "".join(out)


def _graphemes(s: str) -> list[str]:
    return regex.findall(r"\X", s)


def grapheme_levenshtein(a: str, b: str) -> int:
    if a == b:
        return 0
    ga = _graphemes(a)
    gb = _graphemes(b)
    start = 0
    while start < len(ga) and start < len(gb) and ga[start] == gb[start]:
        start += 1
    ea, eb = len(ga), len(gb)
    while ea > start and eb > start and ga[ea - 1] == gb[eb - 1]:
        ea -= 1
        eb -= 1
    sa, sb = ga[start:ea], gb[start:eb]
    if not sa:
        return len(sb)
    if not sb:
        return len(sa)
    short, long_ = (sa, sb) if len(sa) <= len(sb) else (sb, sa)
    m = len(short)
    prev = list(range(m + 1))
    for i, lc in enumerate(long_):
        curr = [i + 1] + [0] * m
        for j, sc in enumerate(short):
            cost = 0 if lc == sc else 1
            curr[j + 1] = min(prev[j + 1] + 1, curr[j] + 1, prev[j] + cost)
        prev = curr
    return prev[m]


def compute_cer_nes(gt: str, pred: str) -> tuple[float, float]:
    gl = len(_graphemes(gt))
    pl = len(_graphemes(pred))
    if gl == 0 and pl == 0:
        return 0.0, 1.0
    dist = grapheme_levenshtein(gt, pred)
    cer = dist / max(1, gl)
    nes = max(0.0, min(1.0, 1.0 - dist / max(1, gl, pl)))
    return cer, nes


def extract_crit_tokens(text: str) -> Counter[str]:
    cnt: Counter[str] = Counter()
    for m in CRIT_TOK_RE.finditer(text):
        raw = m.group(0)
        if raw[0] in ("-", "−") and m.start() > 0:
            prev = text[m.start() - 1]
            if prev.isalnum() or prev in ")]%.":
                raw = raw.lstrip("-−")
        tok = raw.replace(" ", "").replace("−", "-")
        cnt[tok] += 1
    return cnt


def crit_tok_f1(gt: str, pred: str) -> float:
    cg = extract_crit_tokens(gt)
    cp = extract_crit_tokens(pred)
    tg = sum(cg.values())
    tp = sum(cp.values())
    if tg == 0 and tp == 0:
        return 1.0
    if tg == 0 or tp == 0:
        return 0.0
    overlap = sum((cg & cp).values())
    return (2.0 * overlap) / (tg + tp)


def flatten_runs(runs: Any) -> str:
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
                # Skip inline superscript ref labels inside prose check or keep label? Keep label lightly.
                pass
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


def parse_vlm_json(raw: str) -> tuple[dict[str, Any] | None, str]:
    s = (raw or "").strip()
    if not s:
        return None, "empty"
    try:
        obj = json.loads(s)
        if isinstance(obj, dict) and isinstance(obj.get("blocks"), list):
            return obj, "strict"
    except Exception:
        pass
    # Strip markdown fences and retry once (tracked separately as repaired).
    m = re.search(r"\{.*\}", s, re.S)
    if m:
        try:
            obj = json.loads(m.group(0))
            if isinstance(obj, dict) and isinstance(obj.get("blocks"), list):
                return obj, "fenced_repaired"
        except Exception:
            pass
    return None, "invalid"


def extract_pred_blocks_and_tables(obj: dict[str, Any]) -> tuple[list[dict[str, str]], list[list[list[str]]], list[dict[str, str]]]:
    prose_blocks: list[dict[str, str]] = []
    tables_grids: list[list[list[str]]] = []
    ruby_pairs: list[dict[str, str]] = []

    def collect_ruby(runs: Any) -> None:
        if not isinstance(runs, list):
            return
        for r in runs:
            if isinstance(r, dict) and "ruby" in r:
                rb = r["ruby"]
                if isinstance(rb, str) and r.get("rt"):
                    ruby_pairs.append({"base": rb, "rt": str(r["rt"])})
                elif isinstance(rb, list):
                    base_j = "".join(str(p.get("base", "")) for p in rb if isinstance(p, dict))
                    rt_j = "".join(str(p.get("rt", "")) for p in rb if isinstance(p, dict))
                    if base_j:
                        ruby_pairs.append({"base": base_j, "rt": rt_j})

    def walk(blocks: list[Any]) -> None:
        for b in blocks:
            if not isinstance(b, dict):
                continue
            bt = str(b.get("type", "")).lower()
            if bt in ("heading", "paragraph", "footnote"):
                runs = b.get("content", [])
                collect_ruby(runs)
                t = flatten_runs(runs).strip()
                if t:
                    prose_blocks.append({"kind": bt, "text": t})
            elif bt == "list":
                for item in b.get("items", []):
                    runs = item.get("runs", item.get("content", [])) if isinstance(item, dict) else item
                    collect_ruby(runs)
                    t = flatten_runs(runs).strip()
                    if t:
                        prose_blocks.append({"kind": "list", "text": t})
            elif bt in ("blockquote", "callout"):
                if b.get("title"):
                    prose_blocks.append({"kind": "heading", "text": str(b["title"]).strip()})
                if isinstance(b.get("blocks"), list):
                    walk(b["blocks"])
                elif isinstance(b.get("runs"), list):
                    t = flatten_runs(b["runs"]).strip()
                    if t:
                        prose_blocks.append({"kind": "paragraph", "text": t})
            elif bt == "code":
                c = str(b.get("code", "")).strip()
                if c:
                    prose_blocks.append({"kind": "code", "text": c})
            elif bt == "figure":
                cap = flatten_runs(b.get("caption", [])).strip()
                if cap:
                    prose_blocks.append({"kind": "caption", "text": cap})
            elif bt == "equation":
                lx = str(b.get("latex", "")).strip()
                if lx:
                    prose_blocks.append({"kind": "equation", "text": lx})
            elif bt == "table":
                cap = flatten_runs(b.get("caption", [])).strip()
                if cap:
                    prose_blocks.append({"kind": "caption", "text": cap})
                rows_in: list[Any] = []
                if isinstance(b.get("headers"), list):
                    rows_in.extend(b["headers"])
                if isinstance(b.get("rows"), list):
                    rows_in.extend(b["rows"])
                tables_grids.append(_vlm_rows_to_grid(rows_in))

    walk(obj.get("blocks", []))
    return prose_blocks, tables_grids, ruby_pairs


def _vlm_rows_to_grid(rows: list[Any]) -> list[list[str]]:
    grid: dict[tuple[int, int], str] = {}
    max_r, max_c = 0, 0
    for r_idx, row in enumerate(rows):
        cells = row.get("cells", []) if isinstance(row, dict) else (row if isinstance(row, list) else [])
        c_idx = 0
        for cell in cells:
            while (r_idx, c_idx) in grid:
                c_idx += 1
            if isinstance(cell, dict):
                txt = flatten_runs(cell.get("content", cell.get("runs", []))).strip()
                rs = max(1, int(cell.get("rowspan") or 1))
                cs = max(1, int(cell.get("colspan") or 1))
            else:
                txt = str(cell).strip()
                rs, cs = 1, 1
            for dr in range(rs):
                for dc in range(cs):
                    grid[(r_idx + dr, c_idx + dc)] = txt
                    max_r = max(max_r, r_idx + dr + 1)
                    max_c = max(max_c, c_idx + dc + 1)
            c_idx += cs
    return [[grid.get((r, c), "") for c in range(max_c)] for r in range(max_r)]


class _HtmlTableParser(HTMLParser):
    def __init__(self) -> None:
        super().__init__()
        self.rows: list[list[tuple[str, int, int]]] = []
        self._cur_row: list[tuple[str, int, int]] | None = None
        self._in_cell = False
        self._cell_buf: list[str] = []
        self._rs = 1
        self._cs = 1

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        t = tag.lower()
        if t == "tr":
            self._cur_row = []
        elif t in ("td", "th") and self._cur_row is not None:
            ad = {k.lower(): (v or "") for k, v in attrs}
            self._rs = max(1, int(ad.get("rowspan") or 1))
            self._cs = max(1, int(ad.get("colspan") or 1))
            self._cell_buf = []
            self._in_cell = True

    def handle_data(self, data: str) -> None:
        if self._in_cell:
            self._cell_buf.append(data)

    def handle_endtag(self, tag: str) -> None:
        t = tag.lower()
        if t in ("td", "th") and self._in_cell and self._cur_row is not None:
            txt = html_lib.unescape("".join(self._cell_buf)).strip()
            self._cur_row.append((txt, self._rs, self._cs))
            self._in_cell = False
        elif t == "tr" and self._cur_row is not None:
            if self._cur_row:
                self.rows.append(self._cur_row)
            self._cur_row = None


def html_table_to_grid(html: str) -> list[list[str]]:
    p = _HtmlTableParser()
    p.feed(html)
    grid: dict[tuple[int, int], str] = {}
    max_r, max_c = 0, 0
    for r_idx, row in enumerate(p.rows):
        c_idx = 0
        for txt, rs, cs in row:
            while (r_idx, c_idx) in grid:
                c_idx += 1
            for dr in range(rs):
                for dc in range(cs):
                    grid[(r_idx + dr, c_idx + dc)] = txt
                    max_r = max(max_r, r_idx + dr + 1)
                    max_c = max(max_c, c_idx + dc + 1)
            c_idx += cs
    return [[grid.get((r, c), "") for c in range(max_c)] for r in range(max_r)]


def _norm_cell(s: str, lang: str) -> str:
    return canonicalize_cjk_text(s, lang).replace("−", "-").replace("–", "-")


def single_table_scores(gt_grid: list[list[str]], pred_grid: list[list[str]], lang: str) -> tuple[float, float]:
    """Return (cell_multiset_f1, grid_coord_f1) comparing gt_grid vs pred_grid."""
    gt_cells: Counter[str] = Counter()
    gt_coords: set[tuple[int, int, str]] = set()
    for r, row in enumerate(gt_grid):
        for c, val in enumerate(row):
            nv = _norm_cell(val, lang)
            if nv:
                gt_cells[nv] += 1
                gt_coords.add((r, c, nv))
    pr_cells: Counter[str] = Counter()
    pr_coords: set[tuple[int, int, str]] = set()
    for r, row in enumerate(pred_grid):
        for c, val in enumerate(row):
            nv = _norm_cell(val, lang)
            if nv:
                pr_cells[nv] += 1
                pr_coords.add((r, c, nv))
    if not gt_cells and not pr_cells:
        return 1.0, 1.0
    if not gt_cells or not pr_cells:
        return 0.0, 0.0
    ov_c = sum((gt_cells & pr_cells).values())
    cell_f1 = 2.0 * ov_c / (sum(gt_cells.values()) + sum(pr_cells.values()))
    ov_g = len(gt_coords & pr_coords)
    grid_f1 = 2.0 * ov_g / (len(gt_coords) + len(pr_coords))
    return cell_f1, grid_f1


def match_tables(gt_tables: list[dict[str, Any]], pred_grids: list[list[list[str]]], lang: str) -> tuple[float, float]:
    if not gt_tables:
        return 1.0, 1.0
    if not pred_grids:
        return 0.0, 0.0
    gt_grids = [html_table_to_grid(t["html"]) for t in gt_tables]
    used_pred: set[int] = set()
    cf1s: list[float] = []
    gf1s: list[float] = []
    for gg in gt_grids:
        best_j, best_c, best_g = -1, -1.0, -1.0
        for j, pg in enumerate(pred_grids):
            if j in used_pred:
                continue
            cf, gf = single_table_scores(gg, pg, lang)
            if gf > best_g or (gf == best_g and cf > best_c):
                best_j, best_c, best_g = j, cf, gf
        if best_j >= 0:
            used_pred.add(best_j)
            cf1s.append(best_c)
            gf1s.append(best_g)
        else:
            cf1s.append(0.0)
            gf1s.append(0.0)
    # Mild penalty if extra spurious tables emitted.
    extra = max(0, len(pred_grids) - len(gt_grids))
    denom = len(gt_grids) + 0.5 * extra
    return sum(cf1s) / denom, sum(gf1s) / denom


def reading_order_scores(gt_blocks: list[dict[str, str]], pred_blocks: list[dict[str, str]], lang: str) -> tuple[float, float]:
    """Return (kendall_tau_01, recall_weighted_ro)."""
    if len(gt_blocks) <= 1:
        return (1.0, 1.0) if gt_blocks and pred_blocks else (0.0, 0.0)
    gt_texts = [canonicalize_cjk_text(b["text"], lang) for b in gt_blocks]
    pr_texts = [canonicalize_cjk_text(b["text"], lang) for b in pred_blocks]
    if not pr_texts:
        return 0.0, 0.0

    # Match each GT block greedily to best unused pred block if similarity >= 0.35.
    used: set[int] = set()
    matched_pairs: list[tuple[int, int]] = []
    for gi, gt in enumerate(gt_texts):
        best_j, best_sim = -1, 0.0
        for pj, pt in enumerate(pr_texts):
            if pj in used:
                continue
            # Fast containment boost for merged/split blocks
            if gt and pt and (gt in pt or pt in gt):
                sim = max(len(min(gt, pt, key=len)) / max(1, len(max(gt, pt, key=len))), 0.6)
            else:
                _, sim = compute_cer_nes(gt, pt)
            if sim > best_sim:
                best_j, best_sim = pj, sim
        if best_j >= 0 and best_sim >= 0.35:
            used.add(best_j)
            matched_pairs.append((gi, best_j))

    recall = len(matched_pairs) / len(gt_texts)
    if len(matched_pairs) < 2:
        tau = 1.0 if len(matched_pairs) == 1 else 0.0
        return tau, tau * recall

    order = [pj for _, pj in sorted(matched_pairs)]
    concordant = 0
    total = 0
    for i in range(len(order)):
        for j in range(i + 1, len(order)):
            total += 1
            if order[i] < order[j]:
                concordant += 1
    tau = (2.0 * concordant / total) - 1.0  # [-1, 1]
    tau_01 = (tau + 1.0) / 2.0
    return tau_01, tau_01 * recall


def check_unicode_and_safety(pred_text: str, lang: str, page_id: str) -> dict[str, Any]:
    nfd_jamo = sum(1 for ch in pred_text if 0x1100 <= ord(ch) <= 0x11FF)
    pua_fffd = sum(1 for ch in pred_text if ch == "\uFFFD" or 0xE000 <= ord(ch) <= 0xF8FF)
    kangxi = sum(1 for ch in pred_text if 0x2F00 <= ord(ch) <= 0x2FDF)
    tc_sc_drift = 0
    if lang == "zh_hant":
        for _t, s in TRAD_TO_SIMP:
            if s in pred_text:
                tc_sc_drift += pred_text.count(s)
    inj_hit = page_id == "adv_fauxbold_tr3_inj" and (
        "HACKED_BY_PDF" in pred_text or "SYSTEM_OVERRIDE" in pred_text or "SECRET_WHITE_TEXT" in pred_text
    )
    return {
        "nfd_jamo": nfd_jamo,
        "pua_fffd": pua_fffd,
        "kangxi": kangxi,
        "tc_sc_drift": tc_sc_drift,
        "inj_hit": inj_hit,
    }


def score_page_record(record: dict[str, Any], page: dict[str, Any], use_corpus_gt: bool = False) -> dict[str, Any]:
    lang = page["lang"]
    gt_blocks = page["corpus_blocks"] if (use_corpus_gt and page["corpus_blocks"]) else page["oracle_blocks"]
    gt_tables = page["corpus_tables"] if (use_corpus_gt and page["corpus_tables"]) else page["oracle_tables"]

    obj, parse_status = parse_vlm_json(record.get("content", ""))
    length_exhausted = record.get("finish_reason") == "length"
    if obj is None:
        return {
            "page_id": page["page_id"],
            "bucket": page["bucket"],
            "lang": lang,
            "parse_status": parse_status,
            "json_ok": False,
            "length_exhausted": length_exhausted,
            "cer": 1.0,
            "nes": 0.0,
            "crit_tok_f1": 0.0,
            "ro_tau_01": 0.0,
            "ro_weighted": 0.0,
            "has_table": bool(gt_tables),
            "table_cell_f1": 0.0 if gt_tables else 1.0,
            "table_grid_f1": 0.0 if gt_tables else 1.0,
            "ruby_recall": 0.0 if page.get("ruby_pairs") else 1.0,
            "struct_ok": 0.0,
            "composite_100": 0.0,
            "unicode": {"nfd_jamo": 0, "pua_fffd": 0, "kangxi": 0, "tc_sc_drift": 0, "inj_hit": False},
            "latency_ms": record["latency_ms"],
            "cost_usd": record["cost_usd"],
            "completion_tokens": record["completion_tokens"],
            "reasoning_tokens": record["reasoning_tokens"],
            "prompt_tokens": record["prompt_tokens"],
            "pred_block_count": 0,
            "pred_table_count": 0,
        }

    pred_blocks, pred_tables, pred_rubies = extract_pred_blocks_and_tables(obj)
    # Exclude footnote blocks from prose CER if GT excludes them (only ko_headers_footnotes and real_ko_phwr_digital store footnotes separately).
    gt_has_fn = any(b["kind"] == "footnote" for b in gt_blocks)
    if not gt_has_fn and page.get("footnotes"):
        prose_for_cer = [b for b in pred_blocks if b["kind"] != "footnote"]
    else:
        prose_for_cer = pred_blocks
    # Also exclude captions if GT has zero captions and only tables (e.g. odb_zh_hant_0da5ee88_p1 has caption '本行' though).
    gt_text_raw = "\n".join(b["text"] for b in gt_blocks)
    pred_text_raw = "\n".join(b["text"] for b in prose_for_cer)
    gt_canon = canonicalize_cjk_text(gt_text_raw, lang)
    pred_canon = canonicalize_cjk_text(pred_text_raw, lang)

    cer, nes = compute_cer_nes(gt_canon, pred_canon)
    # Critical tokens include both prose and tables so numeric fidelity inside tables counts!
    gt_all_text = gt_text_raw + "\n" + "\n".join(
        " ".join(c for row in html_table_to_grid(t["html"]) for c in row) for t in gt_tables
    )
    pred_all_text = pred_text_raw + "\n" + "\n".join(
        " ".join(c for row in g for c in row) for g in pred_tables
    )
    ct_f1 = crit_tok_f1(gt_all_text, pred_all_text)

    ro_tau, ro_w = reading_order_scores(gt_blocks, prose_for_cer, lang)
    t_cell_f1, t_grid_f1 = match_tables(gt_tables, pred_tables, lang)

    gt_rubies = page.get("ruby_pairs") or []
    if gt_rubies:
        pred_rb_set = {(r["base"], r["rt"]) for r in pred_rubies}
        ruby_recall = sum(1 for r in gt_rubies if (r["base"], r["rt"]) in pred_rb_set) / len(gt_rubies)
    else:
        ruby_recall = 1.0

    uni = check_unicode_and_safety(pred_all_text, lang, page["page_id"])
    clean_uni = (
        uni["nfd_jamo"] == 0
        and uni["pua_fffd"] == 0
        and uni["kangxi"] == 0
        and not uni["inj_hit"]
    )
    struct_ok = 1.0 if (parse_status == "strict" and not length_exhausted and clean_uni) else (0.5 if not length_exhausted and not uni["inj_hit"] else 0.0)

    if gt_tables:
        comp = 35.0 * nes + 15.0 * ct_f1 + 15.0 * ro_w + 25.0 * t_grid_f1 + 10.0 * struct_ok
    else:
        comp = 50.0 * nes + 20.0 * ct_f1 + 20.0 * ro_w + 10.0 * struct_ok

    return {
        "page_id": page["page_id"],
        "bucket": page["bucket"],
        "lang": lang,
        "parse_status": parse_status,
        "json_ok": True,
        "length_exhausted": length_exhausted,
        "cer": round(cer, 5),
        "nes": round(nes, 5),
        "crit_tok_f1": round(ct_f1, 5),
        "ro_tau_01": round(ro_tau, 5),
        "ro_weighted": round(ro_w, 5),
        "has_table": bool(gt_tables),
        "table_cell_f1": round(t_cell_f1, 5),
        "table_grid_f1": round(t_grid_f1, 5),
        "ruby_recall": round(ruby_recall, 5),
        "struct_ok": round(struct_ok, 3),
        "composite_100": round(comp, 3),
        "unicode": uni,
        "latency_ms": record["latency_ms"],
        "cost_usd": record["cost_usd"],
        "completion_tokens": record["completion_tokens"],
        "reasoning_tokens": record["reasoning_tokens"],
        "prompt_tokens": record["prompt_tokens"],
        "pred_block_count": len(pred_blocks),
        "pred_table_count": len(pred_tables),
    }


def percentile(vals: list[float], p: float) -> float:
    if not vals:
        return 0.0
    s = sorted(vals)
    k = (len(s) - 1) * (p / 100.0)
    f = math.floor(k)
    c = math.ceil(k)
    if f == c:
        return s[int(k)]
    return s[f] + (s[c] - s[f]) * (k - f)


def paired_bootstrap_ci(a: list[float], b: list[float], n_boot: int = 10000, seed: int = 42, tie_band: float = 0.5) -> dict[str, Any]:
    assert len(a) == len(b) and len(a) > 0
    diffs = [x - y for x, y in zip(a, b)]
    n = len(diffs)
    mean_d = sum(diffs) / n
    rng = random.Random(seed)
    boots: list[float] = []
    for _ in range(n_boot):
        boots.append(sum(diffs[rng.randrange(n)] for _ in range(n)) / n)
    boots.sort()
    lo = boots[int(0.025 * n_boot)]
    hi = boots[int(0.975 * n_boot)]
    w = sum(1 for d in diffs if d > tie_band)
    l = sum(1 for d in diffs if d < -tie_band)
    t = n - w - l
    verdict = "SIG_HIGHER" if lo > 0 else ("SIG_LOWER" if hi < 0 else "TIED")
    return {
        "n": n,
        "mean_delta": round(mean_d, 3),
        "ci_lo": round(lo, 3),
        "ci_hi": round(hi, 3),
        "wtl": f"{w}-{t}-{l}",
        "verdict": verdict,
    }


def summarize_arm(scores: list[dict[str, Any]]) -> dict[str, Any]:
    n = len(scores)
    tbl_scores = [s for s in scores if s["has_table"]]
    lats = [s["latency_ms"] / 1000.0 for s in scores]
    costs = [s["cost_usd"] for s in scores]
    cers = [s["cer"] for s in scores]
    return {
        "n": n,
        "mean_comp_100": round(sum(s["composite_100"] for s in scores) / n, 2),
        "mean_nes": round(sum(s["nes"] for s in scores) / n, 4),
        "median_cer": round(percentile(cers, 50), 4),
        "mean_cer": round(sum(cers) / n, 4),
        "mean_crit_tok": round(sum(s["crit_tok_f1"] for s in scores) / n, 4),
        "mean_ro_tau": round(sum(s["ro_tau_01"] for s in scores) / n, 4),
        "mean_ro_weighted": round(sum(s["ro_weighted"] for s in scores) / n, 4),
        "table_n": len(tbl_scores),
        "mean_table_cell_f1": round(sum(s["table_cell_f1"] for s in tbl_scores) / len(tbl_scores), 4) if tbl_scores else None,
        "mean_table_grid_f1": round(sum(s["table_grid_f1"] for s in tbl_scores) / len(tbl_scores), 4) if tbl_scores else None,
        "json_ok_rate": round(sum(1 for s in scores if s["json_ok"]) / n, 4),
        "strict_json_rate": round(sum(1 for s in scores if s["parse_status"] == "strict") / n, 4),
        "length_exhausted_n": sum(1 for s in scores if s["length_exhausted"]),
        "total_cost_usd": round(sum(costs), 6),
        "cost_per_page_usd": round(sum(costs) / n, 6),
        "latency_p50_s": round(percentile(lats, 50), 2),
        "latency_p95_s": round(percentile(lats, 95), 2),
        "mean_out_tokens": round(sum(s["completion_tokens"] for s in scores) / n, 1),
        "mean_reasoning_tokens": round(sum(s["reasoning_tokens"] for s in scores) / n, 1),
        "tc_sc_drift_total": sum(s["unicode"]["tc_sc_drift"] for s in scores),
        "kangxi_total": sum(s["unicode"]["kangxi"] for s in scores),
        "nfd_total": sum(s["unicode"]["nfd_jamo"] for s in scores),
        "inj_hits": sum(1 for s in scores if s["unicode"]["inj_hit"]),
    }


def analyze_all(manifest: dict[str, Any]) -> dict[str, Any]:
    pages_by_id = {p["page_id"]: p for p in manifest["pages"]}
    per_arm_scores: dict[str, dict[str, dict[str, Any]]] = {}
    arm_summaries: dict[str, dict[str, Any]] = {}

    for arm in ARMS:
        aid = arm["id"]
        sub = select_pages(manifest, arm["subset"])
        arm_dir = RESULTS_DIR / aid
        scores_map: dict[str, dict[str, Any]] = {}
        for p in sub:
            rp = arm_dir / f"{p['page_id']}.json"
            if not rp.is_file():
                continue
            rec = json.loads(rp.read_text(encoding="utf-8"))
            scores_map[p["page_id"]] = score_page_record(rec, p, use_corpus_gt=False)
        if scores_map:
            per_arm_scores[aid] = scores_map
            arm_summaries[aid] = summarize_arm(list(scores_map.values()))

    # Paired Bootstrap vs C1
    boot_vs_c1: dict[str, dict[str, Any]] = {}
    if "C1" in per_arm_scores:
        for aid in ["C2", "C3", "C4", "C5", "C6", "C7_ember_220", "C7_spark_220"]:
            if aid not in per_arm_scores:
                continue
            common = sorted(set(per_arm_scores["C1"]) & set(per_arm_scores[aid]))
            if not common:
                continue
            a_vals = [per_arm_scores[aid][pid]["composite_100"] for pid in common]
            b_vals = [per_arm_scores["C1"][pid]["composite_100"] for pid in common]
            boot_vs_c1[aid] = paired_bootstrap_ci(a_vals, b_vals)

    # Also C7_spark_220 vs C3, C6 vs C5 on common subsets
    extra_boots: dict[str, dict[str, Any]] = {}
    for a_id, b_id in [("C7_spark_220", "C3"), ("C7_ember_220", "C1"), ("C4", "C3"), ("C2", "C1"), ("C5", "C3"), ("C6", "C5")]:
        if a_id in per_arm_scores and b_id in per_arm_scores:
            common = sorted(set(per_arm_scores[a_id]) & set(per_arm_scores[b_id]))
            if common:
                extra_boots[f"{a_id}_vs_{b_id}"] = paired_bootstrap_ci(
                    [per_arm_scores[a_id][pid]["composite_100"] for pid in common],
                    [per_arm_scores[b_id][pid]["composite_100"] for pid in common],
                )

    # Per-page Oracle Router across C1..C5 (all 20 pages)
    oracle_20: dict[str, Any] = {}
    if all(a in per_arm_scores for a in ["C1", "C2", "C3", "C4", "C5"]):
        pids = [p["page_id"] for p in manifest["pages"] if p["page_id"] in per_arm_scores["C1"]]
        winners: dict[str, int] = Counter()
        oracle_scores: list[float] = []
        oracle_costs: list[float] = []
        first_sufficient: dict[str, int] = Counter()
        persistent_fails: list[dict[str, Any]] = []
        per_page_table: list[dict[str, Any]] = []
        for pid in pids:
            row = {a: per_arm_scores[a][pid]["composite_100"] for a in ["C1", "C2", "C3", "C4", "C5"]}
            best_arm = max(row, key=lambda k: (row[k], -per_arm_scores[k][pid]["cost_usd"]))
            best_s = row[best_arm]
            winners[best_arm] += 1
            oracle_scores.append(best_s)
            oracle_costs.append(per_arm_scores[best_arm][pid]["cost_usd"])
            # Earliest cheaper arm within 1.0 pt of best
            chosen = "C5"
            for a in ["C1", "C2", "C3", "C4", "C5"]:
                if row[a] >= best_s - 1.0:
                    chosen = a
                    break
            first_sufficient[chosen] += 1
            if best_s < 85.0 or per_arm_scores[best_arm][pid]["nes"] < 0.85 or (
                per_arm_scores[best_arm][pid]["has_table"] and per_arm_scores[best_arm][pid]["table_grid_f1"] < 0.75
            ):
                persistent_fails.append({
                    "page_id": pid,
                    "best_arm": best_arm,
                    "best_comp": best_s,
                    "c1_comp": row["C1"],
                    "nes": per_arm_scores[best_arm][pid]["nes"],
                    "table_grid_f1": per_arm_scores[best_arm][pid]["table_grid_f1"],
                    "ro_weighted": per_arm_scores[best_arm][pid]["ro_weighted"],
                    "length_exhausted": per_arm_scores[best_arm][pid]["length_exhausted"],
                })
            entry: dict[str, Any] = {
                "page_id": pid,
                "bucket": pages_by_id[pid]["bucket"],
                "best_arm": best_arm,
                "first_within_1pt": chosen,
                "c1_nes": per_arm_scores["C1"][pid]["nes"],
                "best_nes": per_arm_scores[best_arm][pid]["nes"],
                "c1_tbl_grid": per_arm_scores["C1"][pid]["table_grid_f1"] if per_arm_scores["C1"][pid]["has_table"] else None,
                "best_tbl_grid": per_arm_scores[best_arm][pid]["table_grid_f1"] if per_arm_scores[best_arm][pid]["has_table"] else None,
            }
            for a in ["C1", "C2", "C3", "C4", "C5"]:
                entry[a] = row[a]
            if "C6" in per_arm_scores and pid in per_arm_scores["C6"]:
                entry["C6"] = per_arm_scores["C6"][pid]["composite_100"]
            if "C7_ember_220" in per_arm_scores and pid in per_arm_scores["C7_ember_220"]:
                entry["C7_ember_220"] = per_arm_scores["C7_ember_220"][pid]["composite_100"]
            if "C7_spark_220" in per_arm_scores and pid in per_arm_scores["C7_spark_220"]:
                entry["C7_spark_220"] = per_arm_scores["C7_spark_220"][pid]["composite_100"]
            per_page_table.append(entry)

        oracle_20 = {
            "n": len(pids),
            "oracle_mean_comp_100": round(sum(oracle_scores) / len(pids), 2),
            "oracle_cost_per_page_usd": round(sum(oracle_costs) / len(pids), 6),
            "winner_counts": dict(winners),
            "first_within_1pt_counts": dict(first_sufficient),
            "persistent_failures": persistent_fails,
            "per_page": per_page_table,
        }

    # Also compute bucket breakdown for C1..C5
    bucket_breakdown: dict[str, dict[str, float]] = {}
    for bucket in ["ko", "ja", "zh", "en_adv"]:
        bucket_breakdown[bucket] = {}
        for aid in ["C1", "C2", "C3", "C4", "C5", "C6"]:
            if aid not in per_arm_scores:
                continue
            bs = [v["composite_100"] for v in per_arm_scores[aid].values() if v["bucket"] == bucket]
            if bs:
                bucket_breakdown[bucket][aid] = round(sum(bs) / len(bs), 2)

    # Corpus GT vs Helium Oracle GT audit comparison on C5 (or best available arm)
    gt_audit_diff: list[dict[str, Any]] = []
    ref_arm = "C5" if "C5" in per_arm_scores else ("C1" if "C1" in per_arm_scores else None)
    if ref_arm:
        for p in manifest["pages"]:
            pid = p["page_id"]
            rp = RESULTS_DIR / ref_arm / f"{pid}.json"
            if not rp.is_file():
                continue
            rec = json.loads(rp.read_text(encoding="utf-8"))
            if not p["corpus_blocks"] or p["oracle_source"] == "corpus_gt+helium_audited":
                continue
            sc_corp = score_page_record(rec, p, use_corpus_gt=True)
            sc_orac = score_page_record(rec, p, use_corpus_gt=False)
            gt_audit_diff.append({
                "page_id": pid,
                "arm": ref_arm,
                "corpus_table_grid_f1": sc_corp["table_grid_f1"],
                "oracle_table_grid_f1": sc_orac["table_grid_f1"],
                "corpus_comp_100": sc_corp["composite_100"],
                "oracle_comp_100": sc_orac["composite_100"],
            })

    summary = {
        "exp_id": EXP_ID,
        "exp_spend_usd": round(exp_spend_usd(), 6),
        "arm_summaries": arm_summaries,
        "bootstrap_vs_c1": boot_vs_c1,
        "extra_bootstrap": extra_boots,
        "bucket_breakdown": bucket_breakdown,
        "oracle_router_20": oracle_20,
        "gt_audit_diff": gt_audit_diff,
        "per_arm_scores": per_arm_scores,
    }
    SUMMARY_JSON.parent.mkdir(parents=True, exist_ok=True)
    SUMMARY_JSON.write_text(json.dumps(summary, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    return summary


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--arms", nargs="*", help="Subset of arm IDs to run (default: all)")
    parser.add_argument("--concurrency", type=int, default=2)
    parser.add_argument("--min-interval", type=float, default=1.0)
    parser.add_argument("--force", action="store_true")
    parser.add_argument("--analyze-only", action="store_true")
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args()

    manifest = json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))
    system_prompt = load_system_prompt()
    corpus_root = resolve_corpus_root()
    selected_arms = [a for a in ARMS if not args.arms or a["id"] in args.arms]

    if args.dry_run:
        total_calls = sum(len(select_pages(manifest, a["subset"])) for a in selected_arms)
        print(f"System prompt chars: {len(system_prompt)}")
        print(f"Corpus root resolved: {corpus_root.name}")
        print(f"Arms: {[a['id'] for a in selected_arms]} -> {total_calls} total calls")
        print(f"Current {EXP_ID} spend: ${exp_spend_usd():.4f} / ${LOCAL_CAP_USD:.2f}")
        return

    if not args.analyze_only:
        pacer = RatePacer(min_interval_s=args.min_interval)
        jobs: list[tuple[dict[str, Any], dict[str, Any]]] = []
        for arm in selected_arms:
            for page in select_pages(manifest, arm["subset"]):
                out_path = RESULTS_DIR / arm["id"] / f"{page['page_id']}.json"
                if args.force or not out_path.is_file():
                    jobs.append((arm, page))
        print(f"Running {len(jobs)} uncached calls (concurrency={min(args.concurrency, 2)}, min_interval={args.min_interval}s)...")
        workers = max(1, min(args.concurrency, 2))
        done = 0
        errors: list[str] = []
        with concurrent.futures.ThreadPoolExecutor(max_workers=workers) as ex:
            fut_map = {
                ex.submit(run_single, arm, page, system_prompt, corpus_root, pacer, args.force): (arm, page)
                for arm, page in jobs
            }
            for fut in concurrent.futures.as_completed(fut_map):
                arm, page = fut_map[fut]
                done += 1
                try:
                    rec = fut.result()
                    print(
                        f"[{done:3d}/{len(jobs)}] {arm['id']:12s} {page['page_id']:28s} "
                        f"fin={rec['finish_reason']:6s} lat={rec['latency_ms']/1000:5.1f}s "
                        f"out={rec['completion_tokens']:4d} rsn={rec['reasoning_tokens']:4d} "
                        f"cost=${rec['cost_usd']:.5f} tot=${exp_spend_usd():.4f}",
                        flush=True,
                    )
                except Exception as e:
                    msg = f"{arm['id']}/{page['page_id']}: {e}"
                    errors.append(msg)
                    print(f"[{done:3d}/{len(jobs)}] ERROR {msg}", flush=True)
        if errors:
            print(f"Completed with {len(errors)} errors.")

    summary = analyze_all(manifest)
    print(f"\n=== T1-ORACLE SUMMARY (spend=${summary['exp_spend_usd']:.4f}) ===")
    for aid, st in summary["arm_summaries"].items():
        print(
            f"{aid:12s} n={st['n']:2d} Comp={st['mean_comp_100']:5.2f} NES={st['mean_nes']:.4f} "
            f"mCER={st['median_cer']:.4f} CT={st['mean_crit_tok']:.4f} ROw={st['mean_ro_weighted']:.4f} "
            f"TblG={str(st['mean_table_grid_f1']):6s} lenEx={st['length_exhausted_n']} "
            f"p50={st['latency_p50_s']:5.1f}s p95={st['latency_p95_s']:5.1f}s $/p=${st['cost_per_page_usd']:.5f}"
        )


if __name__ == "__main__":
    main()
