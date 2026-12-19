#!/usr/bin/env python3
"""Fetch and curate Layer A (>=1,000 real PDFs) robustness sweep corpus.

Sources:
  - mozilla/pdf.js test/pdfs/ (real-world bug report PDFs: CJK, Type3, CMap, rotated, forms, scans)
  - qpdf/qpdf qpdf/qtest/qpdf/ (linearized, objstm, xref streams, incremental updates, encrypted, damaged)
  - veraPDF/veraPDF-corpus (ISO 32000-1/2, PDF/A-1/2/3/4, PDF/UA-1/2, Isartor)
  - py-pdf/sample-files (CC-BY-SA-4.0 diverse feature PDFs)
  - J-F-Liu/lopdf assets/ (lopdf fixture PDFs)
  - Live public multilingual documents (KO, JA, ZH-Hans, ZH-Hant, EN gov/agency/arXiv)

All raw PDFs are placed under corpus/campaign/data/layer_a/ (gitignored).
Manifest is written to corpus/campaign/layer_a_manifest.json.
"""

from __future__ import annotations

import argparse
import concurrent.futures
import datetime as dt
import hashlib
import html
import json
import os
import random
import re
import shutil
import ssl
import subprocess
import sys
import urllib.parse
import urllib.request
import xml.etree.ElementTree as ET
from collections import Counter
from pathlib import Path
from typing import Any

REPO_ROOT = Path(__file__).resolve().parents[2]
DATA_DIR = REPO_ROOT / "corpus" / "campaign" / "data" / "layer_a"
STAGING_DIR = DATA_DIR / "_staging"
FILES_DIR = DATA_DIR / "files"
MANIFEST_PATH = REPO_ROOT / "corpus" / "campaign" / "layer_a_manifest.json"
PYMUPDF_PYTHON = REPO_ROOT / "bench" / ".venv-pymupdf" / "bin" / "python"

MAX_FILE_BYTES = 12 * 1024 * 1024  # 12 MiB cap to keep sweep tractable
USER_AGENT = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) unspine-layer-a/1.0"

EDGE_TAG_PATTERNS: list[tuple[str, re.Pattern[str]]] = [
    ("type3", re.compile(r"type3|t3font", re.I)),
    ("cmap_cid", re.compile(r"cmap|tounicode|cid|identity|glyph|unicode|ligature", re.I)),
    ("cjk", re.compile(r"cjk|korea|hangul|japan|kanji|kana|chinese|hanzi|gb|big5|shift.?jis|euc", re.I)),
    ("rtl_complex", re.compile(r"arabic|hebrew|bidi|rtl|hindi|devanagari|indic|thai|persian", re.I)),
    ("vertical", re.compile(r"vertical|vtext|tategaki", re.I)),
    ("rotated_crop", re.compile(r"rotat|crop|mediabox|bleed|trimbox|artbox|bbox|bounding|landscape|skew", re.I)),
    ("scanned_ocr", re.compile(r"scan|ocr|jbig|ccitt|fax|bilevel|jpx|jpeg2000", re.I)),
    ("forms", re.compile(r"form|acro|xfa|field|widget|resetform|calc", re.I)),
    ("encrypted", re.compile(r"encrypt|password|crypt|rc4|aes|owner|userpass|auth|perm", re.I)),
    ("incremental", re.compile(r"increment|append|revision|update", re.I)),
    ("objstm_xref", re.compile(r"objstm|xref|compress|linear|stream|flate|lzw|predictor|brotli", re.I)),
    ("transparency_color", re.compile(r"transp|alpha|blend|smask|mask|softmask|cmyk|icc|lab|calrgb|separation|devicen|pattern|shading|ocg|layer", re.I)),
    ("annot_outline", re.compile(r"annot|outline|bookmark|link|popup|freetext|stamp|highlight|ink", re.I)),
    ("tagged_pdfa", re.compile(r"pdf.?a|pdf.?ua|tag|struct|xmp|isartor", re.I)),
    ("malformed_name", re.compile(r"corrupt|broken|invalid|damaged|malform|trunc|bad[-_]|recover|error|cycle|overflow|unbalanced|missing|garbage|junk", re.I)),
]


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def sanitize_slug(text: str, max_len: int = 44) -> str:
    s = re.sub(r"[^a-zA-Z0-9._-]+", "_", text).strip("._-")
    if not s:
        s = "doc"
    return s[:max_len].strip("._-") or "doc"


