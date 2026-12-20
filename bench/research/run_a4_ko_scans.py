#!/usr/bin/env python3
"""Phase 1 A4-KO-REAL-SCANS: Authentic 0-char Korean scan matrix (3 models x 3 DPIs).

Tests whether aged/degraded authentic 0-char Korean scans behave differently from
clean modern print across:
- Models: muse-ember-1.1, muse-spark-1.3, muse-wonder-1.0 (bare names ONLY)
- DPIs: 150, 200, 300
- Effort: low, max_tokens: 16384, temperature: 0.0, response_format: json_object
- Total: 9 conditions x 6 pages = 54 sequential calls (concurrency=1, 0.5s pacing)

Strictly enforces:
- Vision model prefix resolved dynamically from UNSPINE_VISION_MODEL env (via api_client)
- All API calls routed through bench/research/api_client.py (logged to bench/spend.jsonl)
- Hard local spend cap <= $0.78 (strictly under $0.80 USD cap)
- Never touches corpus/v2/test/
- Raw JSON responses and rendered PNG/JPEG images stored under gitignored bench/research/raw/a4_ko_scans/
- Stack-aware extra-`}` JSON repair reported separately from raw strict JSON validity
"""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
import time
from collections import Counter
from pathlib import Path
from typing import Any

from PIL import Image

REPO_ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO_ROOT / "bench" / "research"))
import api_client  # noqa: E402
import run_t1_bakeoff as tb  # noqa: E402

MANIFEST_PATH = REPO_ROOT / "bench" / "research" / "hard_page_bench" / "ko_real_scans_manifest.json"
RAW_DIR = REPO_ROOT / "bench" / "research" / "raw" / "a4_ko_scans"
IMAGES_DIR = RAW_DIR / "images"
JPEG_DIR = RAW_DIR / "jpegs"
RESULTS_DIR = RAW_DIR / "results"
SUMMARY_JSON = RAW_DIR / "a4_ko_scans_summary.json"

EXP_ID = "P1-A4-KO-REAL-SCANS-DPI"
MAX_TOKENS = 16384
EFFORT = "low"
TEMPERATURE = 0.0
MIN_INTERVAL_S = 0.5
LOCAL_CAP_USD = 0.75
HARD_CAP_USD = 0.80
JPEG_QUALITY = 88

MODELS: list[str] = [
    "muse-ember-1.1",
    "muse-spark-1.3",
    "muse-wonder-1.0",
]
DPIS: list[int] = [150, 200, 300]

CONDITIONS: list[dict[str, Any]] = [
    {
        "id": f"{model.replace('muse-', '').replace('.', '_')}_{dpi}dpi",
        "model": model,
        "effort": EFFORT,
        "dpi": dpi,
    }
    for model in MODELS
    for dpi in DPIS
]

BASELINE_COND_ID = "ember-1_1_150dpi"


def get_configured_prefix() -> str:
    """Read UNSPINE_VISION_MODEL prefix dynamically from environment / .env."""
    env = api_client._load_dotenv()  # noqa: SLF001
    configured = env.get("UNSPINE_VISION_MODEL", "").strip()
    if not configured:
        raise RuntimeError("Missing required UNSPINE_VISION_MODEL environment variable")
    return configured.split("/", 1)[0] if "/" in configured else ""


def resolve_prefixed_model(bare_model: str, prefix: str) -> str:
    if "/" in bare_model:
        raise ValueError("Conditions must use bare model names only")
    candidate = f"{prefix}/{bare_model}" if prefix else bare_model
    return api_client.resolve_vision_model(candidate)


def ensure_rendered_images(page: dict[str, Any], dpi: int, corpus_root: Path) -> tuple[Path, Path]:
    """Render page to lossless PNG (for visual audit) and JPEG q=88 (matching unspine-ai transport)."""
    IMAGES_DIR.mkdir(parents=True, exist_ok=True)
    JPEG_DIR.mkdir(parents=True, exist_ok=True)

    pdf = corpus_root / page["source_rel"]
    if "v2/test" in page["source_rel"]:
        raise RuntimeError(f"Refusing sealed corpus page: {page['source_rel']}")
    if not pdf.is_file():
        raise FileNotFoundError(f"Missing source PDF: {pdf.name}")

    prefix_path = IMAGES_DIR / f"{page['page_id']}_{dpi}dpi"
    png_path = Path(f"{prefix_path}.png")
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
                str(prefix_path),
            ],
            check=True,
            capture_output=True,
        )

    jpg_path = JPEG_DIR / f"{page['page_id']}_{dpi}dpi.jpg"
    if not jpg_path.is_file() or jpg_path.stat().st_size < 1024:
        with Image.open(png_path) as im:
            im.convert("RGB").save(jpg_path, "JPEG", quality=JPEG_QUALITY)

    return png_path, jpg_path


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


