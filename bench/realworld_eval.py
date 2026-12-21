#!/usr/bin/env python3
"""Reusable ongoing evaluation & regression harness for the Real-World Corpus.

Supports BOTH PDF files and single/multi-image inputs via:
  1. `unspine convert` CLI (default)
  2. Live Web Studio HTTP API via `--server-url http://127.0.0.1:8787`
     (`POST /api/jobs` multipart `files[]` -> poll -> download EPUB & report)

Checks per item:
  - exit_code, wall_s, sec_per_page, peak_rss_mb, cost_usd
  - W3C EPUBCheck 5.4.0 (fatal / error / warning)
  - `unspine validate` L1-L7 (passed, errors, warnings, cjk_issues)
  - Extracted XHTML sanity:
      body_chars, non_empty, table_count, table_grid_overflow_count,
      raw_latex_leak_count, figure_count, img_count, toc_entries,
      degraded_raster_pages, review_requests
  - Ground-truth normalized edit similarity (NES) & critical-token recall
    when ground truth is present in the manifest / sidecar JSON
  - Optional `--with-judge`: visual conversion accuracy grading (1-5) via
    the configured OpenAI-compatible vision endpoint (spend-logged via
    `bench/research/api_client.py` with dynamic model prefix from `.env`).
"""

from __future__ import annotations

import argparse
import datetime as dt
import hashlib
import http.cookiejar
import json
import mimetypes
import os
import platform
import re
import shutil
import subprocess
import sys
import tempfile
import time
import unicodedata
import urllib.error
import urllib.request
import uuid
import xml.etree.ElementTree as ET
import zipfile
from html.parser import HTMLParser
from pathlib import Path, PurePosixPath
from typing import Any

REPO_ROOT = Path(__file__).resolve().parents[1]
DEFAULT_MANIFEST = REPO_ROOT / "corpus" / "realworld" / "manifest.json"
DEFAULT_ASSETS_DIR = REPO_ROOT / "corpus" / "realworld" / "assets"

RAW_LATEX_PATTERNS: tuple[re.Pattern[str], ...] = (
    re.compile(r"\$\$[^$\n]{2,}\$\$"),
    re.compile(r"\\begin\{(?:equation|align|gather|matrix|pmatrix|bmatrix|cases|tabular)\*?\}"),
    re.compile(r"\\(?:frac|dfrac|tfrac|sqrt|sum|prod|int|lim|infty|partial|nabla|alpha|beta|gamma|theta|lambda|sigma|omega|mathcal)\b"),
    re.compile(r"\\\([^)]{1,120}\\\)"),
    re.compile(r"\\\[[^\]]{1,240}\\\]"),
)

KANGXI_OFFSET = {
    ord(c): unicodedata.normalize("NFKC", c)
    for c in (chr(cp) for cp in range(0x2F00, 0x2FDF + 1))
}

CJK_ISSUE_TOKENS = ("cjk", "kangxi", "han_", "kana", "hangul", "ruby", "tategaki", "vertical", "tc_sc", "unicode")


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def find_unspine_binary(explicit: str | None) -> Path:
    if explicit:
        return Path(explicit).expanduser().resolve()
    for rel in ("target/release/unspine", "target/debug/unspine"):
        p = REPO_ROOT / rel
        if p.is_file() and os.access(p, os.X_OK):
            return p
    which = shutil.which("unspine")
    if which:
        return Path(which)
    return REPO_ROOT / "target" / "release" / "unspine"


def find_epubcheck_cmd() -> list[str] | None:
    jar = REPO_ROOT / "bench" / ".tools" / "epubcheck" / "epubcheck.jar"
    java = shutil.which("java")
    if jar.is_file() and java:
        return [java, "-jar", str(jar)]
    ep = shutil.which("epubcheck")
    if ep:
        return [ep]
    return None


def resolve_item_inputs(item: dict[str, Any], assets_dir: Path) -> list[Path]:
    raw_files = item.get("files") or []
    paths: list[Path] = []
    for rel in raw_files:
        p = (assets_dir / rel).resolve()
        paths.append(p)
    return paths