def detect_edge_tags(name: str, source: str) -> list[str]:
    tags: list[str] = []
    for tag, pat in EDGE_TAG_PATTERNS:
        if pat.search(name):
            tags.append(tag)
    if source == "verapdf" and "tagged_pdfa" not in tags:
        tags.append("tagged_pdfa")
    return tags


def run_cmd(cmd: list[str], cwd: Path | None = None, timeout: int = 180) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        cmd,
        cwd=str(cwd) if cwd else None,
        capture_output=True,
        text=True,
        timeout=timeout,
    )


def ensure_repos() -> None:
    STAGING_DIR.mkdir(parents=True, exist_ok=True)
    repos = [
        ("pdfjs", "https://github.com/mozilla/pdf.js.git", ["test/pdfs"]),
        ("qpdf", "https://github.com/qpdf/qpdf.git", ["qpdf/qtest/qpdf"]),
        ("verapdf", "https://github.com/veraPDF/veraPDF-corpus.git", None),
        ("pypdf-samples", "https://github.com/py-pdf/sample-files.git", None),
        ("lopdf", "https://github.com/J-F-Liu/lopdf.git", ["assets"]),
    ]
    for name, url, sparse in repos:
        dest = STAGING_DIR / name
        if dest.exists() and any(dest.iterdir()):
            continue
        print(f"[clone] {name} from {url}...", flush=True)
        if sparse:
            run_cmd(["git", "clone", "--depth", "1", "--filter=blob:none", "--sparse", url, name], cwd=STAGING_DIR, timeout=300)
            run_cmd(["git", "sparse-checkout", "set", *sparse], cwd=dest, timeout=300)
        else:
            run_cmd(["git", "clone", "--depth", "1", url, name], cwd=STAGING_DIR, timeout=300)


def fetch_url(url: str, timeout: int = 20, max_bytes: int = MAX_FILE_BYTES) -> bytes | None:
    ctx = ssl.create_default_context()
    req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    try:
        with urllib.request.urlopen(req, timeout=timeout, context=ctx) as resp:
            if resp.status >= 400:
                return None
            cl = resp.headers.get("Content-Length")
            if cl and cl.isdigit() and int(cl) > max_bytes:
                return None
            buf = bytearray()
            while True:
                chunk = resp.read(65536)
                if not chunk:
                    break
                buf.extend(chunk)
                if len(buf) > max_bytes:
                    return None
            return bytes(buf)
    except Exception:
        return None


def fetch_html(url: str, timeout: int = 12) -> str:
    data = fetch_url(url, timeout=timeout, max_bytes=2 * 1024 * 1024)
    if not data:
        return ""
    return data.decode("utf-8", errors="ignore")


def extract_pdf_links(page_url: str, pattern: str = r'href=["\']([^"\']+\.pdf(?:\?[^"\']*)?)["\']') -> list[str]:
    text = fetch_html(page_url)
    if not text:
        return []
    raw = re.findall(pattern, text, re.I)
    out: list[str] = []
    seen: set[str] = set()
    for href in raw:
        unesc = html.unescape(href).strip()
        if unesc.startswith("#") or unesc.startswith("javascript:"):
            continue
        full = urllib.parse.urljoin(page_url, unesc)
        if full not in seen:
            seen.add(full)
            out.append(full)
    return out