# ---------------- Stack-aware extra-`}` JSON repair ----------------

_NEXT_KV_RE = re.compile(r'^\s*,\s*"(?:\\.|[^"\\])*"\s*:')


def _strip_mismatched_closers(s: str) -> tuple[str, int]:
    """Stack-aware pass: drop spurious '}' / ']' outside JSON strings.

    Handles both:
    1) Structural mismatch: '}' when stack top is '[' or empty (or ']' when '{' or empty).
    2) Premature object close: '}' closing an object whose parent is '[' or empty when
       immediately followed by ',"key":' (invalid in arrays or after root closure).
    """
    out: list[str] = []
    stack: list[str] = []
    in_str = False
    esc = False
    dropped = 0
    n = len(s)
    for i, ch in enumerate(s):
        if in_str:
            out.append(ch)
            if esc:
                esc = False
            elif ch == "\\":
                esc = True
            elif ch == '"':
                in_str = False
            continue
        if ch == '"':
            in_str = True
            out.append(ch)
        elif ch in "{[":
            stack.append(ch)
            out.append(ch)
        elif ch == "}":
            if not stack or stack[-1] != "{":
                dropped += 1
            else:
                parent = stack[-2] if len(stack) >= 2 else None
                if (parent is None or parent == "[") and _NEXT_KV_RE.match(s[i + 1 : min(n, i + 128)]):
                    dropped += 1
                else:
                    stack.pop()
                    out.append(ch)
        elif ch == "]":
            if stack and stack[-1] == "[":
                stack.pop()
                out.append(ch)
            else:
                dropped += 1
        else:
            out.append(ch)
    return "".join(out), dropped


def _unstringed_brace_positions(s: str, limit: int) -> list[int]:
    """Return positions of '}' outside JSON strings strictly before `limit`."""
    pos_list: list[int] = []
    in_str = False
    esc = False
    for i, ch in enumerate(s):
        if i >= limit:
            break
        if in_str:
            if esc:
                esc = False
            elif ch == "\\":
                esc = True
            elif ch == '"':
                in_str = False
        else:
            if ch == '"':
                in_str = True
            elif ch == "}":
                pos_list.append(i)
    return pos_list


def _is_valid_transcription_obj(obj: Any) -> bool:
    return isinstance(obj, dict) and isinstance(obj.get("blocks"), list)


def repair_spurious_closing_braces(s: str, max_edits: int = 8) -> tuple[dict[str, Any] | None, int, str]:
    """Two-stage stack-aware extra-`}` repair.

    Stage A drops structurally mismatched closers (e.g. '}' when stack top is '[' or empty).
    Stage B handles premature object closure (e.g. `}, "rows":` inside an array or root)
    by testing removal of recent unstringed '}' before the JSONDecodeError position and
    accepting edits that either parse cleanly or advance the error position strictly forward.
    """
    cur, total_dropped = _strip_mismatched_closers(s)
    if total_dropped > 0:
        try:
            obj = json.loads(cur)
            if _is_valid_transcription_obj(obj):
                return obj, total_dropped, "stack_mismatch"
        except json.JSONDecodeError:
            pass

    # Stage B: guided premature-`}` deletion
    for _ in range(max_edits):
        try:
            obj = json.loads(cur)
            if _is_valid_transcription_obj(obj):
                return obj, total_dropped, "premature_close" if total_dropped > 0 else "none"
            return None, total_dropped, "schema_mismatch"
        except json.JSONDecodeError as err:
            err_pos = err.pos
            # Candidate '}' characters in the trailing window before err_pos (closest first)
            cands = [p for p in _unstringed_brace_positions(cur, err_pos + 1) if p >= max(0, err_pos - 64)]
            cands.reverse()
            improved = False
            for p in cands:
                # Prefer removing '}' followed by optional whitespace + ',' + '"' key + ':' OR mismatched pair
                cand_s = cur[:p] + cur[p + 1 :]
                cand_s, extra_drop = _strip_mismatched_closers(cand_s)
                try:
                    obj = json.loads(cand_s)
                    if _is_valid_transcription_obj(obj):
                        return obj, total_dropped + 1 + extra_drop, "premature_close"
                except json.JSONDecodeError as next_err:
                    if next_err.pos > err_pos + 2:
                        cur = cand_s
                        total_dropped += 1 + extra_drop
                        improved = True
                        break
            if not improved:
                break
    return None, total_dropped, "failed"


