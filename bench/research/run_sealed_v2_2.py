#!/usr/bin/env python3
"""Hardened supervisor-executed sealed evaluation runner for Corpus v2.2.

Guarantees:
1. Optional strict SHA-256 verification against `FROZEN_V2.2.sha256` (both `pdfs/` and `truth/`).
2. Global anti-overfit cap (`MAX_TOTAL_EVALS = 3`) in a file-locked JSONL ledger, with optional
   `--access-token` batch sharing so related runs (e.g. RC cold 2x + BASE 1x) count as 1 access.
3. ZERO truth leakage: never prints, logs, or writes titles, prose, TOC entries, seam strings,
   running header/footer patterns, URLs, or provenance from `--truth-dir/*.truth.json`.
   Outputs ONLY opaque `book_id`, numeric/enum metadata, hashes, and metric scores.
4. Authoritative ruler verification: invokes `<binary> eval-book` on a temporary symlink-staged
   split, hard-verifies compiled `rust_ruler_sha256 == EXPECTED_RUST_RULER_SHA256`, records both
   `rust_ruler_sha256` and `python_script_sha256` in every row, and runs EPUBCheck v5.4.0 by default.
5. Auto-scales timeout for long books (`>= 60p` -> `max(timeout_s, pages * 18)`), defaults
   per-book CLI spend cap to `$1.50` (`UNSPINE_MAX_COST_USD`), polls exact `/<binary> convert`
   Peak RSS (`MiB`), and logs live conversion spend once via `api_client.log_cli_spend`.
6. Supports `--score-only` (with optional `--epub-dir`) to score competitor EPUBs
   (`pdf-craft`, `MinerU`, `Docling`, `Marker`, `Calibre`, etc.) on the exact same ruler.
"""

from __future__ import annotations

import argparse
import datetime as dt
import fcntl
import hashlib
import json
import os
import re
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from typing import Any

SCRIPT_PATH = Path(__file__).resolve()
SCRIPT_DIR = SCRIPT_PATH.parent
REPO_ROOT = SCRIPT_DIR.parents[1]
sys.path.insert(0, str(SCRIPT_DIR))

import api_client  # noqa: E402
import eval_sealed_v2 as ev  # noqa: E402

EXPECTED_RUST_RULER_SHA256 = "a806ee9cc09cc1b9e00de21f0c71cc87072c782aaa7ec5053db0a7ebdaaf951f"
DEFAULT_EVAL_LOG = SCRIPT_DIR / "sealed_v2_2_eval_log.jsonl"
MAX_TOTAL_EVALS = 3

SAFE_ID_RE = re.compile(r"^[A-Za-z0-9_.-]+$")
RULER_HEADER_RE = re.compile(r"Ruler:\s*`([^`]+)`\s*\(SHA-256:\s*`([0-9a-f]{64})`\)")
EC_FAIL_RE = re.compile(r"FAIL\((\d+)e/(\d+)w\)")
LANG_ORDER = ("ko", "en", "ja", "zh_hans", "zh_hant")


def _utc_now_iso() -> str:
    return dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def _sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def python_script_sha256() -> str:
    return _sha256_file(SCRIPT_PATH)


def effective_timeout_s(base_timeout_s: int, pages: int) -> int:
    if pages >= 60:
        return max(base_timeout_s, pages * 18)
    return base_timeout_s


def _strip_model_prefix(model: str) -> str:
    return model.split("/", 1)[-1] if "/" in model else model


def find_epubcheck_jar() -> Path | None:
    env_jar = os.environ.get("EPUBCHECK_JAR", "").strip()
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
            cp = Path(common)
            if not cp.is_absolute():
                cp = (REPO_ROOT / cp).resolve()
            candidates.append(cp.parent / "bench" / ".tools" / "epubcheck" / "epubcheck.jar")
    except Exception:
        pass
    for c in candidates:
        if c.is_file():
            return c
    return ev.find_epubcheck_jar()


def _safe_load_json(path: Path) -> dict[str, Any]:
    """Load JSON without leaking file contents in any exception message."""
    try:
        raw = path.read_text(encoding="utf-8")
        obj = json.loads(raw)
    except json.JSONDecodeError as exc:
        raise RuntimeError(
            f"Invalid JSON in {path.name} (line {exc.lineno}, col {exc.colno})"
        ) from None
    except OSError as exc:
        raise RuntimeError(f"Failed to read {path.name}: {exc.strerror or type(exc).__name__}") from None
    if not isinstance(obj, dict):
        raise RuntimeError(f"Expected JSON object in {path.name}")
    return obj


def _validate_book_id(raw_id: Any, filename: str) -> str:
    bid = str(raw_id or "").strip()
    if not bid or not SAFE_ID_RE.match(bid):
        raise RuntimeError(f"Unsafe or missing book_id in {filename}")
    return bid


def _safe_enum(raw: Any, default: str) -> str:
    val = str(raw or "").strip()
    return val if (val and SAFE_ID_RE.match(val)) else default


def load_opaque_manifest(truth_dir: Path) -> list[dict[str, Any]]:
    """Read ONLY opaque metadata fields from *.truth.json (never retains text/titles/provenance)."""
    if not truth_dir.is_dir():
        raise SystemExit(f"FATAL: truth directory not found: {truth_dir}")
    paths = sorted(p for p in truth_dir.iterdir() if p.is_file() and p.name.endswith(".truth.json"))
    if not paths:
        raise SystemExit(f"FATAL: no *.truth.json files found in {truth_dir}")
    manifest: list[dict[str, Any]] = []
    seen_ids: set[str] = set()
    for p in paths:
        data = _safe_load_json(p)
        bid = _validate_book_id(data.get("book_id"), p.name)
        if bid in seen_ids:
            raise RuntimeError(f"Duplicate book_id '{bid}' detected in {truth_dir.name}")
        seen_ids.add(bid)
        pages = int(data.get("pages") or 0)
        if pages <= 0:
            raise RuntimeError(f"Invalid pages count for '{bid}' in {p.name}")
        manifest.append(
            {
                "book_id": bid,
                "truth_path": p,
                "track": _safe_enum(data.get("track"), "unknown"),
                "lang": _safe_enum(data.get("lang"), "unknown"),
                "is_scanned": bool(data.get("is_scanned", False)),
                "scan_authenticity": _safe_enum(data.get("scan_authenticity"), "unknown"),
                "pages": pages,
            }
        )
        del data
    return manifest


def verify_frozen_sha(
    frozen_sha_path: Path,
    truth_dir: Path,
    pdf_dir: Path | None,
    *,
    require_pdfs: bool,
) -> tuple[str, int]:
    """Verify every locked SHA-256 entry in `frozen_sha_path` against `pdf_dir` and `truth_dir`."""
    fpath = frozen_sha_path.resolve()
    if not fpath.is_file():
        raise SystemExit(f"FATAL: frozen SHA lockfile not found: {fpath}")
    lines = [ln.strip() for ln in fpath.read_text(encoding="utf-8").splitlines() if ln.strip()]
    if not lines:
        raise SystemExit(f"FATAL: frozen SHA lockfile is empty: {fpath}")

    locked_pdfs: set[str] = set()
    locked_truths: set[str] = set()
    verified = 0

    for idx, line in enumerate(lines, 1):
        parts = line.split(None, 1)
        if len(parts) != 2:
            raise SystemExit(f"FATAL: malformed SHA-256 line {idx} in {fpath.name}")
        expected_hex, rel_raw = parts[0].lower(), parts[1].strip().lstrip("*")
        if not re.fullmatch(r"[0-9a-f]{64}", expected_hex):
            raise SystemExit(f"FATAL: invalid SHA-256 digest at line {idx} in {fpath.name}")
        rel = rel_raw.replace("\\", "/")
        fname = Path(rel).name
        if rel.startswith("truth/") or fname.endswith(".truth.json"):
            locked_truths.add(fname)
            target = truth_dir / fname
            if not target.is_file():
                raise SystemExit(f"FATAL: missing locked truth file: {fname}")
            actual_hex = _sha256_file(target)
            if actual_hex != expected_hex:
                raise SystemExit(f"FATAL: SHA-256 mismatch for truth file {fname}")
            verified += 1
        elif rel.startswith("pdfs/") or fname.endswith(".pdf"):
            locked_pdfs.add(fname)
            if pdf_dir is None:
                if require_pdfs:
                    raise SystemExit(f"FATAL: --pdf-dir required to verify locked PDF {fname}")
                continue
            target = pdf_dir / fname
            if not target.is_file():
                raise SystemExit(f"FATAL: missing locked PDF file: {fname}")
            actual_hex = _sha256_file(target)
            if actual_hex != expected_hex:
                raise SystemExit(f"FATAL: SHA-256 mismatch for PDF file {fname}")
            verified += 1
        else:
            raise SystemExit(f"FATAL: unrecognized lockfile entry category at line {idx}: {fname}")

    actual_truths = {p.name for p in truth_dir.iterdir() if p.is_file() and p.name.endswith(".truth.json")}
    if actual_truths != locked_truths:
        missing = sorted(locked_truths - actual_truths)
        extra = sorted(actual_truths - locked_truths)
        raise SystemExit(
            f"FATAL: truth dir set differs from {fpath.name} (missing={len(missing)}, extra={len(extra)})"
        )

    if pdf_dir is not None and pdf_dir.is_dir():
        actual_pdfs = {p.name for p in pdf_dir.iterdir() if p.is_file() and p.name.endswith(".pdf")}
        if actual_pdfs != locked_pdfs:
            missing = sorted(locked_pdfs - actual_pdfs)
            extra = sorted(actual_pdfs - locked_pdfs)
            raise SystemExit(
                f"FATAL: pdf dir set differs from {fpath.name} (missing={len(missing)}, extra={len(extra)})"
            )

    return _sha256_file(fpath), verified


