#!/usr/bin/env python3
"""Run Layer A robustness sweep against the unspine release binary.

Subcommands / modes:
  --mode offline    Run `unspine inspect --json` + `unspine convert --replay --preset fast --decisions none`
                    + garbled-text audit + EPUBCheck 5.4.0 on every PDF in layer_a_manifest.json.
  --mode epubcheck  (Re-)run EPUBCheck 5.4.0 only on produced EPUBs.
  --mode live-slice Run rate-limited live VLM slice (20 diverse edge PDFs, <=2 pages each,
                    <=40 total pages, UNSPINE_VISION_CONCURRENCY=1, 4s sleep between docs).
  --mode summarize  Aggregate raw JSONL outputs into summary.json + print key metrics.

Note: `unspine convert` has no `--offline` flag in this version; `--replay --preset fast
--decisions none` with stripped API env vars guarantees zero external API calls.
"""

from __future__ import annotations

import argparse
import concurrent.futures
import json
import os
import re
import resource
import shutil
import signal
import subprocess
import sys
import threading
import time
import unicodedata
import zipfile
from collections import Counter, defaultdict
from pathlib import Path
from typing import Any
from xml.etree import ElementTree as ET

REPO_ROOT = Path(__file__).resolve().parents[2]
UNSPINE_BIN = REPO_ROOT / "target" / "release" / "unspine"
MANIFEST_PATH = REPO_ROOT / "corpus" / "campaign" / "layer_a_manifest.json"
EPUBCHECK_JAR = REPO_ROOT / "bench" / ".tools" / "epubcheck" / "epubcheck.jar"
PYMUPDF_PYTHON = REPO_ROOT / "bench" / ".venv-pymupdf" / "bin" / "python"
RAW_DIR = REPO_ROOT / "bench" / "campaign" / "raw" / "layer_a"

INSPECT_JSONL = RAW_DIR / "inspect.jsonl"
CONVERT_JSONL = RAW_DIR / "convert.jsonl"
EPUBCHECK_JSONL = RAW_DIR / "epubcheck.jsonl"
LIVE_JSONL = RAW_DIR / "live_slice.jsonl"
LIVE_SLICES_DIR = RAW_DIR / "live_slices"
LIVE_EPUBS_DIR = RAW_DIR / "live_epubs"
LIVE_REPORTS_DIR = RAW_DIR / "live_reports"
EPUBS_DIR = RAW_DIR / "epubs"
REPORTS_DIR = RAW_DIR / "reports"
JOBS_DIR = RAW_DIR / "jobs"
CACHE_DIR = RAW_DIR / "cache"
WORKDIR = RAW_DIR / "workdir"
CONFIG_PATH = RAW_DIR / "layer_a.toml"
SUMMARY_PATH = RAW_DIR / "summary.json"

CID_RE = re.compile(r"\(cid:\d+\)")
HTML_WS_RE = re.compile(r"\s+")
REPLAY_PLACEHOLDER_RE = re.compile(r"Sample page \d+ transcribed in offline replay mode\.")
SECRET_REDACT_RE = re.compile(r"(Bearer\s+[A-Za-z0-9._-]+|sk-[A-Za-z0-9_-]{8,}|api[_-]?key=\S+)", re.I)

API_ENV_VARS = [
    "UNSPINE_VISION_API_KEY",
    "UNSPINE_DECISIONS_API_KEY",
    "OPENAI_API_KEY",
    "LIQUID_API_KEY",
    "UNSPINE_VISION_API_BASE",
    "UNSPINE_DECISIONS_API_BASE",
    "UNSPINE_DECISIONS_PROVIDER",
    "EPUBCHECK_JAR",
]

_jobs_lock = threading.Lock()


def sanitize_text(s: str, max_len: int = 500) -> str:
    cleaned = SECRET_REDACT_RE.sub("[REDACTED]", s or "")
    cleaned = cleaned.replace("\x00", "")
    return cleaned[:max_len]


def write_offline_config() -> None:
    RAW_DIR.mkdir(parents=True, exist_ok=True)
    JOBS_DIR.mkdir(parents=True, exist_ok=True)
    CACHE_DIR.mkdir(parents=True, exist_ok=True)
    WORKDIR.mkdir(parents=True, exist_ok=True)
    EPUBS_DIR.mkdir(parents=True, exist_ok=True)
    REPORTS_DIR.mkdir(parents=True, exist_ok=True)
    toml_txt = f"""preset = "fast"
hitl_mode = "auto"
max_cost_usd = 0.0
cache_dir = "{CACHE_DIR.as_posix()}"

[vision]
base_url = "http://127.0.0.1:9/v1"
model = "offline-disabled"
max_tokens = 1024
max_tokens_ceiling = 2048
concurrency = 2
timeout_secs = 5
input_usd_per_1m = 0.0
output_usd_per_1m = 0.0

[decisions]
provider = "none"
base_url = "http://127.0.0.1:9/v1"
model = "none"
concurrency = 2
timeout_secs = 5
input_usd_per_1m = 0.0

[epub]
reader_profile = "universal"
horizontalize_vertical = false
photo_codec = "jpeg"
emit_page_list = true
emit_ncx = true
emit_ruby_rb = true

[server]
host = "127.0.0.1"
port = 0
data_dir = "{JOBS_DIR.as_posix()}"
max_cost_usd_cap = 0.0
daily_budget_usd = 0.0
"""
    CONFIG_PATH.write_text(toml_txt, encoding="utf-8")


def offline_env() -> dict[str, str]:
    env = dict(os.environ)
    for k in API_ENV_VARS:
        env.pop(k, None)
    env["RUST_BACKTRACE"] = "1"
    env["NO_COLOR"] = "1"
    return env