def validate_manifest(
    manifest_path: Path,
    assets_dir: Path,
    *,
    require_assets: bool = True,
) -> tuple[bool, list[str], dict[str, Any]]:
    errors: list[str] = []
    if not manifest_path.is_file():
        return False, [f"manifest not found: {manifest_path}"], {}
    try:
        data = json.loads(manifest_path.read_text(encoding="utf-8"))
    except Exception as e:
        return False, [f"invalid JSON in manifest: {e}"], {}

    items = data.get("items")
    if not isinstance(items, list) or not items:
        errors.append("manifest must contain a non-empty 'items' list")
        return False, errors, data

    seen_ids: set[str] = set()
    admitted = 0
    pdfs = 0
    images = 0

    for idx, item in enumerate(items):
        iid = item.get("id")
        if not iid or not isinstance(iid, str):
            errors.append(f"item[{idx}] missing string 'id'")
            continue
        if iid in seen_ids:
            errors.append(f"duplicate item id: {iid}")
        seen_ids.add(iid)

        for field in ("category", "modality", "lang", "license", "provenance", "files", "expected_pages"):
            if field not in item:
                errors.append(f"{iid}: missing required field '{field}'")

        status = item.get("status", "ADMIT")
        if status != "ADMIT":
            continue
        admitted += 1

        mod = item.get("modality")
        if mod == "pdf":
            pdfs += 1
        elif mod in ("image", "multi_image"):
            images += 1
        else:
            errors.append(f"{iid}: invalid modality '{mod}'")

        files = item.get("files") or []
        if not isinstance(files, list) or not files:
            errors.append(f"{iid}: 'files' must be a non-empty list")
        elif require_assets:
            expected_hashes = item.get("sha256") or {}
            for rel in files:
                p = assets_dir / rel
                if not p.is_file():
                    errors.append(f"{iid}: missing asset file '{rel}'")
                elif rel in expected_hashes:
                    actual = sha256_file(p)
                    if actual != expected_hashes[rel]:
                        errors.append(f"{iid}: sha256 mismatch for '{rel}' ({actual[:12]} != {expected_hashes[rel][:12]})")

        judge = item.get("judge") or {}
        if judge:
            g = judge.get("gemini") or {}
            m = judge.get("meta") or {}
            if not g and not m:
                errors.append(f"{iid}: judge record missing family scores")

    if admitted == 0:
        errors.append("no admitted items in manifest")

    stats = {"admitted": admitted, "pdf": pdfs, "image_sets": images, "total_listed": len(items)}
    return len(errors) == 0, errors, stats


def canonicalize_text(s: str) -> str:
    s = unicodedata.normalize("NFKC", s)
    s = s.translate(KANGXI_OFFSET)
    for lig, rep in (("ﬁ", "fi"), ("ﬂ", "fl"), ("ﬀ", "ff"), ("ﬃ", "ffi"), ("ﬄ", "ffl")):
        s = s.replace(lig, rep)
    s = re.sub(r"\s+", "", s).lower()
    return s


def normalized_edit_similarity(a: str, b: str, max_len: int = 12000) -> float:
    a = canonicalize_text(a)[:max_len]
    b = canonicalize_text(b)[:max_len]
    if not a and not b:
        return 1.0
    if not a or not b:
        return 0.0
    if len(a) * len(b) > 25_000_000:
        # Use difflib ratio fallback on very long texts to keep runtime bounded.
        import difflib
        return round(difflib.SequenceMatcher(None, a, b).ratio(), 4)
    prev = list(range(len(b) + 1))
    for i, ca in enumerate(a, 1):
        curr = [i] + [0] * len(b)
        for j, cb in enumerate(b, 1):
            cost = 0 if ca == cb else 1
            curr[j] = min(curr[j - 1] + 1, prev[j] + 1, prev[j - 1] + cost)
        prev = curr
    dist = prev[-1]
    return round(max(0.0, 1.0 - dist / max(len(a), len(b))), 4)


def critical_token_recall(gt_tokens: list[str], actual_text: str) -> float | None:
    if not gt_tokens:
        return None
    norm_actual = canonicalize_text(actual_text)
    hits = sum(1 for tok in gt_tokens if canonicalize_text(tok) and canonicalize_text(tok) in norm_actual)
    return round(hits / len(gt_tokens), 4)


class _XhtmlSanityParser(HTMLParser):
    """Parses XHTML chapters to gather text, images, figures, and table span-grid validity."""

    def __init__(self) -> None:
        super().__init__(convert_charrefs=True)
        self.in_body = False
        self.in_skip = 0
        self.text_parts: list[str] = []
        self.figure_count = 0
        self.img_count = 0
        self.table_count = 0
        self.table_grid_overflow_count = 0
        self._table_stack: list[dict[str, Any]] = []

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        t = tag.lower().split(":")[-1]
        attr_map = {k.lower(): (v or "") for k, v in attrs}
        if t == "body":
            self.in_body = True
        if t in ("script", "style", "head"):
            self.in_skip += 1
        if not self.in_body or self.in_skip:
            return
        if t == "figure":
            self.figure_count += 1
        elif t == "img":
            self.img_count += 1
        elif t == "table":
            self.table_count += 1
            self._table_stack.append({"rows": [], "occ": set(), "row_idx": -1, "max_cols": 0, "overflow": False})
        elif t == "tr" and self._table_stack:
            tbl = self._table_stack[-1]
            tbl["row_idx"] += 1
            tbl["rows"].append(0)
        elif t in ("td", "th") and self._table_stack:
            tbl = self._table_stack[-1]
            r = max(0, tbl["row_idx"])
            try:
                cs = max(1, int(attr_map.get("colspan") or 1))
            except ValueError:
                cs = 1
                tbl["overflow"] = True
            try:
                rs = max(1, int(attr_map.get("rowspan") or 1))
            except ValueError:
                rs = 1
                tbl["overflow"] = True
            # Place cell at first free column in row r
            c = 0
            while (r, c) in tbl["occ"]:
                c += 1
            for dr in range(rs):
                for dc in range(cs):
                    coord = (r + dr, c + dc)
                    if coord in tbl["occ"]:
                        tbl["overflow"] = True
                    tbl["occ"].add(coord)
            end_col = c + cs
            if end_col > tbl["max_cols"]:
                if tbl["row_idx"] > 0 and tbl["max_cols"] > 0 and end_col > tbl["max_cols"]:
                    # Row wider than earlier baseline row indicates ragged/overflowing grid.
                    tbl["overflow"] = True
                tbl["max_cols"] = end_col

    def handle_endtag(self, tag: str) -> None:
        t = tag.lower().split(":")[-1]
        if t in ("script", "style", "head") and self.in_skip > 0:
            self.in_skip -= 1
        if t == "body":
            self.in_body = False
        elif t == "table" and self._table_stack:
            tbl = self._table_stack.pop()
            # Check for ragged rows (short or overflowing compared to modal column count).
            if tbl["occ"]:
                row_widths: dict[int, int] = {}
                for r, c in tbl["occ"]:
                    row_widths[r] = max(row_widths.get(r, 0), c + 1)
                if len(set(row_widths.values())) > 1:
                    tbl["overflow"] = True
                # Also flag absurd rowspan extending far beyond declared rows
                declared_rows = len(tbl["rows"])
                if declared_rows > 0 and max(r for r, _ in tbl["occ"]) >= declared_rows:
                    tbl["overflow"] = True
            if tbl["overflow"]:
                self.table_grid_overflow_count += 1

    def handle_data(self, data: str) -> None:
        if self.in_body and not self.in_skip:
            self.text_parts.append(data)