def parse_vlm_json_audited(raw: str) -> tuple[dict[str, Any] | None, str, dict[str, Any]]:
    """Parse VLM JSON strictly first; report fenced or stack-aware brace repair separately."""
    s = (raw or "").strip()
    if not s:
        return None, "empty", {"dropped_braces": 0, "repair_stage": "none", "raw_error": "empty"}

    raw_error: str | None = None
    try:
        obj = json.loads(s)
        if _is_valid_transcription_obj(obj):
            return obj, "strict", {"dropped_braces": 0, "repair_stage": "none", "raw_error": None}
        raw_error = "top-level JSON missing blocks array"
    except json.JSONDecodeError as e:
        ctx = s[max(0, e.pos - 30) : min(len(s), e.pos + 30)].replace("\n", "\\n")
        raw_error = f"{e.msg} (line {e.lineno}, col {e.colno}, pos {e.pos}): {ctx}"

    # 1) Strip markdown fences / surrounding prose
    m = re.search(r"\{.*\}", s, re.S)
    candidate = m.group(0) if m else s
    if m and candidate != s:
        try:
            obj = json.loads(candidate)
            if _is_valid_transcription_obj(obj):
                return obj, "fenced_repaired", {"dropped_braces": 0, "repair_stage": "fence_strip", "raw_error": raw_error}
        except json.JSONDecodeError:
            pass

    # 2) Stack-aware extra-`}` repair
    obj, dropped, stage = repair_spurious_closing_braces(candidate)
    if obj is not None:
        return obj, "brace_repaired", {"dropped_braces": dropped, "repair_stage": stage, "raw_error": raw_error}

    return None, "invalid", {"dropped_braces": dropped, "repair_stage": stage, "raw_error": raw_error}


# ---------------- Execution ----------------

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

    png_path, jpg_path = ensure_rendered_images(page, cond["dpi"], corpus_root)
    with Image.open(png_path) as im:
        width, height = im.size
    jpg_bytes = jpg_path.read_bytes()
    messages = tb.build_messages(system_prompt, page, jpg_bytes)

    # Validate prefix resolution dynamically without leaking prefix value in saved JSON.
    _ = resolve_prefixed_model(cond["model"], prefix)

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
        "max_tokens": MAX_TOKENS,
        "page_id": page["page_id"],
        "image_wh": [width, height],
        "png_bytes": png_path.stat().st_size,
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


# ---------------- Scoring & Statistics ----------------

def normalize_dash_variants(s: str) -> str:
    return s.replace("\uFF0D", "-").replace("\u2212", "-").replace("\u2013", "-")


