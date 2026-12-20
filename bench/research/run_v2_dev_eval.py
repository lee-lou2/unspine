#!/usr/bin/env python3
"""Reusable live/replay evaluator for Corpus v2 dev (24 books, dev-A + dev-B).

Strictly restricted to `corpus/v2/dev/` and `corpus/v2/dev_split.json`.
Never accesses `corpus/v2/test/`.

Reuses frozen `eval-ruler-v2.0` scoring helpers from `bench/research/eval_sealed_v2.py`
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


def _summarize_telemetry(rows: list[dict[str, Any]]) -> dict[str, Any]:
    n = len(rows)
    if n == 0:
        return {}
    total_pages = sum(int(r.get("pages", 0)) for r in rows)
    total_cost = sum(float(r.get("cost_usd", 0.0)) for r in rows)
    total_ms = sum(int(r.get("elapsed_ms", 0)) for r in rows)
    elapsed_vals = sorted(int(r.get("elapsed_ms", 0)) for r in rows if r.get("exit_code") == 0)
    p50_ms = elapsed_vals[len(elapsed_vals) // 2] if elapsed_vals else 0
    return {
        "books": n,
        "ok_books": sum(1 for r in rows if r.get("exit_code") == 0),
        "failed_books": sum(1 for r in rows if r.get("exit_code") != 0),
        "total_pages": total_pages,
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
        "pending_reviews": sum(int(r.get("pending_reviews", 0)) for r in rows),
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

    synth_m = ev.mean_metrics(synth)
    real_m = ev.mean_metrics(real)
    gap = ev.compute_sim_to_real_gap(synth_m, real_m) if synth and real else None

    return {
        "all_dev": ev.mean_metrics(rows),
        "dev_A": ev.mean_metrics(dev_a),
        "dev_B": ev.mean_metrics(dev_b),
        "synthetic_exact": synth_m,
        "real_public": real_m,
        "sim_to_real_gap": gap,
        "ko": ev.mean_metrics(ko),
        "non_ko": ev.mean_metrics(non_ko),
        "digital": ev.mean_metrics(digital),
        "scan": ev.mean_metrics(scan),
        "by_lang": {
            lg: ev.mean_metrics([r for r in rows if r.get("lang") == lg])
            for lg in ("ko", "en", "ja", "zh_hans", "zh_hant")
        },
        "telemetry": _summarize_telemetry(rows),
    }


def _compute_paired(
    rows: list[dict[str, Any]], baseline_rows: list[dict[str, Any]], baseline_id: str
) -> dict[str, Any]:
    return {
        "baseline_id": baseline_id,
        "all_dev": ev.paired_bootstrap_ci_wtl(rows, baseline_rows, seed=20261220),
        "dev_A": ev.paired_bootstrap_ci_wtl(
            [r for r in rows if r.get("dev_split") == "dev-A"], baseline_rows, seed=20261224
        ),
        "dev_B": ev.paired_bootstrap_ci_wtl(
            [r for r in rows if r.get("dev_split") == "dev-B"], baseline_rows, seed=20261225
        ),
        "synthetic_exact": ev.paired_bootstrap_ci_wtl(
            [r for r in rows if r.get("track") == "synthetic_exact"], baseline_rows, seed=20261221
        ),
        "real_public": ev.paired_bootstrap_ci_wtl(
            [r for r in rows if r.get("track") == "real_public"], baseline_rows, seed=20261222
        ),
        "ko": ev.paired_bootstrap_ci_wtl(
            [r for r in rows if r.get("lang") == "ko"], baseline_rows, seed=20261223
        ),
        "non_ko": ev.paired_bootstrap_ci_wtl(
            [r for r in rows if r.get("lang") != "ko"], baseline_rows, seed=20261226
        ),
        "digital": ev.paired_bootstrap_ci_wtl(
            [r for r in rows if not r.get("is_scanned")], baseline_rows, seed=20261227
        ),
        "scan": ev.paired_bootstrap_ci_wtl(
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


def _metric_row(label: str, s: dict[str, Any]) -> str:
    return (
        f"| {label} | {s['ok_books']}/{s['books']} | {s['pages']} | "
        f"**{s['book_composite_100']:.2f}** | {_fmt_opt3(s['toc_chapter_f1'])} | "
        f"{_fmt_opt_pct(s['cross_page_stitch_rate'])} | "
        f"{_fmt_opt_pct(s['neg_stitch_preserve_rate'])} | "
        f"{_fmt_opt_pct(s['hf_leak_rate'])} | {_fmt_opt3(s['sampled_text_nes'])} | "
        f"{s['media_score'] * 100:.1f}% | {s['critical_numeric_recall'] * 100:.1f}% | "
        f"{s['epubcheck_pass_count']}/{s['books']} |"
    )


def _table_header() -> list[str]:
    return [
        "| Slice | OK/Tot | Pages | **Book/100** | TOC F1 | Stitch% | Neg% | HF Leak% | Text NES | Media% | CritNum% | EPUBCheck |",
        "|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|",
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
    lines.append(f"- **Ruler:** `{payload['ruler_version']}` (SHA-256: `{payload['ruler_sha256']}`)")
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
        lines.append(
            f"| **Sim-to-Real Gap (`Synth - Real`)** | — | — | "
            f"**{g['book_composite_100']:+.2f}** | {_fmt_opt3(g['toc_chapter_f1'], signed=True)} | "
            f"{_fmt_opt_pct(g['cross_page_stitch_rate'], signed=True)} | — | "
            f"{_fmt_opt_pct(g['hf_leak_rate'], signed=True)} | {_fmt_opt3(g['sampled_text_nes'], signed=True)} | "
            f"{g['media_score'] * 100:+.1f}%p | — | — |"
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
    lines.append(f"| Pending HITL reviews | {tel.get('pending_reviews', 0)} |")
    lines.append(f"| Tier-A valid EPUBs | {tel.get('tier_a_valid_count', 0)}/{tel.get('books', 0)} |")
    lines.append(f"| EPUBCheck passed / failed | {tel.get('epubcheck_pass_count', 0)} / {tel.get('epubcheck_fail_count', 0)} |")
    lines.append(f"| `slot_ledger_ok` | {tel.get('slot_ledger_ok_count', 0)}/{tel.get('books', 0)} |")
    lines.append(f"| Total spend (USD) | `${tel.get('total_cost_usd', 0.0):.4f}` (`${tel.get('cost_per_page_usd', 0.0):.5f}/p`) |")
    lines.append(f"| Tokens in / out / reasoning / cached | `{tel.get('tokens_in', 0):,}` / `{tel.get('tokens_out', 0):,}` / `{tel.get('reasoning_tokens', 0):,}` / `{tel.get('cached_tokens', 0):,}` |")
    lines.append(f"| Total / per-page / p50 book time | `{tel.get('total_elapsed_ms', 0) / 1000:.1f}s` / `{tel.get('ms_per_page', 0.0):.0f} ms/p` / `{tel.get('book_p50_elapsed_ms', 0) / 1000:.1f}s` |")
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
        "| Book ID | Split | Track | Lang | Mode | P | **Book/100** | TOC | Stitch | Neg% | HF% | NES | Media | CritNum | NF/VLM/FR | Deg | Rev | Cost | Sec | EC |"
    )
    lines.append(
        "|---|---|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---|"
    )
    for r in payload["books"]:
        mode = "2up-scan" if r.get("is_two_up_spread") else ("scan" if r.get("is_scanned") else "digital")
        route = f"{r.get('native_fast_pages', 0)}/{r.get('vlm_pages', 0)}/{r.get('fixed_raster_pages', 0)}"
        lines.append(
            f"| `{r['book_id']}` | `{r.get('dev_split', '?')}` | "
            f"{'synth' if r['track'] == 'synthetic_exact' else 'real'} | `{r['lang']}` | {mode} | "
            f"{r['pages']} | **{r['book_composite_100']:.2f}** | {_fmt_opt3(r['toc_chapter_f1'])} | "
            f"{_fmt_opt_pct(r['cross_page_stitch_rate'])} | {_fmt_opt_pct(r['neg_stitch_preserve_rate'])} | "
            f"{_fmt_opt_pct(r['hf_leak_rate'])} | {_fmt_opt3(r['sampled_text_nes'])} | "
            f"{r['media_score'] * 100:.1f}% | {r['critical_numeric_recall'] * 100:.1f}% | "
            f"{route} | {r.get('degraded_pages', 0)} | {r.get('pending_reviews', 0)} | "
            f"${r.get('cost_usd', 0.0):.4f} | {r.get('elapsed_ms', 0) / 1000:.1f} | `{r['epubcheck_status']}` |"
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

    cost_tel = float(tel.get("total_cost_usd") or 0.0)
    cost_rep = float((report_data.get("cost_by_tier_usd") or {}).get("total_usd") or 0.0)
    cost_snap = float(snap.get("cost_usd") or 0.0)
    cost_usd = max(cost_tel, cost_rep, cost_snap)
    tokens_in = int(tel.get("tokens_in") or 0)
    tokens_out = int(tel.get("tokens_out") or 0)
    reasoning_tokens = int(tel.get("reasoning_tokens") or 0)
    cached_tokens = int(tel.get("cached_tokens") or 0)
    elapsed_ms = int(tel.get("elapsed_ms") or wall_ms)
    pending_reviews = int(snap.get("pending_reviews") or 0)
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

    # Score EPUB using frozen eval-ruler-v2.0
    if exit_code == 0 and out_epub.is_file():
        score = ev.score_book_epub_v2(truth, out_epub, epubcheck_jar)
        epub_stats = extract_epub_stats(out_epub)
    elif score_only and out_epub.is_file():
        score = ev.score_book_epub_v2(truth, out_epub, epubcheck_jar)
        epub_stats = extract_epub_stats(out_epub)
    else:
        score = ev.zero_score_for_missing(truth, exit_code=exit_code or 1)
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
            "slot_ledger_ok": slot_ledger_ok,
            "elapsed_ms": elapsed_ms,
            "wall_ms": wall_ms,
            "job_status": snap.get("status"),
            "report_epubcheck_status": report_data.get("epubcheck_status"),
            "error": err_note or None,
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
        )
        results_by_id[bid] = row
        if not args.score_only and not args.replay:
            run_spend += float(row.get("cost_usd", 0.0))

        print(
            f"    -> Book/100={row['book_composite_100']:.2f} TOC={_fmt_opt3(row['toc_chapter_f1'])} "
            f"Stitch={_fmt_opt_pct(row['cross_page_stitch_rate'])} NES={_fmt_opt3(row['sampled_text_nes'])} "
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
            "ruler_sha256": ev.ruler_sha256(),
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
        "ruler_sha256": ev.ruler_sha256(),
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