def inspect_epub_xhtml(epub_path: Path) -> dict[str, Any]:
    out = {
        "spine_items": 0,
        "toc_entries": 0,
        "body_chars": 0,
        "non_empty": False,
        "table_count": 0,
        "table_grid_overflow_count": 0,
        "raw_latex_leak_count": 0,
        "figure_count": 0,
        "img_count": 0,
        "extracted_text": "",
    }
    if not epub_path.is_file():
        return out
    try:
        with zipfile.ZipFile(epub_path, "r") as zf:
            names = set(zf.namelist())
            container_xml = zf.read("META-INF/container.xml")
            croot = ET.fromstring(container_xml)
            rf = croot.find(".//{*}rootfile")
            if rf is None or not rf.attrib.get("full-path"):
                return out
            opf_path = rf.attrib["full-path"]
            opf_dir = str(PurePosixPath(opf_path).parent)
            if opf_dir == ".":
                opf_dir = ""
            opf_root = ET.fromstring(zf.read(opf_path))

            def resolve(rel: str) -> str:
                rel = rel.split("#", 1)[0]
                return str(PurePosixPath(opf_dir) / rel) if opf_dir else rel

            manifest_items: dict[str, dict[str, str]] = {}
            nav_href: str | None = None
            for it in opf_root.findall(".//{*}manifest/{*}item"):
                iid = it.attrib.get("id", "")
                href = it.attrib.get("href", "")
                props = it.attrib.get("properties", "")
                manifest_items[iid] = {"href": resolve(href), "props": props}
                if "nav" in props.split():
                    nav_href = resolve(href)

            spine_refs = [
                ir.attrib.get("idref", "")
                for ir in opf_root.findall(".//{*}spine/{*}itemref")
                if ir.attrib.get("linear", "yes") != "no"
            ]
            out["spine_items"] = len(spine_refs)

            if nav_href and nav_href in names:
                try:
                    nav_root = ET.fromstring(zf.read(nav_href))
                    for nav in nav_root.findall(".//{*}nav"):
                        epub_type = ""
                        for k, v in nav.attrib.items():
                            if k.endswith("type"):
                                epub_type = v
                        if "toc" in epub_type.split():
                            out["toc_entries"] = len(nav.findall(".//{*}a"))
                            break
                except Exception:
                    pass

            all_text: list[str] = []
            for idref in spine_refs:
                info = manifest_items.get(idref)
                if not info or info["href"] not in names:
                    continue
                if "nav" in info["props"].split():
                    continue
                raw_html = zf.read(info["href"]).decode("utf-8", errors="ignore")
                parser = _XhtmlSanityParser()
                parser.feed(raw_html)
                parser.close()
                txt = " ".join(" ".join(parser.text_parts).split())
                if txt:
                    all_text.append(txt)
                out["table_count"] += parser.table_count
                out["table_grid_overflow_count"] += parser.table_grid_overflow_count
                out["figure_count"] += parser.figure_count
                out["img_count"] += parser.img_count

            full_text = "\n".join(all_text)
            out["extracted_text"] = full_text
            out["body_chars"] = len(re.sub(r"\s+", "", full_text))
            out["non_empty"] = out["body_chars"] > 0
            latex_leaks = 0
            for pat in RAW_LATEX_PATTERNS:
                latex_leaks += len(pat.findall(full_text))
            out["raw_latex_leak_count"] = latex_leaks
    except Exception as e:
        out["parse_error"] = str(e)[:200]
    return out


