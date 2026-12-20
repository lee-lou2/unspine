#!/usr/bin/env python3
"""Reusable live/replay evaluator for Corpus v2 dev (24 books, dev-A + dev-B).

Strictly restricted to `corpus/v2/dev/` and `corpus/v2/dev_split.json`.
Never accesses `corpus/v2/test/`.

Reuses `eval-ruler-v2.1` scoring helpers from `bench/research/eval_sealed_v2.py`
and atomic spend logging/budget guards from `bench/research/api_client.py`.
"""

from __future__ import annotations

import argparse
import datetime as dt
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import time
import zipfile
from pathlib import Path
from typing import Any

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parents[1]
sys.path.insert(0, str(SCRIPT_DIR))

import api_client  # noqa: E402
import eval_sealed_v2 as ev  # noqa: E402

DEV_DIR = REPO_ROOT / "corpus" / "v2" / "dev"
DEV_SPLIT_PATH = REPO_ROOT / "corpus" / "v2" / "dev_split.json"


def _utc_now_iso() -> str:
    return dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def _sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def _strip_model_prefix(model: str) -> str:
    return model.split("/", 1)[-1] if "/" in model else model


def _git_short_sha() -> str:
    try:
        r = subprocess.run(
            ["git", "-C", str(REPO_ROOT), "rev-parse", "--short", "HEAD"],
            capture_output=True,
            text=True,
            check=False,
        )
        return r.stdout.strip() or "unknown"
    except Exception:
        return "unknown"


def find_epubcheck_jar() -> Path | None:
    """Locate W3C EPUBCheck jar dynamically across main checkout and git worktrees."""
    env_jar = os.environ.get("EPUBCHECK_JAR")
    if env_jar:
        p = Path(env_jar)
        if p.is_file():
            return p

    candidates: list[Path] = [
        REPO_ROOT / "bench" / ".tools" / "epubcheck" / "epubcheck.jar",
    ]
    try:
        r = subprocess.run(
            ["git", "-C", str(REPO_ROOT), "rev-parse", "--git-common-dir"],
            capture_output=True,
            text=True,
            check=False,
        )
        common = r.stdout.strip()
        if common:
            common_path = Path(common)
            if not common_path.is_absolute():
                common_path = (REPO_ROOT / common_path).resolve()
            candidates.append(common_path.parent / "bench" / ".tools" / "epubcheck" / "epubcheck.jar")
    except Exception:
        pass

    for c in candidates:
        if c.is_file():
            return c
    return ev.find_epubcheck_jar()


def load_dev_books(split_filter: str = "all", book_filter: set[str] | None = None) -> tuple[str, list[dict[str, Any]]]:
    """Load dev split metadata strictly from `corpus/v2/dev_split.json`."""
    if not DEV_SPLIT_PATH.is_file():
        raise FileNotFoundError(f"Missing dev split file: {DEV_SPLIT_PATH}")
    split_data = json.loads(DEV_SPLIT_PATH.read_text(encoding="utf-8"))
    split_sha = str(split_data.get("split_definition_sha256", ""))

    books: list[dict[str, Any]] = []
    for split_key, split_label in (("dev_A", "dev-A"), ("dev_B", "dev-B")):
        if split_filter != "all" and split_filter != split_label:
            continue
        for entry in split_data[split_key]["books"]:
            bid = entry["book_id"]
            if book_filter is not None and bid not in book_filter:
                continue
            item = dict(entry)
            item["dev_split"] = split_label
            books.append(item)

    if not books:
        raise ValueError(f"No books matched split={split_filter!r}, filter={book_filter}")
    return split_sha, books


def extract_epub_stats(epub_path: Path) -> dict[str, Any]:
    """Extract container stats (chapter count, char count, image assets, size, sha256)."""
    sha = _sha256_file(epub_path)
    size_bytes = epub_path.stat().st_size
    parsed = ev.parse_epub_for_eval(epub_path)
    body_text = " ".join(parsed["paragraphs"])
    char_count = len(re.sub(r"\s+", "", body_text))
    chapter_files = 0
    image_assets = 0
    with zipfile.ZipFile(epub_path, "r") as zf:
        for name in zf.namelist():
            low = name.lower()
            base = Path(low).name
            if low.endswith((".xhtml", ".html")) and base not in ("nav.xhtml", "toc.xhtml"):
                if not base.startswith("cover"):
                    chapter_files += 1
            elif low.endswith((".png", ".jpg", ".jpeg", ".webp", ".gif", ".svg")):
                image_assets += 1
    return {
        "sha256": sha,
        "size_bytes": size_bytes,
        "chapter_count": chapter_files,
        "toc_entries_count": len(parsed["toc_entries"]),
        "char_count": char_count,
        "raw_char_count": len(parsed["all_raw_text"]),
        "asset_count": image_assets,
        "table_count": parsed["tables"],
        "figure_count": parsed["figures"],
    }


def _read_job_snapshot(job_root: Path) -> dict[str, Any]:
    if not job_root.is_dir():
        return {}
    snaps = sorted(job_root.glob("cli_*/state.json"), key=lambda p: p.stat().st_mtime, reverse=True)
    if not snaps:
        return {}
    try:
        return json.loads(snaps[0].read_text(encoding="utf-8", errors="ignore"))
    except Exception:
        return {}


def _build_subprocess_env(
    *,
    base_env: dict[str, str],
    ai_cache_dir: Path,
    job_data_dir: Path,
    concurrency: int,
    max_book_cost_usd: float,
    epubcheck_jar: Path | None,
    env_overrides: dict[str, str],
) -> dict[str, str]:
    env = dict(base_env)
    env["UNSPINE_CACHE_DIR"] = str(ai_cache_dir)
    env["UNSPINE_DATA_DIR"] = str(job_data_dir)
    env["UNSPINE_VISION_CONCURRENCY"] = str(concurrency)
    env["UNSPINE_MAX_COST_USD"] = f"{max(0.01, max_book_cost_usd):.4f}"
    if epubcheck_jar is not None:
        env["EPUBCHECK_JAR"] = str(epubcheck_jar)
    env.update(env_overrides)
    return env


def _read_job_reviews(job_root: Path) -> dict[str, dict[str, int]]:
    """Read actual ReviewRequired events from cli_*/events.jsonl when available."""
    by_kind: dict[str, int] = {}
    by_rule: dict[str, int] = {}
    by_sev: dict[str, int] = {}
    if not job_root.is_dir():
        return {"by_kind": by_kind, "by_rule_key": by_rule, "by_severity": by_sev}
    ev_files = sorted(job_root.glob("cli_*/events.jsonl"), key=lambda p: p.stat().st_mtime, reverse=True)
    if not ev_files:
        return {"by_kind": by_kind, "by_rule_key": by_rule, "by_severity": by_sev}
    try:
        for raw in ev_files[0].read_text(encoding="utf-8", errors="ignore").splitlines():
            s = raw.strip()
            if not s:
                continue
            obj = json.loads(s)
            if obj.get("type") != "review_required":
                continue
            item = (obj.get("payload") or {}).get("item") or {}
            kind = str(item.get("kind") or "unknown")
            rule = str(item.get("auto_rule_key") or "unknown")
            sev = str(item.get("severity") or "unknown")
            by_kind[kind] = by_kind.get(kind, 0) + 1
            by_rule[rule] = by_rule.get(rule, 0) + 1
            by_sev[sev] = by_sev.get(sev, 0) + 1
    except Exception:
        pass
    return {"by_kind": by_kind, "by_rule_key": by_rule, "by_severity": by_sev}