def run_with_rusage(
    cmd: list[str],
    cwd: Path,
    env: dict[str, str],
    timeout_s: float,
) -> dict[str, Any]:
    """Run subprocess in its own process group, measuring wall time and peak RSS (MB)."""
    t0 = time.monotonic()
    timed_out = False
    proc = subprocess.Popen(
        cmd,
        cwd=str(cwd),
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        start_new_session=True,
    )
    stdout_b = b""
    stderr_b = b""
    # Poll via communicate with timeout; note wait4 gives exact child+descendants RSS on POSIX
    try:
        stdout_b, stderr_b = proc.communicate(timeout=timeout_s)
        rc = proc.returncode
        peak_rss_mb = None
    except subprocess.TimeoutExpired:
        timed_out = True
        try:
            os.killpg(proc.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        try:
            stdout_b, stderr_b = proc.communicate(timeout=5)
        except Exception:
            pass
        rc = -9
        peak_rss_mb = None

    elapsed_ms = int((time.monotonic() - t0) * 1000)
    stdout_s = stdout_b.decode("utf-8", errors="replace")
    stderr_s = stderr_b.decode("utf-8", errors="replace")
    panicked = ("panicked at" in stderr_s) or ("RUST_BACKTRACE" in stderr_s and "stack backtrace:" in stderr_s)
    sig_crash = rc < 0 and not timed_out
    return {
        "rc": rc,
        "timed_out": timed_out,
        "panicked": panicked,
        "sig_crash": sig_crash,
        "elapsed_ms": elapsed_ms,
        "peak_rss_mb": peak_rss_mb,
        "stdout": stdout_s,
        "stderr": stderr_s,
    }


def run_with_time_l(
    cmd: list[str],
    cwd: Path,
    env: dict[str, str],
    timeout_s: float,
) -> dict[str, Any]:
    """On macOS wrap command with `/usr/bin/time -l` to get per-process peak RSS in bytes."""
    use_time_l = sys.platform == "darwin" and Path("/usr/bin/time").exists()
    actual_cmd = ["/usr/bin/time", "-l", *cmd] if use_time_l else cmd
    res = run_with_rusage(actual_cmd, cwd=cwd, env=env, timeout_s=timeout_s)
    if use_time_l:
        m = re.search(r"(\d+)\s+maximum resident set size", res["stderr"])
        if m:
            res["peak_rss_mb"] = round(int(m.group(1)) / (1024 * 1024), 2)
        # Strip noisy `/usr/bin/time -l` stats block from stderr snippet
        if "real" in res["stderr"] and "maximum resident set size" in res["stderr"]:
            idx = res["stderr"].rfind("\n")
            lines = [ln for ln in res["stderr"].splitlines() if not re.search(r"(maximum resident set size|average shared|average unshared|page reclaims|page faults|swaps|block input|block output|messages sent|messages received|signals received|voluntary context|involuntary context|instructions retired|cycles elapsed|peak memory footprint|\breal\b.*\buser\b.*\bsys\b)", ln)]
            res["stderr"] = "\n".join(lines).strip()
    return res


def classify_error(rc: int, timed_out: bool, panicked: bool, sig_crash: bool, stderr: str) -> str:
    if timed_out:
        return "timeout"
    if panicked:
        return "rust_panic"
    if sig_crash:
        sig_num = -rc
        return f"signal_{sig_num}"
    if rc == 0:
        return "ok"
    low = stderr.lower()
    if "does not begin with %pdf-" in low:
        return "rejected_pdf_magic_prefix"
    if "neither lopdf nor pdfinfo could open" in low:
        return "rejected_unopenable"
    if "zero pages" in low:
        return "rejected_zero_pages"
    if "could not determine pdf page count" in low:
        return "rejected_page_count"
    if "pdftotext" in low or "bbox-layout" in low:
        return "error_pdftotext"
    if "pdftoppm" in low or "render" in low:
        return "error_poppler_render"
    if "epub" in low:
        return "error_epub_build"
    if "invalid or unsupported pdf" in low:
        return "error_invalid_pdf_other"
    if "out of memory" in low or "allocation" in low:
        return "error_oom"
    if "i/o error" in low or "no such file" in low:
        return "error_io"
    return "error_other"


def inspect_one(item: dict[str, Any], timeout_s: float) -> dict[str, Any]:
    pdf_path = REPO_ROOT / item["rel_path"]
    cmd = [str(UNSPINE_BIN), "--config", str(CONFIG_PATH), "inspect", "--json", str(pdf_path)]
    r = run_with_time_l(cmd, cwd=WORKDIR, env=offline_env(), timeout_s=timeout_s)
    err_kind = classify_error(r["rc"], r["timed_out"], r["panicked"], r["sig_crash"], r["stderr"])

    rec: dict[str, Any] = {
        "doc_id": item["doc_id"],
        "source": item["source"],
        "expected_class": item["expected_class"],
        "language_manifest": item["language"],
        "edge_tags": item["edge_tags"],
        "rc": r["rc"],
        "timed_out": r["timed_out"],
        "panicked": r["panicked"],
        "sig_crash": r["sig_crash"],
        "err_kind": err_kind,
        "elapsed_ms": r["elapsed_ms"],
        "peak_rss_mb": r["peak_rss_mb"],
        "stderr_head": sanitize_text(r["stderr"], 350),
    }

    if r["rc"] == 0 and r["stdout"].strip():
        try:
            data = json.loads(r["stdout"])
            meta = data.get("metadata", {})
            pages = data.get("pages", [])
            verdicts = Counter()
            langs = Counter()
            total_chars = 0
            blank_pages = 0
            two_col_pages = 0
            vertical_pages = 0
            tr3_pages = 0
            nfd_pages = 0
            kangxi_pages = 0
            old_hangul_pages = 0
            for p in pages:
                th = p.get("text_health", {}) or {}
                v = th.get("verdict") or "none"
                verdicts[v] += 1
                langs[p.get("lang") or "unknown"] += 1
                total_chars += int(th.get("char_count", 0))
                if p.get("is_blank"):
                    blank_pages += 1
                if p.get("likely_two_column"):
                    two_col_pages += 1
                if p.get("writing_direction") == "vertical_rl":
                    vertical_pages += 1
                if float(th.get("tr3_invisible_ratio", 0.0)) > 0.05:
                    tr3_pages += 1
                if int(th.get("nfd_repaired_count", 0)) > 0:
                    nfd_pages += 1
                if float(th.get("kangxi_ratio", 0.0)) > 0.0:
                    kangxi_pages += 1
                if th.get("old_hangul_detected"):
                    old_hangul_pages += 1
            rec.update({
                "page_count": int(meta.get("page_count", len(pages))),
                "pymupdf_pages": int(item.get("pymupdf_pages", 0)),
                "pdfinfo_pages": int(item.get("pdfinfo_pages", 0)),
                "has_embedded_fonts": bool(meta.get("has_embedded_fonts", False)),
                "outline_len": len(meta.get("outline", []) or []),
                "total_chars": total_chars,
                "blank_pages": blank_pages,
                "two_col_pages": two_col_pages,
                "vertical_pages": vertical_pages,
                "tr3_pages": tr3_pages,
                "nfd_pages": nfd_pages,
                "kangxi_pages": kangxi_pages,
                "old_hangul_pages": old_hangul_pages,
                "verdicts": dict(verdicts),
                "langs": dict(langs),
            })
        except Exception as ex:
            rec["err_kind"] = "error_invalid_json"
            rec["stderr_head"] = sanitize_text(f"JSON parse error: {ex}", 300)
    return rec


def audit_epub_text(epub_path: Path) -> dict[str, Any]:
    stats = {
        "xhtml_files": 0,
        "total_chars": 0,
        "fffd_count": 0,
        "pua_count": 0,
        "kangxi_count": 0,
        "nfd_diff_chars": 0,
        "compat_jamo_count": 0,
        "cid_literal_count": 0,
        "ctrl_char_count": 0,
        "replay_placeholder_hits": 0,
        "parse_error": None,
        "sample_garbled": "",
    }
    try:
        with zipfile.ZipFile(epub_path, "r") as zf:
            names = [n for n in zf.namelist() if n.lower().endswith(".xhtml") and "nav" not in Path(n).name.lower()]
            stats["xhtml_files"] = len(names)
            all_txt_parts: list[str] = []
            for n in sorted(names):
                raw = zf.read(n).decode("utf-8", errors="replace")
                try:
                    root = ET.fromstring(raw)
                    # Extract body text only
                    body = None
                    for el in root.iter():
                        if el.tag.endswith("}body") or el.tag == "body":
                            body = el
                            break
                    txt = "".join(body.itertext()) if body is not None else "".join(root.itertext())
                except ET.ParseError as pe:
                    stats["parse_error"] = sanitize_text(f"{n}: {pe}", 200)
                    txt = re.sub(r"<[^>]+>", " ", raw)
                all_txt_parts.append(txt)
            full = HTML_WS_RE.sub(" ", " ".join(all_txt_parts)).strip()
            stats["total_chars"] = len(full)
            stats["replay_placeholder_hits"] = len(REPLAY_PLACEHOLDER_RE.findall(full))
            stats["cid_literal_count"] = len(CID_RE.findall(full))
            nfd_diff = 0
            for ch in full:
                cp = ord(ch)
                if cp == 0xFFFD:
                    stats["fffd_count"] += 1
                elif 0xE000 <= cp <= 0xF8FF:
                    stats["pua_count"] += 1
                elif 0x2F00 <= cp <= 0x2FD5:
                    stats["kangxi_count"] += 1
                elif 0x3131 <= cp <= 0x318E:
                    stats["compat_jamo_count"] += 1
                elif cp < 0x20 and cp not in (0x09, 0x0A, 0x0D):
                    stats["ctrl_char_count"] += 1
            nfc = unicodedata.normalize("NFC", full)
            if nfc != full:
                nfd_diff = abs(len(full) - len(nfc))
                if nfd_diff == 0:
                    nfd_diff = sum(1 for a, b in zip(full, nfc) if a != b)
            stats["nfd_diff_chars"] = nfd_diff
            if stats["fffd_count"] or stats["pua_count"] or stats["cid_literal_count"]:
                m = re.search(r".{0,20}(?:\uFFFD|[\uE000-\uF8FF]|\(cid:\d+\)).{0,20}", full)
                if m:
                    stats["sample_garbled"] = sanitize_text(m.group(0), 80)
    except Exception as ex:
        stats["parse_error"] = sanitize_text(str(ex), 200)
    return stats


def cleanup_job_dirs_after_doc(doc_id_marker: Path) -> None:
    """Keep per-job disk usage low during 1,300+ doc sweep (we keep epubs + reports separately)."""
    # Periodically safe cleanup when no active job references old dirs is done outside parallel worker.
    pass


def convert_one(item: dict[str, Any], timeout_s: float) -> dict[str, Any]:
    pdf_path = REPO_ROOT / item["rel_path"]
    out_epub = EPUBS_DIR / f"{item['doc_id']}.epub"
    out_report = REPORTS_DIR / f"{item['doc_id']}.json"
    if out_epub.exists():
        out_epub.unlink()
    if out_report.exists():
        out_report.unlink()

    # Give each worker its own ephemeral data_dir so we can delete preview PNGs safely right after!
    doc_data_dir = JOBS_DIR / item["doc_id"]
    doc_cfg_path = RAW_DIR / f"cfg_{item['doc_id']}.toml"
    doc_data_dir.mkdir(parents=True, exist_ok=True)
    cfg_txt = CONFIG_PATH.read_text(encoding="utf-8").replace(
        f'data_dir = "{JOBS_DIR.as_posix()}"',
        f'data_dir = "{doc_data_dir.as_posix()}"',
    )
    doc_cfg_path.write_text(cfg_txt, encoding="utf-8")

    cmd = [
        str(UNSPINE_BIN),
        "--config", str(doc_cfg_path),
        "convert",
        str(pdf_path),
        "--output", str(out_epub),
        "--preset", "fast",
        "--decisions", "none",
        "--replay",
        "--report", str(out_report),
    ]
    r = run_with_time_l(cmd, cwd=WORKDIR, env=offline_env(), timeout_s=timeout_s)
    err_kind = classify_error(r["rc"], r["timed_out"], r["panicked"], r["sig_crash"], r["stderr"])

    rec: dict[str, Any] = {
        "doc_id": item["doc_id"],
        "source": item["source"],
        "expected_class": item["expected_class"],
        "language_manifest": item["language"],
        "edge_tags": item["edge_tags"],
        "rc": r["rc"],
        "timed_out": r["timed_out"],
        "panicked": r["panicked"],
        "sig_crash": r["sig_crash"],
        "err_kind": err_kind,
        "elapsed_ms": r["elapsed_ms"],
        "peak_rss_mb": r["peak_rss_mb"],
        "epub_exists": out_epub.is_file() and out_epub.stat().st_size > 0,
        "epub_bytes": out_epub.stat().st_size if out_epub.is_file() else 0,
        "stderr_head": sanitize_text(r["stderr"], 350),
    }

    if out_report.is_file():
        try:
            rep = json.loads(out_report.read_text(encoding="utf-8"))
            tel = rep.get("telemetry", {}) or {}
            rec.update({
                "report_pages": len(rep.get("pages", []) or []),
                "structure_proxy_score": rep.get("structure_proxy_score"),
                "epub_tier_a_passed": rep.get("epub_tier_a_passed"),
                "degraded_pages_count": len(rep.get("degraded_pages", []) or []),
                "native_fast_pages": tel.get("native_fast_pages", 0),
                "vlm_pages": tel.get("vlm_pages", 0),
                "fixed_raster_pages": tel.get("fixed_raster_pages", 0),
                "skipped_pages": tel.get("skipped_pages", 0),
                "total_cost_usd": tel.get("total_cost_usd", 0.0),
                "caveats_count": len(rep.get("caveats", []) or []),
            })
        except Exception as ex:
            rec["report_parse_err"] = sanitize_text(str(ex), 150)

    if rec["epub_exists"]:
        rec["text_audit"] = audit_epub_text(out_epub)

    # Clean ephemeral job dir and temp cfg immediately to keep disk/inodes small
    shutil.rmtree(doc_data_dir, ignore_errors=True)
    doc_cfg_path.unlink(missing_ok=True)
    return rec


def run_epubcheck_one(item: dict[str, Any], timeout_s: float = 30.0) -> dict[str, Any]:
    epub_path = EPUBS_DIR / f"{item['doc_id']}.epub"
    if not epub_path.is_file() or epub_path.stat().st_size == 0:
        return {"doc_id": item["doc_id"], "status": "no_epub"}
    cmd = ["java", "-Xmx512m", "-jar", str(EPUBCHECK_JAR), "--json", "-", str(epub_path)]
    t0 = time.monotonic()
    timed_out = False
    try:
        proc = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout_s)
        rc = proc.returncode
        stdout = proc.stdout
        stderr = proc.stderr
    except subprocess.TimeoutExpired:
        timed_out = True
        rc = -9
        stdout = ""
        stderr = "timeout"
    elapsed_ms = int((time.monotonic() - t0) * 1000)

    rec: dict[str, Any] = {
        "doc_id": item["doc_id"],
        "source": item["source"],
        "expected_class": item["expected_class"],
        "rc": rc,
        "timed_out": timed_out,
        "elapsed_ms": elapsed_ms,
        "status": "error",
        "n_fatal": 0,
        "n_error": 0,
        "n_warning": 0,
        "n_usage": 0,
        "error_codes": [],
        "warning_codes": [],
        "sample_errors": [],
    }
    if timed_out:
        rec["status"] = "timeout"
        return rec
    try:
        data = json.loads(stdout)
        chk = data.get("checker", {}) or {}
        nf = int(chk.get("nFatal", 0))
        ne = int(chk.get("nError", 0))
        nw = int(chk.get("nWarning", 0))
        nu = int(chk.get("nUsage", 0))
        rec["n_fatal"] = nf
        rec["n_error"] = ne
        rec["n_warning"] = nw
        rec["n_usage"] = nu
        if nf + ne == 0:
            rec["status"] = "passed_with_warnings" if nw > 0 else "passed"
        else:
            rec["status"] = "failed"
        err_codes: list[str] = []
        warn_codes: list[str] = []
        sample_errs: list[str] = []
        for m in data.get("messages", []) or []:
            sev = m.get("severity", "")
            mid = m.get("ID", "UNKNOWN")
            if sev in ("FATAL", "ERROR"):
                err_codes.append(mid)
                if len(sample_errs) < 5:
                    msg = sanitize_text(m.get("message", ""), 180)
                    loc = ""
                    locs = m.get("locations") or []
                    if locs:
                        loc = locs[0].get("path", "")
                    sample_errs.append(f"{mid} ({loc}): {msg}")
            elif sev == "WARNING":
                warn_codes.append(mid)
        rec["error_codes"] = err_codes
        rec["warning_codes"] = warn_codes
        rec["sample_errors"] = sample_errs
    except Exception as ex:
        rec["status"] = "parse_error"
        rec["sample_errors"] = [sanitize_text(f"{ex} | stderr={stderr[:120]}", 200)]
    return rec