def run_epubcheck(epub_path: Path, cmd_prefix: list[str] | None) -> dict[str, Any]:
    res = {"status": "skipped", "fatal": 0, "error": 0, "warning": 0}
    if not cmd_prefix or not epub_path.is_file():
        return res
    try:
        proc = subprocess.run(
            [*cmd_prefix, "--json", "-", str(epub_path)],
            capture_output=True,
            text=True,
            timeout=120,
        )
        raw = proc.stdout.strip()
        if raw.startswith("{"):
            data = json.loads(raw)
            checker = data.get("checker") or {}
            res["fatal"] = int(checker.get("nFatal") or 0)
            res["error"] = int(checker.get("nError") or 0)
            res["warning"] = int(checker.get("nWarning") or 0)
            res["status"] = "pass" if (res["fatal"] == 0 and res["error"] == 0) else "fail"
        else:
            res["status"] = "pass" if proc.returncode == 0 else "fail"
    except Exception as e:
        res["status"] = f"error:{type(e).__name__}"
    return res


def run_unspine_validate(binary: Path, epub_path: Path, profile: str) -> dict[str, Any]:
    out = {"passed": False, "errors": 0, "warnings": 0, "cjk_issues": 0}
    if not epub_path.is_file():
        return out
    try:
        proc = subprocess.run(
            [str(binary), "validate", "--profile", profile, str(epub_path)],
            capture_output=True,
            text=True,
            timeout=90,
        )
        combined = proc.stdout + "\n" + proc.stderr
        m = re.search(r"Valid:\s*(true|false).*?Errors:\s*(\d+).*?Warnings:\s*(\d+)", combined)
        if m:
            out["passed"] = m.group(1) == "true"
            out["errors"] = int(m.group(2))
            out["warnings"] = int(m.group(3))
        else:
            out["passed"] = proc.returncode == 0
        cjk = 0
        for line in combined.splitlines():
            low = line.lower()
            if (low.strip().startswith("[error]") or low.strip().startswith("[warning]")) and any(
                tok in low for tok in CJK_ISSUE_TOKENS
            ):
                cjk += 1
        out["cjk_issues"] = cjk
    except Exception as e:
        out["error"] = str(e)[:120]
    return out


def parse_peak_rss_mb(stderr_text: str) -> float | None:
    # macOS `/usr/bin/time -l`: `<bytes>  maximum resident set size`
    m_mac = re.search(r"(\d+)\s+maximum resident set size", stderr_text)
    if m_mac:
        return round(int(m_mac.group(1)) / (1024 * 1024), 2)
    # GNU time `/usr/bin/time -v`: `Maximum resident set size (kbytes): <kb>`
    m_lin = re.search(r"Maximum resident set size \(kbytes\):\s*(\d+)", stderr_text)
    if m_lin:
        return round(int(m_lin.group(1)) / 1024.0, 2)
    return None


def _encode_multipart(files: list[tuple[str, str, bytes]]) -> tuple[bytes, str]:
    boundary = f"----unspine-eval-{uuid.uuid4().hex}"
    chunks: list[bytes] = []
    for field_name, filename, content in files:
        mime = mimetypes.guess_type(filename)[0] or "application/octet-stream"
        chunks.append(f"--{boundary}\r\n".encode("utf-8"))
        chunks.append(
            f'Content-Disposition: form-data; name="{field_name}"; filename="{filename}"\r\n'.encode("utf-8")
        )
        chunks.append(f"Content-Type: {mime}\r\n\r\n".encode("utf-8"))
        chunks.append(content)
        chunks.append(b"\r\n")
    chunks.append(f"--{boundary}--\r\n".encode("utf-8"))
    return b"".join(chunks), f"multipart/form-data; boundary={boundary}"


def run_via_server(
    server_url: str,
    inputs: list[Path],
    out_epub: Path,
    out_report: Path,
    *,
    preset: str | None,
    profile: str,
    horizontalize: bool,
    timeout_s: int,
) -> tuple[int, float, float | None, dict[str, Any], str]:
    t0 = time.monotonic()
    jar = http.cookiejar.CookieJar()
    opener = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(jar))
    opener.addheaders = [("User-Agent", "unspine-eval/1.0")]
    base = server_url.rstrip("/")
    params: list[str] = [f"reader_profile={profile}"]
    if preset:
        params.append(f"preset={preset}")
    if horizontalize:
        params.append("horizontalize_vertical=true")
    qs = "&".join(params)

    multipart_files = [("files[]", p.name, p.read_bytes()) for p in inputs]
    body, content_type = _encode_multipart(multipart_files)
    req = urllib.request.Request(
        f"{base}/api/jobs?{qs}",
        data=body,
        headers={"Content-Type": content_type},
        method="POST",
    )
    try:
        with opener.open(req, timeout=60) as resp:
            batch = json.loads(resp.read().decode("utf-8"))
    except urllib.error.HTTPError as e:
        return 1, time.monotonic() - t0, None, {}, f"upload HTTP {e.code}: {e.read().decode('utf-8', 'ignore')[:200]}"
    except Exception as e:
        return 1, time.monotonic() - t0, None, {}, f"upload error: {e}"

    jobs = batch.get("jobs") or []
    if not jobs:
        return 1, time.monotonic() - t0, None, {}, "server returned empty jobs list"
    job_id = jobs[0].get("job_id")
    if not job_id:
        return 1, time.monotonic() - t0, None, {}, "server returned missing job_id"

    deadline = t0 + timeout_s
    snap: dict[str, Any] = {}
    while time.monotonic() < deadline:
        try:
            with opener.open(f"{base}/api/jobs/{job_id}", timeout=30) as resp:
                snap = json.loads(resp.read().decode("utf-8"))
        except Exception as e:
            return 1, time.monotonic() - t0, None, {}, f"poll error: {e}"
        status = str(snap.get("status", "")).lower()
        if status in ("completed", "done", "succeeded"):
            break
        if status in ("failed", "cancelled", "error"):
            return 1, time.monotonic() - t0, None, {}, f"job {job_id} status={status}: {snap.get('error')}"
        time.sleep(1.5)
    else:
        return 1, time.monotonic() - t0, None, {}, f"job {job_id} timed out after {timeout_s}s"

    try:
        with opener.open(f"{base}/api/jobs/{job_id}/epub", timeout=60) as resp:
            out_epub.parent.mkdir(parents=True, exist_ok=True)
            out_epub.write_bytes(resp.read())
    except Exception as e:
        return 1, time.monotonic() - t0, None, {}, f"epub download error: {e}"

    report: dict[str, Any] = {}
    try:
        with opener.open(f"{base}/api/jobs/{job_id}/report", timeout=30) as resp:
            report = json.loads(resp.read().decode("utf-8"))
            out_report.parent.mkdir(parents=True, exist_ok=True)
            out_report.write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
    except Exception:
        pass

    return 0, time.monotonic() - t0, None, report, ""