def _extract_failed_checks(report_data: dict[str, Any]) -> dict[str, int]:
    """Count failed page checks in report.json (proxy when events.jsonl is unavailable)."""
    counts: dict[str, int] = {}
    for pg in report_data.get("pages") or []:
        for chk in pg.get("checks") or []:
            if not chk.get("passed", True):
                name = str(chk.get("name") or "unknown")
                # Collapse per-figure crop ID suffixes (e.g. crop_clips_content:p0003_fig_01)
                base_name = name.split(":", 1)[0]
                counts[base_name] = counts.get(base_name, 0) + 1
    return counts


def _completed_slice_metrics(rows: list[dict[str, Any]]) -> dict[str, Any]:
    """Aggregate dev-eval metrics over COMPLETED books ONLY — never folding timeouts/failures as 0.0."""
    n_total = len(rows)
    completed = [r for r in rows if r.get("exit_code") == 0]
    timeouts = sum(1 for r in rows if r.get("exit_code") == 124)
    failures = sum(1 for r in rows if r.get("exit_code") not in (0, 124))
    n_ok = len(completed)
    comp_mean = (
        round(sum(float(r["book_composite_100"]) for r in completed) / n_ok, 3)
        if n_ok > 0
        else None
    )
    return {
        "books": n_total,
        "ok_books": n_ok,
        "timeouts": timeouts,
        "failures": failures,
        "gate_zero_timeouts": timeouts == 0,
        "pages": sum(int(r.get("pages", 0)) for r in rows),
        "completed_pages": sum(int(r.get("pages", 0)) for r in completed),
        "completed_mean": comp_mean,
        "book_composite_100": comp_mean,
        "toc_chapter_f1": ev._mean_opt(completed, "toc_chapter_f1"),
        "toc_h1_f1": ev._mean_opt(completed, "toc_h1_f1"),
        "toc_full_f1": ev._mean_opt(completed, "toc_full_f1"),
        "cross_page_stitch_rate": ev._mean_opt(completed, "cross_page_stitch_rate"),
        "pos_stitch_rate": ev._mean_opt(completed, "cross_page_stitch_rate"),
        "neg_stitch_preserve_rate": ev._mean_opt(completed, "neg_non_stitch_acc")
        if any(r.get("neg_non_stitch_acc") is not None for r in completed)
        else ev._mean_opt(completed, "neg_stitch_preserve_rate"),
        "neg_non_stitch_acc": ev._mean_opt(completed, "neg_non_stitch_acc"),
        "stitch_score": ev._mean_opt(completed, "stitch_score"),
        "hf_leak_rate": ev._mean_opt(completed, "hf_leak_rate"),
        "sampled_text_nes": ev._mean_opt(completed, "sampled_text_nes"),
        "media_score": round(sum(float(r["media_score"]) for r in completed) / n_ok, 4) if n_ok else None,
        "footnote_bijection_rate": round(sum(float(r["footnote_bijection_rate"]) for r in completed) / n_ok, 4)
        if n_ok
        else None,
        "critical_numeric_recall": round(sum(float(r["critical_numeric_recall"]) for r in completed) / n_ok, 4)
        if n_ok
        else None,
        "epubcheck_pass_count": sum(1 for r in completed if r.get("epubcheck_passed")),
    }


def _compute_dev_gap(synth: dict[str, Any], real: dict[str, Any]) -> dict[str, float | None] | None:
    if synth.get("completed_mean") is None or real.get("completed_mean") is None:
        return None
    media_gap = (
        round(synth["media_score"] - real["media_score"], 4)
        if synth.get("media_score") is not None and real.get("media_score") is not None
        else None
    )
    return {
        "book_composite_100": round(synth["completed_mean"] - real["completed_mean"], 3),
        "toc_chapter_f1": ev._diff_opt(synth.get("toc_chapter_f1"), real.get("toc_chapter_f1")),
        "toc_h1_f1": ev._diff_opt(synth.get("toc_h1_f1"), real.get("toc_h1_f1")),
        "toc_full_f1": ev._diff_opt(synth.get("toc_full_f1"), real.get("toc_full_f1")),
        "cross_page_stitch_rate": ev._diff_opt(synth.get("cross_page_stitch_rate"), real.get("cross_page_stitch_rate")),
        "neg_non_stitch_acc": ev._diff_opt(synth.get("neg_non_stitch_acc"), real.get("neg_non_stitch_acc")),
        "stitch_score": ev._diff_opt(synth.get("stitch_score"), real.get("stitch_score")),
        "hf_leak_rate": ev._diff_opt(synth.get("hf_leak_rate"), real.get("hf_leak_rate")),
        "sampled_text_nes": ev._diff_opt(synth.get("sampled_text_nes"), real.get("sampled_text_nes")),
        "media_score": media_gap,
    }


def _merge_counts(rows: list[dict[str, Any]], field: str) -> dict[str, int]:
    merged: dict[str, int] = {}
    for r in rows:
        d = r.get(field) or {}
        for k, v in d.items():
            merged[str(k)] = merged.get(str(k), 0) + int(v)
    return dict(sorted(merged.items(), key=lambda kv: (-kv[1], kv[0])))