def load_dotenv(env_path: Path) -> dict[str, str]:
    out: dict[str, str] = {}
    if not env_path.is_file():
        return out
    for raw in env_path.read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if not line or line.startswith("#") or "=" not in line:
            continue
        k, v = line.split("=", 1)
        k = k.strip()
        v = v.strip().strip('"').strip("'")
        if k:
            out[k] = v
    return out


def select_live_slice_docs(items: list[dict[str, Any]], inspect_map: dict[str, dict[str, Any]]) -> list[dict[str, Any]]:
    """Select 20 diverse real edge PDFs for rate-limited live VLM slice (<=2 pages each => <=40 pages)."""
    valid_items = [it for it in items if it["expected_class"] == "valid" and it.get("pymupdf_pages", 0) >= 1]
    chosen: list[dict[str, Any]] = []
    chosen_ids: set[str] = set()

    def pick(label: str, pred, count: int) -> None:
        nonlocal chosen
        added = 0
        for it in valid_items:
            if it["doc_id"] in chosen_ids:
                continue
            ins = inspect_map.get(it["doc_id"], {})
            if pred(it, ins):
                c = dict(it)
                c["slice_bucket"] = label
                chosen.append(c)
                chosen_ids.add(it["doc_id"])
                added += 1
                if added >= count:
                    break

    # 1. KO gov PDFs (2) — prefer press release + FSC report
    pick("ko_gov", lambda it, ins: it["source"] == "gov_ko_kma", 1)
    pick("ko_gov", lambda it, ins: it["source"] == "gov_ko_fsc", 1)
    # 2. JA gov PDFs (2) — prefer soumu whitepaper + digital agency
    pick("ja_gov", lambda it, ins: it["source"] == "gov_ja_soumu" and ins.get("kangxi_pages", 0) > 0, 1)
    pick("ja_gov", lambda it, ins: it["source"] == "gov_ja_boj", 1)
    # 3. ZH-Hant gov PDFs (2)
    pick("zh_hant_gov", lambda it, ins: it["source"].startswith("gov_zh_hant_"), 2)
    # 4. ZH-Hans gov PDFs (2)
    pick("zh_hans_gov", lambda it, ins: it["source"].startswith("gov_zh_hans_"), 2)
    # 5. Broken CMap / missing ToUnicode (3) — prefer docs with actual text or CJK/CID
    pick("broken_cmap", lambda it, ins: (ins.get("verdicts") or {}).get("broken_c_map", 0) > 0 and it.get("pymupdf_has_text"), 3)
    # 6. Scanned / Invisible OCR (3)
    pick("scanned_ocr", lambda it, ins: (ins.get("verdicts") or {}).get("invisible_ocr", 0) > 0, 2)
    pick("scanned_ocr", lambda it, ins: "scanned_ocr" in it.get("edge_tags", []), 1)
    # 7. Type3 fonts (2)
    pick("type3", lambda it, ins: "type3" in it.get("edge_tags", []), 2)
    # 8. Rotated / CropBox (1)
    pick("rotated_crop", lambda it, ins: "rotated_crop" in it.get("edge_tags", []) and it.get("pymupdf_has_text"), 1)
    # 9. Vertical CJK (1)
    pick("vertical_cjk", lambda it, ins: ins.get("vertical_pages", 0) > 0 or "vertical" in it.get("edge_tags", []), 1)
    # 10. Arabic RTL (1)
    pick("rtl_arabic", lambda it, ins: it.get("language") == "ar" and it.get("pymupdf_has_text"), 1)
    # 11. arXiv EN academic two-column (1)
    pick("en_arxiv", lambda it, ins: it["source"] == "pub_en_arxiv", 1)

    return chosen[:20]