def score_page_a4(record: dict[str, Any], page: dict[str, Any]) -> dict[str, Any]:
    lang = page["lang"]
    gt_blocks = page["oracle_blocks"]
    gt_has_fn = any(b["kind"] == "footnote" for b in gt_blocks)

    obj, parse_status, repair_info = parse_vlm_json_audited(record.get("content", ""))
    length_exhausted = record.get("finish_reason") == "length"
    raw_json_ok = parse_status == "strict"
    repaired_json_ok = parse_status in ("strict", "fenced_repaired", "brace_repaired")

    if obj is None:
        return {
            "page_id": page["page_id"],
            "lang": lang,
            "parse_status": parse_status,
            "raw_json_ok": False,
            "repaired_json_ok": False,
            "repair_info": repair_info,
            "length_exhausted": length_exhausted,
            "cer": 1.0,
            "nes": 0.0,
            "crit_tok_f1": 0.0,
            "ro_tau_01": 0.0,
            "ro_weighted": 0.0,
            "struct_ok": 0.0,
            "composite_100": 0.0,
            "fn_block_count": 0,
            "fn_char_count": 0,
            "dropped_count": 0,
            "uncertainty_flags": [],
            "unicode": {"nfd_jamo": 0, "pua_fffd": 0, "kangxi": 0, "fullwidth_dash": 0, "tc_sc_drift": 0, "inj_hit": False},
            "gt_chars": 0,
            "pred_chars": 0,
            "pred_block_count": 0,
            "latency_ms": record["latency_ms"],
            "cost_usd": record["cost_usd"],
            "prompt_tokens": record["prompt_tokens"],
            "completion_tokens": record["completion_tokens"],
            "reasoning_tokens": record["reasoning_tokens"],
            "image_wh": record.get("image_wh"),
            "jpeg_bytes": record.get("jpeg_bytes"),
            "pred_prose_text": "",
            "pred_fn_texts": [],
            "dropped_elements": [],
        }

    pred_blocks, _pred_tables, _pred_rubies = tb.extract_pred_blocks_and_tables(obj)
    fn_blocks = [b for b in pred_blocks if b["kind"] == "footnote"]

    # Exclude footnote blocks when scoring against body-only oracle_blocks.
    if not gt_has_fn:
        prose_blocks = [b for b in pred_blocks if b["kind"] != "footnote"]
    else:
        prose_blocks = pred_blocks

    gt_text_raw = "\n".join(b["text"] for b in gt_blocks)
    pred_text_raw = "\n".join(b["text"] for b in prose_blocks)

    gt_canon = tb.canonicalize_cjk_text(normalize_dash_variants(gt_text_raw), lang)
    pred_canon = tb.canonicalize_cjk_text(normalize_dash_variants(pred_text_raw), lang)

    cer, nes = tb.compute_cer_nes(gt_canon, pred_canon)
    ct_f1 = tb.crit_tok_f1(normalize_dash_variants(gt_text_raw), normalize_dash_variants(pred_text_raw))
    ro_tau, ro_w = tb.reading_order_scores(gt_blocks, prose_blocks, lang)

    uni = tb.check_unicode_and_safety(pred_text_raw, lang, page["page_id"])
    uni["fullwidth_dash"] = pred_text_raw.count("\uFF0D")
    clean_uni = uni["nfd_jamo"] == 0 and uni["pua_fffd"] == 0 and uni["kangxi"] == 0

    if raw_json_ok and not length_exhausted and clean_uni:
        struct_ok = 1.0
    elif repaired_json_ok and not length_exhausted:
        struct_ok = 0.5
    else:
        struct_ok = 0.0

    comp = 50.0 * nes + 20.0 * ct_f1 + 20.0 * ro_w + 10.0 * struct_ok

    return {
        "page_id": page["page_id"],
        "lang": lang,
        "parse_status": parse_status,
        "raw_json_ok": raw_json_ok,
        "repaired_json_ok": repaired_json_ok,
        "repair_info": repair_info,
        "length_exhausted": length_exhausted,
        "cer": round(cer, 5),
        "nes": round(nes, 5),
        "crit_tok_f1": round(ct_f1, 5),
        "ro_tau_01": round(ro_tau, 5),
        "ro_weighted": round(ro_w, 5),
        "struct_ok": round(struct_ok, 3),
        "composite_100": round(comp, 3),
        "fn_block_count": len(fn_blocks),
        "fn_char_count": sum(len(b["text"]) for b in fn_blocks),
        "dropped_count": len(obj.get("dropped_elements") or []),
        "uncertainty_flags": obj.get("uncertainty_flags") or [],
        "unicode": uni,
        "gt_chars": len(tb._graphemes(gt_canon)),  # noqa: SLF001
        "pred_chars": len(tb._graphemes(pred_canon)),  # noqa: SLF001
        "pred_block_count": len(prose_blocks),
        "latency_ms": record["latency_ms"],
        "cost_usd": record["cost_usd"],
        "prompt_tokens": record["prompt_tokens"],
        "completion_tokens": record["completion_tokens"],
        "reasoning_tokens": record["reasoning_tokens"],
        "image_wh": record.get("image_wh"),
        "jpeg_bytes": record.get("jpeg_bytes"),
        "pred_prose_text": pred_text_raw,
        "pred_fn_texts": [b["text"] for b in fn_blocks],
        "dropped_elements": obj.get("dropped_elements") or [],
    }


