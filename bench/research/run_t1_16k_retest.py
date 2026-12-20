#!/usr/bin/env python3
"""Phase 1 T1-16K-RETEST: De-confounded 16K re-test of `medium` effort & `220 DPI`.

Strictly enforces:
- All API calls routed through bench/research/api_client.py (exp_id="T1-16K-RETEST")
- Bare model names only (prefix resolved strictly from UNSPINE_VISION_MODEL in .env)
- Hard local spend cap <= $0.23 before starting new calls (strictly under $0.25 cap)
- Gentle pacing (min_interval_s=1.0, max concurrency=2)
- Never touches corpus/v2/test/
- Full per-page JSON caching under bench/research/raw/hard_page_bench/results_16k/
"""

from __future__ import annotations

import argparse
import concurrent.futures
import json
import sys
from collections import Counter
from pathlib import Path
from typing import Any

REPO_ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO_ROOT / "bench" / "research"))
import api_client  # noqa: E402
import run_t1_bakeoff as tb  # noqa: E402

EXP_ID = "T1-16K-RETEST"
MAX_TOKENS = 16384
LOCAL_CAP_USD = 0.23
HARD_CAP_USD = 0.25

RESULTS_16K_DIR = tb.RAW_DIR / "results_16k"
SUMMARY_16K_JSON = tb.RAW_DIR / "t1_16k_retest_summary.json"

# 8 most informative hard pages:
# - Exact 6 `dpi_slice_220` dense KO/table pages (includes odb_zh_hant_0da5ee88_p1 & odb_en_table_99160d71_p1)
# - Plus the only 2 additional pages that hit `length` or failed JSON parse at 6144:
#   ja_tategaki_novel (C1/C2 invalid JSON) and olmocr_en_table_663e413d_p1 (C2 invalid JSON, C4 length).
TARGET_8_PAGES: list[str] = [
    "ko_tech_2col",
    "adv_ko_scanned_skew",
    "phwr_ko_scan_344_p2",
    "zh_hans_finance",
    "odb_zh_hant_0da5ee88_p1",
    "odb_en_table_99160d71_p1",
    "ja_tategaki_novel",
    "olmocr_en_table_663e413d_p1",
]

# 4 hardest table / KO-scan pages for spark-1.3 low vs medium at 16K.
HARD_4_SPARK_PAGES: list[str] = [
    "odb_zh_hant_0da5ee88_p1",
    "odb_en_table_99160d71_p1",
    "olmocr_en_table_663e413d_p1",
    "phwr_ko_scan_344_p2",
]

ORIG_DPI220_6: list[str] = [
    "ko_tech_2col",
    "adv_ko_scanned_skew",
    "phwr_ko_scan_344_p2",
    "zh_hans_finance",
    "odb_zh_hant_0da5ee88_p1",
    "odb_en_table_99160d71_p1",
]

# Bare model names ONLY (prefix resolved at runtime from .env by api_client).
ARMS: list[dict[str, Any]] = [
    {"id": "R1", "model": "muse-ember-1.1", "effort": "low", "dpi": 150, "pages": TARGET_8_PAGES},
    {"id": "R2", "model": "muse-ember-1.1", "effort": "medium", "dpi": 150, "pages": TARGET_8_PAGES},
    {"id": "R3", "model": "muse-ember-1.1", "effort": "low", "dpi": 220, "pages": TARGET_8_PAGES},
    {"id": "R4", "model": "muse-spark-1.3", "effort": "low", "dpi": 150, "pages": HARD_4_SPARK_PAGES},
    {"id": "R5", "model": "muse-spark-1.3", "effort": "medium", "dpi": 150, "pages": HARD_4_SPARK_PAGES},
]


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