def slice_pdf_first_n_pages(src: Path, dest: Path, max_pages: int = 2) -> int:
    script = """
import sys, pymupdf
src, dst, n = sys.argv[1], sys.argv[2], int(sys.argv[3])
doc = pymupdf.open(src)
end = min(len(doc), n) - 1
out = pymupdf.open()
out.insert_pdf(doc, from_page=0, to_page=end)
out.save(dst)
print(end + 1)
out.close()
doc.close()
"""
    proc = subprocess.run(
        [str(PYMUPDF_PYTHON), "-c", script, str(src), str(dest), str(max_pages)],
        capture_output=True,
        text=True,
        timeout=30,
    )
    if proc.returncode != 0:
        raise RuntimeError(f"slice failed: {proc.stderr[:200]}")
    return int(proc.stdout.strip())


def run_live_slice(items: list[dict[str, Any]], sleep_s: float = 4.0) -> None:
    LIVE_SLICES_DIR.mkdir(parents=True, exist_ok=True)
    LIVE_EPUBS_DIR.mkdir(parents=True, exist_ok=True)
    LIVE_REPORTS_DIR.mkdir(parents=True, exist_ok=True)
    inspect_map: dict[str, dict[str, Any]] = {}
    if INSPECT_JSONL.is_file():
        for ln in INSPECT_JSONL.read_text(encoding="utf-8").splitlines():
            if ln.strip():
                r = json.loads(ln)
                inspect_map[r["doc_id"]] = r

    selected = select_live_slice_docs(items, inspect_map)
    print(f"[live-slice] Selected {len(selected)} diverse edge PDFs (<=2 pages each)", flush=True)

    # Load .env at runtime (never log or write secret values or internal URLs!)
    dotenv_vals = load_dotenv(REPO_ROOT / ".env")
    env = dict(os.environ)
    env.update(dotenv_vals)
    env["UNSPINE_VISION_CONCURRENCY"] = "1"
    env["RUST_BACKTRACE"] = "1"
    env["NO_COLOR"] = "1"
    env.pop("EPUBCHECK_JAR", None)

    records: list[dict[str, Any]] = []
    total_pages_live = 0
    for idx, it in enumerate(selected, 1):
        src_pdf = REPO_ROOT / it["rel_path"]
        sliced_pdf = LIVE_SLICES_DIR / f"{it['doc_id']}.pdf"
        try:
            sliced_pages = slice_pdf_first_n_pages(src_pdf, sliced_pdf, max_pages=2)
        except Exception as ex:
            rec = {
                "doc_id": it["doc_id"],
                "slice_bucket": it["slice_bucket"],
                "source": it["source"],
                "language": it["language"],
                "sliced_pages": 0,
                "rc": -1,
                "err_kind": "slice_failed",
                "stderr_head": sanitize_text(str(ex), 200),
            }
            records.append(rec)
            print(f"[{idx}/{len(selected)}] {it['doc_id']} slice_failed", flush=True)
            continue

        total_pages_live += sliced_pages
        out_epub = LIVE_EPUBS_DIR / f"{it['doc_id']}.epub"
        out_report = LIVE_REPORTS_DIR / f"{it['doc_id']}.json"
        if out_epub.exists():
            out_epub.unlink()
        if out_report.exists():
            out_report.unlink()

        doc_data_dir = LIVE_SLICES_DIR / f"job_{it['doc_id']}"
        doc_cache_dir = LIVE_SLICES_DIR / "live_cache"
        doc_data_dir.mkdir(parents=True, exist_ok=True)
        doc_cache_dir.mkdir(parents=True, exist_ok=True)

        # Build live config from env (no replay, concurrency=1)
        cmd = [
            str(UNSPINE_BIN),
            "convert",
            str(sliced_pdf),
            "--output", str(out_epub),
            "--preset", "balanced",
            "--report", str(out_report),
        ]
        # Run from WORKDIR so repo root .unspine-jobs/ isn't polluted; wait: dotenv won't auto-load from WORKDIR
        # because we already loaded .env into `env`! Also redirect server data via minimal live toml?
        # Even simpler: write a minimal live toml WITHOUT any secrets (secrets come from env)!
        live_toml = LIVE_SLICES_DIR / "live.toml"
        v_base = env.get("UNSPINE_VISION_API_BASE", "https://api.meta.ai/v1")
        v_model = env.get("UNSPINE_VISION_MODEL", "muse-ember-1.1")
        d_prov = env.get("UNSPINE_DECISIONS_PROVIDER", "liquid")
        d_base = env.get("UNSPINE_DECISIONS_API_BASE", "https://api.liquid.ai/decisions/v1")
        d_model = env.get("UNSPINE_DECISIONS_MODEL", "d1.3-ultra")
        live_toml.write_text(f"""preset = "balanced"
hitl_mode = "auto"
max_cost_usd = 0.50
cache_dir = "{doc_cache_dir.as_posix()}"

[vision]
base_url = "{v_base}"
model = "{v_model}"
max_tokens = 6144
max_tokens_ceiling = 16384
concurrency = 1
timeout_secs = 90
input_usd_per_1m = 0.15
output_usd_per_1m = 0.60

[decisions]
provider = "{d_prov}"
base_url = "{d_base}"
model = "{d_model}"
concurrency = 1
timeout_secs = 45
input_usd_per_1m = 0.042

[epub]
reader_profile = "universal"
horizontalize_vertical = false
photo_codec = "jpeg"
emit_page_list = true
emit_ncx = true
emit_ruby_rb = true

[server]
host = "127.0.0.1"
port = 0
data_dir = "{doc_data_dir.as_posix()}"
max_cost_usd_cap = 0.50
daily_budget_usd = 5.0
""", encoding="utf-8")

        cmd = [str(UNSPINE_BIN), "--config", str(live_toml), *cmd[1:]]
        r = run_with_time_l(cmd, cwd=WORKDIR, env=env, timeout_s=150.0)
        err_kind = classify_error(r["rc"], r["timed_out"], r["panicked"], r["sig_crash"], r["stderr"])
        rec: dict[str, Any] = {
            "doc_id": it["doc_id"],
            "slice_bucket": it["slice_bucket"],
            "source": it["source"],
            "language": it["language"],
            "sliced_pages": sliced_pages,
            "rc": r["rc"],
            "timed_out": r["timed_out"],
            "panicked": r["panicked"],
            "sig_crash": r["sig_crash"],
            "err_kind": err_kind,
            "elapsed_ms": r["elapsed_ms"],
            "peak_rss_mb": r["peak_rss_mb"],
            "epub_exists": out_epub.is_file() and out_epub.stat().st_size > 0,
            "stderr_head": sanitize_text(r["stderr"], 300),
        }
        if out_report.is_file():
            try:
                rep = json.loads(out_report.read_text(encoding="utf-8"))
                tel = rep.get("telemetry", {}) or {}
                cost = rep.get("cost_by_tier_usd", {}) or {}
                rec.update({
                    "structure_proxy_score": rep.get("structure_proxy_score"),
                    "epub_tier_a_passed": rep.get("epub_tier_a_passed"),
                    "degraded_pages_count": len(rep.get("degraded_pages", []) or []),
                    "native_fast_pages": tel.get("native_fast_pages", 0),
                    "vlm_pages": tel.get("vlm_pages", 0),
                    "fixed_raster_pages": tel.get("fixed_raster_pages", 0),
                    "skipped_pages": tel.get("skipped_pages", 0),
                    "tokens_in": tel.get("tokens_in", 0),
                    "tokens_out": tel.get("tokens_out", 0),
                    "reasoning_tokens": tel.get("reasoning_tokens", 0),
                    "total_cost_usd": tel.get("total_cost_usd", cost.get("total_usd", 0.0)),
                    "report_elapsed_ms": tel.get("elapsed_ms", 0),
                })
            except Exception as ex:
                rec["report_parse_err"] = sanitize_text(str(ex), 120)
        if rec["epub_exists"]:
            rec["text_audit"] = audit_epub_text(out_epub)
            # EPUBCheck 5.4.0 on live output
            ec_proc = subprocess.run(
                ["java", "-Xmx512m", "-jar", str(EPUBCHECK_JAR), "--json", "-", str(out_epub)],
                capture_output=True, text=True, timeout=30,
            )
            try:
                ecd = json.loads(ec_proc.stdout)
                chk = ecd.get("checker", {}) or {}
                rec["epubcheck_errors"] = int(chk.get("nFatal", 0)) + int(chk.get("nError", 0))
                rec["epubcheck_warnings"] = int(chk.get("nWarning", 0))
                rec["epubcheck_codes"] = [m.get("ID") for m in (ecd.get("messages") or []) if m.get("severity") in ("FATAL", "ERROR")]
            except Exception:
                rec["epubcheck_errors"] = -1

        shutil.rmtree(doc_data_dir, ignore_errors=True)
        # Do NOT keep live.toml with base URL on disk after run
        records.append(rec)
        print(
            f"[{idx:02d}/{len(selected)}] {it['slice_bucket']:12s} {it['doc_id'][:32]:32s} "
            f"p={sliced_pages} rc={r['rc']} {r['elapsed_ms']}ms vlm={rec.get('vlm_pages', 0)} "
            f"cost=${rec.get('total_cost_usd', 0.0):.5f} ec_err={rec.get('epubcheck_errors', 'na')}",
            flush=True,
        )
        if idx < len(selected):
            time.sleep(sleep_s)

    # Remove temp live.toml to avoid ever persisting env-derived endpoint URLs
    (LIVE_SLICES_DIR / "live.toml").unlink(missing_ok=True)
    LIVE_JSONL.write_text("\n".join(json.dumps(r, ensure_ascii=False) for r in records) + "\n", encoding="utf-8")
    print(f"[live-slice] Done! {len(records)} docs, {total_pages_live} total sliced pages -> {LIVE_JSONL}", flush=True)