def discover_multilingual_public_urls() -> list[dict[str, str]]:
    """Discover real, live KO / JA / ZH-Hans / ZH-Hant / EN public PDFs."""
    candidates: list[dict[str, str]] = []

    def add(lang: str, source: str, license_str: str, url: str, label: str = "") -> None:
        candidates.append({
            "lang": lang,
            "source": source,
            "license": license_str,
            "url": url,
            "label": label or Path(urllib.parse.urlparse(url).path).name or "doc",
        })

    # --- KO: Korea Meteorological Administration (kma.go.kr) press release PDFs ---
    print("[discover] KO gov PDFs (kma.go.kr, fsc.go.kr)...", flush=True)
    ko_kma_seen: set[str] = set()
    for page in range(1, 5):
        page_url = f"https://www.kma.go.kr/kma/news/press.jsp?page={page}"
        for u in extract_pdf_links(page_url):
            if "mode=download" in u and u not in ko_kma_seen:
                ko_kma_seen.add(u)
                m = re.search(r"k=([A-Za-z0-9_.-]+\.pdf)", u)
                lbl = m.group(1) if m else f"kma_p{page}_{len(ko_kma_seen)}"
                add("ko", "gov_ko_kma", "Korea Open Government License (KOGL / Public)", u, lbl)
    for page in range(1, 3):
        fsc_url = f"https://www.fsc.go.kr/no010101?curPage={page}"
        for u in extract_pdf_links(fsc_url, r'href=["\'](/comm/getFile\?[^"\']+)["\']'):
            add("ko", "gov_ko_fsc", "Korea Open Government License (KOGL / Public)", u, f"fsc_p{page}_{len(candidates)}")

    # --- JA: IPA, MIC/Soumu Whitepaper, Digital Agency, Bank of Japan ---
    print("[discover] JA gov PDFs (soumu.go.jp, digital.go.jp, ipa.go.jp, boj.or.jp)...", flush=True)
    for u in extract_pdf_links("https://www.ipa.go.jp/security/10threats/10threats2025.html"):
        add("ja", "gov_ja_ipa", "IPA Public Release", u)
    for u in extract_pdf_links("https://www.soumu.go.jp/johotsusintokei/whitepaper/ja/r06/pdf/index.html")[:14]:
        if "00zentai" in u:
            continue
        add("ja", "gov_ja_soumu", "Government of Japan Standard Terms of Use (PDL)", u)
    for u in extract_pdf_links("https://www.digital.go.jp/resources/standard_guidelines")[:10]:
        add("ja", "gov_ja_digital", "Government of Japan Digital Agency (PDL)", u)
    for u in extract_pdf_links("https://www.boj.or.jp/research/wps_rev/index.htm")[:6]:
        add("ja", "gov_ja_boj", "Bank of Japan Public Research", u)

    # --- ZH-Hant: HK RVD Property Report 2026 (TC) + HK IRD (TC) ---
    print("[discover] ZH-Hant gov PDFs (rvd.gov.hk/tc, ird.gov.hk/chi)...", flush=True)
    for u in extract_pdf_links("https://www.rvd.gov.hk/tc/publications/hkpr.html")[:14]:
        add("zh-Hant", "gov_zh_hant_hk_rvd", "HK Gov Public Release", u)
    for u in extract_pdf_links("https://www.ird.gov.hk/chi/tax/ind.htm")[:4]:
        add("zh-Hant", "gov_zh_hant_hk_ird", "HK Gov Public Release", u)

    # --- ZH-Hans: HK RVD Property Report 2026 (SC) + HK IRD (SC) + UN Chinese ---
    print("[discover] ZH-Hans gov PDFs (rvd.gov.hk/sc, ird.gov.hk/chs, un.org/zh)...", flush=True)
    for u in extract_pdf_links("https://www.rvd.gov.hk/sc/publications/hkpr.html")[:14]:
        add("zh-Hans", "gov_zh_hans_hk_rvd", "HK Gov Public Release", u)
    for u in extract_pdf_links("https://www.ird.gov.hk/chs/tax/ind.htm")[:4]:
        add("zh-Hans", "gov_zh_hans_hk_ird", "HK Gov Public Release", u)
    for u in extract_pdf_links("https://www.un.org/zh/")[:4]:
        add("zh-Hans", "pub_zh_hans_un", "UN Public Release", u)

    # --- EN: NIST + recent arXiv CS/Math/Physics/Q-Bio ---
    print("[discover] EN public PDFs (NIST, arXiv)...", flush=True)
    for u in [
        "https://nvlpubs.nist.gov/nistpubs/ai/NIST.AI.100-1.pdf",
        "https://nvlpubs.nist.gov/nistpubs/SpecialPublications/NIST.SP.2400-101.ipd.pdf",
        "https://nvlpubs.nist.gov/nistpubs/SpecialPublications/NIST.SP.800-53r5.pdf",
    ]:
        add("en", "gov_en_nist", "US Public Domain (NIST)", u)
    arxiv_queries = [
        ("en", "all:Korean+AND+cat:cs.CL", 4),
        ("en", "all:Japanese+AND+cat:cs.CL", 4),
        ("en", "all:Chinese+AND+cat:cs.CL", 4),
        ("en", "cat:cs.CV+OR+cat:stat.ML", 6),
        ("en", "cat:math.PR+OR+cat:physics.comp-ph", 4),
    ]
    seen_arxiv: set[str] = set()
    for lang, q, n in arxiv_queries:
        api_url = f"https://export.arxiv.org/api/query?search_query={q}&sortBy=submittedDate&sortOrder=descending&max_results={n}"
        xml_text = fetch_html(api_url, timeout=15)
        if not xml_text:
            continue
        try:
            root = ET.fromstring(xml_text)
        except ET.ParseError:
            continue
        ns = {"a": "http://www.w3.org/2005/Atom"}
        for entry in root.findall("a:entry", ns):
            id_el = entry.find("a:id", ns)
            if id_el is None or not id_el.text:
                continue
            pdf_url = id_el.text.strip().replace("/abs/", "/pdf/").replace("http://", "https://")
            if pdf_url in seen_arxiv:
                continue
            seen_arxiv.add(pdf_url)
            aid = pdf_url.rsplit("/", 1)[-1]
            add(lang, "pub_en_arxiv", "arXiv Preprint (individual paper license)", pdf_url, f"arxiv_{aid}")

    return candidates