def run_via_cli(
    binary: Path,
    inputs: list[Path],
    out_epub: Path,
    out_report: Path,
    args: argparse.Namespace,
) -> tuple[int, float, float | None, dict[str, Any], str]:
    cmd: list[str] = []
    time_bin = Path("/usr/bin/time")
    if time_bin.is_file():
        flag = "-l" if platform.system() == "Darwin" else "-v"
        cmd.extend([str(time_bin), flag])
    cmd.extend([str(binary), "convert", "-o", str(out_epub), "--report", str(out_report), "--profile", args.profile])
    if args.preset:
        cmd.extend(["--preset", args.preset])
    if args.cascade:
        cmd.extend(["--cascade", args.cascade])
    if args.book_editor:
        cmd.extend(["--book-editor", args.book_editor])
    if args.digital_fusion is False:
        cmd.append("--no-digital-fusion")
    if args.horizontalize:
        cmd.append("--horizontalize")
    if args.replay:
        cmd.append("--replay")
    if args.cache_dir:
        cmd.extend(["--cache-dir", args.cache_dir])
    cmd.extend(str(p) for p in inputs)

    out_epub.parent.mkdir(parents=True, exist_ok=True)
    out_report.parent.mkdir(parents=True, exist_ok=True)

    t0 = time.monotonic()
    try:
        proc = subprocess.run(cmd, capture_output=True, text=True, timeout=args.timeout_s)
    except subprocess.TimeoutExpired:
        return 124, time.monotonic() - t0, None, {}, f"CLI timeout after {args.timeout_s}s"
    wall_s = time.monotonic() - t0
    peak_rss = parse_peak_rss_mb(proc.stderr)
    report: dict[str, Any] = {}
    if out_report.is_file():
        try:
            report = json.loads(out_report.read_text(encoding="utf-8"))
        except Exception:
            report = {}
    err_tail = (proc.stderr or proc.stdout or "")[-300:] if proc.returncode != 0 else ""
    return proc.returncode, wall_s, peak_rss, report, err_tail


def _render_source_preview_png(inputs: list[Path], out_png: Path) -> bool:
    """Render first page of a PDF or first input image as a JPEG/PNG preview <= 1024px."""
    from PIL import Image, ImageOps

    first = inputs[0]
    if first.suffix.lower() == ".pdf":
        with tempfile.TemporaryDirectory() as td:
            pref = Path(td) / "pg"
            subprocess.run(
                ["pdftoppm", "-png", "-f", "1", "-l", "1", "-r", "120", str(first), str(pref)],
                check=True,
                capture_output=True,
            )
            pngs = sorted(Path(td).glob("pg-*.png"))
            if not pngs:
                return False
            img = Image.open(pngs[0]).convert("RGB")
    else:
        img = ImageOps.exif_transpose(Image.open(first)).convert("RGB")
    img.thumbnail((1024, 1024))
    img.save(out_png, format="JPEG", quality=85)
    return True