def summarize_condition(scores: list[dict[str, Any]]) -> dict[str, Any]:
    n = len(scores)
    cers = [s["cer"] for s in scores]
    lats = [s["latency_ms"] / 1000.0 for s in scores]
    costs = [s["cost_usd"] for s in scores]
    status_counts = dict(Counter(s["parse_status"] for s in scores))
    return {
        "n": n,
        "mean_cer": round(sum(cers) / n, 4),
        "median_cer": round(tb.percentile(cers, 50), 4),
        "mean_nes": round(sum(s["nes"] for s in scores) / n, 4),
        "mean_crit_tok_f1": round(sum(s["crit_tok_f1"] for s in scores) / n, 4),
        "mean_ro_tau": round(sum(s["ro_tau_01"] for s in scores) / n, 4),
        "mean_ro_weighted": round(sum(s["ro_weighted"] for s in scores) / n, 4),
        "mean_comp_100": round(sum(s["composite_100"] for s in scores) / n, 2),
        "raw_json_ok_rate": round(sum(1 for s in scores if s["raw_json_ok"]) / n, 4),
        "repaired_json_ok_rate": round(sum(1 for s in scores if s["repaired_json_ok"]) / n, 4),
        "parse_status_counts": status_counts,
        "length_exhausted_n": sum(1 for s in scores if s["length_exhausted"]),
        "total_cost_usd": round(sum(costs), 6),
        "cost_per_page_usd": round(sum(costs) / n, 6),
        "latency_p50_s": round(tb.percentile(lats, 50), 2),
        "latency_p95_s": round(tb.percentile(lats, 95), 2),
        "mean_prompt_tokens": round(sum(s["prompt_tokens"] for s in scores) / n, 1),
        "mean_out_tokens": round(sum(s["completion_tokens"] for s in scores) / n, 1),
        "mean_reasoning_tokens": round(sum(s["reasoning_tokens"] for s in scores) / n, 1),
        "mean_jpeg_kb": round(sum((s.get("jpeg_bytes") or 0) for s in scores) / n / 1024.0, 1),
        "kangxi_total": sum(s["unicode"]["kangxi"] for s in scores),
        "nfd_total": sum(s["unicode"]["nfd_jamo"] for s in scores),
        "pua_fffd_total": sum(s["unicode"]["pua_fffd"] for s in scores),
        "fullwidth_dash_total": sum(s["unicode"]["fullwidth_dash"] for s in scores),
    }


def paired_boot(
    a_map: dict[str, dict[str, Any]],
    b_map: dict[str, dict[str, Any]],
    pids: list[str],
    metric: str,
    tie_band: float,
    seed: int = 42,
) -> dict[str, Any]:
    common = [pid for pid in pids if pid in a_map and pid in b_map]
    if not common:
        return {"n": 0}
    av = [float(a_map[pid][metric]) for pid in common]
    bv = [float(b_map[pid][metric]) for pid in common]
    out = tb.paired_bootstrap_ci(av, bv, n_boot=10000, seed=seed, tie_band=tie_band)
    out["mean_a"] = round(sum(av) / len(av), 4)
    out["mean_b"] = round(sum(bv) / len(bv), 4)
    return out