def download_multilingual(candidates: list[dict[str, str]]) -> list[dict[str, Any]]:
    print(f"[download] Fetching {len(candidates)} multilingual public PDF candidates...", flush=True)
    results: list[dict[str, Any]] = []
    out_dir = STAGING_DIR / "public_multilingual"
    out_dir.mkdir(parents=True, exist_ok=True)

    # Cap per source so downloads finish fast and stay balanced
    per_source_cap = {
        "gov_ko_kma": 22,
        "gov_ko_fsc": 18,
        "gov_ja_ipa": 6,
        "gov_ja_soumu": 10,
        "gov_ja_digital": 8,
        "gov_ja_boj": 6,
        "gov_zh_hant_hk_rvd": 10,
        "gov_zh_hant_hk_ird": 4,
        "gov_zh_hans_hk_rvd": 10,
        "gov_zh_hans_hk_ird": 4,
        "pub_zh_hans_un": 2,
        "gov_en_nist": 3,
        "pub_en_arxiv": 15,
    }
    by_src: Counter[str] = Counter()
    kept_cands: list[dict[str, str]] = []
    for c in candidates:
        cap = per_source_cap.get(c["source"], 10)
        if by_src[c["source"]] >= cap:
            continue
        by_src[c["source"]] += 1
        kept_cands.append(c)

    def worker(idx_and_c: tuple[int, dict[str, str]]) -> dict[str, Any] | None:
        idx, c = idx_and_c
        data = fetch_url(c["url"], timeout=25, max_bytes=MAX_FILE_BYTES)
        if not data or len(data) < 64:
            return None
        # Only accept real PDFs for public multilingual downloads (skip HWP/HTML attachments)
        if b"%PDF-" not in data[:1024]:
            return None
        fname = f"{idx:03d}_{sanitize_slug(c['source'], 20)}_{sanitize_slug(c['label'], 30)}.pdf"
        path = out_dir / fname
        path.write_bytes(data)
        return {
            "path": path,
            "source": c["source"],
            "source_url": c["url"],
            "license": c["license"],
            "orig_name": c["label"],
            "language_hint": c["lang"],
        }

    with concurrent.futures.ThreadPoolExecutor(max_workers=10) as ex:
        for res in ex.map(worker, enumerate(kept_cands)):
            if res is not None:
                results.append(res)

    src_counts = Counter(r["source"] for r in results)
    print(f"[download] Got {len(results)}/{len(kept_cands)} valid public multilingual PDFs: {dict(src_counts)}", flush=True)
    return results