def exp_call_stats() -> dict[str, Any]:
    log = api_client.SPEND_LOG
    total = 0.0
    calls = 0
    errors = 0
    by_model: dict[str, dict[str, Any]] = {}
    if log.is_file():
        for line in log.read_text(encoding="utf-8", errors="ignore").splitlines():
            if not line.strip():
                continue
            try:
                r = json.loads(line)
            except Exception:
                continue
            if r.get("exp_id") != EXP_ID:
                continue
            c = float(r.get("cost_usd", 0.0) or 0.0)
            m = str(r.get("model", "?"))
            total += c
            calls += 1
            if int(r.get("status") or 0) != 200:
                errors += 1
            bm = by_model.setdefault(m, {"calls": 0, "cost_usd": 0.0, "errors": 0})
            bm["calls"] += 1
            bm["cost_usd"] = round(bm["cost_usd"] + c, 6)
            if int(r.get("status") or 0) != 200:
                bm["errors"] += 1
    return {
        "total_usd": round(total, 6),
        "calls": calls,
        "errors": errors,
        "by_model": by_model,
    }


def diagnose_json_error(raw: str) -> str | None:
    s = (raw or "").strip()
    if not s:
        return "empty"
    try:
        json.loads(s)
        return None
    except json.JSONDecodeError as e:
        ctx = s[max(0, e.pos - 30) : min(len(s), e.pos + 30)].replace("\n", "\\n")
        return f"{e.msg} (line {e.lineno}, col {e.colno}, pos {e.pos}): {ctx}"