# ===================== GLOBAL ANTI-OVERFIT EVAL LOG =====================

def _lock_path_for(eval_log: Path) -> Path:
    return eval_log.with_name(f".{eval_log.name}.lock")


def _read_eval_log(eval_log: Path) -> list[dict[str, Any]]:
    if not eval_log.is_file():
        return []
    rows: list[dict[str, Any]] = []
    for raw in eval_log.read_text(encoding="utf-8", errors="ignore").splitlines():
        s = raw.strip()
        if not s:
            continue
        try:
            obj = json.loads(s)
            if isinstance(obj, dict):
                rows.append(obj)
        except json.JSONDecodeError:
            continue
    return rows


def _slot_key(row: dict[str, Any], idx: int) -> str:
    tok = str(row.get("access_token") or "").strip()
    if tok:
        return f"tok:{tok}"
    return f"row:{idx}:{row.get('ts_utc', '')}:{row.get('candidate_id', '')}"


def reserve_access_slot(
    *,
    eval_log: Path,
    candidate_id: str,
    exp_id: str,
    mode: str,
    access_token: str | None,
    record_access: bool,
    frozen_sha: str | None,
    binary_sha: str,
    py_sha: str,
) -> tuple[bool, str | None, int | None, int]:
    """Check and optionally reserve an access slot against MAX_TOTAL_EVALS = 3.

    Returns (recorded, resolved_token, row_index, distinct_slots_used).
    """
    should_record = record_access or (mode == "live")
    eval_log.parent.mkdir(parents=True, exist_ok=True)
    lock_path = _lock_path_for(eval_log)
    with lock_path.open("a+", encoding="utf-8") as lf:
        fcntl.flock(lf.fileno(), fcntl.LOCK_EX)
        try:
            rows = _read_eval_log(eval_log)
            slots = {_slot_key(r, i) for i, r in enumerate(rows)}
            tok = (access_token or "").strip() or None
            if not should_record:
                return False, tok, None, len(slots)

            resolved_tok = tok or f"auto:{_utc_now_iso()}:{candidate_id}:{len(rows) + 1}"
            target_key = f"tok:{resolved_tok}"
            is_existing_batch = target_key in slots
            if not is_existing_batch and len(slots) >= MAX_TOTAL_EVALS:
                raise PermissionError(
                    f"HARD STOP: global sealed v2.2 evaluation budget exhausted "
                    f"({len(slots)}/{MAX_TOTAL_EVALS} distinct accesses recorded in {eval_log.name})."
                )
            entry = {
                "ts_utc": _utc_now_iso(),
                "access_token": resolved_tok,
                "shared_batch": is_existing_batch,
                "candidate_id": candidate_id,
                "exp_id": exp_id,
                "mode": mode,
                "binary_sha": binary_sha,
                "python_script_sha256": py_sha,
                "frozen_sha256": frozen_sha,
                "status": "started",
            }
            with eval_log.open("a", encoding="utf-8") as f:
                f.write(json.dumps(entry, ensure_ascii=False) + "\n")
                f.flush()
            new_slots = len(slots) if is_existing_batch else len(slots) + 1
            return True, resolved_tok, len(rows), new_slots
        finally:
            fcntl.flock(lf.fileno(), fcntl.LOCK_UN)


def finalize_access_slot(
    *,
    eval_log: Path,
    row_index: int | None,
    rust_ruler_sha: str,
    summary_all: dict[str, Any],
    track_a: dict[str, Any],
    track_b: dict[str, Any],
    gap: dict[str, Any] | None,
    total_cost_usd: float,
) -> None:
    if row_index is None:
        return
    lock_path = _lock_path_for(eval_log)
    with lock_path.open("a+", encoding="utf-8") as lf:
        fcntl.flock(lf.fileno(), fcntl.LOCK_EX)
        try:
            rows = _read_eval_log(eval_log)
            if 0 <= row_index < len(rows):
                r = rows[row_index]
                r["status"] = "completed"
                r["completed_ts_utc"] = _utc_now_iso()
                r["rust_ruler_sha256"] = rust_ruler_sha
                r["books_ok"] = summary_all["ok_books"]
                r["books_total"] = summary_all["books"]
                r["timeouts"] = summary_all["timeouts"]
                r["combined_book_100"] = summary_all["book_composite_100"]
                r["track_a_book_100"] = track_a["book_composite_100"]
                r["track_b_book_100"] = track_b["book_composite_100"]
                r["sim_to_real_gap"] = gap["book_composite_100"] if gap else None
                r["total_cost_usd"] = round(total_cost_usd, 6)
                tmp = eval_log.with_suffix(".jsonl.tmp")
                tmp.write_text(
                    "\n".join(json.dumps(x, ensure_ascii=False) for x in rows) + "\n",
                    encoding="utf-8",
                )
                tmp.replace(eval_log)
        finally:
            fcntl.flock(lf.fileno(), fcntl.LOCK_UN)


# ===================== RSS POLLING & CONVERSION =====================

def _poll_exact_rss_mib(pid: int, binary: Path) -> float | None:
    """Return RSS in MiB for `pid` when its full command line matches `/<binary> convert`."""
    try:
        r = subprocess.run(
            ["ps", "-p", str(pid), "-o", "rss=,args="],
            capture_output=True,
            text=True,
            timeout=2,
            check=False,
        )
    except Exception:
        return None
    if r.returncode != 0:
        return None
    needle_slash = f"/{binary.name} convert"
    needle_full = f"{binary} convert"
    for line in r.stdout.splitlines():
        s = line.strip()
        if not s:
            continue
        parts = s.split(None, 1)
        if len(parts) != 2:
            continue
        rss_s, args_s = parts
        if (needle_slash in args_s) or (needle_full in args_s):
            try:
                return int(rss_s) / 1024.0
            except ValueError:
                return None
    return None