def select_local_suite_files(seed: int, pdfjs_cap: int, qpdf_cap: int, verapdf_cap: int) -> tuple[list[dict[str, Any]], dict[str, int]]:
    rng = random.Random(seed)
    selected: list[dict[str, Any]] = []
    skipped: dict[str, int] = {"too_large": 0}

    # --- mozilla/pdf.js ---
    pdfjs_root = STAGING_DIR / "pdfjs" / "test" / "pdfs"
    pdfjs_all = sorted(p for p in pdfjs_root.rglob("*.pdf") if p.is_file())
    pdfjs_valid_sz = []
    for p in pdfjs_all:
        if p.stat().st_size > MAX_FILE_BYTES:
            skipped["too_large"] += 1
        else:
            pdfjs_valid_sz.append(p)
    edge_pdfjs = [p for p in pdfjs_valid_sz if detect_edge_tags(p.name, "pdfjs")]
    rest_pdfjs = [p for p in pdfjs_valid_sz if not detect_edge_tags(p.name, "pdfjs")]
    rng.shuffle(edge_pdfjs)
    rng.shuffle(rest_pdfjs)
    chosen_pdfjs = (edge_pdfjs + rest_pdfjs)[:pdfjs_cap]
    for p in sorted(chosen_pdfjs):
        rel = p.relative_to(STAGING_DIR / "pdfjs").as_posix()
        selected.append({
            "path": p,
            "source": "pdfjs",
            "source_url": f"https://github.com/mozilla/pdf.js/blob/master/{urllib.parse.quote(rel)}",
            "license": "mozilla/pdf.js test suite (Apache-2.0 repo; third-party bug-report PDFs)",
            "orig_name": p.name,
            "language_hint": "auto",
        })

    # --- qpdf/qpdf ---
    qpdf_root = STAGING_DIR / "qpdf" / "qpdf" / "qtest" / "qpdf"
    qpdf_all = sorted(p for p in qpdf_root.rglob("*.pdf") if p.is_file())
    qpdf_valid_sz = []
    for p in qpdf_all:
        if p.stat().st_size > MAX_FILE_BYTES:
            skipped["too_large"] += 1
        else:
            qpdf_valid_sz.append(p)
    edge_qpdf = [p for p in qpdf_valid_sz if detect_edge_tags(p.name, "qpdf")]
    rest_qpdf = [p for p in qpdf_valid_sz if not detect_edge_tags(p.name, "qpdf")]
    rng.shuffle(edge_qpdf)
    rng.shuffle(rest_qpdf)
    chosen_qpdf = (edge_qpdf + rest_qpdf)[:qpdf_cap]
    for p in sorted(chosen_qpdf):
        rel = p.relative_to(STAGING_DIR / "qpdf").as_posix()
        selected.append({
            "path": p,
            "source": "qpdf",
            "source_url": f"https://github.com/qpdf/qpdf/blob/main/{urllib.parse.quote(rel)}",
            "license": "Apache-2.0",
            "orig_name": p.name,
            "language_hint": "auto",
        })

    # --- veraPDF/veraPDF-corpus (stratified across top-level specification directories) ---
    vera_root = STAGING_DIR / "verapdf"
    by_top: dict[str, list[Path]] = {}
    for p in sorted(vera_root.rglob("*.pdf")):
        if not p.is_file():
            continue
        if p.stat().st_size > MAX_FILE_BYTES:
            skipped["too_large"] += 1
            continue
        top = p.relative_to(vera_root).parts[0]
        by_top.setdefault(top, []).append(p)
    # Round-robin stratified sample across all spec directories
    for lst in by_top.values():
        rng.shuffle(lst)
    chosen_vera: list[Path] = []
    tops = sorted(by_top.keys())
    idx = 0
    while len(chosen_vera) < verapdf_cap:
        added_any = False
        for t in tops:
            if idx < len(by_top[t]) and len(chosen_vera) < verapdf_cap:
                chosen_vera.append(by_top[t][idx])
                added_any = True
        if not added_any:
            break
        idx += 1
    for p in sorted(chosen_vera):
        rel = p.relative_to(vera_root).as_posix()
        selected.append({
            "path": p,
            "source": "verapdf",
            "source_url": f"https://github.com/veraPDF/veraPDF-corpus/blob/staging/{urllib.parse.quote(rel)}",
            "license": "CC-BY-4.0",
            "orig_name": rel,
            "language_hint": "auto",
        })

    # --- py-pdf/sample-files ---
    pypdf_root = STAGING_DIR / "pypdf-samples"
    for p in sorted(pypdf_root.rglob("*.pdf")):
        if not p.is_file():
            continue
        if p.stat().st_size > MAX_FILE_BYTES:
            skipped["too_large"] += 1
            continue
        rel = p.relative_to(pypdf_root).as_posix()
        selected.append({
            "path": p,
            "source": "pypdf_samples",
            "source_url": f"https://github.com/py-pdf/sample-files/blob/main/{urllib.parse.quote(rel)}",
            "license": "CC-BY-SA-4.0",
            "orig_name": rel,
            "language_hint": "auto",
        })

    # --- J-F-Liu/lopdf assets ---
    lopdf_root = STAGING_DIR / "lopdf" / "assets"
    if lopdf_root.exists():
        for p in sorted(lopdf_root.rglob("*.pdf")):
            if not p.is_file():
                continue
            if p.stat().st_size > MAX_FILE_BYTES:
                skipped["too_large"] += 1
                continue
            rel = p.relative_to(STAGING_DIR / "lopdf").as_posix()
            selected.append({
                "path": p,
                "source": "lopdf",
                "source_url": f"https://github.com/J-F-Liu/lopdf/blob/master/{urllib.parse.quote(rel)}",
                "license": "MIT",
                "orig_name": rel,
                "language_hint": "auto",
            })

    return selected, skipped