def run_single(
    arm: dict[str, Any],
    page: dict[str, Any],
    system_prompt: str,
    corpus_root: Path,
    pacer: tb.RatePacer,
    force: bool = False,
) -> dict[str, Any]:
    out_path = RESULTS_16K_DIR / arm["id"] / f"{page['page_id']}.json"
    if out_path.is_file() and not force:
        return json.loads(out_path.read_text(encoding="utf-8"))

    # Safety assertion: never touch corpus/v2/test/
    if "v2/test" in page["source_rel"]:
        raise RuntimeError(f"Refusing sealed corpus page: {page['source_rel']}")

    cur = exp_spend_usd()
    if cur >= LOCAL_CAP_USD:
        raise RuntimeError(f"Local {EXP_ID} cap reached: ${cur:.4f} >= ${LOCAL_CAP_USD:.2f} (hard ${HARD_CAP_USD:.2f})")

    jpg_path = tb.ensure_rendered_jpg(page, arm["dpi"], corpus_root)
    jpg_bytes = jpg_path.read_bytes()
    messages = tb.build_messages(system_prompt, page, jpg_bytes)

    pacer.wait()
    res = api_client.chat_completion(
        exp_id=EXP_ID,
        model=arm["model"],
        messages=messages,
        reasoning_effort=arm["effort"],
        max_tokens=MAX_TOKENS,
        temperature=0.0,
        response_format={"type": "json_object"},
        timeout_s=300,
        min_interval_s=0.0,
        max_retries=3,
    )
    record = {
        "arm_id": arm["id"],
        "model": arm["model"],
        "effort": arm["effort"],
        "dpi": arm["dpi"],
        "max_tokens": MAX_TOKENS,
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


def paired_metric_boot(
    a_map: dict[str, dict[str, Any]],
    b_map: dict[str, dict[str, Any]],
    pids: list[str],
    metric: str,
    tie_band: float,
    scale: float = 1.0,
    seed: int = 42,
) -> dict[str, Any]:
    common = [pid for pid in pids if pid in a_map and pid in b_map]
    if not common:
        return {"n": 0}
    av = [float(a_map[pid][metric]) * scale for pid in common]
    bv = [float(b_map[pid][metric]) * scale for pid in common]
    out = tb.paired_bootstrap_ci(av, bv, n_boot=10000, seed=seed, tie_band=tie_band)
    out["mean_a"] = round(sum(av) / len(av), 4)
    out["mean_b"] = round(sum(bv) / len(bv), 4)
    out["pages"] = common
    return out


def load_p0_scores(pages_by_id: dict[str, dict[str, Any]]) -> dict[str, dict[str, dict[str, Any]]]:
    p0: dict[str, dict[str, dict[str, Any]]] = {}
    for aid in ["C1", "C2", "C3", "C4", "C7_ember_220", "C7_spark_220"]:
        smap: dict[str, dict[str, Any]] = {}
        for pid in TARGET_8_PAGES:
            rp = tb.RESULTS_DIR / aid / f"{pid}.json"
            if rp.is_file():
                rec = json.loads(rp.read_text(encoding="utf-8"))
                sc = tb.score_page_record(rec, pages_by_id[pid], use_corpus_gt=False)
                sc["finish_reason"] = rec.get("finish_reason")
                sc["json_error"] = diagnose_json_error(rec.get("content", "")) if not sc["json_ok"] else None
                smap[pid] = sc
        if smap:
            p0[aid] = smap
    return p0


def summarize_subset(scores: list[dict[str, Any]]) -> dict[str, Any]:
    base = tb.summarize_arm(scores)
    base["mean_prompt_tokens"] = round(sum(s["prompt_tokens"] for s in scores) / len(scores), 1)
    base["mean_visible_out_tokens"] = round(
        sum(max(0, s["completion_tokens"] - s["reasoning_tokens"]) for s in scores) / len(scores), 1
    )
    return base


def analyze_all(manifest: dict[str, Any]) -> dict[str, Any]:
    pages_by_id = {p["page_id"]: p for p in manifest["pages"]}
    per_arm_scores: dict[str, dict[str, dict[str, Any]]] = {}
    per_arm_corpus_gt: dict[str, dict[str, dict[str, Any]]] = {}
    arm_summaries: dict[str, dict[str, Any]] = {}

    for arm in ARMS:
        aid = arm["id"]
        smap: dict[str, dict[str, Any]] = {}
        cmap: dict[str, dict[str, Any]] = {}
        for pid in arm["pages"]:
            rp = RESULTS_16K_DIR / aid / f"{pid}.json"
            if not rp.is_file():
                continue
            rec = json.loads(rp.read_text(encoding="utf-8"))
            sc = tb.score_page_record(rec, pages_by_id[pid], use_corpus_gt=False)
            sc["finish_reason"] = rec.get("finish_reason")
            sc["json_error"] = diagnose_json_error(rec.get("content", "")) if not sc["json_ok"] else None
            sc["visible_out_tokens"] = max(0, int(rec["completion_tokens"]) - int(rec["reasoning_tokens"]))
            smap[pid] = sc
            if pages_by_id[pid].get("corpus_blocks"):
                cmap[pid] = tb.score_page_record(rec, pages_by_id[pid], use_corpus_gt=True)
        if smap:
            per_arm_scores[aid] = smap
            per_arm_corpus_gt[aid] = cmap
            arm_summaries[aid] = summarize_subset(list(smap.values()))

    p0_scores = load_p0_scores(pages_by_id)
    p0_matched: dict[str, dict[str, Any]] = {}
    for aid, pids in [
        ("C1", TARGET_8_PAGES),
        ("C2", TARGET_8_PAGES),
        ("C7_ember_220", ORIG_DPI220_6),
        ("C3", HARD_4_SPARK_PAGES),
        ("C4", HARD_4_SPARK_PAGES),
    ]:
        if aid in p0_scores:
            vals = [p0_scores[aid][p] for p in pids if p in p0_scores[aid]]
            if vals:
                p0_matched[f"{aid}_n{len(vals)}"] = summarize_subset(vals)

    # Also R1/R2/R3 summaries on exact 6 original dpi_220 pages and 4 spark pages
    arm_summaries_slices: dict[str, dict[str, Any]] = {}
    for aid in ["R1", "R2", "R3"]:
        if aid in per_arm_scores:
            v6 = [per_arm_scores[aid][p] for p in ORIG_DPI220_6 if p in per_arm_scores[aid]]
            v4 = [per_arm_scores[aid][p] for p in HARD_4_SPARK_PAGES if p in per_arm_scores[aid]]
            if len(v6) == 6:
                arm_summaries_slices[f"{aid}_dpi6"] = summarize_subset(v6)
            if len(v4) == 4:
                arm_summaries_slices[f"{aid}_hard4"] = summarize_subset(v4)

    # Paired bootstrap comparisons across key metrics
    comparisons: dict[str, dict[str, Any]] = {}
    comp_specs = [
        ("R2_vs_R1_n8", "R2", "R1", TARGET_8_PAGES),
        ("R3_vs_R1_n8", "R3", "R1", TARGET_8_PAGES),
        ("R3_vs_R1_dpi6", "R3", "R1", ORIG_DPI220_6),
        ("R2_vs_R1_dpi6", "R2", "R1", ORIG_DPI220_6),
        ("R5_vs_R4_hard4", "R5", "R4", HARD_4_SPARK_PAGES),
        ("R4_vs_R1_hard4", "R4", "R1", HARD_4_SPARK_PAGES),
        ("R5_vs_R2_hard4", "R5", "R2", HARD_4_SPARK_PAGES),
    ]
    for label, a_id, b_id, pids in comp_specs:
        if a_id in per_arm_scores and b_id in per_arm_scores:
            tbl_pids = [p for p in pids if pages_by_id[p]["oracle_tables"]]
            entry = {
                "composite_100": paired_metric_boot(per_arm_scores[a_id], per_arm_scores[b_id], pids, "composite_100", 0.5),
                "nes": paired_metric_boot(per_arm_scores[a_id], per_arm_scores[b_id], pids, "nes", 0.005),
                "cer": paired_metric_boot(per_arm_scores[a_id], per_arm_scores[b_id], pids, "cer", 0.005),
                "crit_tok_f1": paired_metric_boot(per_arm_scores[a_id], per_arm_scores[b_id], pids, "crit_tok_f1", 0.005),
                "ro_weighted": paired_metric_boot(per_arm_scores[a_id], per_arm_scores[b_id], pids, "ro_weighted", 0.01),
            }
            if tbl_pids:
                entry["table_grid_f1"] = paired_metric_boot(
                    per_arm_scores[a_id], per_arm_scores[b_id], tbl_pids, "table_grid_f1", 0.005
                )
            comparisons[label] = entry

    # De-confounding comparison: 16K vs 6K
    deconfound_vs_6k: dict[str, dict[str, Any]] = {}
    for label, r_id, c_id, pids in [
        ("R1_vs_C1_n8", "R1", "C1", TARGET_8_PAGES),
        ("R2_vs_C2_n8", "R2", "C2", TARGET_8_PAGES),
        ("R3_vs_C7e_dpi6", "R3", "C7_ember_220", ORIG_DPI220_6),
        ("R4_vs_C3_hard4", "R4", "C3", HARD_4_SPARK_PAGES),
        ("R5_vs_C4_hard4", "R5", "C4", HARD_4_SPARK_PAGES),
    ]:
        if r_id in per_arm_scores and c_id in p0_scores:
            deconfound_vs_6k[label] = {
                "composite_100": paired_metric_boot(per_arm_scores[r_id], p0_scores[c_id], pids, "composite_100", 0.5),
                "table_grid_f1": paired_metric_boot(
                    per_arm_scores[r_id],
                    p0_scores[c_id],
                    [p for p in pids if pages_by_id[p]["oracle_tables"]],
                    "table_grid_f1",
                    0.005,
                ),
            }

    # Sensitivity: valid-only composite / non-odb_zh_hant NES (explain GT artifact cleanly)
    sensitivity: dict[str, Any] = {}
    if all(a in per_arm_scores for a in ["R1", "R2", "R3"]):
        no_zh = [p for p in TARGET_8_PAGES if p != "odb_zh_hant_0da5ee88_p1"]
        sensitivity["R2_vs_R1_excl_odb_zh_n7"] = {
            "composite_100": paired_metric_boot(per_arm_scores["R2"], per_arm_scores["R1"], no_zh, "composite_100", 0.5),
            "nes": paired_metric_boot(per_arm_scores["R2"], per_arm_scores["R1"], no_zh, "nes", 0.005),
        }
        sensitivity["R3_vs_R1_excl_odb_zh_n7"] = {
            "composite_100": paired_metric_boot(per_arm_scores["R3"], per_arm_scores["R1"], no_zh, "composite_100", 0.5),
            "nes": paired_metric_boot(per_arm_scores["R3"], per_arm_scores["R1"], no_zh, "nes", 0.005),
        }
        # Only JSON-valid in BOTH R2 and R1
        both_valid_r2 = [
            p for p in TARGET_8_PAGES if per_arm_scores["R1"].get(p, {}).get("json_ok") and per_arm_scores["R2"].get(p, {}).get("json_ok")
        ]
        both_valid_r3 = [
            p for p in TARGET_8_PAGES if per_arm_scores["R1"].get(p, {}).get("json_ok") and per_arm_scores["R3"].get(p, {}).get("json_ok")
        ]
        sensitivity["R2_vs_R1_both_json_ok"] = {
            "n": len(both_valid_r2),
            "pages": both_valid_r2,
            "composite_100": paired_metric_boot(per_arm_scores["R2"], per_arm_scores["R1"], both_valid_r2, "composite_100", 0.5),
        }
        sensitivity["R3_vs_R1_both_json_ok"] = {
            "n": len(both_valid_r3),
            "pages": both_valid_r3,
            "composite_100": paired_metric_boot(per_arm_scores["R3"], per_arm_scores["R1"], both_valid_r3, "composite_100", 0.5),
        }

    # Check raw OmniDocBench GT vs Helium Oracle GT on odb_zh_hant_0da5ee88_p1
    odb_zh_gt_check: dict[str, Any] = {}
    for aid in ["R1", "R2", "R3", "R4", "R5"]:
        pid = "odb_zh_hant_0da5ee88_p1"
        if aid in per_arm_scores and pid in per_arm_scores[aid]:
            odb_zh_gt_check[aid] = {
                "oracle_tbl_grid": per_arm_scores[aid][pid]["table_grid_f1"],
                "corpus_tbl_grid": per_arm_corpus_gt[aid][pid]["table_grid_f1"] if pid in per_arm_corpus_gt[aid] else None,
                "oracle_comp": per_arm_scores[aid][pid]["composite_100"],
                "corpus_comp": per_arm_corpus_gt[aid][pid]["composite_100"] if pid in per_arm_corpus_gt[aid] else None,
                "crit_tok": per_arm_scores[aid][pid]["crit_tok_f1"],
                "nes": per_arm_scores[aid][pid]["nes"],
            }

    spend_stats = exp_call_stats()
    summary = {
        "exp_id": EXP_ID,
        "max_tokens": MAX_TOKENS,
        "target_8_pages": TARGET_8_PAGES,
        "hard_4_spark_pages": HARD_4_SPARK_PAGES,
        "spend": spend_stats,
        "arm_summaries": arm_summaries,
        "arm_summaries_slices": arm_summaries_slices,
        "phase0_6k_matched": p0_matched,
        "comparisons": comparisons,
        "deconfound_vs_6k": deconfound_vs_6k,
        "sensitivity": sensitivity,
        "odb_zh_gt_check": odb_zh_gt_check,
        "per_arm_scores": per_arm_scores,
        "phase0_scores": p0_scores,
    }
    SUMMARY_16K_JSON.parent.mkdir(parents=True, exist_ok=True)
    SUMMARY_16K_JSON.write_text(json.dumps(summary, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    return summary


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--arms", nargs="*", help="Subset of arm IDs (R1..R5)")
    parser.add_argument("--concurrency", type=int, default=2)
    parser.add_argument("--min-interval", type=float, default=1.0)
    parser.add_argument("--force", action="store_true")
    parser.add_argument("--analyze-only", action="store_true")
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args()

    manifest = json.loads(tb.MANIFEST_PATH.read_text(encoding="utf-8"))
    pages_by_id = {p["page_id"]: p for p in manifest["pages"]}
    system_prompt = tb.load_system_prompt()
    corpus_root = tb.resolve_corpus_root()
    selected_arms = [a for a in ARMS if not args.arms or a["id"] in args.arms]

    if args.dry_run:
        total_calls = sum(len(a["pages"]) for a in selected_arms)
        print(f"System prompt chars: {len(system_prompt)}")
        print(f"Corpus root: {corpus_root.name}")
        print(f"Max tokens: {MAX_TOKENS}")
        print(f"Arms: {[(a['id'], a['model'], a['effort'], a['dpi'], len(a['pages'])) for a in selected_arms]} -> {total_calls} calls")
        print(f"Current {EXP_ID} spend: ${exp_spend_usd():.4f} / ${LOCAL_CAP_USD:.2f} (hard ${HARD_CAP_USD:.2f})")
        for pid in TARGET_8_PAGES:
            p = pages_by_id[pid]
            has_220 = (tb.RAW_DIR / f"{pid}_220dpi.jpg").is_file()
            print(f"  {pid:28s} has_150={(tb.RAW_DIR / f'{pid}_150dpi.jpg').is_file()} has_220={has_220} src={p['source_rel']}")
        return

    if not args.analyze_only:
        pacer = tb.RatePacer(min_interval_s=args.min_interval)
        jobs: list[tuple[dict[str, Any], dict[str, Any]]] = []
        for arm in selected_arms:
            for pid in arm["pages"]:
                out_path = RESULTS_16K_DIR / arm["id"] / f"{pid}.json"
                if args.force or not out_path.is_file():
                    jobs.append((arm, pages_by_id[pid]))
        print(
            f"Running {len(jobs)} uncached calls (max_tokens={MAX_TOKENS}, "
            f"concurrency={min(args.concurrency, 2)}, min_interval={args.min_interval}s, "
            f"local_cap=${LOCAL_CAP_USD:.2f})...",
            flush=True,
        )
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
                        f"[{done:2d}/{len(jobs)}] {arm['id']:3s} {arm['model']:14s} {arm['effort']:6s} "
                        f"{arm['dpi']}dpi {page['page_id']:28s} fin={rec['finish_reason']:6s} "
                        f"lat={rec['latency_ms']/1000:5.1f}s pt={rec['prompt_tokens']:4d} "
                        f"out={rec['completion_tokens']:5d} rsn={rec['reasoning_tokens']:4d} "
                        f"cost=${rec['cost_usd']:.5f} tot=${exp_spend_usd():.4f}",
                        flush=True,
                    )
                except Exception as e:
                    msg = f"{arm['id']}/{page['page_id']}: {e}"
                    errors.append(msg)
                    print(f"[{done:2d}/{len(jobs)}] ERROR {msg}", flush=True)
        if errors:
            print(f"Completed with {len(errors)} errors.", flush=True)

    summary = analyze_all(manifest)
    sp = summary["spend"]
    print(f"\n=== T1-16K-RETEST SUMMARY (calls={sp['calls']}, errors={sp['errors']}, spend=${sp['total_usd']:.4f}) ===")
    for aid, st in summary["arm_summaries"].items():
        print(
            f"{aid:4s} n={st['n']:2d} Comp={st['mean_comp_100']:5.2f} NES={st['mean_nes']:.4f} "
            f"mCER={st['median_cer']:.4f} CT={st['mean_crit_tok']:.4f} TblG={str(st['mean_table_grid_f1']):6s} "
            f"JSON={st['json_ok_rate']*100:5.1f}% lenEx={st['length_exhausted_n']} "
            f"out={st['mean_out_tokens']:6.1f}(rsn={st['mean_reasoning_tokens']:6.1f}) "
            f"p50={st['latency_p50_s']:5.1f}s p95={st['latency_p95_s']:5.1f}s $/p=${st['cost_per_page_usd']:.5f}"
        )
    print("\n--- Paired Bootstrap Comparisons (Comp/100) ---")
    for lbl, d in summary["comparisons"].items():
        c = d["composite_100"]
        tg = d.get("table_grid_f1", {})
        print(
            f"{lbl:18s} n={c['n']} dComp={c['mean_delta']:+6.2f} [{c['ci_lo']:+6.2f}, {c['ci_hi']:+6.2f}] "
            f"WTL={c['wtl']:5s} {c['verdict']:10s} | dTblG={tg.get('mean_delta', 0):+.4f} {tg.get('verdict', '-')}"
        )


if __name__ == "__main__":
    main()
