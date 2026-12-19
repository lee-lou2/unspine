#!/usr/bin/env python3
"""Run Layer C book-scale evaluations on `dev` (offline replay + live VLM subset).

Strictly verifies `FROZEN_CAMPAIGN_C.sha256` before running, and refuses to run
against `test` unless `--allow-frozen-test` is explicitly supplied.

Outputs (gitignored under bench/campaign/outputs/):
  - bench/campaign/outputs/layer_c_dev_offline/{manifest.json,runs.jsonl,eval_book.md,diagnostics.json,...}
  - bench/campaign/outputs/layer_c_dev_live/{manifest.json,runs.jsonl,eval_book.md,diagnostics.json,...}

Never prints, logs, or writes API keys, secrets, or internal endpoint URLs.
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
import urllib.parse
import xml.etree.ElementTree as ET
import zipfile
from collections import Counter
from pathlib import Path
from typing import Any

REPO_ROOT = Path(__file__).resolve().parents[2]
CAMPAIGN_DIR = REPO_ROOT / "corpus" / "campaign"
CORPUS_ROOT = CAMPAIGN_DIR / "data" / "layer_c"
MANIFEST_PATH = CAMPAIGN_DIR / "layer_c_manifest.json"
FROZEN_PATH = CAMPAIGN_DIR / "FROZEN_CAMPAIGN_C.sha256"
UNSPINE_BIN = REPO_ROOT / "target" / "release" / "unspine"
EPUBCHECK_JAR = REPO_ROOT / "bench" / ".tools" / "epubcheck" / "epubcheck.jar"
OUT_ROOT = REPO_ROOT / "bench" / "campaign" / "outputs"

PUBLIC_HOSTS = {
    "api.openai.com",
    "api.meta.ai",
    "api.liquid.ai",
    "openrouter.ai",
    "generativelanguage.googleapis.com",
    "localhost",
    "127.0.0.1",
}


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def verify_frozen_manifest() -> tuple[bool, int]:
    if not FROZEN_PATH.is_file():
        raise SystemExit(f"Missing {FROZEN_PATH}; freeze test split before evaluation.")
    r = subprocess.run(
        ["shasum", "-a", "256", "-c", FROZEN_PATH.name],
        cwd=str(CAMPAIGN_DIR),
        capture_output=True,
        text=True,
        check=False,
    )
    entries = [ln for ln in FROZEN_PATH.read_text().splitlines() if ln.strip()]
    if r.returncode != 0:
        raise SystemExit(
            f"FROZEN_CAMPAIGN_C.sha256 verification FAILED!\n{r.stderr or r.stdout}"
        )
    return True, len(entries)


def load_env_file(path: Path) -> dict[str, str]:
    vals: dict[str, str] = {}
    if not path.is_file():
        return vals
    for raw in path.read_text(encoding="utf-8", errors="ignore").splitlines():
        line = raw.strip()
        if not line or line.startswith("#") or "=" not in line:
            continue
        k, v = line.split("=", 1)
        vals[k.strip()] = v.strip().strip('"').strip("'")
    return vals


def sanitize_provider(base_url: str) -> str:
    if not base_url:
        return "unset"
    host = (urllib.parse.urlparse(base_url).hostname or "").lower()
    return host if host in PUBLIC_HOSTS else "openai-compat"


def clean_model_id(model_id: str) -> str:
    s = model_id.strip()
    return s.rsplit("/", 1)[-1] if "/" in s else s


def redact_text(text: str, secrets: list[str]) -> str:
    out = text
    for s in secrets:
        if s and len(s) >= 6:
            out = out.replace(s, "[REDACTED]")
    return out


def parse_peak_rss_mb(stderr_text: str) -> float | None:
    # macOS `/usr/bin/time -l` reports maximum resident set size in bytes.
    m = re.search(r"(\d+)\s+maximum resident set size", stderr_text)
    if m:
        return round(int(m.group(1)) / (1024 * 1024), 1)
    return None


def run_epubcheck_detailed(epub_path: Path) -> dict[str, Any]:
    if not (EPUBCHECK_JAR.is_file() and shutil.which("java")):
        return {"status": "skipped", "fatal": 0, "error": 0, "warning": 0, "codes": {}}
    try:
        r = subprocess.run(
            [
                "java",
                "-Duser.language=en",
                "-jar",
                str(EPUBCHECK_JAR),
                "--json",
                "-",
                str(epub_path),
            ],
            capture_output=True,
            text=True,
            timeout=180,
            check=False,
        )
        parsed = json.loads(r.stdout) if r.stdout.strip() else {}
        chk = parsed.get("checker", {})
        msgs = parsed.get("messages", [])
        codes: Counter[str] = Counter()
        samples: dict[str, str] = {}
        for msg in msgs:
            sev = msg.get("severity", "")
            mid = msg.get("ID", "UNKNOWN")
            if sev in ("FATAL", "ERROR", "WARNING"):
                key = f"{sev}:{mid}"
                codes[key] += 1
                if key not in samples:
                    samples[key] = str(msg.get("message", ""))[:180]
        return {
            "status": "passed"
            if (chk.get("nFatal", 0) + chk.get("nError", 0)) == 0
            else "failed",
            "fatal": chk.get("nFatal", 0),
            "error": chk.get("nError", 0),
            "warning": chk.get("nWarning", 0),
            "codes": dict(codes.most_common(12)),
            "sample_messages": samples,
        }
    except Exception as exc:
        return {
            "status": "error",
            "fatal": 0,
            "error": 1,
            "warning": 0,
            "codes": {"RUNNER_ERR": 1},
            "sample_messages": {"RUNNER_ERR": str(exc)[:180]},
        }


def inspect_epub_structure(epub_path: Path, truth: dict[str, Any]) -> dict[str, Any]:
    """Extract structural diagnostics from converted dev EPUB for open coding."""
    out: dict[str, Any] = {
        "size_mb": round(epub_path.stat().st_size / (1024 * 1024), 2),
        "spine_docs": 0,
        "toc_entries": 0,
        "toc_sample": [],
        "headings_h1_h2": 0,
        "paragraphs": 0,
        "noteref_total": 0,
        "noteref_resolved": 0,
        "dangling_noterefs": 0,
        "footnote_asides": 0,
        "body_imgs": 0,
        "body_imgs_with_alt": 0,
        "tables": 0,
        "hf_leak_hits": 0,
        "hf_leak_samples": [],
        "stitch_hits": 0,
        "stitch_total": len(truth.get("sample_cross_page_seams", [])),
        "xhtml_bytes": 0,
    }
    try:
        with zipfile.ZipFile(epub_path, "r") as zf:
            names = set(zf.namelist())
            container = ET.fromstring(zf.read("META-INF/container.xml"))
            opf_path = ""
            for el in container.iter():
                if el.tag.endswith("rootfile"):
                    opf_path = el.attrib.get("full-path", "")
                    break
            opf_dir = opf_path.rsplit("/", 1)[0] if "/" in opf_path else ""
            opf_xml = ET.fromstring(zf.read(opf_path))

            def join_href(base: str, rel: str) -> str:
                rel = rel.split("#", 1)[0].split("?", 1)[0]
                return f"{base}/{rel}" if base and not rel.startswith("/") else rel.lstrip("/")

            manifest: dict[str, tuple[str, str]] = {}
            cover_hrefs: set[str] = set()
            for el in opf_xml.iter():
                if el.tag.endswith("item") and "id" in el.attrib and "href" in el.attrib:
                    href = join_href(opf_dir, el.attrib["href"])
                    props = el.attrib.get("properties", "")
                    manifest[el.attrib["id"]] = (href, props)
                    if "cover-image" in props.split():
                        cover_hrefs.add(href)

            nav_href = next((h for h, p in manifest.values() if "nav" in p.split()), None)
            if nav_href and nav_href in names:
                nav_raw = zf.read(nav_href).decode("utf-8", errors="replace")
                toc_m = re.search(
                    r'<nav[^>]*epub:type="toc"[^>]*>(.*?)</nav>', nav_raw, re.S | re.I
                )
                pl_m = re.search(
                    r'<nav[^>]*epub:type="page-list"[^>]*>(.*?)</nav>',
                    nav_raw,
                    re.S | re.I,
                )
                toc_scope = toc_m.group(1) if toc_m else nav_raw
                toc_labels = re.findall(r"<a\b[^>]*>(.*?)</a>", toc_scope, re.S)
                cleaned_toc = [
                    re.sub(r"\s+", " ", re.sub(r"<[^>]+>", "", t)).strip()
                    for t in toc_labels
                ]
                cleaned_toc = [t for t in cleaned_toc if t]
                out["toc_entries"] = len(cleaned_toc)
                out["toc_sample"] = cleaned_toc[:10]
                out["page_list_entries"] = (
                    len(re.findall(r"<a\b", pl_m.group(1))) if pl_m else 0
                )

            spine_hrefs: list[str] = []
            for el in opf_xml.iter():
                if el.tag.endswith("itemref"):
                    ref = manifest.get(el.attrib.get("idref", ""))
                    if ref and "nav" not in ref[1].split():
                        spine_hrefs.append(ref[0])
            out["spine_docs"] = len(spine_hrefs)

            noteref_targets: list[str] = []
            fn_ids: set[str] = set()
            all_paras: list[str] = []

            for sh in spine_hrefs:
                if sh not in names:
                    continue
                raw_bytes = zf.read(sh)
                out["xhtml_bytes"] += len(raw_bytes)
                xhtml = raw_bytes.decode("utf-8", errors="replace")
                doc_dir = sh.rsplit("/", 1)[0] if "/" in sh else ""
                out["headings_h1_h2"] += len(re.findall(r"<h[12]\b", xhtml, re.I))
                out["tables"] += len(re.findall(r"<table\b", xhtml, re.I))

                for m in re.finditer(r"<aside\b([^>]*)>", xhtml, re.I):
                    attrs = m.group(1)
                    if re.search(r"footnote|endnote|rearnote", attrs, re.I):
                        out["footnote_asides"] += 1
                        im = re.search(r'\bid="([^"]+)"', attrs)
                        if im:
                            fn_ids.add(im.group(1))

                for m in re.finditer(r"<a\b([^>]*)>", xhtml, re.I):
                    attrs = m.group(1)
                    if re.search(r"noteref", attrs, re.I):
                        hm = re.search(r'\bhref="([^"]*)"', attrs)
                        frag = hm.group(1).rsplit("#", 1)[1] if hm and "#" in hm.group(1) else ""
                        noteref_targets.append(frag)

                for m in re.finditer(r"<img\b([^>]*)>", xhtml, re.I):
                    attrs = m.group(1)
                    sm = re.search(r'\bsrc="([^"]+)"', attrs)
                    if sm and join_href(doc_dir, sm.group(1)) in cover_hrefs:
                        continue
                    out["body_imgs"] += 1
                    am = re.search(r'\balt="([^"]*)"', attrs)
                    if am and am.group(1).strip():
                        out["body_imgs_with_alt"] += 1

                for pm in re.finditer(r"<p\b[^>]*>(.*?)</p>", xhtml, re.S | re.I):
                    txt = re.sub(r"\s+", " ", re.sub(r"<[^>]+>", "", pm.group(1))).strip()
                    if txt:
                        all_paras.append(txt)

            out["paragraphs"] = len(all_paras)
            out["noteref_total"] = len(noteref_targets)
            out["noteref_resolved"] = sum(1 for t in noteref_targets if t in fn_ids)
            out["dangling_noterefs"] = out["noteref_total"] - out["noteref_resolved"]

            # Mirror HF leak count roughly for sample inspection.
            hf_hits = 0
            hf_samples: list[str] = []
            for pat in truth.get("running_hf_patterns", []):
                try:
                    rx = re.compile(pat, re.I)
                except re.error:
                    continue
                for p in all_paras:
                    if rx.search(p):
                        hf_hits += 1
                        if len(hf_samples) < 3:
                            hf_samples.append(f"[{pat[:28]}] -> {p[:85]}")
            out["hf_leak_hits"] = hf_hits
            out["hf_leak_samples"] = hf_samples

            # Mirror seam stitching check for open coding.
            def norm_cmp(s: str) -> str:
                return re.sub(r"[\s\u00ad\-]+", "", s).lower()

            para_cmps = [norm_cmp(p) for p in all_paras]
            hits = 0
            for seam in truth.get("sample_cross_page_seams", []):
                tc = norm_cmp(seam.get("tail", ""))
                hc = norm_cmp(seam.get("head", ""))
                if not tc or not hc:
                    continue
                matched = False
                for pc in para_cmps:
                    ti = pc.find(tc)
                    if ti != -1:
                        after = pc[ti + len(tc):]
                        hi = after.find(hc)
                        if hi != -1 and hi <= 25:
                            matched = True
                            break
                if matched:
                    hits += 1
            out["stitch_hits"] = hits
    except Exception as exc:
        out["inspect_error"] = str(exc)[:200]
    return out


def run_one_book(
    book: dict[str, Any],
    mode: str,
    run_id: str,
    out_dir: Path,
    base_env: dict[str, str],
    secrets: list[str],
    timeout_s: int,
    concurrency: int = 2,
    cache_dir: Path | None = None,
) -> tuple[dict[str, Any], dict[str, Any]]:
    bid = book["book_id"]
    split = book["split"]
    pdf_path = CORPUS_ROOT / split / f"{bid}.pdf"
    truth_path = CORPUS_ROOT / split / f"{bid}.book_truth.json"
    truth = json.loads(truth_path.read_text(encoding="utf-8"))

    tool_name = "unspine_offline" if mode == "offline" else "unspine_live"
    book_out_dir = out_dir / "outputs" / tool_name / split / bid
    book_out_dir.mkdir(parents=True, exist_ok=True)
    epub_path = book_out_dir / "out.epub"
    report_path = book_out_dir / "report.json"

    cmd = ["/usr/bin/time", "-l", str(UNSPINE_BIN), "convert"]
    if mode == "offline":
        cmd.append("--replay")
    cmd.extend(["--report", str(report_path), "-o", str(epub_path), str(pdf_path)])

    env = dict(base_env)
    # Give every run its own isolated data/cache dir to avoid cross-run cache contamination
    # when comparing cold offline vs live performance.
    if mode == "offline":
        for k in list(env.keys()):
            if k.endswith("_API_KEY") or k.endswith("_API_BASE"):
                env.pop(k, None)
        env["UNSPINE_DECISIONS_PROVIDER"] = "none"
        env["UNSPINE_VISION_CONCURRENCY"] = str(concurrency)
        env["UNSPINE_DATA_DIR"] = str(book_out_dir / ".job_data")
        env["UNSPINE_CACHE_DIR"] = str(cache_dir or (out_dir / ".cache_offline"))
    else:
        env["UNSPINE_VISION_CONCURRENCY"] = str(concurrency)
        env["UNSPINE_DATA_DIR"] = str(book_out_dir / ".job_data")
        env["UNSPINE_CACHE_DIR"] = str(cache_dir or (out_dir / ".cache_live"))

    t0 = time.monotonic()
    timed_out = False
    exit_code = -1
    stderr_txt = ""
    stdout_txt = ""
    try:
        r = subprocess.run(
            cmd,
            cwd=str(REPO_ROOT),
            env=env,
            capture_output=True,
            text=True,
            timeout=timeout_s,
            check=False,
        )
        exit_code = r.returncode
        stdout_txt = r.stdout or ""
        stderr_txt = r.stderr or ""
    except subprocess.TimeoutExpired as exc:
        timed_out = True
        exit_code = 124
        stderr_txt = (exc.stderr or "") if isinstance(exc.stderr, str) else ""

    elapsed_ms = int(round((time.monotonic() - t0) * 1000))
    peak_rss_mb = parse_peak_rss_mb(stderr_txt)

    # Clean up job_data temp dirs immediately to avoid bloating disk.
    job_data_dir = book_out_dir / ".job_data"
    if job_data_dir.is_dir():
        shutil.rmtree(job_data_dir, ignore_errors=True)

    rep: dict[str, Any] = {}
    if report_path.is_file():
        try:
            rep = json.loads(report_path.read_text(encoding="utf-8"))
        except Exception:
            rep = {}

    ec = (
        run_epubcheck_detailed(epub_path)
        if exit_code == 0 and epub_path.is_file()
        else {"status": "missing", "fatal": 0, "error": 1, "warning": 0, "codes": {}}
    )
    diag = (
        inspect_epub_structure(epub_path, truth)
        if exit_code == 0 and epub_path.is_file()
        else {}
    )

    cost_tier = rep.get("cost_by_tier_usd") or {}
    telem = rep.get("telemetry") or {}
    api_usd = float(cost_tier.get("total_usd") or telem.get("total_cost_usd") or 0.0)
    tokens_in = int(telem.get("tokens_in") or 0)
    tokens_out = int(telem.get("tokens_out") or 0)
    reasoning_tokens = int(telem.get("reasoning_tokens") or 0)

    error_summary = None
    if exit_code != 0:
        raw_err = stderr_txt.strip() or stdout_txt.strip() or ("timeout" if timed_out else "nonzero exit")
        # Drop `/usr/bin/time` statistics lines from error summary.
        lines = [ln for ln in raw_err.splitlines() if "maximum resident set size" not in ln and "user" not in ln[-12:]][:5]
        error_summary = redact_text(" | ".join(lines)[:300], secrets)

    row = {
        "run_id": run_id,
        "tool": tool_name,
        "tool_version": "unspine 0.1.0",
        "model_id": "replay-offline" if mode == "offline" else clean_model_id(env.get("UNSPINE_VISION_MODEL", "unknown")),
        "provider": "offline" if mode == "offline" else sanitize_provider(env.get("UNSPINE_VISION_API_BASE", "")),
        "split": split,
        "doc_id": bid,
        "lang": book["lang"],
        "doc_mode": book["mode"],
        "pages": book["pages"],
        "output_path": str(epub_path.relative_to(out_dir)) if epub_path.is_file() else None,
        "output_bytes": epub_path.stat().st_size if epub_path.is_file() else 0,
        "exit_code": exit_code,
        "timed_out": timed_out,
        "elapsed_ms": elapsed_ms,
        "sec_per_page": round((elapsed_ms / 1000.0) / max(book["pages"], 1), 3),
        "peak_rss_mb": peak_rss_mb,
        "epubcheck": {
            "status": ec["status"],
            "fatal": ec["fatal"],
            "error": ec["error"],
            "warning": ec["warning"],
            "codes": ec.get("codes", {}),
        },
        "api_usd": api_usd,
        "cost_by_tier_usd": cost_tier,
        "tokens_in": tokens_in,
        "tokens_out": tokens_out,
        "reasoning_tokens": reasoning_tokens,
        "native_fast_pages": telem.get("native_fast_pages"),
        "vlm_pages": telem.get("vlm_pages"),
        "fixed_raster_pages": telem.get("fixed_raster_pages"),
        "degraded_pages": len(rep.get("degraded_pages") or []) if isinstance(rep.get("degraded_pages"), list) else rep.get("degraded_pages"),
        "error": error_summary,
    }
    diag_entry = {
        "book_id": bid,
        "lang": book["lang"],
        "doc_mode": book["mode"],
        "pages": book["pages"],
        "expected_chapters": len(truth.get("expected_chapters", [])),
        "min_expected_figures": truth.get("min_expected_figures", 0),
        "min_expected_tables": truth.get("min_expected_tables", 0),
        "expected_footnotes": truth.get("expected_footnotes", 0),
        "hf_patterns": truth.get("running_hf_patterns", []),
        "epubcheck_detail": ec,
        "structure": diag,
    }
    return row, diag_entry


def main() -> None:
    parser = argparse.ArgumentParser(description="Run Layer C book-scale benchmark on dev")
    parser.add_argument("--mode", choices=["offline", "live"], required=True)
    parser.add_argument("--split", choices=["dev", "test"], default="dev")
    parser.add_argument("--allow-frozen-test", action="store_true")
    parser.add_argument("--timeout-s", type=int, default=900)
    parser.add_argument("--max-cost-usd", type=float, default=2.50)
    parser.add_argument("--only", nargs="*", default=None, help="Optional subset of book_ids")
    parser.add_argument(
        "--out-dir",
        type=Path,
        default=None,
        help="Optional explicit output directory (default: bench/campaign/outputs/layer_c_<split>_<mode>)",
    )
    parser.add_argument("--concurrency", type=int, default=2)
    parser.add_argument("--pace-s", type=float, default=0.0)
    parser.add_argument("--cache-dir", type=Path, default=None)
    args = parser.parse_args()

    if args.split == "test" and not args.allow_frozen_test:
        raise SystemExit(
            "Refusing to evaluate frozen `test` split without --allow-frozen-test. "
            "Inspect and diagnose failures ONLY on `dev`!"
        )
    ok, frozen_n = verify_frozen_manifest()
    print(f"Verified {FROZEN_PATH.name} ({frozen_n} entries, ok={ok})")

    if not UNSPINE_BIN.is_file():
        raise SystemExit(f"Missing release binary: {UNSPINE_BIN}")

    manifest = json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))
    books = [b for b in manifest["books"] if b["split"] == args.split]
    if args.mode == "live" and not args.only:
        books = [b for b in books if b.get("live_vlm_pick")]
    if args.only:
        allow = set(args.only)
        books = [b for b in books if b["book_id"] in allow]
    if not books:
        raise SystemExit("No books selected.")

    run_id = dt.datetime.now(dt.timezone.utc).strftime("%Y%m%d-%H%M%SZ")
    out_dir = (
        args.out_dir.resolve()
        if args.out_dir is not None
        else (OUT_ROOT / f"layer_c_{args.split}_{args.mode}")
    )
    out_dir.mkdir(parents=True, exist_ok=True)

    env_vals = load_env_file(REPO_ROOT / ".env")
    base_env = dict(os.environ)
    secrets: list[str] = []
    cache_dir = args.cache_dir.resolve() if args.cache_dir is not None else None
    if cache_dir is not None:
        cache_dir.mkdir(parents=True, exist_ok=True)
    if args.mode == "live":
        for k, v in env_vals.items():
            base_env.setdefault(k, v)
            if "KEY" in k or "SECRET" in k or "TOKEN" in k or "BASE" in k:
                if v:
                    secrets.append(v)
        base_env["UNSPINE_MAX_COST_USD"] = f"{args.max_cost_usd:.2f}"
        base_env["UNSPINE_VISION_CONCURRENCY"] = str(args.concurrency)

    runs_path = out_dir / "runs.jsonl"
    diag_path = out_dir / "diagnostics.json"
    eval_md_path = out_dir / "eval_book.md"

    rows: list[dict[str, Any]] = []
    diags: list[dict[str, Any]] = []
    total_cost = 0.0

    with runs_path.open("w", encoding="utf-8") as rf:
        for i, book in enumerate(books, 1):
            print(
                f"[{i}/{len(books)}] ({args.mode}) {book['book_id']} "
                f"[{book['lang']}, {book['pages']}p, {book['mode']}] ...",
                flush=True,
            )
            row, diag = run_one_book(
                book=book,
                mode=args.mode,
                run_id=run_id,
                out_dir=out_dir,
                base_env=base_env,
                secrets=secrets,
                timeout_s=args.timeout_s,
                concurrency=args.concurrency,
                cache_dir=cache_dir,
            )
            rows.append(row)
            diags.append(diag)
            rf.write(json.dumps(row, ensure_ascii=False) + "\n")
            rf.flush()
            total_cost += row["api_usd"]
            ec = row["epubcheck"]
            st = diag.get("structure", {})
            print(
                f"  -> exit={row['exit_code']} | {row['elapsed_ms']/1000:.1f}s "
                f"({row['sec_per_page']:.2f}s/p) | rss={row['peak_rss_mb']}MB | "
                f"EC={ec['status']}(e{ec['error']}/w{ec['warning']}) | "
                f"toc={st.get('toc_entries',0)}/{diag['expected_chapters']} | "
                f"stitch={st.get('stitch_hits',0)}/{st.get('stitch_total',0)} | "
                f"hf={st.get('hf_leak_hits',0)} | "
                f"fn={st.get('noteref_resolved',0)}/{st.get('noteref_total',0)} | "
                f"img={st.get('body_imgs',0)} tbl={st.get('tables',0)} | "
                f"${row['api_usd']:.4f}",
                flush=True,
            )
            if args.mode == "live" and total_cost >= args.max_cost_usd:
                print(f"STOP: reached cost cap ${total_cost:.4f} >= ${args.max_cost_usd:.2f}")
                break
            if args.pace_s > 0 and i < len(books):
                time.sleep(args.pace_s)

    diag_path.write_text(
        json.dumps(diags, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    meta = {
        "run_id": run_id,
        "mode": args.mode,
        "split": args.split,
        "books": len(rows),
        "total_pages": sum(r["pages"] for r in rows),
        "ok_books": sum(1 for r in rows if r["exit_code"] == 0),
        "epubcheck_passed": sum(
            1 for r in rows if r["epubcheck"]["status"] == "passed"
        ),
        "total_elapsed_s": round(sum(r["elapsed_ms"] for r in rows) / 1000.0, 2),
        "total_api_usd": round(total_cost, 6),
        "vision_concurrency": args.concurrency,
        "pace_s": args.pace_s,
        "frozen_manifest_verified": True,
        "frozen_entries": frozen_n,
        "model_id": rows[0]["model_id"] if rows else None,
        "provider": rows[0]["provider"] if rows else None,
    }
    (out_dir / "manifest.json").write_text(
        json.dumps(meta, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )

    print(f"\nRunning unspine eval-book -> {eval_md_path} ...", flush=True)
    eval_r = subprocess.run(
        [
            str(UNSPINE_BIN),
            "eval-book",
            "--corpus",
            str(CORPUS_ROOT),
            "--split",
            args.split,
            "--results",
            str(out_dir),
            "--out-md",
            str(eval_md_path),
        ],
        cwd=str(REPO_ROOT),
        capture_output=True,
        text=True,
        check=False,
    )
    if eval_r.returncode != 0:
        print(f"eval-book FAILED ({eval_r.returncode}):\n{eval_r.stderr or eval_r.stdout}")
    else:
        print(f"eval-book OK ({eval_md_path})")


if __name__ == "__main__":
    main()