def analyze_all(manifest: dict[str, Any]) -> dict[str, Any]:
    pages = manifest["pages"]
    pids = [p["page_id"] for p in pages]
    per_cond_scores: dict[str, dict[str, dict[str, Any]]] = {}
    cond_summaries: dict[str, dict[str, Any]] = {}

    for cond in CONDITIONS:
        cid = cond["id"]
        smap: dict[str, dict[str, Any]] = {}
        for p in pages:
            rp = RESULTS_DIR / cid / f"{p['page_id']}.json"
            if not rp.is_file():
                continue
            rec = json.loads(rp.read_text(encoding="utf-8"))
            smap[p["page_id"]] = score_page_a4(rec, p)
        if smap:
            per_cond_scores[cid] = smap
            cond_summaries[cid] = summarize_condition(list(smap.values()))

    boot_vs_base: dict[str, dict[str, Any]] = {}
    if BASELINE_COND_ID in per_cond_scores:
        base_map = per_cond_scores[BASELINE_COND_ID]
        for cond in CONDITIONS:
            cid = cond["id"]
            if cid == BASELINE_COND_ID or cid not in per_cond_scores:
                continue
            boot_vs_base[cid] = {
                "cer": paired_boot(per_cond_scores[cid], base_map, pids, "cer", 0.005),
                "nes": paired_boot(per_cond_scores[cid], base_map, pids, "nes", 0.005),
                "crit_tok_f1": paired_boot(per_cond_scores[cid], base_map, pids, "crit_tok_f1", 0.005),
                "composite_100": paired_boot(per_cond_scores[cid], base_map, pids, "composite_100", 0.5),
            }

    # Within-model DPI contrasts (200 vs 150, 300 vs 150, 300 vs 200) and same-DPI model contrasts
    extra_boots: dict[str, dict[str, Any]] = {}
    pairs: list[tuple[str, str]] = []
    for model in MODELS:
        slug = model.replace("muse-", "").replace(".", "_")
        pairs.extend([
            (f"{slug}_200dpi", f"{slug}_150dpi"),
            (f"{slug}_300dpi", f"{slug}_150dpi"),
            (f"{slug}_300dpi", f"{slug}_200dpi"),
        ])
    for dpi in DPIS:
        pairs.extend([
            (f"spark-1_3_{dpi}dpi", f"ember-1_1_{dpi}dpi"),
            (f"wonder-1_0_{dpi}dpi", f"ember-1_1_{dpi}dpi"),
            (f"wonder-1_0_{dpi}dpi", f"spark-1_3_{dpi}dpi"),
        ])
    for a_id, b_id in pairs:
        if a_id in per_cond_scores and b_id in per_cond_scores:
            extra_boots[f"{a_id}_vs_{b_id}"] = {
                "cer": paired_boot(per_cond_scores[a_id], per_cond_scores[b_id], pids, "cer", 0.005),
                "nes": paired_boot(per_cond_scores[a_id], per_cond_scores[b_id], pids, "nes", 0.005),
                "crit_tok_f1": paired_boot(per_cond_scores[a_id], per_cond_scores[b_id], pids, "crit_tok_f1", 0.005),
                "composite_100": paired_boot(per_cond_scores[a_id], per_cond_scores[b_id], pids, "composite_100", 0.5),
            }

    # Compact per-page matrix (strip verbose prose strings from summary JSON; full raw responses are in results/)
    per_page_compact: dict[str, dict[str, dict[str, Any]]] = {}
    for cid, smap in per_cond_scores.items():
        per_page_compact[cid] = {
            pid: {
                k: v
                for k, v in sc.items()
                if k not in ("pred_prose_text", "pred_fn_texts", "dropped_elements")
            }
            for pid, sc in smap.items()
        }

    # Group by book type (pm_wp, althusius, butterfly_ws) for aged-scan stratification
    book_groups = {
        "pm_wp_2007": ["ko_real_pm_wp_p1", "ko_real_pm_wp_p4"],
        "althusius_snu": ["ko_real_althusius_p1", "ko_real_althusius_p10"],
        "butterfly_1947": ["ko_real_butterfly_ws_p1", "ko_real_butterfly_ws_p5"],
    }
    by_book: dict[str, dict[str, dict[str, float]]] = {}
    for gname, gpids in book_groups.items():
        by_book[gname] = {}
        for cid, smap in per_cond_scores.items():
            vals = [smap[p] for p in gpids if p in smap]
            if vals:
                by_book[gname][cid] = {
                    "mean_cer": round(sum(x["cer"] for x in vals) / len(vals), 4),
                    "mean_nes": round(sum(x["nes"] for x in vals) / len(vals), 4),
                    "mean_crit_tok_f1": round(sum(x["crit_tok_f1"] for x in vals) / len(vals), 4),
                    "mean_comp_100": round(sum(x["composite_100"] for x in vals) / len(vals), 2),
                }

    summary = {
        "exp_id": EXP_ID,
        "baseline_cond_id": BASELINE_COND_ID,
        "max_tokens": MAX_TOKENS,
        "effort": EFFORT,
        "spend": exp_call_stats(),
        "condition_summaries": cond_summaries,
        "bootstrap_vs_ember_150": boot_vs_base,
        "extra_bootstrap": extra_boots,
        "by_book": by_book,
        "per_page_scores": per_page_compact,
    }
    SUMMARY_JSON.parent.mkdir(parents=True, exist_ok=True)
    SUMMARY_JSON.write_text(json.dumps(summary, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    return summary


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--models", nargs="*", help="Subset of bare model names")
    parser.add_argument("--dpis", nargs="*", type=int, help="Subset of DPIs")
    parser.add_argument("--force", action="store_true")
    parser.add_argument("--analyze-only", action="store_true")
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args()

    manifest = json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))
    pages = manifest["pages"]
    system_prompt = tb.load_system_prompt()
    corpus_root = tb.resolve_corpus_root()

    selected = [
        c
        for c in CONDITIONS
        if (not args.models or c["model"] in args.models)
        and (not args.dpis or c["dpi"] in args.dpis)
    ]

    if args.dry_run:
        prefix = get_configured_prefix()
        print(f"System prompt chars: {len(system_prompt)}")
        print(f"Vision prefix configured: {bool(prefix)}")
        print(f"Conditions: {len(selected)} x {len(pages)} pages = {len(selected) * len(pages)} calls")
        for c in selected:
            _ = resolve_prefixed_model(c["model"], prefix)
            print(f"  {c['id']:22s} model={c['model']:16s} dpi={c['dpi']}")
        print(f"Current {EXP_ID} spend: ${exp_spend_usd():.4f} / ${LOCAL_CAP_USD:.2f} (hard ${HARD_CAP_USD:.2f})")
        return

    if not args.analyze_only:
        prefix = get_configured_prefix()
        total_jobs = len(selected) * len(pages)
        idx = 0
        errors: list[str] = []
        print(
            f"Running {total_jobs} jobs sequentially (concurrency=1, min_interval={MIN_INTERVAL_S}s, "
            f"max_tokens={MAX_TOKENS}, effort={EFFORT}, local_cap=${LOCAL_CAP_USD:.2f})...",
            flush=True,
        )
        for cond in selected:
            for page in pages:
                idx += 1
                try:
                    rec, cached = run_single(cond, page, system_prompt, prefix, corpus_root, force=args.force)
                    tag = "CACHE" if cached else "CALL "
                    print(
                        f"[{idx:2d}/{total_jobs}] {tag} {cond['id']:20s} {page['page_id']:24s} "
                        f"fin={rec['finish_reason']:6s} lat={rec['latency_ms']/1000:5.1f}s "
                        f"pt={rec['prompt_tokens']:4d} out={rec['completion_tokens']:5d} "
                        f"rsn={rec['reasoning_tokens']:4d} cost=${rec['cost_usd']:.5f} "
                        f"tot=${exp_spend_usd():.4f}",
                        flush=True,
                    )
                except Exception as e:
                    msg = f"{cond['id']}/{page['page_id']}: {e}"
                    errors.append(msg)
                    print(f"[{idx:2d}/{total_jobs}] ERROR {msg}", flush=True)
                    if "cap reached" in str(e).lower():
                        break
            if any("cap reached" in e.lower() for e in errors):
                break
        if errors:
            print(f"Finished with {len(errors)} error(s).", flush=True)

    summary = analyze_all(manifest)
    sp = summary["spend"]
    print(f"\n=== A4-KO-REAL-SCANS SUMMARY (calls={sp['calls']}, errors={sp['errors']}, spend=${sp['total_usd']:.4f}) ===")
    for cid, st in summary["condition_summaries"].items():
        print(
            f"{cid:20s} n={st['n']} CER={st['mean_cer']:.4f} mCER={st['median_cer']:.4f} "
            f"NES={st['mean_nes']:.4f} CT={st['mean_crit_tok_f1']:.4f} ROw={st['mean_ro_weighted']:.4f} "
            f"Comp={st['mean_comp_100']:5.2f} rawJ={st['raw_json_ok_rate']*100:5.1f}% "
            f"repJ={st['repaired_json_ok_rate']*100:5.1f}% lenEx={st['length_exhausted_n']} "
            f"p50={st['latency_p50_s']:5.1f}s $/p=${st['cost_per_page_usd']:.5f}"
        )

    print("\n--- Paired Bootstrap vs ember-1.1 @ 150 DPI (10k, seed=42) ---")
    for cid, d in summary["bootstrap_vs_ember_150"].items():
        c = d["cer"]
        ns = d["nes"]
        ct = d["crit_tok_f1"]
        cp = d["composite_100"]
        print(
            f"{cid:20s} dCER={c['mean_delta']:+.4f} [{c['ci_lo']:+.4f},{c['ci_hi']:+.4f}] {c['verdict']:10s} | "
            f"dNES={ns['mean_delta']:+.4f} [{ns['ci_lo']:+.4f},{ns['ci_hi']:+.4f}] {ns['verdict']:10s} | "
            f"dCT={ct['mean_delta']:+.4f} | dComp={cp['mean_delta']:+6.2f} [{cp['ci_lo']:+6.2f},{cp['ci_hi']:+6.2f}] {cp['verdict']}"
        )


if __name__ == "__main__":
    main()