def percentile(vals: list[float], p: float) -> float | None:
    if not vals:
        return None
    s = sorted(vals)
    k = (len(s) - 1) * (p / 100.0)
    f = int(k)
    c = min(f + 1, len(s) - 1)
    if f == c:
        return round(s[f], 2)
    return round(s[f] * (c - k) + s[c] * (k - f), 2)


def summarize() -> dict[str, Any]:
    manifest = json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))
    items_by_id = {it["doc_id"]: it for it in manifest["items"]}

    def read_jsonl(p: Path) -> list[dict[str, Any]]:
        if not p.is_file():
            return []
        return [json.loads(ln) for ln in p.read_text(encoding="utf-8").splitlines() if ln.strip()]

    ins_rows = read_jsonl(INSPECT_JSONL)
    conv_rows = read_jsonl(CONVERT_JSONL)
    ec_rows = read_jsonl(EPUBCHECK_JSONL)
    live_rows = read_jsonl(LIVE_JSONL)

    def summarize_stage(rows: list[dict[str, Any]]) -> dict[str, Any]:
        if not rows:
            return {}
        by_class_err: dict[str, Counter[str]] = defaultdict(Counter)
        for r in rows:
            by_class_err[r["expected_class"]][r["err_kind"]] += 1
        valid_rows = [r for r in rows if r["expected_class"] == "valid"]
        nonvalid_rows = [r for r in rows if r["expected_class"] != "valid"]
        lat_all = [float(r["elapsed_ms"]) for r in rows if not r.get("timed_out")]
        rss_all = [float(r["peak_rss_mb"]) for r in rows if r.get("peak_rss_mb") is not None]
        panics = [r for r in rows if r.get("panicked")]
        sig_crashes = [r for r in rows if r.get("sig_crash")]
        timeouts = [r for r in rows if r.get("timed_out")]
        valid_err = [r for r in valid_rows if r["rc"] != 0]
        return {
            "total": len(rows),
            "valid_total": len(valid_rows),
            "valid_ok": sum(1 for r in valid_rows if r["rc"] == 0),
            "valid_failed": len(valid_err),
            "nonvalid_total": len(nonvalid_rows),
            "nonvalid_ok": sum(1 for r in nonvalid_rows if r["rc"] == 0),
            "nonvalid_rejected": sum(1 for r in nonvalid_rows if r["rc"] != 0),
            "panics": len(panics),
            "sig_crashes": len(sig_crashes),
            "timeouts": len(timeouts),
            "err_breakdown_by_expected_class": {k: dict(v.most_common()) for k, v in sorted(by_class_err.items())},
            "latency_ms": {"p50": percentile(lat_all, 50), "p95": percentile(lat_all, 95), "p99": percentile(lat_all, 99), "max": max(lat_all) if lat_all else None},
            "peak_rss_mb": {"p50": percentile(rss_all, 50), "p95": percentile(rss_all, 95), "p99": percentile(rss_all, 99), "max": max(rss_all) if rss_all else None},
            "panic_ids": [r["doc_id"] for r in panics][:30],
            "sig_crash_ids": [r["doc_id"] for r in sig_crashes][:30],
            "timeout_ids": [r["doc_id"] for r in timeouts][:30],
        }

    # Text / garbled stats across produced EPUBs
    epubs = [r for r in conv_rows if r.get("epub_exists") and r.get("text_audit")]
    text_summary = {
        "epubs_audited": len(epubs),
        "epubs_with_fffd": sum(1 for r in epubs if r["text_audit"]["fffd_count"] > 0),
        "epubs_with_pua": sum(1 for r in epubs if r["text_audit"]["pua_count"] > 0),
        "epubs_with_kangxi": sum(1 for r in epubs if r["text_audit"]["kangxi_count"] > 0),
        "epubs_with_nfd_diff": sum(1 for r in epubs if r["text_audit"]["nfd_diff_chars"] > 0),
        "epubs_with_compat_jamo": sum(1 for r in epubs if r["text_audit"]["compat_jamo_count"] > 0),
        "epubs_with_cid_literal": sum(1 for r in epubs if r["text_audit"]["cid_literal_count"] > 0),
        "epubs_with_ctrl_chars": sum(1 for r in epubs if r["text_audit"]["ctrl_char_count"] > 0),
        "epubs_with_xml_parse_error": sum(1 for r in epubs if r["text_audit"]["parse_error"]),
        "epubs_empty_text": sum(1 for r in epubs if r["text_audit"]["total_chars"] == 0),
        "epubs_with_replay_placeholder": sum(1 for r in epubs if r["text_audit"]["replay_placeholder_hits"] > 0),
        "tier_a_passed": sum(1 for r in epubs if r.get("epub_tier_a_passed") is True),
        "tier_a_failed": sum(1 for r in epubs if r.get("epub_tier_a_passed") is False),
    }

    # EPUBCheck summary
    ec_statuses = Counter(r["status"] for r in ec_rows)
    ec_err_codes = Counter(code for r in ec_rows for code in r.get("error_codes", []))
    ec_warn_codes = Counter(code for r in ec_rows for code in r.get("warning_codes", []))
    ec_tier_a_mismatch = 0
    conv_map = {r["doc_id"]: r for r in conv_rows}
    for r in ec_rows:
        cr = conv_map.get(r["doc_id"])
        if cr and cr.get("epub_tier_a_passed") is True and r["status"] == "failed":
            ec_tier_a_mismatch += 1

    # Inspect page-count mismatch & verdicts
    page_mismatch = []
    verdict_totals = Counter()
    for r in ins_rows:
        if r["rc"] == 0:
            for k, v in (r.get("verdicts") or {}).items():
                verdict_totals[k] += v
            pc = r.get("page_count", 0)
            mu = r.get("pymupdf_pages", 0)
            if mu > 0 and pc != mu:
                page_mismatch.append({"doc_id": r["doc_id"], "unspine_pages": pc, "pymupdf_pages": mu, "pdfinfo_pages": r.get("pdfinfo_pages", 0)})

    # Live slice summary
    live_summary: dict[str, Any] = {}
    if live_rows:
        ok_live = [r for r in live_rows if r.get("rc") == 0]
        total_p = sum(int(r.get("sliced_pages", 0)) for r in ok_live)
        total_cost = sum(float(r.get("total_cost_usd", 0.0)) for r in live_rows)
        total_ms = sum(int(r.get("elapsed_ms", 0)) for r in ok_live)
        live_summary = {
            "total_docs": len(live_rows),
            "ok_docs": len(ok_live),
            "failed_docs": len(live_rows) - len(ok_live),
            "total_sliced_pages_attempted": sum(int(r.get("sliced_pages", 0)) for r in live_rows),
            "total_sliced_pages_ok": total_p,
            "vlm_pages": sum(int(r.get("vlm_pages", 0)) for r in ok_live),
            "native_fast_pages": sum(int(r.get("native_fast_pages", 0)) for r in ok_live),
            "fixed_raster_pages": sum(int(r.get("fixed_raster_pages", 0)) for r in ok_live),
            "total_tokens_in": sum(int(r.get("tokens_in", 0)) for r in live_rows),
            "total_tokens_out": sum(int(r.get("tokens_out", 0)) for r in live_rows),
            "total_cost_usd": round(total_cost, 6),
            "cost_per_page_usd": round(total_cost / total_p, 6) if total_p else None,
            "avg_latency_ms_per_page": round(total_ms / total_p, 1) if total_p else None,
            "epubcheck_passed_docs": sum(1 for r in ok_live if r.get("epubcheck_errors") == 0),
            "epubcheck_failed_docs": sum(1 for r in ok_live if (r.get("epubcheck_errors") or 0) > 0),
            "degraded_pages_total": sum(int(r.get("degraded_pages_count", 0)) for r in live_rows),
        }

    summary = {
        "manifest_summary": manifest["summary"],
        "inspect": summarize_stage(ins_rows),
        "inspect_verdict_page_totals": dict(verdict_totals.most_common()),
        "inspect_page_count_mismatch_count": len(page_mismatch),
        "inspect_page_count_mismatch_sample": page_mismatch[:20],
        "convert_replay": summarize_stage(conv_rows),
        "text_audit": text_summary,
        "epubcheck": {
            "total_checked": len(ec_rows),
            "statuses": dict(ec_statuses.most_common()),
            "tier_a_pass_but_epubcheck_fail": ec_tier_a_mismatch,
            "top_error_codes": ec_err_codes.most_common(25),
            "top_warning_codes": ec_warn_codes.most_common(20),
        },
        "live_slice": live_summary,
    }
    SUMMARY_PATH.write_text(json.dumps(summary, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    return summary


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--mode", choices=["offline", "epubcheck", "live-slice", "summarize"], required=True)
    ap.add_argument("--workers", type=int, default=8)
    ap.add_argument("--timeout", type=float, default=30.0)
    ap.add_argument("--limit", type=int, default=0)
    ap.add_argument("--sleep", type=float, default=4.0)
    args = ap.parse_args()

    manifest = json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))
    items = manifest["items"]
    if args.limit > 0:
        items = items[: args.limit]

    write_offline_config()

    if args.mode == "offline":
        print(f"[layer-a] Stage 1: inspect {len(items)} PDFs (workers={args.workers}, timeout={args.timeout}s)", flush=True)
        t0 = time.monotonic()
        ins_rows: list[dict[str, Any]] = []
        with concurrent.futures.ThreadPoolExecutor(max_workers=args.workers) as ex:
            for idx, rec in enumerate(ex.map(lambda it: inspect_one(it, args.timeout), items), 1):
                ins_rows.append(rec)
                if idx % 100 == 0 or idx == len(items):
                    ok = sum(1 for r in ins_rows if r["rc"] == 0)
                    print(f"  inspect {idx}/{len(items)} (ok={ok}, elapsed={time.monotonic()-t0:.1f}s)", flush=True)
        INSPECT_JSONL.write_text("\n".join(json.dumps(r, ensure_ascii=False) for r in ins_rows) + "\n", encoding="utf-8")

        print(f"[layer-a] Stage 2: convert --replay {len(items)} PDFs (workers={args.workers}, timeout={args.timeout}s)", flush=True)
        t1 = time.monotonic()
        conv_rows: list[dict[str, Any]] = []
        with concurrent.futures.ThreadPoolExecutor(max_workers=args.workers) as ex:
            for idx, rec in enumerate(ex.map(lambda it: convert_one(it, args.timeout), items), 1):
                conv_rows.append(rec)
                if idx % 100 == 0 or idx == len(items):
                    ok = sum(1 for r in conv_rows if r["rc"] == 0)
                    ep = sum(1 for r in conv_rows if r["epub_exists"])
                    print(f"  convert {idx}/{len(items)} (ok={ok}, epubs={ep}, elapsed={time.monotonic()-t1:.1f}s)", flush=True)
        CONVERT_JSONL.write_text("\n".join(json.dumps(r, ensure_ascii=False) for r in conv_rows) + "\n", encoding="utf-8")

        print(f"[layer-a] Stage 3: EPUBCheck 5.4.0 on produced EPUBs (workers={args.workers})", flush=True)
        t2 = time.monotonic()
        ec_rows: list[dict[str, Any]] = []
        with concurrent.futures.ThreadPoolExecutor(max_workers=args.workers) as ex:
            for idx, rec in enumerate(ex.map(lambda it: run_epubcheck_one(it, 30.0), items), 1):
                ec_rows.append(rec)
                if idx % 100 == 0 or idx == len(items):
                    passed = sum(1 for r in ec_rows if r["status"] in ("passed", "passed_with_warnings"))
                    failed = sum(1 for r in ec_rows if r["status"] == "failed")
                    print(f"  epubcheck {idx}/{len(items)} (pass={passed}, fail={failed}, elapsed={time.monotonic()-t2:.1f}s)", flush=True)
        EPUBCHECK_JSONL.write_text("\n".join(json.dumps(r, ensure_ascii=False) for r in ec_rows) + "\n", encoding="utf-8")

        summary = summarize()
        print("[layer-a] Summary written ->", SUMMARY_PATH)
        print(json.dumps(summary, indent=2, ensure_ascii=False))

    elif args.mode == "epubcheck":
        t2 = time.monotonic()
        ec_rows = []
        with concurrent.futures.ThreadPoolExecutor(max_workers=args.workers) as ex:
            for idx, rec in enumerate(ex.map(lambda it: run_epubcheck_one(it, 30.0), items), 1):
                ec_rows.append(rec)
                if idx % 100 == 0 or idx == len(items):
                    print(f"  epubcheck {idx}/{len(items)} (elapsed={time.monotonic()-t2:.1f}s)", flush=True)
        EPUBCHECK_JSONL.write_text("\n".join(json.dumps(r, ensure_ascii=False) for r in ec_rows) + "\n", encoding="utf-8")
        summarize()

    elif args.mode == "live-slice":
        run_live_slice(items, sleep_s=args.sleep)
        summarize()

    elif args.mode == "summarize":
        summary = summarize()
        print(json.dumps(summary, indent=2, ensure_ascii=False))

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