def probe_batch_with_pymupdf(paths: list[str]) -> dict[str, dict[str, Any]]:
    """Run PyMuPDF in its venv to objectively check openability, password requirement, page count, and script."""
    script = r"""
import json, sys, re
import pymupdf
pymupdf.TOOLS.mupdf_display_errors(False)

def guess_lang(txt):
    ko = ja = han = lat = 0
    for ch in txt[:4000]:
        cp = ord(ch)
        if 0xAC00 <= cp <= 0xD7A3: ko += 1
        elif 0x3040 <= cp <= 0x30FF: ja += 1
        elif 0x4E00 <= cp <= 0x9FFF: han += 1
        elif (0x41 <= cp <= 0x5A) or (0x61 <= cp <= 0x7A): lat += 1
        elif 0x0600 <= cp <= 0x06FF: return "ar"
    total = max(1, ko + ja + han + lat)
    if ko * 4 >= total: return "ko"
    if ja > 0 and (ja + han) * 4 >= total: return "ja"
    if han * 4 >= total: return "zh"
    if lat >= 10: return "en"
    return "unknown"

out = {}
for p in json.load(sys.stdin):
    info = {"openable": False, "pages": 0, "needs_password": False, "is_encrypted": False, "lang": "unknown", "has_text": False, "err": ""}
    try:
        doc = pymupdf.open(p)
        info["is_encrypted"] = bool(doc.is_encrypted)
        info["needs_password"] = bool(doc.needs_pass)
        if not doc.needs_pass:
            info["openable"] = True
            info["pages"] = len(doc)
            if len(doc) > 0:
                txt = ""
                for i in range(min(3, len(doc))):
                    try:
                        txt += doc[i].get_text()
                    except Exception:
                        pass
                info["has_text"] = len(txt.strip()) >= 20
                info["lang"] = guess_lang(txt)
        doc.close()
    except Exception as e:
        info["err"] = str(e)[:200]
    out[p] = info
print(json.dumps(out))
"""
    results: dict[str, dict[str, Any]] = {}
    chunk_size = 200
    for i in range(0, len(paths), chunk_size):
        chunk = paths[i : i + chunk_size]
        proc = subprocess.run(
            [str(PYMUPDF_PYTHON), "-c", script],
            input=json.dumps(chunk),
            capture_output=True,
            text=True,
            timeout=120,
        )
        if proc.returncode == 0 and proc.stdout.strip():
            results.update(json.loads(proc.stdout))
        else:
            # Fallback one-by-one if a pathological PDF crashed PyMuPDF subprocess
            for p in chunk:
                try:
                    sub = subprocess.run(
                        [str(PYMUPDF_PYTHON), "-c", script],
                        input=json.dumps([p]),
                        capture_output=True,
                        text=True,
                        timeout=10,
                    )
                    if sub.returncode == 0 and sub.stdout.strip():
                        results.update(json.loads(sub.stdout))
                    else:
                        results[p] = {"openable": False, "pages": 0, "needs_password": False, "is_encrypted": False, "lang": "unknown", "has_text": False, "err": f"rc={sub.returncode}"}
                except Exception as ex:
                    results[p] = {"openable": False, "pages": 0, "needs_password": False, "is_encrypted": False, "lang": "unknown", "has_text": False, "err": str(ex)[:120]}
    return results