def judge_conversion_accuracy(
    item: dict[str, Any],
    inputs: list[Path],
    xhtml_stats: dict[str, Any],
    *,
    model_short: str,
    exp_id: str,
    max_usd: float,
) -> tuple[float | None, str, float]:
    sys.path.insert(0, str(REPO_ROOT / "bench" / "research"))
    import api_client  # type: ignore

    # Enforce per-exp_id cap against spend.jsonl
    spent_exp = 0.0
    if api_client.SPEND_LOG.is_file():
        for line in api_client.SPEND_LOG.read_text(encoding="utf-8", errors="ignore").splitlines():
            if not line.strip():
                continue
            try:
                r = json.loads(line)
                if r.get("exp_id") == exp_id:
                    spent_exp += float(r.get("cost_usd", 0.0) or 0.0)
            except Exception:
                continue
    if spent_exp >= max_usd:
        return None, f"judge cap reached (${spent_exp:.4f} >= ${max_usd:.2f})", 0.0

    with tempfile.TemporaryDirectory() as td:
        preview = Path(td) / "src.jpg"
        if not _render_source_preview_png(inputs, preview):
            return None, "preview render failed", 0.0
        img_url = api_client.encode_image_data_url(preview.read_bytes(), "image/jpeg")

    excerpt = (xhtml_stats.get("extracted_text") or "")[:3500]
    prompt = (
        "You are an impartial EPUB conversion quality judge.\n"
        "Compare the attached source page image against the extracted EPUB summary & excerpt.\n"
        f"Item: {item['id']} | category={item['category']} | lang={item['lang']} | pages={item['expected_pages']}\n"
        f"EPUB stats: body_chars={xhtml_stats['body_chars']}, tables={xhtml_stats['table_count']}, "
        f"grid_overflows={xhtml_stats['table_grid_overflow_count']}, raw_latex_leaks={xhtml_stats['raw_latex_leak_count']}, "
        f"figures={xhtml_stats['figure_count']}, imgs={xhtml_stats['img_count']}, toc_entries={xhtml_stats['toc_entries']}\n"
        "Extracted EPUB text excerpt:\n---\n"
        f"{excerpt}\n---\n"
        'Return STRICT JSON only: {"accuracy_1_5": <1..5>, "rationale": "<concise 1-2 sentences>"}.'
    )
    resp = api_client.chat_completion(
        exp_id=exp_id,
        model=model_short,
        messages=[
            {
                "role": "user",
                "content": [
                    {"type": "text", "text": prompt},
                    {"type": "image_url", "image_url": {"url": img_url, "detail": "low"}},
                ],
            }
        ],
        reasoning_effort="low",
        max_tokens=512,
        temperature=0.0,
        min_interval_s=8.2,
    )
    raw = resp["content"].strip()
    m = re.search(r"\{.*\}", raw, re.S)
    score = None
    rationale = raw[:180]
    if m:
        try:
            obj = json.loads(m.group(0))
            score = float(obj.get("accuracy_1_5"))
            rationale = str(obj.get("rationale", ""))[:240]
        except Exception:
            pass
    return score, rationale, float(resp.get("cost_usd", 0.0) or 0.0)


def render_markdown_table(summary: dict[str, Any]) -> str:
    lines = [
        "# Real-World Corpus Evaluation Report",
        "",
        f"- Timestamp (UTC): `{summary['ts_utc']}`",
        f"- Mode: `{summary['mode']}` | Profile: `{summary['profile']}` | Preset: `{summary.get('preset') or 'default'}`",
        f"- Items evaluated: **{summary['totals']['items']}** (OK: **{summary['totals']['passed_cli']}**, EPUBCheck pass: **{summary['totals']['epubcheck_pass']}**, Rust L1-L7 pass: **{summary['totals']['rust_valid_pass']}**)",
        f"- Total cost: **${summary['totals']['cost_usd']:.4f}** | Total wall: **{summary['totals']['wall_s']:.1f}s** | Mean NES: **{summary['totals']['mean_nes']}**",
        "",
        "| Item | Mod | Lang | Pgs | Exit | Wall(s) | s/pg | RSS(MB) | Cost($) | EC | Rust | BodyCh | Tbl(ovf) | LaTeX | Fig/Img | TOC | Deg/Rev | NES | CritTok | Judge |",
        "|---|---|---|---:|---:|---:|---:|---:|---:|---|---|---:|---|---:|---|---:|---|---:|---:|---:|",
    ]
    for r in summary["results"]:
        ec = r["epubcheck"]["status"]
        if r["epubcheck"]["status"] == "fail":
            ec = f"F:{r['epubcheck']['fatal']}/{r['epubcheck']['error']}"
        elif r["epubcheck"]["status"] == "pass" and r["epubcheck"]["warning"]:
            ec = f"P(w{r['epubcheck']['warning']})"
        elif r["epubcheck"]["status"] == "pass":
            ec = "PASS"
        rust = "PASS" if r["validate"]["passed"] else f"FAIL({r['validate']['errors']})"
        deg_rev = f"{len(r['degraded_raster_pages'])}/{r['review_requests']}"
        rss = f"{r['peak_rss_mb']:.1f}" if r["peak_rss_mb"] is not None else "-"
        nes = f"{r['nes']:.3f}" if r["nes"] is not None else "-"
        ct = f"{r['crit_tok_recall']:.3f}" if r["crit_tok_recall"] is not None else "-"
        jg = f"{r['judge_accuracy']:.1f}" if r.get("judge_accuracy") is not None else "-"
        lines.append(
            f"| `{r['id']}` | {r['modality']} | {r['lang']} | {r['expected_pages']} | {r['exit_code']} | "
            f"{r['wall_s']:.1f} | {r['sec_per_page']:.2f} | {rss} | {r['cost_usd']:.4f} | {ec} | {rust} | "
            f"{r['xhtml']['body_chars']} | {r['xhtml']['table_count']}({r['xhtml']['table_grid_overflow_count']}) | "
            f"{r['xhtml']['raw_latex_leak_count']} | {r['xhtml']['figure_count']}/{r['xhtml']['img_count']} | "
            f"{r['xhtml']['toc_entries']} | {deg_rev} | {nes} | {ct} | {jg} |"
        )
    return "\n".join(lines) + "\n"