def _summarize_telemetry(rows: list[dict[str, Any]]) -> dict[str, Any]:
    n = len(rows)
    if n == 0:
        return {}
    completed_rows = [r for r in rows if r.get("exit_code") == 0]
    timeout_ids = [r["book_id"] for r in rows if r.get("exit_code") == 124]
    failed_ids = [r["book_id"] for r in rows if r.get("exit_code") not in (0, 124)]
    total_pages = sum(int(r.get("pages", 0)) for r in rows)
    completed_pages = sum(int(r.get("pages", 0)) for r in completed_rows)
    dig_completed = [r for r in completed_rows if not r.get("is_scanned")]
    scan_completed = [r for r in completed_rows if r.get("is_scanned")]
    dig_pages = sum(int(r.get("pages", 0)) for r in dig_completed)
    scan_pages = sum(int(r.get("pages", 0)) for r in scan_completed)
    dig_rev = sum(int(r.get("pending_reviews", 0)) for r in dig_completed)
    scan_rev = sum(int(r.get("pending_reviews", 0)) for r in scan_completed)
    total_rev = sum(int(r.get("pending_reviews", 0)) for r in completed_rows)

    total_cost = sum(float(r.get("cost_usd", 0.0)) for r in rows)
    total_ms = sum(int(r.get("elapsed_ms", 0)) for r in rows)
    elapsed_vals = sorted(int(r.get("elapsed_ms", 0)) for r in completed_rows)
    p50_ms = elapsed_vals[len(elapsed_vals) // 2] if elapsed_vals else 0
    return {
        "books": n,
        "ok_books": len(completed_rows),
        "timeouts": len(timeout_ids),
        "failures": len(failed_ids),
        "timeout_book_ids": timeout_ids,
        "failed_book_ids": failed_ids,
        "gate_zero_timeouts": len(timeout_ids) == 0,
        "total_pages": total_pages,
        "completed_pages": completed_pages,
        "total_cost_usd": round(total_cost, 6),
        "cost_per_page_usd": round(total_cost / total_pages, 6) if total_pages else 0.0,
        "tokens_in": sum(int(r.get("tokens_in", 0)) for r in rows),
        "tokens_out": sum(int(r.get("tokens_out", 0)) for r in rows),
        "reasoning_tokens": sum(int(r.get("reasoning_tokens", 0)) for r in rows),
        "cached_tokens": sum(int(r.get("cached_tokens", 0)) for r in rows),
        "native_fast_pages": sum(int(r.get("native_fast_pages", 0)) for r in rows),
        "vlm_pages": sum(int(r.get("vlm_pages", 0)) for r in rows),
        "fixed_raster_pages": sum(int(r.get("fixed_raster_pages", 0)) for r in rows),
        "skipped_pages": sum(int(r.get("skipped_pages", 0)) for r in rows),
        "degraded_pages": sum(int(r.get("degraded_pages", 0)) for r in rows),
        "pending_reviews": total_rev,
        "reviews_per_100p": round((total_rev / completed_pages) * 100.0, 2) if completed_pages else None,
        "digital_completed_pages": dig_pages,
        "digital_pending_reviews": dig_rev,
        "reviews_per_100p_digital": round((dig_rev / dig_pages) * 100.0, 2) if dig_pages else None,
        "scan_completed_pages": scan_pages,
        "scan_pending_reviews": scan_rev,
        "reviews_per_100p_scan": round((scan_rev / scan_pages) * 100.0, 2) if scan_pages else None,
        "reviews_by_kind": _merge_counts(completed_rows, "reviews_by_kind"),
        "reviews_by_rule_key": _merge_counts(completed_rows, "reviews_by_rule_key"),
        "reviews_by_severity": _merge_counts(completed_rows, "reviews_by_severity"),
        "failed_checks_by_name": _merge_counts(completed_rows, "failed_checks_by_name"),
        "total_elapsed_ms": total_ms,
        "ms_per_page": round(total_ms / total_pages, 1) if total_pages else 0.0,
        "book_p50_elapsed_ms": p50_ms,
        "tier_a_valid_count": sum(1 for r in rows if r.get("tier_a_valid")),
        "epubcheck_pass_count": sum(1 for r in rows if r.get("epubcheck_passed")),
        "epubcheck_fail_count": sum(1 for r in rows if r.get("epubcheck_status") == "failed"),
        "slot_ledger_ok_count": sum(1 for r in rows if r.get("slot_ledger_ok") is True),
    }


def _aggregate_all(rows: list[dict[str, Any]]) -> dict[str, Any]:
    dev_a = [r for r in rows if r.get("dev_split") == "dev-A"]
    dev_b = [r for r in rows if r.get("dev_split") == "dev-B"]
    synth = [r for r in rows if r.get("track") == "synthetic_exact"]
    real = [r for r in rows if r.get("track") == "real_public"]
    ko = [r for r in rows if r.get("lang") == "ko"]
    non_ko = [r for r in rows if r.get("lang") != "ko"]
    digital = [r for r in rows if not r.get("is_scanned")]
    scan = [r for r in rows if r.get("is_scanned")]

    synth_m = _completed_slice_metrics(synth)
    real_m = _completed_slice_metrics(real)
    gap = _compute_dev_gap(synth_m, real_m) if synth and real else None

    return {
        "all_dev": _completed_slice_metrics(rows),
        "dev_A": _completed_slice_metrics(dev_a),
        "dev_B": _completed_slice_metrics(dev_b),
        "synthetic_exact": synth_m,
        "real_public": real_m,
        "sim_to_real_gap": gap,
        "ko": _completed_slice_metrics(ko),
        "non_ko": _completed_slice_metrics(non_ko),
        "digital": _completed_slice_metrics(digital),
        "scan": _completed_slice_metrics(scan),
        "by_lang": {
            lg: _completed_slice_metrics([r for r in rows if r.get("lang") == lg])
            for lg in ("ko", "en", "ja", "zh_hans", "zh_hant")
        },
        "telemetry": _summarize_telemetry(rows),
    }


def _paired_completed(rows: list[dict[str, Any]], baseline_rows: list[dict[str, Any]], seed: int) -> dict[str, Any]:
    c_ok = [r for r in rows if r.get("exit_code") == 0]
    b_ok = [r for r in baseline_rows if r.get("exit_code") == 0]
    res = ev.paired_bootstrap_ci_wtl(c_ok, b_ok, seed=seed)
    c_ids = {r["book_id"] for r in rows}
    b_ids = {r["book_id"] for r in baseline_rows}
    res["excluded_incomplete"] = len((c_ids & b_ids) - ({r["book_id"] for r in c_ok} & {r["book_id"] for r in b_ok}))
    return res


def _compute_paired(
    rows: list[dict[str, Any]], baseline_rows: list[dict[str, Any]], baseline_id: str
) -> dict[str, Any]:
    return {
        "baseline_id": baseline_id,
        "all_dev": _paired_completed(rows, baseline_rows, seed=20261220),
        "dev_A": _paired_completed(
            [r for r in rows if r.get("dev_split") == "dev-A"], baseline_rows, seed=20261224
        ),
        "dev_B": _paired_completed(
            [r for r in rows if r.get("dev_split") == "dev-B"], baseline_rows, seed=20261225
        ),
        "synthetic_exact": _paired_completed(
            [r for r in rows if r.get("track") == "synthetic_exact"], baseline_rows, seed=20261221
        ),
        "real_public": _paired_completed(
            [r for r in rows if r.get("track") == "real_public"], baseline_rows, seed=20261222
        ),
        "ko": _paired_completed(
            [r for r in rows if r.get("lang") == "ko"], baseline_rows, seed=20261223
        ),
        "non_ko": _paired_completed(
            [r for r in rows if r.get("lang") != "ko"], baseline_rows, seed=20261226
        ),
        "digital": _paired_completed(
            [r for r in rows if not r.get("is_scanned")], baseline_rows, seed=20261227
        ),
        "scan": _paired_completed(
            [r for r in rows if r.get("is_scanned")], baseline_rows, seed=20261228
        ),
    }


def _fmt_opt3(v: float | None, signed: bool = False) -> str:
    if v is None:
        return "N/A"
    return f"{v:+.3f}" if signed else f"{v:.3f}"


def _fmt_opt_pct(v: float | None, signed: bool = False) -> str:
    if v is None:
        return "N/A"
    return f"{v * 100:+.1f}%p" if signed else f"{v * 100:.1f}%"


def _fmt_opt_f2(v: float | None) -> str:
    return "N/A" if v is None else f"{v:.2f}"


def _metric_row(label: str, s: dict[str, Any]) -> str:
    media_str = "N/A" if s.get("media_score") is None else f"{s['media_score'] * 100:.1f}%"
    crit_str = "N/A" if s.get("critical_numeric_recall") is None else f"{s['critical_numeric_recall'] * 100:.1f}%"
    cm = s.get("completed_mean")
    cm_str = f"**{cm:.2f}**" if cm is not None else "N/A"
    return (
        f"| {label} | {s['ok_books']}/{s['books']} | {s.get('timeouts', 0)}/{s.get('failures', 0)} | {s['pages']} | "
        f"{cm_str} | {_fmt_opt3(s['toc_chapter_f1'])} | {_fmt_opt3(s.get('toc_h1_f1'))} | "
        f"{_fmt_opt3(s.get('toc_full_f1'))} | {_fmt_opt_pct(s['cross_page_stitch_rate'])} | "
        f"{_fmt_opt_pct(s.get('neg_non_stitch_acc', s.get('neg_stitch_preserve_rate')))} | "
        f"{_fmt_opt_pct(s.get('stitch_score'))} | {_fmt_opt_pct(s['hf_leak_rate'])} | "
        f"{_fmt_opt3(s['sampled_text_nes'])} | {media_str} | {crit_str} | "
        f"{s['epubcheck_pass_count']}/{s['ok_books']} |"
    )


def _table_header() -> list[str]:
    return [
        "| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |",
        "|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|",
    ]


def render_markdown(payload: dict[str, Any]) -> str:
    agg = payload["summary"]
    tel = agg["telemetry"]
    lines: list[str] = []
    lines.append(f"# Corpus v2 Dev Evaluation — `{payload['exp_id']}` (`{payload['run_name']}`)")
    lines.append("")
    lines.append(f"- **Evaluated UTC:** `{payload['ts_utc']}`")
    lines.append(f"- **Binary Git SHA:** `{payload['binary_git_sha']}` (`{Path(payload['binary']).name}`)")
    lines.append(f"- **Model / Decisions:** `{payload['model']}` / `{payload['decisions_provider']}` (`{payload['decisions_model']}`)")
    lines.append(f"- **Concurrency / Timeout / Mode:** `UNSPINE_VISION_CONCURRENCY={payload['concurrency']}` / `{payload['timeout_s']}s` / `{'replay' if payload['replay'] else 'live'}`")
    lines.append(
        f"- **Ruler:** `{payload['ruler_version']}` "
        f"(Python SHA-256: `{payload.get('python_ruler_sha256', payload['ruler_sha256'])}`, "
        f"Rust SHA-256: `{payload.get('rust_ruler_sha256') or 'unavailable'}`)"
    )
    lines.append(
        f"- **Timeout Gate (`timeouts == 0`):** `{'PASS' if tel.get('gate_zero_timeouts') else 'FAIL'}` "
        f"(timeouts=`{tel.get('timeouts', 0)}`, failures=`{tel.get('failures', 0)}`; "
        f"means exclude incomplete runs — NEVER folded as `0.0`)"
    )
    lines.append(f"- **Dev Split SHA-256:** `{payload['dev_split_sha256']}` (`corpus/v2/dev_split.json`)")
    lines.append(
        f"- **EPUBCheck:** `{'enabled' if payload['epubcheck_jar_found'] else 'skipped_not_installed'}` "
        f"(pass `{tel.get('epubcheck_pass_count', 0)}/{tel.get('books', 0)}`, "
        f"fail `{tel.get('epubcheck_fail_count', 0)}`)"
    )
    lines.append(
        f"- **Total Spend / Latency:** `${tel.get('total_cost_usd', 0.0):.4f}` "
        f"(`${tel.get('cost_per_page_usd', 0.0):.5f}/p`, tokens `{tel.get('tokens_in', 0):,}` in / `{tel.get('tokens_out', 0):,}` out, "
        f"reasoning `{tel.get('reasoning_tokens', 0):,}`, cached `{tel.get('cached_tokens', 0):,}`) | "
        f"`{tel.get('total_elapsed_ms', 0) / 1000:.1f}s` total (`{tel.get('ms_per_page', 0.0):.0f} ms/p`, book p50 `{tel.get('book_p50_elapsed_ms', 0) / 1000:.1f}s`)"
    )
    lines.append("")

    # 1. All dev
    lines.append(f"## 1. All dev ({agg['all_dev']['books']} books)")
    lines.append("")
    lines.extend(_table_header())
    lines.append(_metric_row("**All dev**", agg["all_dev"]))
    lines.append("")

    # 2. dev-A vs dev-B
    lines.append(
        f"## 2. `dev-A` ({agg['dev_A']['books']} books — tuning) vs "
        f"`dev-B` ({agg['dev_B']['books']} books — GATE-1 holdout)"
    )
    lines.append("")
    lines.extend(_table_header())
    lines.append(_metric_row("`dev-A` (tuning)", agg["dev_A"]))
    lines.append(_metric_row("`dev-B` (GATE-1 holdout)", agg["dev_B"]))
    lines.append("")

    # 3. Track A vs Track B + Sim-to-Real Gap
    lines.append("## 3. Track A (`synthetic_exact`) vs Track B (`real_public`) + Sim-to-Real Gap")
    lines.append("")
    lines.extend(_table_header())
    lines.append(_metric_row("Track A: `synthetic_exact`", agg["synthetic_exact"]))
    lines.append(_metric_row("Track B: `real_public`", agg["real_public"]))
    g = agg.get("sim_to_real_gap")
    if g:
        media_g = "N/A" if g.get("media_score") is None else f"{g['media_score'] * 100:+.1f}%p"
        lines.append(
            f"| **Sim-to-Real Gap (`Synth - Real`)** | — | — | — | "
            f"**{g['book_composite_100']:+.2f}** | {_fmt_opt3(g['toc_chapter_f1'], signed=True)} | "
            f"{_fmt_opt3(g.get('toc_h1_f1'), signed=True)} | {_fmt_opt3(g.get('toc_full_f1'), signed=True)} | "
            f"{_fmt_opt_pct(g['cross_page_stitch_rate'], signed=True)} | "
            f"{_fmt_opt_pct(g.get('neg_non_stitch_acc'), signed=True)} | "
            f"{_fmt_opt_pct(g.get('stitch_score'), signed=True)} | "
            f"{_fmt_opt_pct(g['hf_leak_rate'], signed=True)} | {_fmt_opt3(g['sampled_text_nes'], signed=True)} | "
            f"{media_g} | — | — |"
        )
    lines.append("")

    # 4. Korean vs Non-Korean, By Lang, Digital vs Scan
    lines.append("## 4. Korean Subtotal vs Non-Korean, Languages, and Digital vs Scan")
    lines.append("")
    lines.extend(_table_header())
    lines.append(_metric_row("**Korean (`ko`)**", agg["ko"]))
    lines.append(_metric_row("Non-Korean (`en/ja/zh`)", agg["non_ko"]))
    lines.append(_metric_row("Digital native", agg["digital"]))
    lines.append(_metric_row("Scan (incl. 2-up & real_layout)", agg["scan"]))
    for lg in ("ko", "en", "ja", "zh_hans", "zh_hant"):
        st = agg["by_lang"][lg]
        if st["books"] > 0:
            lines.append(_metric_row(f"lang=`{lg}`", st))
    lines.append("")

    # 5. Routing, Reviews, Latency & Cost
    lines.append("## 5. Routing, Reliability & Cost Telemetry")
    lines.append("")
    lines.append("| Metric | Value |")
    lines.append("|---|---:|")
    lines.append(f"| NativeFast pages | {tel.get('native_fast_pages', 0)} |")
    lines.append(f"| VLM pages | {tel.get('vlm_pages', 0)} |")
    lines.append(f"| FixedRaster pages | {tel.get('fixed_raster_pages', 0)} |")
    lines.append(f"| Skipped blank pages | {tel.get('skipped_pages', 0)} |")
    lines.append(f"| Degraded pages | {tel.get('degraded_pages', 0)} |")
    lines.append(f"| Timeouts / Failures (excluded from means) | `{tel.get('timeouts', 0)}` / `{tel.get('failures', 0)}` (gate `timeouts==0`: `{'PASS' if tel.get('gate_zero_timeouts') else 'FAIL'}`) |")
    if tel.get("timeout_book_ids"):
        lines.append(f"| Timeout book IDs | {', '.join(f'`{b}`' for b in tel['timeout_book_ids'])} |")
    if tel.get("failed_book_ids"):
        lines.append(f"| Failed book IDs | {', '.join(f'`{b}`' for b in tel['failed_book_ids'])} |")
    lines.append(
        f"| Pending HITL reviews (All / completed pages) | {tel.get('pending_reviews', 0)} / {tel.get('completed_pages', 0)}p "
        f"(**{_fmt_opt_f2(tel.get('reviews_per_100p'))}** / 100p) |"
    )
    lines.append(
        f"| `reviews_per_100p` — Digital | {tel.get('digital_pending_reviews', 0)} / {tel.get('digital_completed_pages', 0)}p "
        f"(**{_fmt_opt_f2(tel.get('reviews_per_100p_digital'))}** / 100p) |"
    )
    lines.append(
        f"| `reviews_per_100p` — Scan | {tel.get('scan_pending_reviews', 0)} / {tel.get('scan_completed_pages', 0)}p "
        f"(**{_fmt_opt_f2(tel.get('reviews_per_100p_scan'))}** / 100p) |"
    )
    lines.append(f"| Tier-A valid EPUBs | {tel.get('tier_a_valid_count', 0)}/{tel.get('books', 0)} |")
    lines.append(f"| EPUBCheck passed / failed | {tel.get('epubcheck_pass_count', 0)} / {tel.get('epubcheck_fail_count', 0)} |")
    lines.append(f"| `slot_ledger_ok` | {tel.get('slot_ledger_ok_count', 0)}/{tel.get('books', 0)} |")
    lines.append(f"| Total spend (USD) | `${tel.get('total_cost_usd', 0.0):.4f}` (`${tel.get('cost_per_page_usd', 0.0):.5f}/p`) |")
    lines.append(f"| Tokens in / out / reasoning / cached | `{tel.get('tokens_in', 0):,}` / `{tel.get('tokens_out', 0):,}` / `{tel.get('reasoning_tokens', 0):,}` / `{tel.get('cached_tokens', 0):,}` |")
    lines.append(f"| Total / per-page / p50 book time | `{tel.get('total_elapsed_ms', 0) / 1000:.1f}s` / `{tel.get('ms_per_page', 0.0):.0f} ms/p` / `{tel.get('book_p50_elapsed_ms', 0) / 1000:.1f}s` |")
    lines.append("")

    rbk = tel.get("reviews_by_kind") or {}
    if rbk:
        lines.append("### Review Kind Breakdown (`events.jsonl`)")
        lines.append("")
        lines.append("| `review_kind` | Count |")
        lines.append("|---|---:|")
        for k, v in rbk.items():
            lines.append(f"| `{k}` | {v} |")
        lines.append("")
    fck = tel.get("failed_checks_by_name") or {}
    if fck:
        lines.append("### Failed Page Check Breakdown (`report.json` proxy)")
        lines.append("")
        lines.append("| Check Name | Count |")
        lines.append("|---|---:|")
        for k, v in fck.items():
            lines.append(f"| `{k}` | {v} |")
        lines.append("")

    # 6. Paired bootstrap (optional)
    if payload.get("paired_vs_baseline"):
        pb = payload["paired_vs_baseline"]
        lines.append(f"## 6. Paired Bootstrap 95% CI & W-T-L vs `{pb['baseline_id']}`")
        lines.append("")
        lines.append(f"> {ev.BOOTSTRAP_RESAMPLES:,} resamples; tie band `|Δ| < {ev.TIE_BAND}` Book/100.")
        lines.append("")
        lines.append("| Slice | Paired | Mean Δ | 95% CI | W-T-L | Verdict |")
        lines.append("|---|---:|---:|---:|---:|---|")
        for label, key in [
            ("All dev", "all_dev"),
            ("`dev-A`", "dev_A"),
            ("`dev-B` (holdout)", "dev_B"),
            ("`synthetic_exact`", "synthetic_exact"),
            ("`real_public`", "real_public"),
            ("`ko`", "ko"),
            ("Non-`ko`", "non_ko"),
            ("Digital", "digital"),
            ("Scan", "scan"),
        ]:
            st = pb[key]
            lines.append(
                f"| {label} | {st['paired_books']} | {st['mean_delta']:+.2f} | "
                f"[{st['ci_lo']:+.2f}, {st['ci_hi']:+.2f}] | {st['wins']}-{st['ties']}-{st['losses']} | "
                f"**{st['verdict']}** |"
            )
        lines.append("")

    # 7. Per-book detail
    lines.append("## 7. Per-Book Scores & Telemetry")
    lines.append("")
    lines.append(
        "| Book ID | Split | Track | Lang | Mode | P | Status | **Book/100** | TOC | H1 | Full | Pos% | Neg% | Stitch | HF% | NES | Media | CritNum | NF/VLM/FR | Deg | Rev | Cost | Sec | EC |"
    )
    lines.append(
        "|---|---|---|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---|"
    )
    for r in payload["books"]:
        mode = "2up-scan" if r.get("is_two_up_spread") else ("scan" if r.get("is_scanned") else "digital")
        route = f"{r.get('native_fast_pages', 0)}/{r.get('vlm_pages', 0)}/{r.get('fixed_raster_pages', 0)}"
        ec_code = int(r.get("exit_code", 0))
        status = "OK" if ec_code == 0 else ("TIMEOUT" if ec_code == 124 else f"FAIL({ec_code})")
        bscore = f"**{r['book_composite_100']:.2f}**" if ec_code == 0 else "EXCL"
        lines.append(
            f"| `{r['book_id']}` | `{r.get('dev_split', '?')}` | "
            f"{'synth' if r['track'] == 'synthetic_exact' else 'real'} | `{r['lang']}` | {mode} | "
            f"{r['pages']} | {status} | {bscore} | {_fmt_opt3(r['toc_chapter_f1'])} | "
            f"{_fmt_opt3(r.get('toc_h1_f1'))} | {_fmt_opt3(r.get('toc_full_f1'))} | "
            f"{_fmt_opt_pct(r['cross_page_stitch_rate'])} | "
            f"{_fmt_opt_pct(r.get('neg_non_stitch_acc', r.get('neg_stitch_preserve_rate')))} | "
            f"{_fmt_opt_pct(r.get('stitch_score'))} | {_fmt_opt_pct(r['hf_leak_rate'])} | "
            f"{_fmt_opt3(r['sampled_text_nes'])} | {r['media_score'] * 100:.1f}% | "
            f"{r['critical_numeric_recall'] * 100:.1f}% | {route} | {r.get('degraded_pages', 0)} | "
            f"{r.get('pending_reviews', 0)} | ${r.get('cost_usd', 0.0):.4f} | {r.get('elapsed_ms', 0) / 1000:.1f} | "
            f"`{r['epubcheck_status']}` |"
        )
    lines.append("")
    return "\n".join(lines)


def _save_outputs(out_dir: Path, payload: dict[str, Any], out_md: Path | None) -> str:
    out_dir.mkdir(parents=True, exist_ok=True)
    scores_path = out_dir / "scores.json"
    scores_path.write_text(json.dumps(payload, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    md = render_markdown(payload)
    (out_dir / "report.md").write_text(md, encoding="utf-8")
    if out_md is not None:
        out_md.parent.mkdir(parents=True, exist_ok=True)
        out_md.write_text(md, encoding="utf-8")
    return md


def _parse_env_overrides(items: list[str]) -> dict[str, str]:
    out: dict[str, str] = {}
    for item in items:
        if "=" not in item:
            raise ValueError(f"Invalid --env entry (expected KEY=VAL): {item!r}")
        k, v = item.split("=", 1)
        out[k.strip()] = v
    return out


def _convert_and_score_book(
    *,
    entry: dict[str, Any],
    binary: Path,
    base_env: dict[str, str],
    out_dir: Path,
    ai_cache_dir: Path,
    jobs_root: Path,
    epubcheck_jar: Path | None,
    concurrency: int,
    timeout_s: int,
    remaining_run_budget: float,
    replay: bool,
    extra_args: list[str],
    env_overrides: dict[str, str],
    exp_id: str,
    run_name: str,
    model_label: str,
    score_only: bool,
    prev_row: dict[str, Any] | None = None,
) -> dict[str, Any]:
    bid = entry["book_id"]
    pdf_path = DEV_DIR / f"{bid}.pdf"
    truth_path = DEV_DIR / f"{bid}.truth.json"
    if not truth_path.is_file():
        raise FileNotFoundError(f"Missing truth file: {truth_path}")
    truth = json.loads(truth_path.read_text(encoding="utf-8"))

    epub_dir = out_dir / "epubs"
    rep_dir = out_dir / "reports"
    log_dir = out_dir / "logs"
    epub_dir.mkdir(parents=True, exist_ok=True)
    rep_dir.mkdir(parents=True, exist_ok=True)
    log_dir.mkdir(parents=True, exist_ok=True)

    out_epub = epub_dir / f"{bid}.epub"
    out_report = rep_dir / f"{bid}.report.json"
    out_log = log_dir / f"{bid}.log"
    job_data_dir = jobs_root / bid

    exit_code = 0
    wall_ms = 0
    err_note = ""

    if not score_only:
        if not pdf_path.is_file():
            raise FileNotFoundError(f"Missing dev PDF: {pdf_path}")
        if out_epub.exists():
            out_epub.unlink()
        if out_report.exists():
            out_report.unlink()
        if job_data_dir.exists():
            shutil.rmtree(job_data_dir, ignore_errors=True)
        job_data_dir.mkdir(parents=True, exist_ok=True)

        env = _build_subprocess_env(
            base_env=base_env,
            ai_cache_dir=ai_cache_dir,
            job_data_dir=job_data_dir,
            concurrency=concurrency,
            max_book_cost_usd=remaining_run_budget,
            epubcheck_jar=epubcheck_jar,
            env_overrides=env_overrides,
        )
        cmd = [
            str(binary),
            "convert",
            str(pdf_path),
            "-o",
            str(out_epub),
            "--report",
            str(out_report),
        ]
        if replay:
            cmd.append("--replay")
        cmd.extend(extra_args)

        t0 = time.monotonic()
        try:
            proc = subprocess.run(
                cmd,
                env=env,
                capture_output=True,
                text=True,
                timeout=timeout_s,
                check=False,
            )
            wall_ms = int((time.monotonic() - t0) * 1000)
            exit_code = proc.returncode
            out_log.write_text(
                f"=== CMD ===\n{' '.join(cmd)}\n\n=== EXIT {exit_code} ({wall_ms}ms) ===\n\n"
                f"=== STDOUT ===\n{proc.stdout}\n\n=== STDERR ===\n{proc.stderr}\n",
                encoding="utf-8",
            )
            if exit_code != 0:
                err_note = f"exit={exit_code}"
        except subprocess.TimeoutExpired as exc:
            wall_ms = int((time.monotonic() - t0) * 1000)
            exit_code = 124
            err_note = f"timeout_{timeout_s}s"
            out_s = exc.stdout.decode("utf-8", errors="ignore") if isinstance(exc.stdout, bytes) else (exc.stdout or "")
            err_s = exc.stderr.decode("utf-8", errors="ignore") if isinstance(exc.stderr, bytes) else (exc.stderr or "")
            out_log.write_text(
                f"=== CMD ===\n{' '.join(cmd)}\n\n=== TIMEOUT ({wall_ms}ms) ===\n\n"
                f"=== STDOUT ===\n{out_s}\n\n=== STDERR ===\n{err_s}\n",
                encoding="utf-8",
            )

    # Parse report + snapshot telemetry
    report_data: dict[str, Any] = {}
    if out_report.is_file():
        try:
            report_data = json.loads(out_report.read_text(encoding="utf-8"))
        except Exception:
            report_data = {}
    tel = report_data.get("telemetry") or {}
    snap = _read_job_snapshot(job_data_dir)
    job_reviews = _read_job_reviews(job_data_dir)
    failed_checks = _extract_failed_checks(report_data)

    cost_tel = float(tel.get("total_cost_usd") or 0.0)
    cost_rep = float((report_data.get("cost_by_tier_usd") or {}).get("total_usd") or 0.0)
    cost_snap = float(snap.get("cost_usd") or 0.0)
    cost_usd = max(cost_tel, cost_rep, cost_snap)
    if score_only and prev_row is not None and not report_data:
        cost_usd = float(prev_row.get("cost_usd") or 0.0)
    tokens_in = int(tel.get("tokens_in") or (prev_row.get("tokens_in") if (score_only and prev_row) else 0) or 0)
    tokens_out = int(tel.get("tokens_out") or (prev_row.get("tokens_out") if (score_only and prev_row) else 0) or 0)
    reasoning_tokens = int(tel.get("reasoning_tokens") or (prev_row.get("reasoning_tokens") if (score_only and prev_row) else 0) or 0)
    cached_tokens = int(tel.get("cached_tokens") or (prev_row.get("cached_tokens") if (score_only and prev_row) else 0) or 0)
    elapsed_ms = int(tel.get("elapsed_ms") or wall_ms or (prev_row.get("elapsed_ms") if (score_only and prev_row) else 0) or 0)
    pending_reviews = int(
        snap.get("pending_reviews")
        if snap.get("pending_reviews") is not None
        else ((prev_row.get("pending_reviews") if (score_only and prev_row) else 0) or 0)
    )
    degraded_pages = len(report_data.get("degraded_pages") or [])
    slot_ledger_ok = report_data.get("slot_ledger_ok")
    if not score_only and not replay:
        note = f"{run_name}:{bid}" + (f":{err_note}" if err_note else ":ok")
        api_client.log_cli_spend(
            exp_id=exp_id,
            model=model_label,
            cost_usd=cost_usd,
            prompt_tokens=tokens_in,
            completion_tokens=tokens_out,
            latency_ms=elapsed_ms,
            note=note,
        )

    # Score EPUB using eval-ruler-v2.1 (preserving original exit_code on score_only misses)
    if exit_code == 0 and out_epub.is_file():
        score = ev.score_book_epub_v2(truth, out_epub, epubcheck_jar)
        epub_stats = extract_epub_stats(out_epub)
    elif score_only and out_epub.is_file():
        score = ev.score_book_epub_v2(truth, out_epub, epubcheck_jar)
        epub_stats = extract_epub_stats(out_epub)
    else:
        miss_ec = (
            int(prev_row.get("exit_code", 1))
            if (score_only and prev_row is not None and int(prev_row.get("exit_code", 0)) != 0)
            else (exit_code or 1)
        )
        score = ev.zero_score_for_missing(truth, exit_code=miss_ec)
        epub_stats = {}

    score.update(
        {
            "dev_split": entry["dev_split"],
            "is_two_up_spread": bool(entry.get("is_two_up_spread", False)),
            "logical_pages": int(entry.get("logical_pages", entry["pages"])),
            "cost_usd": round(cost_usd, 6),
            "tokens_in": tokens_in,
            "tokens_out": tokens_out,
            "reasoning_tokens": reasoning_tokens,
            "cached_tokens": cached_tokens,
            "native_fast_pages": int(tel.get("native_fast_pages") or 0),
            "vlm_pages": int(tel.get("vlm_pages") or 0),
            "fixed_raster_pages": int(tel.get("fixed_raster_pages") or 0),
            "skipped_pages": int(tel.get("skipped_pages") or 0),
            "degraded_pages": degraded_pages,
            "pending_reviews": pending_reviews,
            "reviews_by_kind": job_reviews["by_kind"],
            "reviews_by_rule_key": job_reviews["by_rule_key"],
            "reviews_by_severity": job_reviews["by_severity"],
            "failed_checks_by_name": failed_checks,
            "slot_ledger_ok": slot_ledger_ok,
            "elapsed_ms": elapsed_ms,
            "wall_ms": wall_ms,
            "job_status": snap.get("status") or (prev_row.get("job_status") if (score_only and prev_row) else None),
            "report_epubcheck_status": report_data.get("epubcheck_status"),
            "error": err_note or (prev_row.get("error") if (score_only and prev_row) else None),
            "epub_path": str(out_epub) if out_epub.is_file() else None,
            "epub_stats": epub_stats,
        }
    )
    return score


def main() -> int:
    parser = argparse.ArgumentParser(description="Evaluate unspine on corpus/v2/dev/ (24 books).")
    parser.add_argument("--run-name", required=True, help="Output folder name under bench/research/raw/ and cache/.")
    parser.add_argument("--exp-id", required=True, help="Experiment ID logged into bench/spend.jsonl.")
    parser.add_argument("--binary", default=str(REPO_ROOT / "target" / "release" / "unspine"))
    parser.add_argument("--split", choices=("all", "dev-A", "dev-B"), default="all")
    parser.add_argument("--books", default="", help="Optional comma-separated subset of dev book_ids.")
    parser.add_argument("--concurrency", type=int, default=2, help="UNSPINE_VISION_CONCURRENCY override.")
    parser.add_argument("--timeout-s", type=int, default=360, help="Per-book timeout in seconds.")
    parser.add_argument("--max-cost-usd", type=float, default=0.85, help="Hard per-run spend cap in USD.")
    parser.add_argument("--baseline", default="", help="Optional baseline scores.json for paired CI + W-T-L.")
    parser.add_argument("--out-dir", default="", help="Override output dir (default: bench/research/raw/<run-name>).")
    parser.add_argument("--cache-dir", default="", help="Override cache dir (default: bench/research/cache/<run-name>).")
    parser.add_argument("--out-md", default="", help="Optional extra Markdown output path.")
    parser.add_argument("--replay", action="store_true", help="Run unspine convert with --replay (zero API calls).")
    parser.add_argument("--skip-existing", action="store_true", help="Reuse already scored entries from scores.json.")
    parser.add_argument("--score-only", action="store_true", help="Skip conversion and re-score existing EPUBs.")
    parser.add_argument("--no-epubcheck", action="store_true", help="Skip W3C EPUBCheck jar invocation.")
    parser.add_argument("--env", action="append", default=[], help="Extra KEY=VAL env override (repeatable).")
    parser.add_argument("--extra-args", nargs=argparse.REMAINDER, default=[], help="Extra args passed to `unspine convert`.")
    args = parser.parse_args()

    binary = Path(args.binary).resolve()
    if not args.score_only and not binary.is_file():
        raise FileNotFoundError(f"Binary not found: {binary}")

    out_dir = Path(args.out_dir).resolve() if args.out_dir else (REPO_ROOT / "bench" / "research" / "raw" / args.run_name)
    cache_dir = Path(args.cache_dir).resolve() if args.cache_dir else (REPO_ROOT / "bench" / "research" / "cache" / args.run_name)
    out_md = Path(args.out_md).resolve() if args.out_md else None
    ai_cache_dir = cache_dir / "ai_cache"
    jobs_root = cache_dir / "jobs"
    ai_cache_dir.mkdir(parents=True, exist_ok=True)
    jobs_root.mkdir(parents=True, exist_ok=True)

    env_overrides = _parse_env_overrides(args.env)
    extra_args = list(args.extra_args)
    if extra_args and extra_args[0] == "--":
        extra_args = extra_args[1:]

    base_env = api_client._load_dotenv()
    raw_model = env_overrides.get("UNSPINE_VISION_MODEL", base_env.get("UNSPINE_VISION_MODEL", "unknown"))
    model_label = _strip_model_prefix(raw_model)
    decisions_provider = env_overrides.get("UNSPINE_DECISIONS_PROVIDER", base_env.get("UNSPINE_DECISIONS_PROVIDER", "liquid"))
    decisions_model = _strip_model_prefix(
        env_overrides.get("UNSPINE_DECISIONS_MODEL", base_env.get("UNSPINE_DECISIONS_MODEL", "unknown"))
    )

    epubcheck_jar = None if args.no_epubcheck else find_epubcheck_jar()
    if not args.no_epubcheck and epubcheck_jar is None:
        print("WARN: EPUBCheck jar not found; epubcheck will report skipped_not_installed", flush=True)

    book_filter = {b.strip() for b in args.books.split(",") if b.strip()} or None
    split_sha, books = load_dev_books(split_filter=args.split, book_filter=book_filter)

    baseline_rows: list[dict[str, Any]] | None = None
    baseline_id = "baseline"
    if args.baseline:
        bp = Path(args.baseline).resolve()
        bdata = json.loads(bp.read_text(encoding="utf-8"))
        baseline_rows = bdata["books"]
        baseline_id = bdata.get("exp_id") or bdata.get("run_name") or bp.stem

    existing_by_id: dict[str, dict[str, Any]] = {}
    scores_path = out_dir / "scores.json"
    if (args.skip_existing or args.score_only) and scores_path.is_file():
        try:
            prev = json.loads(scores_path.read_text(encoding="utf-8"))
            for row in prev.get("books", []):
                existing_by_id[row["book_id"]] = row
        except Exception:
            existing_by_id = {}

    results_by_id: dict[str, dict[str, Any]] = dict(existing_by_id) if args.skip_existing else {}
    run_spend = sum(float(r.get("cost_usd", 0.0)) for r in results_by_id.values())

    print(
        f"[{args.exp_id}] run={args.run_name} books={len(books)} split={args.split} "
        f"model={model_label} conc={args.concurrency} cap=${args.max_cost_usd:.2f} "
        f"epubcheck={'ON' if epubcheck_jar else 'OFF'}",
        flush=True,
    )

    for idx, entry in enumerate(books, start=1):
        bid = entry["book_id"]
        if args.skip_existing and bid in existing_by_id:
            prev_row = existing_by_id[bid]
            prev_epub = prev_row.get("epub_path")
            if prev_row.get("exit_code") == 0 and prev_epub and Path(prev_epub).is_file():
                print(
                    f"  [{idx:02d}/{len(books):02d}] SKIP {bid} (already scored: "
                    f"{prev_row['book_composite_100']:.2f}, ${prev_row.get('cost_usd', 0.0):.4f})",
                    flush=True,
                )
                continue

        remaining = args.max_cost_usd - run_spend
        if not args.score_only and not args.replay:
            if remaining <= 0.01:
                raise api_client.BudgetExceededError(
                    f"Run cap reached for {args.run_name}: ${run_spend:.4f} / ${args.max_cost_usd:.2f}"
                )
            api_client._check_budget_locked(reserve_usd=min(0.05, remaining))

        print(
            f"  [{idx:02d}/{len(books):02d}] RUN  {bid} ({entry['dev_split']}, "
            f"{entry['lang']}, {entry['pages']}p, {'scan' if entry['is_scanned'] else 'digital'}) "
            f"[rem=${remaining:.3f}]",
            flush=True,
        )

        row = _convert_and_score_book(
            entry=entry,
            binary=binary,
            base_env=base_env,
            out_dir=out_dir,
            ai_cache_dir=ai_cache_dir,
            jobs_root=jobs_root,
            epubcheck_jar=epubcheck_jar,
            concurrency=args.concurrency,
            timeout_s=args.timeout_s,
            remaining_run_budget=max(0.02, remaining),
            replay=args.replay,
            extra_args=extra_args,
            env_overrides=env_overrides,
            exp_id=args.exp_id,
            run_name=args.run_name,
            model_label=model_label,
            score_only=args.score_only,
            prev_row=existing_by_id.get(bid),
        )
        results_by_id[bid] = row
        if not args.score_only and not args.replay:
            run_spend += float(row.get("cost_usd", 0.0))

        print(
            f"    -> ec={row['exit_code']} Book/100={row['book_composite_100']:.2f} "
            f"TOC={_fmt_opt3(row['toc_chapter_f1'])}(H1={_fmt_opt3(row.get('toc_h1_f1'))},Full={_fmt_opt3(row.get('toc_full_f1'))}) "
            f"Stitch={_fmt_opt_pct(row.get('stitch_score'))}(+{_fmt_opt_pct(row['cross_page_stitch_rate'])},-{_fmt_opt_pct(row.get('neg_non_stitch_acc'))}) "
            f"NES={_fmt_opt3(row['sampled_text_nes'])} "
            f"HF={_fmt_opt_pct(row['hf_leak_rate'])} NF/VLM/FR={row['native_fast_pages']}/{row['vlm_pages']}/{row['fixed_raster_pages']} "
            f"deg={row['degraded_pages']} rev={row['pending_reviews']} EC={row['epubcheck_status']} "
            f"${row['cost_usd']:.4f} {row['elapsed_ms']/1000:.1f}s (run_sum=${run_spend:.4f})",
            flush=True,
        )

        ordered_rows = [results_by_id[k] for k in sorted(results_by_id)]
        payload = {
            "run_name": args.run_name,
            "exp_id": args.exp_id,
            "ts_utc": _utc_now_iso(),
            "binary": str(binary),
            "binary_git_sha": _git_short_sha(),
            "model": model_label,
            "decisions_provider": decisions_provider,
            "decisions_model": decisions_model,
            "concurrency": args.concurrency,
            "timeout_s": args.timeout_s,
            "replay": args.replay,
            "extra_args": extra_args,
            "ruler_version": ev.RULER_VERSION,
            "ruler_sha256": ev.python_ruler_sha256(),
            "python_ruler_sha256": ev.python_ruler_sha256(),
            "rust_ruler_sha256": ev.rust_ruler_sha256(),
            "dev_split_sha256": split_sha,
            "split_filter": args.split,
            "epubcheck_jar_found": epubcheck_jar is not None,
            "summary": _aggregate_all(ordered_rows),
            "paired_vs_baseline": (
                _compute_paired(ordered_rows, baseline_rows, baseline_id)
                if baseline_rows is not None
                else None
            ),
            "books": ordered_rows,
        }
        _save_outputs(out_dir, payload, out_md)

    ordered_rows = [results_by_id[k] for k in sorted(results_by_id)]
    final_payload = {
        "run_name": args.run_name,
        "exp_id": args.exp_id,
        "ts_utc": _utc_now_iso(),
        "binary": str(binary),
        "binary_git_sha": _git_short_sha(),
        "model": model_label,
        "decisions_provider": decisions_provider,
        "decisions_model": decisions_model,
        "concurrency": args.concurrency,
        "timeout_s": args.timeout_s,
        "replay": args.replay,
        "extra_args": extra_args,
        "ruler_version": ev.RULER_VERSION,
        "ruler_sha256": ev.python_ruler_sha256(),
        "python_ruler_sha256": ev.python_ruler_sha256(),
        "rust_ruler_sha256": ev.rust_ruler_sha256(),
        "dev_split_sha256": split_sha,
        "split_filter": args.split,
        "epubcheck_jar_found": epubcheck_jar is not None,
        "summary": _aggregate_all(ordered_rows),
        "paired_vs_baseline": (
            _compute_paired(ordered_rows, baseline_rows, baseline_id)
            if baseline_rows is not None
            else None
        ),
        "books": ordered_rows,
    }
    md = _save_outputs(out_dir, final_payload, out_md)
    print("\n" + md, flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