def probe_pdfinfo(path: Path) -> tuple[bool, int]:
    try:
        proc = subprocess.run(
            ["pdfinfo", str(path)],
            capture_output=True,
            text=True,
            timeout=6,
        )
        if proc.returncode != 0:
            return False, 0
        m = re.search(r"^Pages:\s+(\d+)", proc.stdout, re.M)
        pages = int(m.group(1)) if m else 0
        return pages > 0, pages
    except Exception:
        return False, 0


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--seed", type=int, default=20261219)
    ap.add_argument("--pdfjs-cap", type=int, default=520)
    ap.add_argument("--qpdf-cap", type=int, default=380)
    ap.add_argument("--verapdf-cap", type=int, default=380)
    ap.add_argument("--skip-public", action="store_true")
    args = ap.parse_args()

    ensure_repos()
    local_selected, skipped = select_local_suite_files(args.seed, args.pdfjs_cap, args.qpdf_cap, args.verapdf_cap)

    pub_selected: list[dict[str, Any]] = []
    if not args.skip_public:
        urls = discover_multilingual_public_urls()
        pub_selected = download_multilingual(urls)

    all_cands = local_selected + pub_selected

    # Reset output files dir cleanly for deterministic rebuild
    if FILES_DIR.exists():
        shutil.rmtree(FILES_DIR)
    FILES_DIR.mkdir(parents=True, exist_ok=True)

    # Deduplicate by SHA-256 and copy into flat files/ dir
    seen_sha: set[str] = set()
    dup_count = 0
    staged_items: list[dict[str, Any]] = []
    src_seq: Counter[str] = Counter()

    for c in all_cands:
        p: Path = c["path"]
        raw = p.read_bytes()
        digest = sha256_bytes(raw)
        if digest in seen_sha:
            dup_count += 1
            continue
        seen_sha.add(digest)

        src = c["source"]
        src_seq[src] += 1
        stem = sanitize_slug(Path(c["orig_name"]).stem, 32)
        doc_id = f"{src}_{src_seq[src]:04d}_{stem}"
        dest = FILES_DIR / f"{doc_id}.pdf"
        dest.write_bytes(raw)

        magic_offset = raw[:1024].find(b"%PDF-")
        starts_with_magic = raw.startswith(b"%PDF-")
        edge_tags = detect_edge_tags(c["orig_name"], src)

        staged_items.append({
            "doc_id": doc_id,
            "filename": dest.name,
            "rel_path": f"corpus/campaign/data/layer_a/files/{dest.name}",
            "source": src,
            "source_url": c["source_url"],
            "license": c["license"],
            "orig_name": c["orig_name"],
            "language_hint": c["language_hint"],
            "edge_tags": edge_tags,
            "starts_with_pdf_magic": starts_with_magic,
            "pdf_magic_offset": magic_offset,
            "size_bytes": len(raw),
            "sha256": digest,
        })

    print(f"[probe] Probing {len(staged_items)} unique PDFs with PyMuPDF + pdfinfo...", flush=True)
    all_paths = [str(FILES_DIR / it["filename"]) for it in staged_items]
    mupdf_info = probe_batch_with_pymupdf(all_paths)

    pdfinfo_results: dict[str, tuple[bool, int]] = {}
    with concurrent.futures.ThreadPoolExecutor(max_workers=12) as ex:
        futs = {p: ex.submit(probe_pdfinfo, Path(p)) for p in all_paths}
        for p, fut in futs.items():
            pdfinfo_results[p] = fut.result()

    items: list[dict[str, Any]] = []
    for it in staged_items:
        full_p = str(FILES_DIR / it["filename"])
        mi = mupdf_info.get(full_p, {})
        pi_ok, pi_pages = pdfinfo_results.get(full_p, (False, 0))
        mu_ok = bool(mi.get("openable", False))
        mu_pages = int(mi.get("pages", 0))
        needs_pw = bool(mi.get("needs_password", False))
        is_enc = bool(mi.get("is_encrypted", False))

        # Objective expected_class (never hides unspine bugs by filename guessing!)
        if it["size_bytes"] == 0 or it["pdf_magic_offset"] < 0:
            expected_class = "damaged_malformed"
        elif needs_pw:
            expected_class = "encrypted_password"
        elif not mu_ok and not pi_ok:
            expected_class = "damaged_malformed"
        elif mu_ok and mu_pages == 0 and pi_pages == 0:
            expected_class = "zero_page"
        else:
            expected_class = "valid"

        lang = it["language_hint"]
        if lang == "auto":
            lang = mi.get("lang", "unknown") or "unknown"

        it["expected_class"] = expected_class
        it["is_encrypted"] = is_enc
        it["needs_password"] = needs_pw
        it["pymupdf_openable"] = mu_ok
        it["pymupdf_pages"] = mu_pages
        it["pymupdf_has_text"] = bool(mi.get("has_text", False))
        it["pdfinfo_openable"] = pi_ok
        it["pdfinfo_pages"] = pi_pages
        it["language"] = lang
        items.append(it)

    # Summary stats
    by_source = Counter(it["source"] for it in items)
    by_class = Counter(it["expected_class"] for it in items)
    by_lang = Counter(it["language"] for it in items)
    tag_counts = Counter(t for it in items for t in it["edge_tags"])
    total_bytes = sum(it["size_bytes"] for it in items)

    manifest = {
        "schema_version": "1.0",
        "layer": "A",
        "generated_at": dt.datetime.now(dt.timezone.utc).isoformat(),
        "seed": args.seed,
        "max_file_bytes": MAX_FILE_BYTES,
        "summary": {
            "total_unique_pdfs": len(items),
            "duplicates_removed": dup_count,
            "skipped": skipped,
            "total_bytes": total_bytes,
            "by_source": dict(sorted(by_source.items())),
            "by_expected_class": dict(sorted(by_class.items())),
            "by_language": dict(sorted(by_lang.items())),
            "by_edge_tag": dict(sorted(tag_counts.items())),
            "non_zero_magic_offset": sum(1 for it in items if not it["starts_with_pdf_magic"] and it["pdf_magic_offset"] >= 0),
            "missing_pdf_magic": sum(1 for it in items if it["pdf_magic_offset"] < 0),
            "encrypted_any": sum(1 for it in items if it["is_encrypted"]),
            "scanned_or_no_text": sum(1 for it in items if it["expected_class"] == "valid" and not it["pymupdf_has_text"]),
        },
        "items": items,
    }

    MANIFEST_PATH.parent.mkdir(parents=True, exist_ok=True)
    MANIFEST_PATH.write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"[done] Wrote {MANIFEST_PATH} with {len(items)} unique PDFs ({total_bytes / (1024*1024):.1f} MiB)")
    print(json.dumps(manifest["summary"], indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