def main() -> int:
    ap = argparse.ArgumentParser(description="Evaluate unspine against the curated real-world corpus.")
    ap.add_argument("--manifest", type=Path, default=DEFAULT_MANIFEST)
    ap.add_argument("--assets-dir", type=Path, default=DEFAULT_ASSETS_DIR)
    ap.add_argument("--out-dir", type=Path, default=None)
    ap.add_argument("--binary", type=str, default=None)
    ap.add_argument("--server-url", type=str, default=None, help="Use live Web Studio HTTP API instead of CLI.")
    ap.add_argument("--preset", choices=["fast", "balanced", "max_accuracy"], default=None)
    ap.add_argument("--profile", choices=["universal", "kindle_friendly", "strict_epub3"], default="universal")
    ap.add_argument("--cascade", type=str, default=None)
    ap.add_argument("--book-editor", type=str, default=None)
    ap.add_argument("--digital-fusion", action=argparse.BooleanOptionalAction, default=None)
    ap.add_argument("--horizontalize", action="store_true")
    ap.add_argument("--replay", action="store_true")
    ap.add_argument("--cache-dir", type=str, default=None)
    ap.add_argument("--items", type=str, default=None, help="Comma-separated item IDs to run.")
    ap.add_argument("--category", type=str, default=None)
    ap.add_argument("--modality", choices=["all", "pdf", "image"], default="all")
    ap.add_argument("--timeout-s", type=int, default=300)
    ap.add_argument("--validate-manifest", action="store_true")
    ap.add_argument("--dry-run", action="store_true")
    ap.add_argument("--with-judge", action="store_true")
    ap.add_argument("--judge-model", type=str, default="muse-wonder-full-1.0")
    ap.add_argument("--judge-exp-id", type=str, default="REALWORLD-EVAL-JUDGE")
    ap.add_argument("--judge-max-usd", type=float, default=0.50)
    ap.add_argument("--out-json", type=Path, default=None)
    ap.add_argument("--out-md", type=Path, default=None)
    args = ap.parse_args()

    ok, errs, stats = validate_manifest(
        args.manifest,
        args.assets_dir,
        require_assets=not (args.validate_manifest and not args.assets_dir.exists()),
    )
    if args.validate_manifest:
        print(json.dumps({"valid": ok, "stats": stats, "errors": errs}, ensure_ascii=False, indent=2))
        return 0 if ok else 1
    if not ok:
        print("Manifest validation failed:", file=sys.stderr)
        for e in errs:
            print(f"  - {e}", file=sys.stderr)
        return 1

    manifest = json.loads(args.manifest.read_text(encoding="utf-8"))
    item_filter = {x.strip() for x in args.items.split(",") if x.strip()} if args.items else None

    selected: list[dict[str, Any]] = []
    for item in manifest["items"]:
        if item.get("status", "ADMIT") != "ADMIT":
            continue
        if item_filter and item["id"] not in item_filter:
            continue
        if args.category and item["category"] != args.category:
            continue
        if args.modality == "pdf" and item["modality"] != "pdf":
            continue
        if args.modality == "image" and item["modality"] not in ("image", "multi_image"):
            continue
        selected.append(item)

    if not selected:
        print("No matching admitted items selected.", file=sys.stderr)
        return 1

    binary = find_unspine_binary(args.binary)
    epubcheck_cmd = find_epubcheck_cmd()

    if args.dry_run:
        mode = f"server:{args.server_url}" if args.server_url else f"cli:{binary}"
        print(f"[DRY RUN] mode={mode} | epubcheck={'found' if epubcheck_cmd else 'missing'} | selected={len(selected)}")
        for it in selected:
            inputs = resolve_item_inputs(it, args.assets_dir)
            exists_all = all(p.is_file() for p in inputs)
            print(
                f"  - {it['id']} | {it['modality']} ({len(inputs)} file(s), exists={exists_all}) | "
                f"lang={it['lang']} | pages={it['expected_pages']} | cat={it['category']}"
            )
        return 0

    ts = dt.datetime.now(dt.timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    out_dir = args.out_dir or (REPO_ROOT / "bench" / "results" / f"realworld-{ts}")
    out_dir.mkdir(parents=True, exist_ok=True)

    results: list[dict[str, Any]] = []
    for it in selected:
        iid = it["id"]
        inputs = resolve_item_inputs(it, args.assets_dir)
        out_epub = out_dir / "epubs" / f"{iid}.epub"
        out_report = out_dir / "reports" / f"{iid}.json"

        if args.server_url:
            rc, wall_s, peak_rss, report, err = run_via_server(
                args.server_url,
                inputs,
                out_epub,
                out_report,
                preset=args.preset,
                profile=args.profile,
                horizontalize=args.horizontalize,
                timeout_s=args.timeout_s,
            )
        else:
            rc, wall_s, peak_rss, report, err = run_via_cli(binary, inputs, out_epub, out_report, args)

        xhtml = inspect_epub_xhtml(out_epub) if rc == 0 else {
            "spine_items": 0, "toc_entries": 0, "body_chars": 0, "non_empty": False,
            "table_count": 0, "table_grid_overflow_count": 0, "raw_latex_leak_count": 0,
            "figure_count": 0, "img_count": 0, "extracted_text": "",
        }
        ec = run_epubcheck(out_epub, epubcheck_cmd) if rc == 0 else {"status": "skipped", "fatal": 0, "error": 0, "warning": 0}
        val = run_unspine_validate(binary, out_epub, args.profile) if rc == 0 else {"passed": False, "errors": 0, "warnings": 0, "cjk_issues": 0}

        cost_usd = float(
            (report.get("cost_by_tier_usd") or {}).get("total_usd")
            or (report.get("telemetry") or {}).get("total_cost_usd")
            or 0.0
        )
        degraded_raster = list(report.get("degraded_raster_pages") or [])
        pending_review_pages = [
            p for p in (report.get("pages") or []) if p.get("state") == "pending_review"
        ]
        review_requests = int(
            (report.get("telemetry") or {}).get("review_requests")
            or len(pending_review_pages)
            or len(report.get("degraded_pages") or [])
            or 0
        )

        gt_text = it.get("ground_truth_text")
        gt_tokens = it.get("critical_tokens") or []
        if not gt_text and it.get("gt_file"):
            gt_path = args.assets_dir / it["gt_file"]
            if gt_path.is_file():
                gt_obj = json.loads(gt_path.read_text(encoding="utf-8"))
                gt_text = gt_obj.get("text")
                gt_tokens = gt_tokens or gt_obj.get("critical_tokens") or []

        nes = normalized_edit_similarity(gt_text, xhtml["extracted_text"]) if (gt_text and xhtml["extracted_text"]) else None
        crit_recall = critical_token_recall(gt_tokens, xhtml["extracted_text"]) if (gt_tokens and xhtml["extracted_text"]) else None

        judge_score = None
        judge_note = ""
        judge_cost = 0.0
        if args.with_judge and rc == 0:
            judge_score, judge_note, judge_cost = judge_conversion_accuracy(
                it,
                inputs,
                xhtml,
                model_short=args.judge_model,
                exp_id=args.judge_exp_id,
                max_usd=args.judge_max_usd,
            )

        expected_pages = max(1, int(it.get("expected_pages") or 1))
        xhtml_slim = {k: v for k, v in xhtml.items() if k != "extracted_text"}
        results.append(
            {
                "id": iid,
                "category": it["category"],
                "modality": it["modality"],
                "lang": it["lang"],
                "expected_pages": expected_pages,
                "exit_code": rc,
                "error": err,
                "wall_s": round(wall_s, 3),
                "sec_per_page": round(wall_s / expected_pages, 3),
                "peak_rss_mb": peak_rss,
                "cost_usd": round(cost_usd, 6),
                "epubcheck": ec,
                "validate": val,
                "xhtml": xhtml_slim,
                "degraded_raster_pages": degraded_raster,
                "review_requests": review_requests,
                "nes": nes,
                "crit_tok_recall": crit_recall,
                "judge_accuracy": judge_score,
                "judge_note": judge_note,
                "judge_cost_usd": round(judge_cost, 6),
            }
        )

    nes_vals = [r["nes"] for r in results if r["nes"] is not None]
    summary = {
        "ts_utc": dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "mode": f"server:{args.server_url}" if args.server_url else "cli",
        "profile": args.profile,
        "preset": args.preset,
        "totals": {
            "items": len(results),
            "passed_cli": sum(1 for r in results if r["exit_code"] == 0),
            "epubcheck_pass": sum(1 for r in results if r["epubcheck"]["status"] == "pass"),
            "rust_valid_pass": sum(1 for r in results if r["validate"]["passed"]),
            "cost_usd": round(sum(r["cost_usd"] for r in results), 6),
            "judge_cost_usd": round(sum(r["judge_cost_usd"] for r in results), 6),
            "wall_s": round(sum(r["wall_s"] for r in results), 2),
            "mean_nes": round(sum(nes_vals) / len(nes_vals), 4) if nes_vals else None,
        },
        "results": results,
    }

    out_json = args.out_json or (out_dir / "summary.json")
    out_md = args.out_md or (out_dir / "report.md")
    out_json.write_text(json.dumps(summary, ensure_ascii=False, indent=2), encoding="utf-8")
    md_text = render_markdown_table(summary)
    out_md.write_text(md_text, encoding="utf-8")
    print(md_text)
    print(f"Saved: {out_json} and {out_md}")
    any_failed = any(
        r["exit_code"] != 0
        or r["epubcheck"]["status"] not in ("pass", "skipped")
        or not r["validate"]["passed"]
        for r in results
    )
    return 1 if any_failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