def _run_convert_with_rss(
    cmd: list[str],
    *,
    env: dict[str, str],
    binary: Path,
    timeout_s: int,
) -> tuple[int, float, float]:
    """Execute `unspine convert` with timeout and polled Peak RSS (MiB).

    Suppresses raw stdout/stderr from ever being emitted or persisted.
    """
    t0 = time.monotonic()
    peak_mib = 0.0
    proc = subprocess.Popen(
        cmd,
        env=env,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    deadline = t0 + max(1, timeout_s)
    timed_out = False
    while True:
        rss = _poll_exact_rss_mib(proc.pid, binary)
        if rss is not None and rss > peak_mib:
            peak_mib = rss
        rc = proc.poll()
        if rc is not None:
            break
        if time.monotonic() >= deadline:
            timed_out = True
            proc.kill()
            proc.wait()
            break
        time.sleep(0.05)
    wall_s = time.monotonic() - t0
    exit_code = 124 if timed_out else int(proc.returncode or 0)
    return exit_code, wall_s, round(peak_mib, 2)


def _read_job_pending_reviews(job_root: Path) -> int:
    if not job_root.is_dir():
        return 0
    snaps = sorted(job_root.glob("cli_*/state.json"), key=lambda p: p.stat().st_mtime, reverse=True)
    if not snaps:
        return 0
    try:
        snap = json.loads(snaps[0].read_text(encoding="utf-8", errors="ignore"))
        return int(snap.get("pending_reviews") or 0)
    except Exception:
        return 0


def _read_job_cost_usd(job_root: Path) -> float:
    if not job_root.is_dir():
        return 0.0
    snaps = sorted(job_root.glob("cli_*/state.json"), key=lambda p: p.stat().st_mtime, reverse=True)
    if not snaps:
        return 0.0
    try:
        snap = json.loads(snaps[0].read_text(encoding="utf-8", errors="ignore"))
        return float(snap.get("cost_usd") or 0.0)
    except Exception:
        return 0.0


def _parse_report_telemetry(report_path: Path, job_root: Path) -> dict[str, Any]:
    rep: dict[str, Any] = {}
    if report_path.is_file():
        try:
            rep = json.loads(report_path.read_text(encoding="utf-8", errors="ignore"))
        except Exception:
            rep = {}
    tel = rep.get("telemetry") or {}
    cost_tel = float(tel.get("total_cost_usd") or 0.0)
    cost_rep = float((rep.get("cost_by_tier_usd") or {}).get("total_usd") or 0.0)
    cost_snap = _read_job_cost_usd(job_root)
    return {
        "cost_usd": max(cost_tel, cost_rep, cost_snap),
        "tokens_in": int(tel.get("tokens_in") or 0),
        "tokens_out": int(tel.get("tokens_out") or 0),
        "elapsed_ms": int(tel.get("elapsed_ms") or 0),
        "degraded_pages": len(rep.get("degraded_pages") or []),
        "pending_reviews": _read_job_pending_reviews(job_root),
    }


def _build_convert_env(
    *,
    base_env: dict[str, str],
    ai_cache_dir: Path,
    job_data_dir: Path,
    concurrency: int,
    max_book_cost_usd: float,
    epubcheck_jar: Path | None,
) -> dict[str, str]:
    env = dict(base_env)
    env["UNSPINE_CACHE_DIR"] = str(ai_cache_dir)
    env["UNSPINE_DATA_DIR"] = str(job_data_dir)
    env["UNSPINE_VISION_CONCURRENCY"] = str(max(1, concurrency))
    env["UNSPINE_MAX_COST_USD"] = f"{max(0.01, max_book_cost_usd):.4f}"
    if epubcheck_jar is not None:
        env["EPUBCHECK_JAR"] = str(epubcheck_jar)
    else:
        env.pop("EPUBCHECK_JAR", None)
    return env


def _discover_epubs(epub_dir: Path, manifest: list[dict[str, Any]]) -> dict[str, tuple[Path | None, int]]:
    out: dict[str, tuple[Path | None, int]] = {}
    runs_jsonl = epub_dir / "runs.jsonl"
    if runs_jsonl.is_file():
        for raw in runs_jsonl.read_text(encoding="utf-8", errors="ignore").splitlines():
            s = raw.strip()
            if not s:
                continue
            try:
                row = json.loads(s)
            except json.JSONDecodeError:
                continue
            bid = row.get("doc_id") or row.get("book_id")
            if not bid:
                continue
            rel = row.get("output_path")
            p = (Path(rel) if Path(rel).is_absolute() else epub_dir / rel) if rel else None
            if p and p.suffix.lower() == ".md":
                continue
            ec = int(row.get("exit_code", 0))
            out[str(bid)] = (p if (p and p.is_file()) else None, ec)

    for entry in manifest:
        bid = entry["book_id"]
        if bid in out:
            continue
        cands = [
            epub_dir / f"{bid}.epub",
            epub_dir / "epubs" / f"{bid}.epub",
            epub_dir / bid / "out.epub",
            epub_dir / bid / f"{bid}.epub",
            epub_dir / "test" / bid / "out.epub",
            epub_dir / "test" / f"{bid}.epub",
        ]
        found = next((c for c in cands if c.is_file()), None)
        out[bid] = (found, 0 if found else 1)
    return out


# ===================== RUST `eval-book` RULER & PARSING =====================

def _parse_opt_float(cell: str) -> float | None:
    s = cell.strip().replace("**", "")
    if not s or s.upper() == "N/A":
        return None
    if s.endswith("%"):
        try:
            return round(float(s[:-1]) / 100.0, 4)
        except ValueError:
            return None
    try:
        return round(float(s), 4)
    except ValueError:
        return None


def _parse_epubcheck_cell(cell: str) -> str:
    s = cell.strip().strip("`")
    if s == "PASS":
        return "passed"
    if s == "SKIP":
        return "skipped_not_installed"
    if EC_FAIL_RE.match(s):
        return "failed"
    return "missing_or_failed"


def _parse_eval_book_markdown(md: str) -> tuple[str, str, dict[str, dict[str, Any]]]:
    """Extract (ruler_version, rust_ruler_sha256, {book_id: numeric_metrics}) from `eval-book` output."""
    m = RULER_HEADER_RE.search(md)
    if not m:
        raise RuntimeError("eval-book output missing Ruler SHA-256 header")
    ruler_ver, rust_sha = m.group(1), m.group(2)

    rows: dict[str, dict[str, Any]] = {}
    in_detail = False
    for line in md.splitlines():
        s = line.strip()
        if s.startswith("## 3."):
            in_detail = True
            continue
        if in_detail and s.startswith("## "):
            break
        if not in_detail or not s.startswith("|"):
            continue
        cells = [c.strip() for c in s.strip("|").split("|")]
        if len(cells) < 15 or cells[0] in ("Tool", "---") or set(cells[0]) <= {"-", ":", " "}:
            continue
        bid = cells[1].strip("`").strip()
        if not SAFE_ID_RE.match(bid):
            continue
        ec_cell = cells[14]
        rows[bid] = {
            "book_composite_100": _parse_opt_float(cells[3]) or 0.0,
            "toc_chapter_f1": _parse_opt_float(cells[4]),
            "toc_h1_f1": _parse_opt_float(cells[5]),
            "toc_full_f1": _parse_opt_float(cells[6]),
            "pos_stitch_rate": _parse_opt_float(cells[7]),
            "neg_stitch_preserve_rate": _parse_opt_float(cells[8]),
            "stitch_score": _parse_opt_float(cells[9]),
            "hf_leak_rate": _parse_opt_float(cells[10]),
            "body_text_nes": _parse_opt_float(cells[11]),
            "epubcheck_status": _parse_epubcheck_cell(ec_cell),
        }
    return ruler_ver, rust_sha, rows


def _probe_binary_ruler_sha(binary: Path, expected_sha: str) -> str:
    """Verify binary's compiled `rust_ruler_sha256` using an ephemeral synthetic 1-book EPUB."""
    dummy_truth = {
        "book_id": "probe_ruler_only",
        "lang": "en",
        "pages": 1,
        "is_scanned": False,
        "expected_chapters": ["Probe One"],
        "toc_hierarchy": [],
        "running_hf_patterns": [],
        "min_expected_figures": 0,
        "min_expected_tables": 0,
        "expected_footnotes": 0,
        "sample_cross_page_seams": [],
        "negative_non_stitch_seams": [],
        "reference_text_pages": [],
    }
    with tempfile.TemporaryDirectory(prefix="unspine_ruler_probe_") as td_s:
        td = Path(td_s)
        sd = td / "corpus" / "staging"
        rd = td / "results" / "probe"
        sd.mkdir(parents=True)
        rd.mkdir(parents=True)
        (sd / "probe_ruler_only.book_truth.json").write_text(json.dumps(dummy_truth), encoding="utf-8")
        ev._write_dummy_epub_from_truth(dummy_truth, rd / "probe_ruler_only.epub", degrade=False)
        env = dict(os.environ)
        env.pop("EPUBCHECK_JAR", None)
        proc = subprocess.run(
            [
                str(binary),
                "eval-book",
                "--corpus",
                str(td / "corpus"),
                "--results",
                str(td / "results"),
                "--split",
                "staging",
            ],
            cwd=str(td),
            env=env,
            capture_output=True,
            text=True,
            check=False,
        )
        if proc.returncode != 0:
            raise SystemExit(f"FATAL: failed to probe ruler SHA-256 via {binary.name} eval-book (rc={proc.returncode})")
        _, rust_sha, _ = _parse_eval_book_markdown(proc.stdout)
    if expected_sha and rust_sha != expected_sha:
        raise SystemExit(
            f"FATAL: rust_ruler_sha256 mismatch: got {rust_sha}, expected {expected_sha}"
        )
    return rust_sha


def _run_rust_eval_book(
    *,
    binary: Path,
    manifest: list[dict[str, Any]],
    epub_map: dict[str, tuple[Path | None, int]],
    epubcheck_jar: Path | None,
    expected_sha: str,
) -> tuple[str, str, dict[str, dict[str, Any]]]:
    """Run `<binary> eval-book` once across all staged EPUBs in an ephemeral temp directory."""
    staged = [
        (entry, epub_map[entry["book_id"]][0])
        for entry in manifest
        if epub_map.get(entry["book_id"], (None, 1))[0] is not None
        and epub_map.get(entry["book_id"], (None, 1))[1] == 0
    ]
    if not staged:
        rust_sha = _probe_binary_ruler_sha(binary, expected_sha)
        return ev.RULER_VERSION, rust_sha, {}

    with tempfile.TemporaryDirectory(prefix="unspine_eval_stage_") as td_s:
        td = Path(td_s)
        split_dir = td / "corpus" / "staging"
        tool_dir = td / "results" / "candidate"
        split_dir.mkdir(parents=True)
        tool_dir.mkdir(parents=True)

        for entry, epub_path in staged:
            bid = entry["book_id"]
            assert epub_path is not None
            (split_dir / f"{bid}.book_truth.json").symlink_to(entry["truth_path"].resolve())
            (tool_dir / f"{bid}.epub").symlink_to(epub_path.resolve())

        env = dict(os.environ)
        if epubcheck_jar is not None:
            env["EPUBCHECK_JAR"] = str(epubcheck_jar)
        else:
            env.pop("EPUBCHECK_JAR", None)

        proc = subprocess.run(
            [
                str(binary),
                "eval-book",
                "--corpus",
                str(td / "corpus"),
                "--results",
                str(td / "results"),
                "--split",
                "staging",
            ],
            cwd=str(td),
            env=env,
            capture_output=True,
            text=True,
            check=False,
        )
        if proc.returncode != 0:
            raise SystemExit(
                f"FATAL: {binary.name} eval-book failed (exit={proc.returncode}); aborting without emitting truth."
            )
        ruler_ver, rust_sha, parsed_rows = _parse_eval_book_markdown(proc.stdout)

    if expected_sha and rust_sha != expected_sha:
        raise SystemExit(
            f"FATAL: rust_ruler_sha256 mismatch: got {rust_sha}, expected {expected_sha}"
        )
    return ruler_ver, rust_sha, parsed_rows


def _score_media_only(truth_path: Path, epub_path: Path) -> float:
    """Compute exact 4-decimal `media_preservation` (figure+table+caption/alt) without extra EPUBCheck."""
    truth = _safe_load_json(truth_path)
    py_score = ev.score_book_epub_v2(truth, epub_path, epubcheck_jar=None)
    del truth
    return round(float(py_score.get("media_score") or 0.0), 4)


# ===================== AGGREGATION & MARKDOWN SUMMARY =====================

def _mean_opt(rows: list[dict[str, Any]], key: str) -> float | None:
    vals = [float(r[key]) for r in rows if r.get(key) is not None]
    return round(sum(vals) / len(vals), 4) if vals else None


def _diff_opt(a: float | None, b: float | None, ndigits: int = 4) -> float | None:
    if a is None or b is None:
        return None
    return round(a - b, ndigits)


def _aggregate_slice(rows: list[dict[str, Any]]) -> dict[str, Any]:
    n = len(rows)
    if n == 0:
        return {
            "books": 0,
            "ok_books": 0,
            "timeouts": 0,
            "failures": 0,
            "pages": 0,
            "book_composite_100": None,
            "book_composite_100_ok_only": None,
            "toc_chapter_f1": None,
            "toc_h1_f1": None,
            "toc_full_f1": None,
            "pos_stitch_rate": None,
            "neg_stitch_preserve_rate": None,
            "stitch_score": None,
            "hf_leak_rate": None,
            "body_text_nes": None,
            "media_preservation": None,
            "epubcheck_pass_count": 0,
            "epubcheck_pass_rate": None,
            "pending_reviews": 0,
            "reviews_per_100p": None,
            "degraded_pages": 0,
            "cost_usd": 0.0,
            "cost_per_page": None,
            "cost_per_100p": None,
            "max_peak_rss_mib": None,
            "median_peak_rss_mib": None,
        }
    ok_rows = [r for r in rows if int(r["exit_code"]) == 0]
    timeouts = sum(1 for r in rows if int(r["exit_code"]) == 124)
    failures = sum(1 for r in rows if int(r["exit_code"]) not in (0, 124))
    pages = sum(int(r["pages"]) for r in rows)
    cost = sum(float(r["cost_usd"]) for r in rows)
    reviews = sum(int(r["pending_reviews"]) for r in rows)
    ec_pass = sum(1 for r in ok_rows if r["epubcheck_status"] == "passed")
    rss_vals = [float(r["peak_rss_mib"]) for r in rows if r.get("peak_rss_mib") is not None]
    comp_all = round(sum(float(r["book_composite_100"]) for r in rows) / n, 3)
    comp_ok = round(sum(float(r["book_composite_100"]) for r in ok_rows) / len(ok_rows), 3) if ok_rows else None
    return {
        "books": n,
        "ok_books": len(ok_rows),
        "timeouts": timeouts,
        "failures": failures,
        "pages": pages,
        "book_composite_100": comp_all,
        "book_composite_100_ok_only": comp_ok,
        "toc_chapter_f1": _mean_opt(rows, "toc_chapter_f1"),
        "toc_h1_f1": _mean_opt(rows, "toc_h1_f1"),
        "toc_full_f1": _mean_opt(rows, "toc_full_f1"),
        "pos_stitch_rate": _mean_opt(rows, "pos_stitch_rate"),
        "neg_stitch_preserve_rate": _mean_opt(rows, "neg_stitch_preserve_rate"),
        "stitch_score": _mean_opt(rows, "stitch_score"),
        "hf_leak_rate": _mean_opt(rows, "hf_leak_rate"),
        "body_text_nes": _mean_opt(rows, "body_text_nes"),
        "media_preservation": _mean_opt(rows, "media_preservation"),
        "epubcheck_pass_count": ec_pass,
        "epubcheck_pass_rate": round(ec_pass / len(ok_rows), 4) if ok_rows else None,
        "pending_reviews": reviews,
        "reviews_per_100p": round((reviews / max(pages, 1)) * 100.0, 2),
        "degraded_pages": sum(int(r["degraded_pages"]) for r in rows),
        "cost_usd": round(cost, 6),
        "cost_per_page": round(cost / max(pages, 1), 6),
        "cost_per_100p": round((cost / max(pages, 1)) * 100.0, 4),
        "max_peak_rss_mib": round(max(rss_vals), 2) if rss_vals else None,
        "median_peak_rss_mib": round(statistics.median(rss_vals), 2) if rss_vals else None,
    }


def _compute_gap(synth: dict[str, Any], real: dict[str, Any]) -> dict[str, float | None] | None:
    if synth["book_composite_100"] is None or real["book_composite_100"] is None:
        return None
    return {
        "book_composite_100": round(synth["book_composite_100"] - real["book_composite_100"], 3),
        "toc_chapter_f1": _diff_opt(synth["toc_chapter_f1"], real["toc_chapter_f1"]),
        "toc_h1_f1": _diff_opt(synth["toc_h1_f1"], real["toc_h1_f1"]),
        "toc_full_f1": _diff_opt(synth["toc_full_f1"], real["toc_full_f1"]),
        "pos_stitch_rate": _diff_opt(synth["pos_stitch_rate"], real["pos_stitch_rate"]),
        "neg_stitch_preserve_rate": _diff_opt(
            synth["neg_stitch_preserve_rate"], real["neg_stitch_preserve_rate"]
        ),
        "stitch_score": _diff_opt(synth["stitch_score"], real["stitch_score"]),
        "hf_leak_rate": _diff_opt(synth["hf_leak_rate"], real["hf_leak_rate"]),
        "body_text_nes": _diff_opt(synth["body_text_nes"], real["body_text_nes"]),
        "media_preservation": _diff_opt(synth["media_preservation"], real["media_preservation"]),
    }


def build_aggregates(books: list[dict[str, Any]]) -> dict[str, Any]:
    track_a = _aggregate_slice([r for r in books if r["track"] == "synthetic_exact"])
    track_b = _aggregate_slice([r for r in books if r["track"] == "real_public"])
    all_langs = list(LANG_ORDER) + sorted({r["lang"] for r in books if r["lang"] not in LANG_ORDER})
    by_lang = {lg: _aggregate_slice([r for r in books if r["lang"] == lg]) for lg in all_langs}
    digital = _aggregate_slice([r for r in books if not r["is_scanned"]])
    auth_scans = _aggregate_slice(
        [r for r in books if r["is_scanned"] and r["scan_authenticity"] == "authentic_real_scan"]
    )
    synth_scans = _aggregate_slice(
        [r for r in books if r["is_scanned"] and r["scan_authenticity"] != "authentic_real_scan"]
    )
    all_scans = _aggregate_slice([r for r in books if r["is_scanned"]])
    by_length = {
        "short_lt_20p": _aggregate_slice([r for r in books if int(r["pages"]) < 20]),
        "medium_20_59p": _aggregate_slice([r for r in books if 20 <= int(r["pages"]) < 60]),
        "long_ge_60p": _aggregate_slice([r for r in books if int(r["pages"]) >= 60]),
    }
    all_agg = _aggregate_slice(books)
    return {
        "all": all_agg,
        "gate_zero_timeouts": all_agg["timeouts"] == 0,
        "track_a_synthetic_exact": track_a,
        "track_b_real_public": track_b,
        "sim_to_real_gap": _compute_gap(track_a, track_b),
        "ko_vs_non_ko": {
            "ko": _aggregate_slice([r for r in books if r["lang"] == "ko"]),
            "non_ko": _aggregate_slice([r for r in books if r["lang"] != "ko"]),
        },
        "by_lang": by_lang,
        "by_scan_mode": {
            "digital": digital,
            "authentic_real_scan": auth_scans,
            "synth_or_rasterized_scan": synth_scans,
            "scanned_all": all_scans,
        },
        "by_length": by_length,
    }


def _fmt_f(v: float | None, digits: int = 3, signed: bool = False) -> str:
    if v is None:
        return "N/A"
    return f"{v:+.{digits}f}" if signed else f"{v:.{digits}f}"


def _fmt_pct(v: float | None, signed: bool = False) -> str:
    if v is None:
        return "N/A"
    return f"{v * 100:+.1f}%p" if signed else f"{v * 100:.1f}%"


def _fmt_row(label: str, s: dict[str, Any]) -> str:
    rss = f"{s['max_peak_rss_mib']:.1f}" if s["max_peak_rss_mib"] is not None else "N/A"
    ec = f"{s['epubcheck_pass_count']}/{s['ok_books']}" if s["ok_books"] else "0/0"
    rev = f"{s['reviews_per_100p']:.1f}" if s["reviews_per_100p"] is not None else "N/A"
    c_p = f"${s['cost_per_page']:.4f}" if s["cost_per_page"] is not None else "N/A"
    return (
        f"| {label} | {s['ok_books']}/{s['books']} | {s['timeouts']} | {s['pages']} | "
        f"**{_fmt_f(s['book_composite_100'], 2)}** | {_fmt_f(s['toc_chapter_f1'])} | "
        f"{_fmt_f(s['toc_h1_f1'])} | {_fmt_f(s['toc_full_f1'])} | "
        f"{_fmt_pct(s['pos_stitch_rate'])} | {_fmt_pct(s['neg_stitch_preserve_rate'])} | "
        f"{_fmt_pct(s['stitch_score'])} | {_fmt_pct(s['hf_leak_rate'])} | "
        f"{_fmt_f(s['body_text_nes'])} | {_fmt_pct(s['media_preservation'])} | "
        f"{ec} | {rev} | {rss} | ${s['cost_usd']:.4f} | {c_p} |"
    )


def render_summary_md(payload: dict[str, Any]) -> str:
    agg = payload["aggregates"]
    all_s = agg["all"]
    gate_label = "PASS" if agg["gate_zero_timeouts"] else f"FAIL ({all_s['timeouts']} timeouts)"
    ec_rate = _fmt_pct(all_s["epubcheck_pass_rate"])
    dig_rev = _fmt_f(agg["by_scan_mode"]["digital"]["reviews_per_100p"], 2)
    scan_rev = _fmt_f(agg["by_scan_mode"]["scanned_all"]["reviews_per_100p"], 2)
    max_rss = _fmt_f(all_s["max_peak_rss_mib"], 1)
    med_rss = _fmt_f(all_s["median_peak_rss_mib"], 1)
    c_p = f"${all_s['cost_per_page']:.4f}" if all_s["cost_per_page"] is not None else "N/A"

    header_cols = (
        "| Slice | OK/Tot | TO | P | **Book/100** | TOC | H1 | Full | Pos% | Neg% | Stitch% | "
        "HF% | NES | Media% | EC Pass | Rev/100p | Max RSS | Cost | $/p |"
    )
    sep_cols = "|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|"

    lines: list[str] = [
        f"# Sealed Corpus v2.2 Evaluation — `{payload['run_name']}`",
        "",
        f"- **Exp ID:** `{payload['exp_id']}` | **Mode:** `{payload['mode']}` | **UTC:** `{payload['ts_utc']}`",
        f"- **Ruler:** `{payload['ruler_version']}` (Rust SHA-256: `{payload['rust_ruler_sha256']}`)",
        f"- **Python Script SHA-256:** `{payload['python_script_sha256']}`",
        f"- **Binary SHA-256:** `{payload['binary_sha']}`",
        f"- **Frozen SHA-256:** `{payload['frozen_sha256'] or 'none'}`",
        f"- **Gates:** `timeouts == 0`: **{gate_label}** | EPUBCheck Pass: **{ec_rate}** ({all_s['epubcheck_pass_count']}/{all_s['ok_books']}) | "
        f"`reviews/100p` (digital / scan): **{dig_rev} / {scan_rev}** | "
        f"Peak RSS (max / median MiB): **{max_rss} / {med_rss}** | "
        f"Spend: **${all_s['cost_usd']:.4f}** ({c_p}/p)",
        "",
        "## 1. Overall, Track A vs Track B, and Sim-to-Real Gap",
        "",
        header_cols,
        sep_cols,
        _fmt_row(f"**All ({all_s['books']})**", all_s),
        _fmt_row("Track A (`synthetic_exact`)", agg["track_a_synthetic_exact"]),
        _fmt_row("Track B (`real_public`)", agg["track_b_real_public"]),
    ]
    g = agg["sim_to_real_gap"]
    if g is not None:
        lines.append(
            f"| **Sim-to-Real Gap (`A - B`)** | — | — | — | **{_fmt_f(g['book_composite_100'], 2, signed=True)}** | "
            f"{_fmt_f(g['toc_chapter_f1'], signed=True)} | {_fmt_f(g['toc_h1_f1'], signed=True)} | "
            f"{_fmt_f(g['toc_full_f1'], signed=True)} | {_fmt_pct(g['pos_stitch_rate'], signed=True)} | "
            f"{_fmt_pct(g['neg_stitch_preserve_rate'], signed=True)} | {_fmt_pct(g['stitch_score'], signed=True)} | "
            f"{_fmt_pct(g['hf_leak_rate'], signed=True)} | {_fmt_f(g['body_text_nes'], signed=True)} | "
            f"{_fmt_pct(g['media_preservation'], signed=True)} | — | — | — | — | — |"
        )
    lines.extend(["", "## 2. Korean vs Non-Korean & Languages", "", header_cols, sep_cols])
    lines.append(_fmt_row("Korean (`ko`)", agg["ko_vs_non_ko"]["ko"]))
    lines.append(_fmt_row("Non-Korean (`non-ko`)", agg["ko_vs_non_ko"]["non_ko"]))
    for lg, st in agg["by_lang"].items():
        if st["books"] > 0:
            lines.append(_fmt_row(f"lang=`{lg}`", st))

    lines.extend(["", "## 3. Scan Mode & Length Buckets", "", header_cols, sep_cols])
    for label, key in (
        ("Digital Native", "digital"),
        ("Authentic Real Scans", "authentic_real_scan"),
        ("Synth/Rasterized Scans", "synth_or_rasterized_scan"),
        ("All Scans", "scanned_all"),
    ):
        lines.append(_fmt_row(label, agg["by_scan_mode"][key]))
    for label, key in (
        ("Short (`< 20p`)", "short_lt_20p"),
        ("Medium (`20-59p`)", "medium_20_59p"),
        ("Long (`>= 60p`)", "long_ge_60p"),
    ):
        lines.append(_fmt_row(label, agg["by_length"][key]))

    lines.extend(
        [
            "",
            "## 4. Per-Book Scores (Opaque IDs Only)",
            "",
            "| Book ID | Track | Lang | Scan | Auth | P | Exit | **Book/100** | TOC | H1 | Full | Pos% | Neg% | Stitch% | HF% | NES | Media% | EC | Rev | Deg | Cost | Wall(s) | RSS(MiB) |",
            "|---|---|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|",
        ]
    )
    for r in payload["books"]:
        rss_s = f"{r['peak_rss_mib']:.1f}" if r.get("peak_rss_mib") is not None else "N/A"
        tr_short = "synth" if r["track"] == "synthetic_exact" else ("real" if r["track"] == "real_public" else r["track"])
        lines.append(
            f"| `{r['book_id']}` | `{tr_short}` | `{r['lang']}` | {'yes' if r['is_scanned'] else 'no'} | "
            f"`{r['scan_authenticity']}` | {r['pages']} | {r['exit_code']} | "
            f"**{r['book_composite_100']:.2f}** | {_fmt_f(r['toc_chapter_f1'])} | "
            f"{_fmt_f(r['toc_h1_f1'])} | {_fmt_f(r['toc_full_f1'])} | "
            f"{_fmt_pct(r['pos_stitch_rate'])} | {_fmt_pct(r['neg_stitch_preserve_rate'])} | "
            f"{_fmt_pct(r['stitch_score'])} | {_fmt_pct(r['hf_leak_rate'])} | "
            f"{_fmt_f(r['body_text_nes'])} | {_fmt_pct(r['media_preservation'])} | "
            f"`{r['epubcheck_status']}` | {r['pending_reviews']} | {r['degraded_pages']} | "
            f"${r['cost_usd']:.4f} | {r['wall_s']:.2f} | {rss_s} |"
        )
    lines.append("")
    return "\n".join(lines)


# ===================== MAIN EXECUTION =====================

def run_evaluation(args: argparse.Namespace) -> dict[str, Any]:
    binary = Path(args.binary).resolve()
    if not binary.is_file():
        raise SystemExit(f"FATAL: binary not found: {binary}")
    truth_dir = Path(args.truth_dir).resolve()
    pdf_dir = Path(args.pdf_dir).resolve() if args.pdf_dir else None
    out_dir = Path(args.out_dir).resolve()
    eval_log = Path(args.eval_log).resolve()

    extra_args = list(args.extra_args or [])
    if extra_args and extra_args[0] == "--":
        extra_args = extra_args[1:]
    is_replay = bool(args.replay or ("--replay" in extra_args))
    if is_replay and "--replay" not in extra_args:
        extra_args = ["--replay", *extra_args]
    mode = "score_only" if args.score_only else ("replay" if is_replay else "live")

    if not args.score_only and (pdf_dir is None or not pdf_dir.is_dir()):
        raise SystemExit("FATAL: --pdf-dir must point to an existing directory for conversion runs")

    frozen_sha_hex: str | None = None
    if args.frozen_sha:
        frozen_sha_hex, _verified = verify_frozen_sha(
            Path(args.frozen_sha),
            truth_dir,
            pdf_dir,
            require_pdfs=(not args.score_only),
        )

    manifest = load_opaque_manifest(truth_dir)
    binary_sha = _sha256_file(binary)
    py_sha = python_script_sha256()

    recorded, access_token, log_row_idx, _slots_used = reserve_access_slot(
        eval_log=eval_log,
        candidate_id=args.run_name,
        exp_id=args.exp_id,
        mode=mode,
        access_token=args.access_token,
        record_access=bool(args.record_access),
        frozen_sha=frozen_sha_hex,
        binary_sha=binary_sha,
        py_sha=py_sha,
    )

    epubcheck_jar = None if args.no_epubcheck else find_epubcheck_jar()
    out_dir.mkdir(parents=True, exist_ok=True)
    epub_map: dict[str, tuple[Path | None, int]] = {}
    telemetry_map: dict[str, dict[str, Any]] = {}

    if args.score_only:
        src_epub_dir = Path(args.epub_dir).resolve() if args.epub_dir else (out_dir / "epubs")
        if not src_epub_dir.is_dir():
            raise SystemExit(f"FATAL: EPUB directory not found: {src_epub_dir}")
        epub_map = _discover_epubs(src_epub_dir, manifest)
        for entry in manifest:
            bid = entry["book_id"]
            telemetry_map[bid] = {
                "cost_usd": 0.0,
                "degraded_pages": 0,
                "pending_reviews": 0,
                "wall_s": 0.0,
                "peak_rss_mib": None,
            }
    else:
        assert pdf_dir is not None
        base_env = api_client._load_dotenv()
        model_label = _strip_model_prefix(base_env.get("UNSPINE_VISION_MODEL", "unknown"))
        cache_dir = Path(args.cache_dir).resolve() if args.cache_dir else (out_dir / "cache")
        ai_cache_dir = cache_dir / "ai_cache"
        jobs_root = cache_dir / "jobs"
        epubs_out = out_dir / "epubs"
        reports_out = out_dir / "reports"
        for d in (ai_cache_dir, jobs_root, epubs_out, reports_out):
            d.mkdir(parents=True, exist_ok=True)

        for entry in manifest:
            bid = entry["book_id"]
            pages = int(entry["pages"])
            pdf_path = pdf_dir / f"{bid}.pdf"
            if not pdf_path.is_file():
                epub_map[bid] = (None, 1)
                telemetry_map[bid] = {
                    "cost_usd": 0.0,
                    "degraded_pages": 0,
                    "pending_reviews": 0,
                    "wall_s": 0.0,
                    "peak_rss_mib": 0.0,
                }
                continue

            book_timeout_s = effective_timeout_s(int(args.timeout_s), pages)
            per_book_cap = float(args.max_cost_usd)
            if mode == "live":
                total_spent, daily_spent = api_client._check_budget_locked(reserve_usd=0.02)
                rem_total = api_client.TOTAL_HARD_CAP_USD - total_spent
                rem_daily = api_client.DAILY_HARD_CAP_USD - daily_spent
                per_book_cap = min(per_book_cap, rem_total, rem_daily)
                if per_book_cap < 0.01:
                    raise api_client.BudgetExceededError("Remaining experiment budget < $0.01")

            out_epub = epubs_out / f"{bid}.epub"
            out_report = reports_out / f"{bid}.report.json"
            job_dir = jobs_root / bid
            if out_epub.exists():
                out_epub.unlink()
            if out_report.exists():
                out_report.unlink()
            if job_dir.exists():
                shutil.rmtree(job_dir, ignore_errors=True)
            job_dir.mkdir(parents=True, exist_ok=True)

            env = _build_convert_env(
                base_env=base_env,
                ai_cache_dir=ai_cache_dir,
                job_data_dir=job_dir,
                concurrency=int(args.concurrency),
                max_book_cost_usd=per_book_cap,
                epubcheck_jar=epubcheck_jar,
            )
            cmd = [str(binary), "convert", str(pdf_path), "-o", str(out_epub), "--report", str(out_report), *extra_args]
            exit_code, wall_s, peak_rss_mib = _run_convert_with_rss(
                cmd, env=env, binary=binary, timeout_s=book_timeout_s
            )
            tel = _parse_report_telemetry(out_report, job_dir)

            if mode == "live":
                status_tag = "ok" if exit_code == 0 else (f"timeout_{book_timeout_s}s" if exit_code == 124 else f"exit_{exit_code}")
                api_client.log_cli_spend(
                    exp_id=args.exp_id,
                    model=model_label,
                    cost_usd=float(tel["cost_usd"]),
                    prompt_tokens=int(tel["tokens_in"]),
                    completion_tokens=int(tel["tokens_out"]),
                    latency_ms=int(tel["elapsed_ms"] or round(wall_s * 1000)),
                    note=f"{args.run_name}:{bid}:{status_tag}",
                )

            epub_map[bid] = (out_epub if (exit_code == 0 and out_epub.is_file()) else None, exit_code)
            telemetry_map[bid] = {
                "cost_usd": round(float(tel["cost_usd"]), 6),
                "degraded_pages": int(tel["degraded_pages"]),
                "pending_reviews": int(tel["pending_reviews"]),
                "wall_s": round(wall_s, 3),
                "peak_rss_mib": peak_rss_mib,
            }

    ruler_ver, rust_ruler_sha, rust_rows = _run_rust_eval_book(
        binary=binary,
        manifest=manifest,
        epub_map=epub_map,
        epubcheck_jar=epubcheck_jar,
        expected_sha=EXPECTED_RUST_RULER_SHA256,
    )

    book_rows: list[dict[str, Any]] = []
    for entry in manifest:
        bid = entry["book_id"]
        epub_path, exit_code = epub_map.get(bid, (None, 1))
        tel = telemetry_map[bid]
        rrow = rust_rows.get(bid)
        if exit_code == 0 and epub_path is not None and rrow is not None:
            media_pres = _score_media_only(entry["truth_path"], epub_path)
            book_rows.append(
                {
                    "book_id": bid,
                    "track": entry["track"],
                    "lang": entry["lang"],
                    "is_scanned": entry["is_scanned"],
                    "scan_authenticity": entry["scan_authenticity"],
                    "pages": entry["pages"],
                    "exit_code": 0,
                    "book_composite_100": rrow["book_composite_100"],
                    "toc_chapter_f1": rrow["toc_chapter_f1"],
                    "toc_h1_f1": rrow["toc_h1_f1"],
                    "toc_full_f1": rrow["toc_full_f1"],
                    "pos_stitch_rate": rrow["pos_stitch_rate"],
                    "neg_stitch_preserve_rate": rrow["neg_stitch_preserve_rate"],
                    "stitch_score": rrow["stitch_score"],
                    "hf_leak_rate": rrow["hf_leak_rate"],
                    "body_text_nes": rrow["body_text_nes"],
                    "media_preservation": media_pres,
                    "epubcheck_status": rrow["epubcheck_status"],
                    "pending_reviews": tel["pending_reviews"],
                    "degraded_pages": tel["degraded_pages"],
                    "cost_usd": tel["cost_usd"],
                    "wall_s": tel["wall_s"],
                    "peak_rss_mib": tel["peak_rss_mib"],
                    "rust_ruler_sha256": rust_ruler_sha,
                    "python_script_sha256": py_sha,
                    "binary_sha": binary_sha,
                }
            )
        else:
            miss_ec = exit_code if exit_code != 0 else 1
            book_rows.append(
                {
                    "book_id": bid,
                    "track": entry["track"],
                    "lang": entry["lang"],
                    "is_scanned": entry["is_scanned"],
                    "scan_authenticity": entry["scan_authenticity"],
                    "pages": entry["pages"],
                    "exit_code": miss_ec,
                    "book_composite_100": 0.0,
                    "toc_chapter_f1": 0.0,
                    "toc_h1_f1": 0.0,
                    "toc_full_f1": 0.0,
                    "pos_stitch_rate": 0.0,
                    "neg_stitch_preserve_rate": 0.0,
                    "stitch_score": 0.0,
                    "hf_leak_rate": 1.0,
                    "body_text_nes": 0.0,
                    "media_preservation": 0.0,
                    "epubcheck_status": "missing_or_failed",
                    "pending_reviews": tel["pending_reviews"],
                    "degraded_pages": tel["degraded_pages"],
                    "cost_usd": tel["cost_usd"],
                    "wall_s": tel["wall_s"],
                    "peak_rss_mib": tel["peak_rss_mib"],
                    "rust_ruler_sha256": rust_ruler_sha,
                    "python_script_sha256": py_sha,
                    "binary_sha": binary_sha,
                }
            )

    aggregates = build_aggregates(book_rows)
    payload: dict[str, Any] = {
        "run_name": args.run_name,
        "exp_id": args.exp_id,
        "ts_utc": _utc_now_iso(),
        "mode": mode,
        "access_recorded": recorded,
        "access_token": access_token,
        "ruler_version": ruler_ver,
        "rust_ruler_sha256": rust_ruler_sha,
        "python_script_sha256": py_sha,
        "binary_sha": binary_sha,
        "frozen_sha256": frozen_sha_hex,
        "aggregates": aggregates,
        "books": book_rows,
    }
    (out_dir / "scores.json").write_text(json.dumps(payload, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    (out_dir / "summary.md").write_text(render_summary_md(payload), encoding="utf-8")

    finalize_access_slot(
        eval_log=eval_log,
        row_index=log_row_idx,
        rust_ruler_sha=rust_ruler_sha,
        summary_all=aggregates["all"],
        track_a=aggregates["track_a_synthetic_exact"],
        track_b=aggregates["track_b_real_public"],
        gap=aggregates["sim_to_real_gap"],
        total_cost_usd=float(aggregates["all"]["cost_usd"]),
    )

    all_s = aggregates["all"]
    print(
        f"DONE run={args.run_name} mode={mode} books={all_s['ok_books']}/{all_s['books']} "
        f"timeouts={all_s['timeouts']} book_100={all_s['book_composite_100']:.2f} "
        f"ruler={rust_ruler_sha[:12]} cost=${all_s['cost_usd']:.4f}"
    )
    return payload


# ===================== OFFLINE SELF-TEST =====================

def _make_minimal_pdf(text: str, pages: int = 1) -> bytes:
    """Build a valid minimal PDF 1.4 with pure stdlib bytes (no external dependencies)."""
    safe_txt = text.replace("\\", "\\\\").replace("(", "\\(").replace(")", "\\)")
    objs: list[bytes] = []
    # 1: Catalog, 2: Pages, 3: Font
    kids_refs = " ".join(f"{4 + i * 2} 0 R" for i in range(pages))
    objs.append(b"<< /Type /Catalog /Pages 2 0 R >>")
    objs.append(f"<< /Type /Pages /Kids [{kids_refs}] /Count {pages} >>".encode("ascii"))
    objs.append(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>")
    for i in range(pages):
        page_id = 4 + i * 2
        content_id = page_id + 1
        stream = f"BT /F1 12 Tf 72 720 Td ({safe_txt} p{i + 1}) Tj ET".encode("ascii")
        objs.append(
            f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] "
            f"/Resources << /Font << /F1 3 0 R >> >> /Contents {content_id} 0 R >>".encode("ascii")
        )
        objs.append(f"<< /Length {len(stream)} >>\nstream\n".encode("ascii") + stream + b"\nendstream")

    out = bytearray(b"%PDF-1.4\n")
    offsets = [0]
    for i, body in enumerate(objs, 1):
        offsets.append(len(out))
        out.extend(f"{i} 0 obj\n".encode("ascii"))
        out.extend(body)
        out.extend(b"\nendobj\n")
    xref_pos = len(out)
    out.extend(f"xref\n0 {len(objs) + 1}\n".encode("ascii"))
    out.extend(b"0000000000 65535 f \n")
    for off in offsets[1:]:
        out.extend(f"{off:010d} 00000 n \n".encode("ascii"))
    out.extend(
        f"trailer\n<< /Size {len(objs) + 1} /Root 1 0 R >>\nstartxref\n{xref_pos}\n%%EOF\n".encode("ascii")
    )
    return bytes(out)


def _write_frozen_manifest(frozen_path: Path, pdf_dir: Path, truth_dir: Path) -> None:
    lines: list[str] = []
    for p in sorted(pdf_dir.glob("*.pdf")):
        lines.append(f"{_sha256_file(p)}  pdfs/{p.name}")
    for p in sorted(truth_dir.glob("*.truth.json")):
        lines.append(f"{_sha256_file(p)}  truth/{p.name}")
    frozen_path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def _assert_zero_canaries(canaries: list[str], root_dir: Path, extra_texts: list[str]) -> None:
    for text in extra_texts:
        for c in canaries:
            assert c not in text, f"TRUTH LEAK detected in stdout/stderr: canary len={len(c)}"
    for p in sorted(root_dir.rglob("*")):
        if not p.is_file() or p.suffix.lower() in (".epub", ".pdf", ".png", ".jpg", ".jpeg", ".lock"):
            continue
        txt = p.read_text(encoding="utf-8", errors="ignore")
        for c in canaries:
            assert c not in txt, f"TRUTH LEAK detected in {p.name}: canary len={len(c)}"


def run_self_test(binary_arg: str | None) -> int:
    binary = Path(binary_arg).resolve() if binary_arg else (REPO_ROOT / "target" / "release" / "unspine")
    if not binary.is_file():
        raise SystemExit(f"FATAL: --self-test binary not found: {binary}")

    assert effective_timeout_s(600, 12) == 600
    assert effective_timeout_s(600, 59) == 600
    assert effective_timeout_s(600, 60) == 1080
    assert effective_timeout_s(600, 70) == 1260
    assert effective_timeout_s(1500, 70) == 1500

    canaries = [
        "CANARY_TITLE_ALPHA_9481",
        "CANARY_TITLE_BETA_9482",
        "CANARY_TOC_H1_5512",
        "CANARY_TOC_SUB_5513",
        "CANARY_SEAM_TAIL_3301",
        "CANARY_SEAM_HEAD_3302",
        "CANARY_NEG_TAIL_4401",
        "CANARY_NEG_HEAD_4402",
        "CANARY_PROSE_SECRET_7723",
        "CANARY_HF_SECRET_6610",
        "https://example.invalid/sealed-canary-8821",
        "CANARY_FULLTEXT_9910",
    ]
    truth_a = {
        "book_id": "v2t2_st_synth",
        "track": "synthetic_exact",
        "lang": "en",
        "pages": 2,
        "is_scanned": False,
        "scan_authenticity": "digital_native",
        "title": "CANARY_TITLE_ALPHA_9481",
        "source_provenance": "https://example.invalid/sealed-canary-8821",
        "expected_chapters": ["CANARY_TOC_H1_5512"],
        "toc_hierarchy": [
            {"level": 1, "title": "CANARY_TOC_H1_5512"},
            {"level": 2, "title": "CANARY_TOC_SUB_5513"},
        ],
        "running_hf_patterns": ["CANARY_HF_SECRET_6610"],
        "min_expected_figures": 1,
        "min_expected_tables": 1,
        "expected_footnotes": 0,
        "sample_cross_page_seams": [{"tail": "CANARY_SEAM_TAIL_3301", "head": "CANARY_SEAM_HEAD_3302"}],
        "negative_non_stitch_seams": [{"tail": "CANARY_NEG_TAIL_4401", "head": "CANARY_NEG_HEAD_4402"}],
        "reference_text_pages": [{"page_num": 1, "text": "CANARY_PROSE_SECRET_7723"}],
        "full_text": "CANARY_FULLTEXT_9910",
    }
    truth_b = {
        "book_id": "v2t2_st_real",
        "track": "real_public",
        "lang": "ko",
        "pages": 70,
        "is_scanned": True,
        "scan_authenticity": "authentic_real_scan",
        "title": "CANARY_TITLE_BETA_9482",
        "source_provenance": "https://example.invalid/sealed-canary-8821",
        "expected_chapters": ["CANARY_TOC_H1_5512"],
        "toc_hierarchy": [{"level": 1, "title": "CANARY_TOC_H1_5512"}],
        "running_hf_patterns": [],
        "min_expected_figures": 0,
        "min_expected_tables": 0,
        "expected_footnotes": 0,
        "sample_cross_page_seams": [],
        "negative_non_stitch_seams": [],
        "reference_text_pages": [],
    }

    with tempfile.TemporaryDirectory(prefix="unspine_sealed_v2_2_st_") as td_s:
        td = Path(td_s)
        pdf_dir = td / "pdfs"
        truth_dir = td / "truth"
        pdf_dir.mkdir()
        truth_dir.mkdir()
        (pdf_dir / "v2t2_st_synth.pdf").write_bytes(_make_minimal_pdf("Synthetic sample line", pages=2))
        (pdf_dir / "v2t2_st_real.pdf").write_bytes(_make_minimal_pdf("Second sample line", pages=1))
        (truth_dir / "v2t2_st_synth.truth.json").write_text(json.dumps(truth_a), encoding="utf-8")
        (truth_dir / "v2t2_st_real.truth.json").write_text(json.dumps(truth_b), encoding="utf-8")
        frozen = td / "FROZEN_TEST.sha256"
        _write_frozen_manifest(frozen, pdf_dir, truth_dir)

        # 1. SHA verification pass, tamper fail, and extra-file fail
        fsha, n_ver = verify_frozen_sha(frozen, truth_dir, pdf_dir, require_pdfs=True)
        assert len(fsha) == 64 and n_ver == 4
        bad_pdf_dir = td / "pdfs_bad"
        shutil.copytree(pdf_dir, bad_pdf_dir)
        (bad_pdf_dir / "v2t2_st_synth.pdf").write_bytes(b"tampered")
        try:
            verify_frozen_sha(frozen, truth_dir, bad_pdf_dir, require_pdfs=True)
            raise AssertionError("Tampered PDF must fail SHA verification")
        except SystemExit:
            pass
        extra_truth_dir = td / "truth_extra"
        shutil.copytree(truth_dir, extra_truth_dir)
        (extra_truth_dir / "extra.truth.json").write_text("{}", encoding="utf-8")
        try:
            verify_frozen_sha(frozen, extra_truth_dir, pdf_dir, require_pdfs=True)
            raise AssertionError("Extra truth file must fail SHA verification")
        except SystemExit:
            pass

        # 2. Replay CLI run via subprocess (checks stdout/stderr/files for 0 truth leaks)
        eval_log_dir = td / "eval_logs"
        eval_log_dir.mkdir()
        eval_log = eval_log_dir / "eval_log.jsonl"
        replay_out = td / "replay_out"
        p_rep = subprocess.run(
            [
                sys.executable,
                str(SCRIPT_PATH),
                "--pdf-dir",
                str(pdf_dir),
                "--truth-dir",
                str(truth_dir),
                "--binary",
                str(binary),
                "--out-dir",
                str(replay_out),
                "--run-name",
                "st_replay",
                "--exp-id",
                "ST-REPLAY",
                "--frozen-sha",
                str(frozen),
                "--eval-log",
                str(eval_log),
                "--replay",
                "--record-access",
                "--access-token",
                "batch-1",
                "--no-epubcheck",
            ],
            capture_output=True,
            text=True,
            check=False,
        )
        assert p_rep.returncode == 0, f"Replay CLI failed ({p_rep.returncode}): {p_rep.stderr or p_rep.stdout}"
        rep_scores = json.loads((replay_out / "scores.json").read_text(encoding="utf-8"))
        required_book_keys = {
            "book_id",
            "track",
            "lang",
            "is_scanned",
            "scan_authenticity",
            "pages",
            "exit_code",
            "book_composite_100",
            "toc_chapter_f1",
            "toc_h1_f1",
            "toc_full_f1",
            "pos_stitch_rate",
            "neg_stitch_preserve_rate",
            "stitch_score",
            "hf_leak_rate",
            "body_text_nes",
            "media_preservation",
            "epubcheck_status",
            "pending_reviews",
            "degraded_pages",
            "cost_usd",
            "wall_s",
            "peak_rss_mib",
            "rust_ruler_sha256",
            "python_script_sha256",
            "binary_sha",
        }
        assert len(rep_scores["books"]) == 2
        for brow in rep_scores["books"]:
            assert required_book_keys <= set(brow.keys()), f"Missing keys: {required_book_keys - set(brow.keys())}"
            assert brow["rust_ruler_sha256"] == EXPECTED_RUST_RULER_SHA256
            assert len(brow["python_script_sha256"]) == 64
            assert len(brow["binary_sha"]) == 64
        _assert_zero_canaries(canaries, replay_out, [p_rep.stdout, p_rep.stderr])
        _assert_zero_canaries(canaries, eval_log_dir, [])

        # 3. --score-only competitor EPUB scoring (without --pdf-dir) + parity check
        comp_epubs = td / "comp_epubs"
        comp_epubs.mkdir()
        ev._write_dummy_epub_from_truth(truth_a, comp_epubs / "v2t2_st_synth.epub", degrade=False)
        ev._write_dummy_epub_from_truth(truth_b, comp_epubs / "v2t2_st_real.epub", degrade=False)
        so_out = td / "score_only_out"
        p_so = subprocess.run(
            [
                sys.executable,
                str(SCRIPT_PATH),
                "--truth-dir",
                str(truth_dir),
                "--binary",
                str(binary),
                "--out-dir",
                str(so_out),
                "--epub-dir",
                str(comp_epubs),
                "--run-name",
                "st_comp",
                "--frozen-sha",
                str(frozen),
                "--eval-log",
                str(eval_log),
                "--score-only",
                "--record-access",
                "--access-token",
                "batch-1",
                "--no-epubcheck",
            ],
            capture_output=True,
            text=True,
            check=False,
        )
        assert p_so.returncode == 0, f"Score-only CLI failed ({p_so.returncode}): {p_so.stderr or p_so.stdout}"
        so_scores = json.loads((so_out / "scores.json").read_text(encoding="utf-8"))
        so_by_id = {r["book_id"]: r for r in so_scores["books"]}
        assert so_by_id["v2t2_st_synth"]["exit_code"] == 0
        assert so_by_id["v2t2_st_synth"]["epubcheck_status"] == "skipped_not_installed"
        assert so_by_id["v2t2_st_synth"]["media_preservation"] == 1.0
        py_check = ev.score_book_epub_v2(truth_a, comp_epubs / "v2t2_st_synth.epub", epubcheck_jar=None)
        # Rust eval-book enforces full 7-layer Tier-A validation (dcterms:modified + broken img links),
        # so compare all content sub-metrics strictly and assert exact Rust composite 86.67 on dummy EPUB.
        assert abs(so_by_id["v2t2_st_synth"]["toc_chapter_f1"] - py_check["toc_chapter_f1"]) <= 0.002
        assert abs(so_by_id["v2t2_st_synth"]["stitch_score"] - py_check["stitch_score"]) <= 0.002
        assert abs(so_by_id["v2t2_st_synth"]["hf_leak_rate"] - py_check["hf_leak_rate"]) <= 0.002
        assert abs(so_by_id["v2t2_st_synth"]["body_text_nes"] - py_check["sampled_text_nes"]) <= 0.002
        assert so_by_id["v2t2_st_synth"]["book_composite_100"] == 86.67, so_by_id["v2t2_st_synth"]["book_composite_100"]
        _assert_zero_canaries(canaries, so_out, [p_so.stdout, p_so.stderr])
        # Verify batch-1 was shared across replay + score-only (still 1 distinct slot)
        rows_after_b1 = _read_eval_log(eval_log)
        assert len({_slot_key(r, i) for i, r in enumerate(rows_after_b1)}) == 1

        # 4. Enforce MAX_TOTAL_EVALS = 3 across distinct accesses (refuse 4th with exit code 2)
        for tok in ("batch-2", "batch-3"):
            p_ok = subprocess.run(
                [
                    sys.executable,
                    str(SCRIPT_PATH),
                    "--truth-dir",
                    str(truth_dir),
                    "--binary",
                    str(binary),
                    "--out-dir",
                    str(so_out),
                    "--epub-dir",
                    str(comp_epubs),
                    "--run-name",
                    f"st_{tok}",
                    "--eval-log",
                    str(eval_log),
                    "--score-only",
                    "--record-access",
                    "--access-token",
                    tok,
                    "--no-epubcheck",
                ],
                capture_output=True,
                text=True,
                check=False,
            )
            assert p_ok.returncode == 0, f"Expected slot {tok} to succeed"

        p_deny = subprocess.run(
            [
                sys.executable,
                str(SCRIPT_PATH),
                "--truth-dir",
                str(truth_dir),
                "--binary",
                str(binary),
                "--out-dir",
                str(so_out),
                "--epub-dir",
                str(comp_epubs),
                "--run-name",
                "st_batch_4",
                "--eval-log",
                str(eval_log),
                "--score-only",
                "--record-access",
                "--access-token",
                "batch-4",
                "--no-epubcheck",
            ],
            capture_output=True,
            text=True,
            check=False,
        )
        assert p_deny.returncode == 2, f"Expected exit code 2 on 4th distinct eval, got {p_deny.returncode}"

        # 5. Ruler mismatch hard-stop check
        try:
            _probe_binary_ruler_sha(binary, "0" * 64)
            raise AssertionError("Mismatched ruler SHA must abort")
        except SystemExit:
            pass

        # 6. Isolated spend logging schema + hard cap verification (never touches repo spend.jsonl)
        orig_log, orig_lock = api_client.SPEND_LOG, api_client.SPEND_LOCK
        try:
            api_client.SPEND_LOG = td / "spend.jsonl"
            api_client.SPEND_LOCK = td / ".spend.lock"
            api_client.log_cli_spend(
                exp_id="ST-SPEND",
                model="test-model",
                cost_usd=0.012345,
                prompt_tokens=100,
                completion_tokens=200,
                latency_ms=345,
                note="st_spend:v2t2_st_synth:ok",
            )
            spend_rows = [json.loads(ln) for ln in api_client.SPEND_LOG.read_text(encoding="utf-8").splitlines() if ln.strip()]
            assert len(spend_rows) == 1
            sr = spend_rows[0]
            for k in ("ts_utc", "exp_id", "provider", "model", "prompt_tokens", "completion_tokens", "cost_usd", "latency_ms", "status", "note"):
                assert k in sr
            assert sr["provider"] == "unspine_cli" and sr["status"] == 200
            api_client.log_cli_spend(exp_id="ST-SPEND", model="test-model", cost_usd=12.50, note="cap-test")
            try:
                api_client._check_budget_locked(reserve_usd=0.02)
                raise AssertionError("Daily cap >= $12 must raise BudgetExceededError")
            except api_client.BudgetExceededError:
                pass
        finally:
            api_client.SPEND_LOG, api_client.SPEND_LOCK = orig_log, orig_lock

        # 3b. Verify default EPUBCheck ON invokes EPUBCheck jar (not skipped) when jar is present
        ec_jar = find_epubcheck_jar()
        if ec_jar is not None:
            so_ec_out = td / "score_only_ec_out"
            p_ec = subprocess.run(
                [
                    sys.executable,
                    str(SCRIPT_PATH),
                    "--truth-dir",
                    str(truth_dir),
                    "--binary",
                    str(binary),
                    "--out-dir",
                    str(so_ec_out),
                    "--epub-dir",
                    str(comp_epubs),
                    "--run-name",
                    "st_comp_ec",
                    "--eval-log",
                    str(eval_log),
                    "--score-only",
                ],
                capture_output=True,
                text=True,
                check=False,
            )
            assert p_ec.returncode == 0, f"EPUBCheck-ON score-only failed ({p_ec.returncode})"
            ec_scores = json.loads((so_ec_out / "scores.json").read_text(encoding="utf-8"))
            assert all(r["epubcheck_status"] != "skipped_not_installed" for r in ec_scores["books"])
            _assert_zero_canaries(canaries, so_ec_out, [p_ec.stdout, p_ec.stderr])

        # 7. Exact RSS helper check (non-match -> None; exact `/unspine convert` match -> > 0 MiB)
        assert _poll_exact_rss_mib(os.getpid(), binary) is None
        fake_bin = td / binary.name
        fake_bin.symlink_to(Path(sys.executable))
        p_rss = subprocess.Popen(
            [str(fake_bin), "-c", "import time; time.sleep(0.4)", "convert"],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        try:
            # Verify negative case: `-c` separates binary and `convert` so exact match fails
            assert _poll_exact_rss_mib(p_rss.pid, binary) is None
        finally:
            p_rss.terminate()
            p_rss.wait()
        fake_script = td / "fake_unspine"
        fake_script.write_text("#!/bin/sh\nsleep 0.4\n", encoding="utf-8")
        fake_script.chmod(0o755)
        p_rss_ok = subprocess.Popen(
            [str(fake_script), "convert", "dummy.pdf"],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        try:
            time.sleep(0.1)
            rss_val = _poll_exact_rss_mib(p_rss_ok.pid, fake_script)
            assert rss_val is not None and rss_val > 0.0, f"Expected positive RSS MiB, got {rss_val}"
        finally:
            p_rss_ok.terminate()
            p_rss_ok.wait()

    print(
        f"SELF-TEST PASSED: sha_check=OK replay=OK ruler={EXPECTED_RUST_RULER_SHA256[:12]} "
        f"score_only=OK epubcheck={'ON' if find_epubcheck_jar() else 'N/A'} zero_truth_leaks=OK "
        f"max_total_evals_guard=OK spend_schema=OK timeout_autoscale=OK rss_poll=OK"
    )
    return 0


def build_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(description="Hardened supervisor runner for Corpus v2.2 sealed evaluation.")
    p.add_argument("--pdf-dir", default="", help="Directory containing sealed *.pdf files.")
    p.add_argument("--truth-dir", default="", help="Directory containing sealed *.truth.json files.")
    p.add_argument("--binary", default="", help="Path to unspine release binary.")
    p.add_argument("--out-dir", default="", help="Directory to write scores.json and summary.md.")
    p.add_argument("--run-name", default="sealed_v2_2", help="Opaque run label (default: sealed_v2_2).")
    p.add_argument("--exp-id", default="SEALED-V2.2", help="Experiment ID logged to bench/spend.jsonl.")
    p.add_argument("--concurrency", type=int, default=2, help="UNSPINE_VISION_CONCURRENCY (default: 2).")
    p.add_argument("--timeout-s", type=int, default=600, help="Base per-book timeout s (>=60p scales to pages*18).")
    p.add_argument("--max-cost-usd", type=float, default=1.50, help="Per-book CLI spend cap USD (default: 1.50).")
    p.add_argument("--frozen-sha", default="", help="Optional FROZEN_V2.2.sha256 manifest to verify.")
    p.add_argument("--eval-log", default=str(DEFAULT_EVAL_LOG), help="Path to anti-overfit JSONL access log.")
    p.add_argument("--access-token", default="", help="Shared batch token so related runs count as 1 access.")
    p.add_argument("--record-access", action="store_true", help="Record/enforce an access slot even in score-only/replay.")
    p.add_argument("--cache-dir", default="", help="Optional cache/jobs dir (default: <out-dir>/cache).")
    p.add_argument("--score-only", action="store_true", help="Score pre-generated EPUBs without conversion.")
    p.add_argument("--epub-dir", default="", help="Pre-generated EPUB directory for --score-only.")
    p.add_argument("--no-epubcheck", action="store_true", help="Disable EPUBCheck (ON by default).")
    p.add_argument("--replay", action="store_true", help="Pass --replay to unspine convert (zero API calls).")
    p.add_argument("--self-test", action="store_true", help="Run offline self-test in a temporary directory.")
    p.add_argument("--extra-args", nargs=argparse.REMAINDER, default=[], help="Extra args for unspine convert (place last).")
    return p


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    if args.self_test:
        return run_self_test(args.binary or None)

    missing = [name for name in ("truth_dir", "binary", "out_dir") if not getattr(args, name)]
    if not args.score_only and not args.pdf_dir:
        missing.insert(0, "pdf_dir")
    if missing:
        raise SystemExit(f"FATAL: missing required args: {', '.join('--' + m.replace('_', '-') for m in missing)}")

    try:
        run_evaluation(args)
    except PermissionError as exc:
        print(str(exc), file=sys.stderr)
        return 2
    except api_client.BudgetExceededError as exc:
        print(f"BUDGET STOP: {exc}", file=sys.stderr)
        return 3
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
