#!/usr/bin/env python3
"""Build Layer B: 300+ real multilingual documents / 2,000+ pages with ground truth.

Sources & verified licenses (all raw PDFs & GT JSONs land under gitignored
`corpus/campaign/data/layer_b/{dev,test}/` — never committed to git):
  1. KDCA PHWR (KO, CC BY 4.0): publisher full-text HTML + multi-page PDF
     (disjoint sets for digital-native PDFs and 180-DPI skewed image-only scans).
  2. Wikisource ProofreadPage (KO/JA/ZH-Hant/ZH-Hans/EN, Public Domain):
     human-proofread/validated (quality >= 3) transcriptions paired with real
     Wikimedia Commons PDF/DjVu scans or Commons digital PDFs (grouped by book,
     never split across dev/test).
  3. OmniDocBench (ZH-Hans/EN/ZH-Hant, research-only non-commercial terms):
     human-annotated, expert-QA'd 200-DPI real page images with layout, reading
     order, text, HTML tables, headers/footers, captions, and footnotes.
  4. olmOCR-bench (EN, ODC-BY 1.0): real PDFs with unit-test assertions
     (`old_scans`, `multi_column`, `headers_footers`, `table_tests`,
     `long_tiny_text`), tagged honestly as `gt_kind="assertion_gt"`.
  5. arXiv (EN, CC BY 4.0 verified on abstract page): full 5-14p papers paired
     with author-authored LaTeX e-print source (non-circular GT).
  6. J-STAGE / Zenodo (JA/ZH-Hans/ZH-Hant, CC BY 4.0): real multi-page
     digital-native PDFs where author HTML/LaTeX is unavailable, dual-checked
     between `pdftotext` and `pypdf` and tagged honestly as
     `gt_kind="dual_extracted_clean_pdf"`.

Outputs:
  - corpus/campaign/data/layer_b/{dev,test}/<doc_id>.pdf
  - corpus/campaign/data/layer_b/{dev,test}/<doc_id>.ground_truth.json
  - corpus/campaign/layer_b_manifest.json
  - corpus/campaign/FROZEN_CAMPAIGN_B.sha256 (SHA-256 of EVERY file in test/)
"""

from __future__ import annotations

import argparse
import collections
import gzip
import hashlib
import io
import json
import math
import os
import random
import re
import shutil
import subprocess
import tarfile
import tempfile
import threading
import time
from concurrent.futures import ThreadPoolExecutor, as_completed
import unicodedata
import urllib.parse
from pathlib import Path
from typing import Any

import numpy as np
import requests
from bs4 import BeautifulSoup, Tag
from huggingface_hub import hf_hub_download
from PIL import Image
from pypdf import PdfReader, PdfWriter

try:
    import cv2

    HAS_CV2 = True
except ImportError:
    HAS_CV2 = False

ROOT = Path(__file__).resolve().parent
DATA_DIR = ROOT / "data" / "layer_b"
CACHE_DIR = DATA_DIR / "_cache"
META_DIR = DATA_DIR / "_meta"
DEV_DIR = DATA_DIR / "dev"
TEST_DIR = DATA_DIR / "test"
MANIFEST_PATH = ROOT / "layer_b_manifest.json"
FROZEN_PATH = ROOT / "FROZEN_CAMPAIGN_B.sha256"

WS_UA = "unspine-eval-corpus/1.0 (+https://github.com/lee-lou2/unspine)"
GEN_UA = "Mozilla/5.0 (compatible; unspine-eval-corpus/1.0)"
_COMMONS_LOCK = threading.Lock()
_COMMONS_LAST_TS = [0.0]


def _commons_pace(min_gap: float = 0.25) -> None:
    with _COMMONS_LOCK:
        now = time.monotonic()
        wait = (_COMMONS_LAST_TS[0] + min_gap) - now
        if wait > 0:
            time.sleep(wait)
        _COMMONS_LAST_TS[0] = time.monotonic()

# High-confidence Traditional-only vs Simplified-only character sets for ZH script split.
TRAD_CHARS = set("體學國語書為這說發開關會對經過實業無與從裡來後見長門點機時當產問頭電個們還進樣動種認義設點話實區總報應處現結變號經濟資將並讓專傳運達壓題觀類導聯條據網護廣組選醫華臺臺灣")
SIMP_CHARS = set("体学国语书为这说发开关会对经过实业无与从里来后见长门点机时当产问头电个们还进样动种认义设话实区总报应处现结变号经济资将并让专传运达压题观类导联条据网护广组选医华台台湾")
# Disjoint sets only
TRAD_ONLY = TRAD_CHARS - SIMP_CHARS
SIMP_ONLY = SIMP_CHARS - TRAD_CHARS

CRIT_TOK_RE = re.compile(
    r"(?:\d{4}-\d{2}-\d{2}|[$€£¥₩]\s?\d[\d,]*(?:\.\d+)?|\d[\d,]*(?:\.\d+)?\s?%|\d[\d,]*\.\d+|\b\d{4,}\b)"
)

LIGATURE_MAP = str.maketrans({
    "\ufb00": "ff",
    "\ufb01": "fi",
    "\ufb02": "fl",
    "\ufb03": "ffi",
    "\ufb04": "ffl",
    "\ufb05": "st",
    "\ufb06": "st",
})


def make_session(ua: str = GEN_UA) -> requests.Session:
    s = requests.Session()
    s.headers["User-Agent"] = ua
    return s


def http_get(
    session: requests.Session,
    url: str,
    *,
    timeout: int = 30,
    retries: int = 3,
    pause: float = 0.0,
    accept: str | None = None,
) -> requests.Response:
    headers = {"Accept": accept} if accept else None
    last_err: Exception | None = None
    for attempt in range(retries):
        try:
            if pause > 0:
                time.sleep(pause)
            r = session.get(url, timeout=timeout, headers=headers, allow_redirects=True)
            if r.status_code in (429, 502, 503, 504):
                wait = min(20.0, 2.0 * (attempt + 1))
                time.sleep(wait)
                last_err = RuntimeError(f"HTTP {r.status_code} for {url}")
                continue
            r.raise_for_status()
            return r
        except Exception as e:
            last_err = e
            time.sleep(min(12.0, 1.2 * (attempt + 1)))
    raise RuntimeError(f"GET failed after {retries} attempts: {url}: {last_err}")


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def clean_text(text: str) -> str:
    text = text.translate(LIGATURE_MAP)
    text = unicodedata.normalize("NFC", text)
    text = text.replace("\u00a0", " ").replace("\u200b", "").replace("\ufeff", "").replace("\u00ad", "")
    text = re.sub(r"[ \t\r\f\v]+", " ", text)
    return text.strip()


def script_stats(text: str) -> dict[str, Any]:
    hangul = kana = han = ascii_alpha = old_jamo = trad = simp = total = 0
    for ch in text:
        cp = ord(ch)
        if ch.isspace():
            continue
        total += 1
        if 0xAC00 <= cp <= 0xD7A3 or 0x3131 <= cp <= 0x318E:
            hangul += 1
        elif 0x1100 <= cp <= 0x11FF:
            old_jamo += 1
        elif 0x3040 <= cp <= 0x30FF or 0x31F0 <= cp <= 0x31FF:
            kana += 1
        elif 0x3400 <= cp <= 0x4DBF or 0x4E00 <= cp <= 0x9FFF:
            han += 1
            if ch in TRAD_ONLY:
                trad += 1
            elif ch in SIMP_ONLY:
                simp += 1
        elif ("a" <= ch <= "z") or ("A" <= ch <= "Z"):
            ascii_alpha += 1
    denom = max(1, total)
    return {
        "total": total,
        "hangul_ratio": hangul / denom,
        "kana_ratio": kana / denom,
        "han_ratio": han / denom,
        "ascii_ratio": ascii_alpha / denom,
        "old_jamo": old_jamo,
        "trad": trad,
        "simp": simp,
    }


def extract_critical_tokens(text: str, limit: int = 35) -> list[str]:
    found: list[str] = []
    seen: set[str] = set()
    for m in CRIT_TOK_RE.finditer(text):
        tok = m.group(0).strip().replace(" ", "")
        if tok and tok not in seen and len(tok) <= 32:
            seen.add(tok)
            found.append(tok)
        if len(found) >= limit:
            break
    return found


def pdf_page_count(pdf_path: Path) -> int:
    try:
        out = subprocess.check_output(["pdfinfo", str(pdf_path)], text=True, stderr=subprocess.DEVNULL, timeout=15)
        for line in out.splitlines():
            if line.startswith("Pages:"):
                return int(line.split(":", 1)[1].strip())
    except Exception:
        pass
    reader = PdfReader(str(pdf_path))
    return len(reader.pages)


def pdftotext_extract(pdf_path: Path, first_page: int | None = None, last_page: int | None = None) -> str:
    cmd = ["pdftotext"]
    if first_page is not None:
        cmd += ["-f", str(first_page)]
    if last_page is not None:
        cmd += ["-l", str(last_page)]
    cmd += [str(pdf_path), "-"]
    try:
        return subprocess.check_output(cmd, text=True, stderr=subprocess.DEVNULL, timeout=30)
    except Exception:
        return ""


def pypdf_extract(pdf_path: Path) -> list[str]:
    reader = PdfReader(str(pdf_path))
    pages = []
    for pg in reader.pages:
        try:
            pages.append(pg.extract_text() or "")
        except Exception:
            pages.append("")
    return pages


def slice_pdf(src: Path, dst: Path, pages_1idx: list[int]) -> None:
    reader = PdfReader(str(src))
    writer = PdfWriter()
    for p in pages_1idx:
        writer.add_page(reader.pages[p - 1])
    with open(dst, "wb") as f:
        writer.write(f)


def images_to_pdf(images: list[Image.Image], dst: Path, dpi: float = 180.0, max_dim: int = 1800) -> None:
    processed: list[Image.Image] = []
    for im in images:
        rgb = im.convert("RGB")
        w, h = rgb.size
        if max(w, h) > max_dim:
            scale = max_dim / max(w, h)
            rgb = rgb.resize((max(1, int(w * scale)), max(1, int(h * scale))), Image.Resampling.LANCZOS)
        processed.append(rgb)
    dst.parent.mkdir(parents=True, exist_ok=True)
    processed[0].save(
        dst,
        "PDF",
        resolution=dpi,
        save_all=True,
        append_images=processed[1:],
    )


def rasterize_pdf_to_scan(src: Path, dst: Path, *, dpi: int = 170, skew_deg: float = 1.0, seed: int = 42, max_dim: int = 1650) -> None:
    with tempfile.TemporaryDirectory() as tmp:
        prefix = os.path.join(tmp, "p")
        subprocess.check_call(["pdftoppm", "-png", "-r", str(dpi), str(src), prefix], timeout=90)
        pngs = sorted(Path(tmp).glob("p-*.png"))
        if not pngs:
            raise RuntimeError(f"pdftoppm produced no pages for {src}")
        rng = np.random.default_rng(seed)
        pil_pages: list[Image.Image] = []
        for png in pngs:
            im = Image.open(png).convert("RGB")
            w, h = im.size
            if max(w, h) > max_dim:
                scale = max_dim / max(w, h)
                im = im.resize((max(1, int(w * scale)), max(1, int(h * scale))), Image.Resampling.LANCZOS)
            arr = np.asarray(im, dtype=np.float32)
            tint = np.array([247, 245, 241], dtype=np.float32)
            blended = np.clip(arr * 0.95 + tint * 0.05, 0, 255)
            noise = rng.normal(0.0, 2.0, size=blended.shape).astype(np.float32)
            noisy = np.clip(blended + noise, 0, 255).astype(np.uint8)
            if HAS_CV2 and abs(skew_deg) > 0.01:
                nh, nw = noisy.shape[:2]
                mat = cv2.getRotationMatrix2D((nw / 2.0, nh / 2.0), skew_deg, 0.985)
                noisy = cv2.warpAffine(noisy, mat, (nw, nh), borderValue=(245, 244, 240))
            pil_pages.append(Image.fromarray(noisy))
        pil_pages[0].save(
            dst,
            "PDF",
            resolution=float(dpi),
            save_all=True,
            append_images=pil_pages[1:],
        )


def make_gt_doc(
    *,
    doc_id: str,
    lang: str,
    pages: int,
    blocks: list[dict[str, Any]],
    noise_items: list[dict[str, Any]] | None = None,
    tables: list[dict[str, Any]] | None = None,
    figures: list[dict[str, Any]] | None = None,
    footnotes: list[dict[str, Any]] | None = None,
    ruby_pairs: list[dict[str, str]] | None = None,
    assertions: list[dict[str, Any]] | None = None,
    critical_tokens: list[str] | None = None,
) -> dict[str, Any]:
    clean_blocks: list[dict[str, Any]] = []
    for i, b in enumerate(blocks):
        txt = clean_text(str(b.get("text", "")))
        if not txt:
            continue
        item: dict[str, Any] = {
            "id": str(b.get("id") or f"b{i + 1}"),
            "kind": b.get("kind", "paragraph"),
            "text": txt,
        }
        if b.get("level") is not None:
            item["level"] = int(b["level"])
        if b.get("page") is not None:
            item["page"] = int(b["page"])
        if b.get("col") is not None:
            item["col"] = int(b["col"])
        clean_blocks.append(item)
    tables = tables or []
    figures = figures or []
    body_text = "\n".join(b["text"] for b in clean_blocks if b["kind"] != "footnote")
    crits = critical_tokens if critical_tokens is not None else extract_critical_tokens(body_text)
    return {
        "doc_id": doc_id,
        "lang": lang,
        "split": "dev",  # overwritten during stratified split
        "pages": int(pages),
        "has_tables": len(tables) > 0,
        "has_figures": len(figures) > 0,
        "noise_items": noise_items or [],
        "blocks": clean_blocks,
        "reading_order": [b["id"] for b in clean_blocks],
        "critical_tokens": crits,
        "tables": tables,
        "figures": figures,
        "footnotes": footnotes or [],
        "ruby_pairs": ruby_pairs or [],
        "assertions": assertions or [],
    }


def sanitize_table_html(tbl: Tag) -> str | None:
    rows_out: list[str] = []
    max_cols = 0
    for tr in tbl.find_all("tr"):
        cells = tr.find_all(["th", "td"], recursive=False)
        if not cells:
            continue
        max_cols = max(max_cols, len(cells))
        parts = []
        for c in cells:
            tag = "th" if c.name == "th" else "td"
            attrs = ""
            for attr in ("colspan", "rowspan"):
                val = c.get(attr)
                if val and str(val).isdigit() and int(val) > 1:
                    attrs += f' {attr}="{int(val)}"'
            txt = clean_text(c.get_text(" ", strip=True))
            txt = txt.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
            parts.append(f"<{tag}{attrs}>{txt}</{tag}>")
        rows_out.append("<tr>" + "".join(parts) + "</tr>")
    if len(rows_out) < 2 or max_cols < 2:
        return None
    return "<table>" + "".join(rows_out) + "</table>"


def save_candidate(
    records: list[dict[str, Any]],
    *,
    doc_id: str,
    lang: str,
    source: str,
    source_url: str,
    license_id: str,
    mode: str,
    gt_kind: str,
    book_group: str,
    pdf_path: Path,
    gt_doc: dict[str, Any],
    notes: str = "",
) -> None:
    records.append({
        "doc_id": doc_id,
        "lang": lang,
        "source": source,
        "source_url": source_url,
        "license": license_id,
        "mode": mode,
        "gt_kind": gt_kind,
        "book_group": book_group,
        "staging_pdf": str(pdf_path),
        "gt_doc": gt_doc,
        "pages": gt_doc["pages"],
        "n_blocks": len(gt_doc["blocks"]),
        "n_tables": len(gt_doc["tables"]),
        "n_figures": len(gt_doc["figures"]),
        "n_assertions": len(gt_doc["assertions"]),
        "notes": notes,
    })


# ---------------------------------------------------------------------------
# 1. KDCA PHWR (KO, CC BY 4.0) — Publisher full-text HTML + multi-page PDF
# ---------------------------------------------------------------------------

def parse_phwr_html(html: str, doc_id: str, pages: int) -> tuple[dict[str, Any] | None, str | None]:
    soup = BeautifulSoup(html, "lxml")
    if "creativecommons.org/licenses/by" not in html:
        return None, None
    doi_m = re.search(r"10\.56786/PHWR\.[0-9A-Za-z.]+", html)
    if not doi_m:
        return None, None
    doi = doi_m.group(0)

    blocks: list[dict[str, Any]] = []
    tables: list[dict[str, Any]] = []
    figures: list[dict[str, Any]] = []
    noise_items: list[dict[str, Any]] = []

    sec01 = soup.select_one(".origin_section01")
    if sec01:
        hdr = clean_text(sec01.get_text(" ", strip=True))
        if hdr:
            noise_items.append({"kind": "header", "text": hdr[:80], "count": max(1, pages - 1)})

    title_el = soup.select_one(".origin_section02 h2")
    if title_el:
        blocks.append({"id": f"b{len(blocks)+1}", "kind": "heading", "level": 1, "text": title_el.get_text(" ", strip=True)})

    for sec in soup.select(".origin_section03"):
        tit_h3 = sec.select_one(".section03_tit h3")
        sec_title = clean_text(tit_h3.get_text(" ", strip=True)) if tit_h3 else ""
        # Skip duplicate chrome nav dropdowns inside section03_tit
        if sec_title and sec_title not in ("Declarations",):
            blocks.append({"id": f"b{len(blocks)+1}", "kind": "heading", "level": 2, "text": sec_title})
        if sec_title == "Declarations":
            continue
        body = sec.select_one(".go_section")
        if not body:
            continue
        for el in body.find_all(["h3", "h4", "p", "li", "table", "figcaption"]):
            if el.find_parent("table") and el.name != "table":
                continue
            if el.name == "table":
                html_tbl = sanitize_table_html(el)
                if html_tbl:
                    tables.append({"id": f"t{len(tables)+1}", "html": html_tbl, "cross_page": False})
                continue
            txt = clean_text(el.get_text(" ", strip=True))
            if not txt:
                continue
            # Drop correspondence/PII footer lines (Tel / E-mail)
            if any(k in txt for k in ("Corresponding author:", "E-mail:", "Tel: +82")):
                continue
            if el.name in ("h3", "h4"):
                lvl = 2 if el.name == "h3" else 3
                blocks.append({"id": f"b{len(blocks)+1}", "kind": "heading", "level": lvl, "text": txt})
            elif el.name == "li":
                blocks.append({"id": f"b{len(blocks)+1}", "kind": "list_item", "text": txt})
            elif el.name == "figcaption" or re.match(r"^(그림|Figure|표|Table)\s*\d+", txt):
                blocks.append({"id": f"b{len(blocks)+1}", "kind": "caption", "text": txt})
                if re.match(r"^(그림|Figure)\s*\d+", txt):
                    figures.append({"id": f"f{len(figures)+1}", "source_kind": "raster", "caption": txt})
            else:
                if len(txt) >= 8:
                    blocks.append({"id": f"b{len(blocks)+1}", "kind": "paragraph", "text": txt})

    body_text = " ".join(b["text"] for b in blocks)
    st = script_stats(body_text)
    if len(body_text) < 400 or st["hangul_ratio"] < 0.30:
        return None, doi

    gt = make_gt_doc(
        doc_id=doc_id,
        lang="ko",
        pages=pages,
        blocks=blocks,
        noise_items=noise_items,
        tables=tables,
        figures=figures,
    )
    return gt, doi


def collect_phwr(target_digital: int = 22, target_scan: int = 12) -> list[dict[str, Any]]:
    print(f"[PHWR] Target: {target_digital} digital + {target_scan} scan KO docs")
    s = make_session("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36")
    cache = CACHE_DIR / "phwr"
    cache.mkdir(parents=True, exist_ok=True)

    uids: list[str] = []
    seen_uids: set[str] = set()
    for url in [
        "https://www.phwr.org/journal/archives.html",
        "https://www.phwr.org/journal/archives.html?year=2025",
        "https://www.phwr.org/journal/archives.html?year=2024",
    ]:
        try:
            r = http_get(s, url, timeout=20, pause=0.4)
            for u in re.findall(r"view\.html\?pn=vol&amp;uid=(\d+)|view\.html\?pn=vol&uid=(\d+)", r.text):
                uid = u[0] or u[1]
                if uid and uid not in seen_uids:
                    seen_uids.add(uid)
                    uids.append(uid)
        except Exception as e:
            print(f"  [PHWR] archive fetch err {url}: {e}")

    print(f"  [PHWR] Found {len(uids)} candidate article UIDs")
    random.Random(20261219).shuffle(uids)
    out: list[dict[str, Any]] = []
    n_dig = n_scan = 0
    for uid in uids:
        if n_dig >= target_digital and n_scan >= target_scan:
            break
        want_mode = "digital" if n_dig < target_digital else "scan"
        html_cache = cache / f"{uid}.html"
        pdf_cache = cache / f"{uid}.pdf"
        try:
            if html_cache.is_file():
                html = html_cache.read_text(encoding="utf-8", errors="replace")
            else:
                r = http_get(s, f"https://www.phwr.org/journal/view.html?pn=vol&uid={uid}&vmd=Full", timeout=20, pause=0.35)
                html = r.text
                html_cache.write_text(html, encoding="utf-8")

            gt_probe, doi = parse_phwr_html(html, f"phwr_ko_{want_mode}_{uid}", 1)
            if not gt_probe or not doi:
                continue

            if not pdf_cache.is_file():
                pdf_url = f"https://www.phwr.org/journal/download_pdf.php?doi={urllib.parse.quote(doi)}"
                r_pdf = http_get(s, pdf_url, timeout=30, pause=0.35)
                if r_pdf.content[:5] != b"%PDF-":
                    continue
                pdf_cache.write_bytes(r_pdf.content)

            pages = pdf_page_count(pdf_cache)
            if not (2 <= pages <= 16):
                continue

            doc_id = f"phwr_ko_{want_mode}_{uid}"
            gt_doc, _ = parse_phwr_html(html, doc_id, pages)
            if not gt_doc:
                continue

            if want_mode == "scan":
                skew = 0.85 + (int(uid) % 7) * 0.08
                scan_pdf = cache / f"{uid}_scan.pdf"
                if not scan_pdf.is_file():
                    rasterize_pdf_to_scan(pdf_cache, scan_pdf, dpi=165, skew_deg=skew, seed=int(uid))
                if len(pdftotext_extract(scan_pdf).strip()) > 0:
                    continue
                final_pdf = scan_pdf
                n_scan += 1
                notes = f"Real KDCA PHWR layout rasterized at 165 DPI, {skew:.2f} deg skew, 0 embedded chars; GT from publisher HTML."
            else:
                if len(pdftotext_extract(pdf_cache).strip()) < 200:
                    continue
                final_pdf = pdf_cache
                n_dig += 1
                notes = "Real digital-native KDCA PHWR PDF; GT from publisher HTML."

            save_candidate(
                out,
                doc_id=doc_id,
                lang="ko",
                source="kdca_phwr",
                source_url=f"https://www.phwr.org/journal/view.html?doi={doi}",
                license_id="CC-BY-4.0",
                mode=want_mode,
                gt_kind="publisher_html",
                book_group=f"phwr_{uid}",
                pdf_path=final_pdf,
                gt_doc=gt_doc,
                notes=notes,
            )
            if (n_dig + n_scan) % 10 == 0 or (n_dig >= target_digital and n_scan >= target_scan):
                print(f"  [PHWR] progress: digital={n_dig}/{target_digital}, scan={n_scan}/{target_scan}")
        except Exception as e:
            print(f"  [PHWR] skip uid={uid}: {e}")
    return out


# ---------------------------------------------------------------------------
# 2. Wikisource ProofreadPage (KO/JA/ZH-Hant/ZH-Hans/EN, Public Domain)
# ---------------------------------------------------------------------------

def ws_api_get(s: requests.Session, lang: str, params: dict[str, Any]) -> dict[str, Any]:
    params = {**params, "format": "json"}
    url = f"https://{lang}.wikisource.org/w/api.php?" + urllib.parse.urlencode(params)
    r = http_get(s, url, timeout=25, pause=0.12)
    return r.json()


def commons_imageinfo(s: requests.Session, filename: str) -> dict[str, Any] | None:
    _commons_pace(0.25)
    url = "https://commons.wikimedia.org/w/api.php?" + urllib.parse.urlencode({
        "action": "query",
        "titles": f"File:{filename}",
        "prop": "imageinfo",
        "iiprop": "url|size|mime",
        "format": "json",
    })
    d = http_get(s, url, timeout=20, pause=0.05).json()
    pages = d.get("query", {}).get("pages", {})
    for p in pages.values():
        ii = p.get("imageinfo")
        if ii:
            return ii[0]
    return None


def commons_page_thumb(s: requests.Session, filename: str, page_num: int, width: int = 1200) -> str | None:
    _commons_pace(0.25)
    url = "https://commons.wikimedia.org/w/api.php?" + urllib.parse.urlencode({
        "action": "query",
        "titles": f"File:{filename}",
        "prop": "imageinfo",
        "iiprop": "url",
        "iiurlwidth": str(width),
        "iiurlparam": f"page{page_num}-{width}px",
        "format": "json",
    })
    d = http_get(s, url, timeout=20, pause=0.05).json()
    for p in d.get("query", {}).get("pages", {}).values():
        ii = p.get("imageinfo")
        if ii and ii[0].get("thumburl"):
            return ii[0]["thumburl"]
    return None


def parse_wikisource_page_html(s: requests.Session, lang: str, title: str, cache_dir: Path) -> tuple[list[dict[str, Any]], list[dict[str, Any]], list[dict[str, str]], list[dict[str, Any]]]:
    key = sha256_bytes(title.encode("utf-8"))[:20]
    cfile = cache_dir / f"{lang}_{key}.json"
    if cfile.is_file():
        html = json.loads(cfile.read_text(encoding="utf-8")).get("html", "")
    else:
        d = ws_api_get(s, lang, {
            "action": "parse",
            "page": title,
            "prop": "text",
            "disableeditsection": "1",
            "disabletoc": "1",
        })
        html = d.get("parse", {}).get("text", {}).get("*", "")
        cfile.write_text(json.dumps({"title": title, "html": html}, ensure_ascii=False), encoding="utf-8")

    soup = BeautifulSoup(html, "lxml")
    # Remove proofread chrome, navigation, edit links, noexport blocks
    for sel in [
        ".ws-noexport", ".mw-editsection", ".pagetemplate", ".prp-page-qualityheader",
        ".prp-page-image", "table.headertemplate", "div.noprint", "style", "script",
        "span.pagenum", "span.mw-headline-number",
    ]:
        for node in soup.select(sel):
            node.decompose()

    body = soup.select_one(".prp-pages-output") or soup.select_one(".mw-parser-output") or soup
    ruby_pairs: list[dict[str, str]] = []
    for rb in body.find_all("ruby"):
        rts = rb.find_all("rt")
        rt_txt = clean_text("".join(r.get_text() for r in rts))
        for r in rb.find_all(["rt", "rp"]):
            r.decompose()
        base_txt = clean_text(rb.get_text())
        if base_txt and rt_txt:
            ruby_pairs.append({"base": base_txt, "rt": rt_txt})
        rb.replace_with(base_txt)

    # Extract footnotes
    footnotes: list[dict[str, Any]] = []
    for ol in body.select("ol.references"):
        for li in ol.find_all("li"):
            ft = clean_text(li.get_text(" ", strip=True))
            ft = re.sub(r"^↑\s*", "", ft)
            if ft:
                footnotes.append({"id": f"fn{len(footnotes)+1}", "text": ft})
        ol.decompose()
    for sup in body.select("sup.reference"):
        sup.decompose()

    blocks: list[dict[str, Any]] = []
    tables: list[dict[str, Any]] = []

    for el in body.find_all(["h1", "h2", "h3", "h4", "p", "li", "blockquote", "table"]):
        if el.find_parent("table") and el.name != "table":
            continue
        if el.find_parent("blockquote") and el.name == "p":
            continue
        if el.name == "table":
            if "ws-summary" in " ".join(el.get("class", [])) or el.get("id") == "headerContainer":
                continue
            tbl_html = sanitize_table_html(el)
            if tbl_html:
                tables.append({"id": f"t{len(tables)+1}", "html": tbl_html, "cross_page": False})
            continue
        txt = clean_text(el.get_text(" ", strip=True))
        if not txt or len(txt) < 2:
            continue
        if el.name in ("h1", "h2", "h3", "h4"):
            lvl = int(el.name[1])
            blocks.append({"kind": "heading", "level": min(4, lvl), "text": txt})
        elif el.name == "blockquote":
            blocks.append({"kind": "blockquote", "text": txt})
        elif el.name == "li":
            blocks.append({"kind": "list_item", "text": txt})
        else:
            blocks.append({"kind": "paragraph", "text": txt})

    if not blocks:
        # Some poem/short proofread pages use plain text inside div without <p>
        raw = clean_text(body.get_text("\n", strip=True))
        for line in raw.splitlines():
            ln = clean_text(line)
            if len(ln) >= 3:
                blocks.append({"kind": "paragraph", "text": ln})

    return blocks, tables, ruby_pairs, footnotes


def list_ws_books(s: requests.Session, ws_lang: str, categories: list[str], ns: str, max_pages_per_cat: int = 2500) -> dict[str, list[tuple[int, str]]]:
    books: dict[str, dict[int, str]] = {}
    for cat in categories:
        cmcont = ""
        scanned = 0
        while scanned < max_pages_per_cat:
            params: dict[str, Any] = {
                "action": "query",
                "list": "categorymembers",
                "cmtitle": cat,
                "cmlimit": "500",
                "cmnamespace": ns,
            }
            if cmcont:
                params["cmcontinue"] = cmcont
            try:
                d = ws_api_get(s, ws_lang, params)
            except Exception as e:
                print(f"  [WS:{ws_lang}] cat list err {cat}: {e}")
                break
            cms = d.get("query", {}).get("categorymembers", [])
            if not cms:
                break
            for c in cms:
                title = c["title"]
                if "/" not in title or ":" not in title:
                    continue
                base_with_ns, pg_str = title.rsplit("/", 1)
                if not pg_str.isdigit():
                    continue
                pg_num = int(pg_str)
                filename = base_with_ns.split(":", 1)[1]
                if not filename.lower().endswith((".pdf", ".djvu")):
                    continue
                books.setdefault(filename, {})[pg_num] = title
            scanned += len(cms)
            cmcont = d.get("continue", {}).get("cmcontinue", "")
            if not cmcont:
                break
    return {k: sorted(v.items()) for k, v in books.items() if len(v) >= 4}


def find_consecutive_runs(page_items: list[tuple[int, str]], min_len: int = 5, max_len: int = 9) -> list[list[tuple[int, str]]]:
    runs: list[list[tuple[int, str]]] = []
    cur: list[tuple[int, str]] = []
    for item in page_items:
        if cur and item[0] == cur[-1][0] + 1:
            cur.append(item)
        else:
            if len(cur) >= min_len:
                runs.append(cur)
            cur = [item]
        if len(cur) >= max_len:
            runs.append(cur)
            cur = []
    if len(cur) >= min_len:
        runs.append(cur)
    return runs


def collect_wikisource_lang(
    *,
    ws_lang: str,
    target_lang: str,
    categories: list[str],
    ns: str,
    target_docs: int,
    max_docs_per_book: int = 2,
    min_chunk_pages: int = 5,
    max_chunk_pages: int = 9,
    zh_script: str | None = None,
    max_scan_cat: int = 3000,
) -> list[dict[str, Any]]:
    print(f"[WS:{target_lang}] Listing proofread books from {ws_lang}.wikisource.org (target {target_docs} docs)")
    s = make_session(WS_UA)
    cache = CACHE_DIR / "wikisource" / target_lang
    img_cache = CACHE_DIR / "wikisource_imgs"
    pdf_cache = CACHE_DIR / "wikisource_pdfs"
    cache.mkdir(parents=True, exist_ok=True)
    img_cache.mkdir(parents=True, exist_ok=True)
    pdf_cache.mkdir(parents=True, exist_ok=True)

    books = list_ws_books(s, ws_lang, categories, ns, max_pages_per_cat=max_scan_cat)
    print(f"  [WS:{target_lang}] Discovered {len(books)} multi-page books (>=4 proofread pages)")
    # Prefer PDFs + diverse books
    book_list = list(books.items())
    random.Random(f"ws_{target_lang}_2026").shuffle(book_list)
    book_list.sort(key=lambda kv: (0 if kv[0].lower().endswith(".pdf") else 1))

    out: list[dict[str, Any]] = []
    for filename, page_items in book_list:
        if len(out) >= target_docs:
            break
        # Skip overly noisy/excluded genres if needed
        runs = find_consecutive_runs(page_items, min_len=min_chunk_pages, max_len=max_chunk_pages)
        if not runs:
            continue
        # Sample runs spread through book, skip cover page 1 if enough runs
        chosen_runs = [r for r in runs if r[0][0] >= 2] or runs
        if len(chosen_runs) > max_docs_per_book:
            step = max(1, len(chosen_runs) // max_docs_per_book)
            chosen_runs = chosen_runs[::step][:max_docs_per_book]

        # Pre-check 1 sample page's script ratio BEFORE downloading large Commons PDFs!
        try:
            probe_title = chosen_runs[0][min(1, len(chosen_runs[0]) - 1)][1]
            p_blks, _, _, _ = parse_wikisource_page_html(s, ws_lang, probe_title, cache)
            p_txt = " ".join(b["text"] for b in p_blks)
            if len(p_txt) >= 80:
                pst = script_stats(p_txt)
                if target_lang == "ko" and (pst["hangul_ratio"] < 0.15 or pst["old_jamo"] > 5):
                    continue
                if target_lang == "ja" and pst["kana_ratio"] < 0.10:
                    continue
                if target_lang == "en" and pst["ascii_ratio"] < 0.45:
                    continue
                if target_lang == "zh_hant" and (pst["han_ratio"] < 0.35 or pst["trad"] < pst["simp"]):
                    continue
                if target_lang == "zh_hans" and (pst["han_ratio"] < 0.35 or pst["simp"] < pst["trad"]):
                    continue
        except Exception:
            pass

        # Check Commons file metadata
        try:
            ii = commons_imageinfo(s, filename)
        except Exception as e:
            print(f"  [WS:{target_lang}] commons info err {filename[:40]}: {e}")
            continue
        if not ii:
            continue
        mime = ii.get("mime", "")
        file_url = ii.get("url", "")
        file_size = int(ii.get("size", 0) or 0)
        is_pdf = mime == "application/pdf" and file_url and file_size <= 25 * 1024 * 1024

        # Download PDF once if reasonably small so we can check digital vs scan directly
        local_src_pdf: Path | None = None
        is_digital_pdf = False
        if is_pdf:
            fkey = sha256_bytes(filename.encode("utf-8"))[:16]
            cand_pdf = pdf_cache / f"{fkey}.pdf"
            try:
                if not cand_pdf.is_file():
                    r = http_get(s, file_url, timeout=45, pause=0.2)
                    if r.content[:5] == b"%PDF-":
                        cand_pdf.write_bytes(r.content)
                if cand_pdf.is_file():
                    local_src_pdf = cand_pdf
                    sample_p = chosen_runs[0][min(1, len(chosen_runs[0]) - 1)][0]
                    sample_txt = pdftotext_extract(cand_pdf, first_page=sample_p, last_page=sample_p)
                    is_digital_pdf = len(sample_txt.strip()) >= 150
            except Exception as e:
                print(f"  [WS:{target_lang}] pdf dl err {filename[:40]}: {e}")
                local_src_pdf = None

        book_hash = sha256_bytes(filename.encode("utf-8"))[:10]
        book_added = 0
        for r_idx, run in enumerate(chosen_runs):
            if len(out) >= target_docs:
                break
            all_blocks: list[dict[str, Any]] = []
            all_tables: list[dict[str, Any]] = []
            all_ruby: list[dict[str, str]] = []
            all_fn: list[dict[str, Any]] = []
            valid_pages: list[tuple[int, str]] = []

            try:
                for local_p, (orig_p, ptitle) in enumerate(run, start=1):
                    blks, tbls, rbs, fns = parse_wikisource_page_html(s, ws_lang, ptitle, cache)
                    page_txt = " ".join(b["text"] for b in blks)
                    if len(page_txt) < 40:
                        continue
                    for b in blks:
                        b2 = dict(b)
                        b2["page"] = local_p
                        b2["col"] = 0
                        all_blocks.append(b2)
                    all_tables.extend(tbls)
                    all_ruby.extend(rbs)
                    all_fn.extend(fns)
                    valid_pages.append((orig_p, ptitle))
            except Exception as e:
                print(f"  [WS:{target_lang}] parse err {filename[:35]}: {e}")
                continue

            if len(valid_pages) < max(3, min_chunk_pages - 2):
                continue

            joined = " ".join(b["text"] for b in all_blocks)
            st = script_stats(joined)
            if len(joined) < 300:
                continue
            # Script integrity check
            if target_lang == "ko":
                if st["hangul_ratio"] < 0.20 or st["old_jamo"] > 5:
                    continue
            elif target_lang == "ja":
                if st["kana_ratio"] < 0.14:
                    continue
            elif target_lang == "en":
                if st["ascii_ratio"] < 0.55:
                    continue
            elif target_lang == "zh_hant":
                if st["han_ratio"] < 0.45 or st["trad"] <= st["simp"]:
                    continue
            elif target_lang == "zh_hans":
                if st["han_ratio"] < 0.45 or st["simp"] <= st["trad"]:
                    continue

            p_start, p_end = valid_pages[0][0], valid_pages[-1][0]
            doc_id = f"ws_{target_lang}_{book_hash}_p{p_start}_{p_end}"
            out_pdf = cache / f"{doc_id}.pdf"
            mode = "digital" if is_digital_pdf else "scan"

            try:
                if local_src_pdf is not None:
                    # Slice real PDF directly (digital or original scan PDF!)
                    n_total = pdf_page_count(local_src_pdf)
                    idxs = [p for p, _ in valid_pages if 1 <= p <= n_total]
                    if len(idxs) != len(valid_pages):
                        continue
                    if not out_pdf.is_file():
                        slice_pdf(local_src_pdf, out_pdf, idxs)
                    actual_txt = pdftotext_extract(out_pdf).strip()
                    mode = "digital" if len(actual_txt) >= 150 * len(valid_pages) else "scan"
                else:
                    # Fetch individual page scan thumbnails from Wikimedia Commons
                    if not out_pdf.is_file():
                        pil_imgs: list[Image.Image] = []
                        for orig_p, _ in valid_pages:
                            img_key = sha256_bytes(f"{filename}#{orig_p}".encode("utf-8"))[:20]
                            im_file = img_cache / f"{img_key}.jpg"
                            if not im_file.is_file():
                                turl = commons_page_thumb(s, filename, orig_p, width=1100)
                                if not turl:
                                    raise RuntimeError(f"no thumburl for {filename} p{orig_p}")
                                _commons_pace(0.35)
                                ir = http_get(s, turl, timeout=30, pause=0.05)
                                im = Image.open(io.BytesIO(ir.content)).convert("RGB")
                                im.save(im_file, "JPEG", quality=88)
                            pil_imgs.append(Image.open(im_file).convert("RGB"))
                        images_to_pdf(pil_imgs, out_pdf, dpi=160.0, max_dim=1650)
                    mode = "scan"
            except Exception as e:
                print(f"  [WS:{target_lang}] pdf build err {doc_id}: {e}")
                continue

            # Renumber IDs cleanly
            for i, b in enumerate(all_blocks):
                b["id"] = f"b{i+1}"
            for i, t in enumerate(all_tables):
                t["id"] = f"t{i+1}"
            for i, fn in enumerate(all_fn):
                fn["id"] = f"fn{i+1}"

            gt_doc = make_gt_doc(
                doc_id=doc_id,
                lang=target_lang,
                pages=len(valid_pages),
                blocks=all_blocks,
                tables=all_tables,
                footnotes=all_fn,
                ruby_pairs=all_ruby,
            )
            src_url = f"https://{ws_lang}.wikisource.org/wiki/" + urllib.parse.quote(valid_pages[0][1])
            save_candidate(
                out,
                doc_id=doc_id,
                lang=target_lang,
                source=f"wikisource_{ws_lang}",
                source_url=src_url,
                license_id="Public-Domain",
                mode=mode,
                gt_kind="wikisource_proofread",
                book_group=f"ws_{ws_lang}_{book_hash}",
                pdf_path=out_pdf,
                gt_doc=gt_doc,
                notes=f"Wikisource ProofreadPage (q>=3) chunk from {filename} pp.{p_start}-{p_end} ({mode}).",
            )
            book_added += 1
            if len(out) % 5 == 0 or len(out) == target_docs:
                print(f"  [WS:{target_lang}] progress: {len(out)}/{target_docs} (last: {filename[:30]} {len(valid_pages)}p {mode})")
    print(f"  [WS:{target_lang}] finished with {len(out)} docs")
    return out


# ---------------------------------------------------------------------------
# 3. OmniDocBench (ZH-Hans / EN / ZH-Hant, research-only non-commercial)
# ---------------------------------------------------------------------------

def collect_omnidocbench(targets: dict[str, int]) -> list[dict[str, Any]]:
    print(f"[OmniDocBench] Targets: {targets}")
    odb_json = META_DIR / "omnidocbench" / "OmniDocBench.json"
    if not odb_json.is_file():
        odb_json_path = hf_hub_download(
            "opendatalab/OmniDocBench",
            "OmniDocBench.json",
            repo_type="dataset",
            local_dir=str(META_DIR / "omnidocbench"),
        )
        odb_json = Path(odb_json_path)

    data = json.loads(odb_json.read_text(encoding="utf-8"))
    img_cache = CACHE_DIR / "omnidocbench_imgs"
    pdf_cache = CACHE_DIR / "omnidocbench_pdfs"
    img_cache.mkdir(parents=True, exist_ok=True)
    pdf_cache.mkdir(parents=True, exist_ok=True)

    lang_map = {
        "simplified_chinese": "zh_hans",
        "english": "en",
        "traditional_chinese": "zh_hant",
    }
    by_lang: dict[str, list[dict[str, Any]]] = collections.defaultdict(list)
    for item in data:
        pa = item.get("page_info", {}).get("page_attribute", {})
        tl = lang_map.get(pa.get("language"))
        if tl and tl in targets:
            # Skip unannotated / empty pages
            dets = [d for d in item.get("layout_dets", []) if not d.get("ignore")]
            if len(dets) >= 2:
                by_lang[tl].append(item)

    s = make_session(GEN_UA)
    out: list[dict[str, Any]] = []
    for tl, want in targets.items():
        pool = by_lang[tl]
        # Stratify by (data_source, layout), preferring entries with tables/headers/text
        buckets: dict[tuple[str, str], list[dict[str, Any]]] = collections.defaultdict(list)
        for item in pool:
            pa = item["page_info"]["page_attribute"]
            key = (str(pa.get("data_source", "other")), str(pa.get("layout", "other")))
            buckets[key].append(item)
        for key in buckets:
            buckets[key].sort(
                key=lambda it: (
                    -sum(1 for d in it.get("layout_dets", []) if d.get("category_type") == "table" and d.get("html")),
                    -sum(1 for d in it.get("layout_dets", []) if d.get("category_type") in ("header", "footer", "page_number")),
                    -len(it.get("layout_dets", [])),
                )
            )
        selected: list[dict[str, Any]] = []
        bucket_keys = sorted(buckets.keys())
        round_idx = 0
        while len(selected) < want:
            progressed = False
            for k in bucket_keys:
                if round_idx < len(buckets[k]):
                    selected.append(buckets[k][round_idx])
                    progressed = True
                    if len(selected) >= want:
                        break
            if not progressed:
                break
            round_idx += 1

        added = 0
        for item in selected:
            pi = item["page_info"]
            pa = pi.get("page_attribute", {})
            img_name = pi["image_path"]
            stem = sha256_bytes(img_name.encode("utf-8"))[:12]
            ds_slug = re.sub(r"[^a-z0-9]+", "_", str(pa.get("data_source", "doc")).lower()).strip("_")[:14]
            doc_id = f"odb_{tl}_{ds_slug}_{stem}"

            # Parse layout_dets in reading order
            dets = [d for d in item.get("layout_dets", []) if not d.get("ignore")]
            def sort_key(d: dict[str, Any]) -> tuple[int, float, float]:
                ord_v = d.get("order")
                poly = d.get("poly") or [0, 0]
                y = float(poly[1]) if len(poly) >= 2 else 0.0
                x = float(poly[0]) if len(poly) >= 1 else 0.0
                if isinstance(ord_v, (int, float)) and ord_v >= 0:
                    return (0, float(ord_v), y)
                return (1, y, x)
            dets.sort(key=sort_key)

            blocks: list[dict[str, Any]] = []
            noise_items: list[dict[str, Any]] = []
            tables: list[dict[str, Any]] = []
            figures: list[dict[str, Any]] = []
            footnotes: list[dict[str, Any]] = []
            pending_fig_caps: list[str] = []

            for d in dets:
                cat = str(d.get("category_type", ""))
                txt = clean_text(str(d.get("text") or ""))
                latex = clean_text(str(d.get("latex") or ""))
                html_tbl = str(d.get("html") or "").strip()

                if cat in ("header", "footer", "page_number"):
                    if txt:
                        kind_map = {"header": "header", "footer": "footer", "page_number": "pagenum"}
                        noise_items.append({"kind": kind_map[cat], "text": txt, "count": 1})
                    continue
                if cat.endswith("_mask") or cat in ("abandon", "unknown_mask"):
                    continue
                if cat == "table":
                    if html_tbl:
                        if "<table" not in html_tbl.lower():
                            html_tbl = f"<table>{html_tbl}</table>"
                        tables.append({"id": f"t{len(tables)+1}", "html": html_tbl, "cross_page": False})
                    continue
                if cat == "figure":
                    figures.append({"id": f"f{len(figures)+1}", "source_kind": "raster", "caption": None})
                    continue
                if cat == "figure_caption":
                    if txt:
                        blocks.append({"kind": "caption", "text": txt, "page": 1, "col": 0})
                        pending_fig_caps.append(txt)
                    continue
                if cat in ("table_caption", "equation_caption"):
                    if txt:
                        blocks.append({"kind": "caption", "text": txt, "page": 1, "col": 0})
                    continue
                if cat in ("page_footnote", "table_footnote", "figure_footnote"):
                    if txt:
                        footnotes.append({"id": f"fn{len(footnotes)+1}", "text": txt})
                    continue
                if cat == "title":
                    if txt:
                        lvl = 1 if not any(b["kind"] == "heading" for b in blocks) else 2
                        blocks.append({"kind": "heading", "level": lvl, "text": txt, "page": 1, "col": 0})
                    continue
                if cat in ("equation_isolated", "equation_semantic"):
                    val = latex or txt
                    if val:
                        blocks.append({"kind": "math", "text": val, "page": 1, "col": 0})
                    continue
                if cat == "code_txt":
                    if txt:
                        blocks.append({"kind": "code_block", "text": txt, "page": 1, "col": 0})
                    continue
                if cat == "list_group":
                    if txt:
                        blocks.append({"kind": "list_item", "text": txt, "page": 1, "col": 0})
                    continue
                if txt:
                    blocks.append({"kind": "paragraph", "text": txt, "page": 1, "col": 0})

            for i, cap in enumerate(pending_fig_caps):
                if i < len(figures):
                    figures[i]["caption"] = cap
                else:
                    figures.append({"id": f"f{len(figures)+1}", "source_kind": "raster", "caption": cap})

            body_text = " ".join(b["text"] for b in blocks)
            if len(body_text) < 25 and not tables:
                continue

            for i, b in enumerate(blocks):
                b["id"] = f"b{i+1}"

            # Download page image and wrap into 1-page image-only PDF
            im_file = img_cache / img_name
            pdf_file = pdf_cache / f"{doc_id}.pdf"
            try:
                if not im_file.is_file():
                    img_url = f"https://huggingface.co/datasets/opendatalab/OmniDocBench/resolve/main/images/{urllib.parse.quote(img_name)}"
                    r = http_get(s, img_url, timeout=30, pause=0.05)
                    im_file.write_bytes(r.content)
                if not pdf_file.is_file():
                    im = Image.open(im_file).convert("RGB")
                    images_to_pdf([im], pdf_file, dpi=200.0, max_dim=1900)
            except Exception as e:
                print(f"  [OmniDocBench] img err {img_name}: {e}")
                continue

            gt_doc = make_gt_doc(
                doc_id=doc_id,
                lang=tl,
                pages=1,
                blocks=blocks,
                noise_items=noise_items,
                tables=tables,
                figures=figures,
                footnotes=footnotes,
            )
            save_candidate(
                out,
                doc_id=doc_id,
                lang=tl,
                source="omnidocbench",
                source_url="https://huggingface.co/datasets/opendatalab/OmniDocBench",
                license_id="OmniDocBench-Research-Only",
                mode="scan",
                gt_kind="human_annotated_layout",
                book_group=doc_id,
                pdf_path=pdf_file,
                gt_doc=gt_doc,
                notes=f"source_type={pa.get('data_source')}, layout={pa.get('layout')}, subset={pa.get('subset', '')}",
            )
            added += 1
        print(f"  [OmniDocBench] {tl}: collected {added}/{want}")
    return out


# ---------------------------------------------------------------------------
# 4. olmOCR-bench (EN, ODC-BY 1.0) — unit-test assertion GT on real PDFs
# ---------------------------------------------------------------------------

def collect_olmocr(quotas: dict[str, int]) -> list[dict[str, Any]]:
    print(f"[olmOCR] Quotas: {quotas}")
    bench_dir = META_DIR / "olmocr" / "bench_data"
    pdf_cache = CACHE_DIR / "olmocr_pdfs"
    pdf_cache.mkdir(parents=True, exist_ok=True)
    s = make_session(GEN_UA)

    out: list[dict[str, Any]] = []
    for subset, want in quotas.items():
        jsonl = bench_dir / f"{subset}.jsonl"
        if not jsonl.is_file():
            hf_hub_download("allenai/olmOCR-bench", f"bench_data/{subset}.jsonl", repo_type="dataset", local_dir=str(META_DIR / "olmocr"))
        grouped: dict[str, list[dict[str, Any]]] = collections.defaultdict(list)
        for line in jsonl.read_text(encoding="utf-8").splitlines():
            if not line.strip():
                continue
            row = json.loads(line)
            if row.get("type") in ("present", "absent", "order", "table"):
                grouped[row["pdf"]].append(row)
        # Prefer PDFs with rich tests (2..10 tests)
        cands = sorted(grouped.items(), key=lambda kv: (-min(len(kv[1]), 8), kv[0]))
        random.Random(f"olmocr_{subset}").shuffle(cands[: min(len(cands), want * 4)])
        added = 0
        for rel_pdf, tests in cands:
            if added >= want:
                break
            local_pdf = pdf_cache / rel_pdf.replace("/", "__")
            try:
                if not local_pdf.is_file():
                    url = f"https://huggingface.co/datasets/allenai/olmOCR-bench/resolve/main/bench_data/pdfs/{urllib.parse.quote(rel_pdf)}"
                    r = http_get(s, url, timeout=30, pause=0.05)
                    if r.content[:5] != b"%PDF-":
                        continue
                    local_pdf.write_bytes(r.content)
                pages = pdf_page_count(local_pdf)
                if pages > 5:
                    continue
            except Exception as e:
                print(f"  [olmOCR] skip {rel_pdf}: {e}")
                continue

            stem = sha256_bytes(rel_pdf.encode("utf-8"))[:10]
            doc_id = f"olmocr_en_{subset}_{stem}"
            blocks: list[dict[str, Any]] = []
            noise_items: list[dict[str, Any]] = []
            assertions: list[dict[str, Any]] = []
            seen_blocks: set[str] = set()

            for t in tests:
                ttype = t.get("type")
                if ttype == "present":
                    txt = clean_text(str(t.get("text", "")))
                    if txt:
                        if txt not in seen_blocks:
                            seen_blocks.add(txt)
                            blocks.append({"id": f"b{len(blocks)+1}", "kind": "paragraph", "text": txt, "page": int(t.get("page", 1))})
                        assertions.append({"kind": "present", "text": txt})
                elif ttype == "absent":
                    txt = clean_text(str(t.get("text", "")))
                    if txt:
                        noise_items.append({"kind": "header", "text": txt, "count": 1})
                        assertions.append({"kind": "absent", "text": txt})
                elif ttype == "order":
                    bef = clean_text(str(t.get("before", "")))
                    aft = clean_text(str(t.get("after", "")))
                    if bef and aft:
                        b_id = f"b{len(blocks)+1}"
                        blocks.append({"id": b_id, "kind": "paragraph", "text": bef, "page": int(t.get("page", 1))})
                        a_id = f"b{len(blocks)+1}"
                        blocks.append({"id": a_id, "kind": "paragraph", "text": aft, "page": int(t.get("page", 1))})
                        assertions.append({"kind": "col_before", "a": b_id, "b": a_id})
                elif ttype == "table":
                    cell = clean_text(str(t.get("cell", "")))
                    if cell:
                        assertions.append({"kind": "present", "text": cell})

            is_scan = subset == "old_scans" or len(pdftotext_extract(local_pdf).strip()) < 100
            gt_doc = make_gt_doc(
                doc_id=doc_id,
                lang="en",
                pages=pages,
                blocks=blocks,
                noise_items=noise_items,
                assertions=assertions,
            )
            save_candidate(
                out,
                doc_id=doc_id,
                lang="en",
                source=f"olmocr_{subset}",
                source_url="https://huggingface.co/datasets/allenai/olmOCR-bench",
                license_id="ODC-BY-1.0",
                mode="scan" if is_scan else "digital",
                gt_kind="assertion_gt",
                book_group=doc_id,
                pdf_path=local_pdf,
                gt_doc=gt_doc,
                notes=f"olmOCR-bench {subset} ({len(tests)} unit tests; assertion_gt — sparse blocks, evaluate assertions + H/F + order!).",
            )
            added += 1
        print(f"  [olmOCR] {subset}: {added}/{want}")
    return out


# ---------------------------------------------------------------------------
# 5. arXiv CC-BY 4.0 (EN) — Full papers paired with author LaTeX source
# ---------------------------------------------------------------------------

def strip_latex_inline(s: str) -> str:
    # Remove comments
    s = re.sub(r"(?<!\\)%.*$", "", s, flags=re.M)
    # Remove common non-text commands
    s = re.sub(r"\\(?:cite[tp]?|citep|citet|eqref|ref|label|pageref|autoref|cref|Cref|bibliography|bibliographystyle|includegraphics|vspace|hspace|centering|noindent|small|large|Large|huge|normalsize|footnotesize|tiny|raggedright)\*?(?:\[[^\]]*\])?(?:\{[^}]*\})?", " ", s)
    # Unwrap simple formatting macros (3 passes for light nesting)
    for _ in range(3):
        s = re.sub(r"\\(?:textbf|textit|emph|texttt|textrm|textsf|textsc|underline|text|mathrm|mathbf|mathit|mbox|footnote)\{([^{}]*)\}", r"\1", s)
        s = re.sub(r"\\url\{([^{}]*)\}", r"\1", s)
        s = re.sub(r"\\href\{[^{}]*\}\{([^{}]*)\}", r"\1", s)
    # Replace simple inline math markers gently
    s = s.replace("~", " ").replace(r"\%", "%").replace(r"\&", "&").replace(r"\$", "$").replace(r"\_", "_")
    s = s.replace("``", '"').replace("''", '"').replace("--", "–").replace("\\\\", " ")
    s = re.sub(r"\\[a-zA-Z]+\*?(?:\[[^\]]*\])?", " ", s)
    s = s.replace("{", "").replace("}", "")
    return clean_text(s)


def latex_tabular_to_html(body: str) -> str | None:
    # Strip toprule/midrule/bottomrule/hline/cline
    body = re.sub(r"\\(?:toprule|midrule|bottomrule|hline|cline\{[^}]*\})", "", body)
    raw_rows = [r.strip() for r in re.split(r"\\\\(?:\[[^\]]*\])?", body) if r.strip()]
    if len(raw_rows) < 2:
        return None
    html_rows: list[str] = []
    max_cols = 0
    for r_idx, row in enumerate(raw_rows[:40]):
        cells = [strip_latex_inline(c) for c in re.split(r"(?<!\\)&", row)]
        if len(cells) < 2:
            continue
        max_cols = max(max_cols, len(cells))
        tag = "th" if r_idx == 0 else "td"
        esc = [c.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;") for c in cells]
        html_rows.append("<tr>" + "".join(f"<{tag}>{c}</{tag}>" for c in esc) + "</tr>")
    if len(html_rows) < 2 or max_cols < 2:
        return None
    return "<table>" + "".join(html_rows) + "</table>"


def extract_latex_main(raw_bytes: bytes) -> str | None:
    # Try tar.gz first, then plain gzip, then raw tex
    tex_files: dict[str, str] = {}
    try:
        with tarfile.open(fileobj=io.BytesIO(raw_bytes), mode="r:*") as tf:
            for m in tf.getmembers():
                if m.isfile() and m.name.lower().endswith(".tex") and m.size < 2_000_000:
                    f = tf.extractfile(m)
                    if f:
                        tex_files[m.name] = f.read().decode("utf-8", errors="replace")
    except Exception:
        try:
            txt = gzip.decompress(raw_bytes).decode("utf-8", errors="replace")
            if "\\begin{document}" in txt:
                return txt
        except Exception:
            try:
                txt = raw_bytes.decode("utf-8", errors="replace")
                if "\\begin{document}" in txt:
                    return txt
            except Exception:
                return None

    if not tex_files:
        return None
    mains = [(k, v) for k, v in tex_files.items() if "\\begin{document}" in v]
    if not mains:
        return None
    # Pick largest main tex
    main_name, main_txt = max(mains, key=lambda kv: len(kv[1]))
    base_dir = os.path.dirname(main_name)

    def resolve_input(m: re.Match[str]) -> str:
        ref = m.group(1).strip()
        cands = [ref, ref + ".tex"]
        if base_dir:
            cands += [f"{base_dir}/{ref}", f"{base_dir}/{ref}.tex"]
        for c in cands:
            c_norm = os.path.normpath(c).lstrip("./")
            for k, v in tex_files.items():
                if os.path.normpath(k).lstrip("./") == c_norm:
                    return "\n" + v + "\n"
        return ""

    for _ in range(2):
        main_txt = re.sub(r"\\(?:input|include)\{([^}]+)\}", resolve_input, main_txt)
    return main_txt


def parse_arxiv_latex_to_gt(tex: str, doc_id: str, pages: int) -> dict[str, Any] | None:
    if "\\begin{document}" not in tex:
        return None
    title_m = re.search(r"\\title(?:\[[^\]]*\])?\{((?:[^{}]|\{[^{}]*\})*)\}", tex)
    body = tex.split("\\begin{document}", 1)[1]
    body = body.split("\\end{document}", 1)[0]
    body = re.sub(r"(?<!\\)%.*$", "", body, flags=re.M)
    # Remove bibliography environment & heavy tikz/equation blocks
    body = re.sub(r"\\begin\{thebibliography\}.*?\\end\{thebibliography\}", "", body, flags=re.S)
    body = re.sub(r"\\begin\{tikzpicture\}.*?\\end\{tikzpicture\}", "", body, flags=re.S)

    blocks: list[dict[str, Any]] = []
    tables: list[dict[str, Any]] = []
    figures: list[dict[str, Any]] = []

    if title_m:
        t_clean = strip_latex_inline(title_m.group(1))
        if t_clean:
            blocks.append({"kind": "heading", "level": 1, "text": t_clean})

    # Extract abstract
    abs_m = re.search(r"\\begin\{abstract\}(.*?)\\end\{abstract\}", body, flags=re.S)
    if abs_m:
        blocks.append({"kind": "heading", "level": 2, "text": "Abstract"})
        for para in re.split(r"\n\s*\n", abs_m.group(1)):
            pt = strip_latex_inline(para)
            if len(pt) >= 25:
                blocks.append({"kind": "paragraph", "text": pt})
        body = body[: abs_m.start()] + "\n" + body[abs_m.end() :]

    # Extract tables and figures with captions
    for m in re.finditer(r"\\begin\{tabular\*?\}(?:\{[^}]*\})?\{[^}]*\}(.*?)\\end\{tabular\*?\}", body, flags=re.S):
        tbl_html = latex_tabular_to_html(m.group(1))
        if tbl_html:
            tables.append({"id": f"t{len(tables)+1}", "html": tbl_html, "cross_page": False})
    for m in re.finditer(r"\\begin\{figure\*?\}(.*?)\\end\{figure\*?\}", body, flags=re.S):
        cap_m = re.search(r"\\caption(?:\[[^\]]*\])?\{((?:[^{}]|\{[^{}]*\})*)\}", m.group(1))
        cap = strip_latex_inline(cap_m.group(1)) if cap_m else None
        figures.append({"id": f"f{len(figures)+1}", "source_kind": "raster", "caption": cap or None})
        if cap:
            blocks.append({"kind": "caption", "text": cap})

    # Strip float/math environments for prose stream
    prose = re.sub(r"\\begin\{(?:table|figure|tabular|equation|align|gather|multline|algorithm|lstlisting|verbatim)\*?\}.*?\\end\{(?:table|figure|tabular|equation|align|gather|multline|algorithm|lstlisting|verbatim)\*?\}", "\n\n", body, flags=re.S)
    prose = re.sub(r"\\\[.*?\\\]", " ", prose, flags=re.S)
    prose = re.sub(r"\$\$.*?\$\$", " ", prose, flags=re.S)

    token_re = re.compile(r"\\(section|subsection|subsubsection)\*?\{((?:[^{}]|\{[^{}]*\})*)\}")
    pos = 0
    for m in token_re.finditer(prose):
        chunk = prose[pos : m.start()]
        for para in re.split(r"\n\s*\n", chunk):
            pt = strip_latex_inline(para)
            if len(pt) >= 35 and not pt.startswith("item "):
                blocks.append({"kind": "paragraph", "text": pt})
        lvl = {"section": 2, "subsection": 3, "subsubsection": 4}[m.group(1)]
        ht = strip_latex_inline(m.group(2))
        if ht:
            blocks.append({"kind": "heading", "level": lvl, "text": ht})
        pos = m.end()
    for para in re.split(r"\n\s*\n", prose[pos:]):
        pt = strip_latex_inline(para)
        if len(pt) >= 35:
            blocks.append({"kind": "paragraph", "text": pt})

    for i, b in enumerate(blocks):
        b["id"] = f"b{i+1}"
    total_chars = sum(len(b["text"]) for b in blocks)
    if total_chars < 1000 or len(blocks) < 6:
        return None
    return make_gt_doc(
        doc_id=doc_id,
        lang="en",
        pages=pages,
        blocks=blocks,
        tables=tables,
        figures=figures,
    )


def collect_arxiv_cc_by(target_docs: int = 24) -> list[dict[str, Any]]:
    print(f"[arXiv] Target: {target_docs} CC-BY 4.0 papers (5-14 pages) with LaTeX GT")
    s = make_session(WS_UA)
    cache = CACHE_DIR / "arxiv"
    cache.mkdir(parents=True, exist_ok=True)
    cats = ["cs.CL", "cs.LG", "cs.CV", "stat.ML", "q-bio.QM", "econ.EM", "physics.soc-ph"]
    cand_ids: list[str] = []
    seen: set[str] = set()
    for cat in cats:
        try:
            url = f"https://export.arxiv.org/api/query?search_query=cat:{cat}&max_results=45&sortBy=submittedDate&sortOrder=descending"
            r = http_get(s, url, timeout=20, pause=1.0)
            for aid in re.findall(r"<id>https?://arxiv\.org/abs/([^<]+)</id>", r.text):
                base_id = aid.strip()
                if base_id not in seen:
                    seen.add(base_id)
                    cand_ids.append(base_id)
        except Exception as e:
            print(f"  [arXiv] query err {cat}: {e}")

    print(f"  [arXiv] Screening {len(cand_ids)} candidates for CC-BY 4.0 + 5-14p + LaTeX")
    random.Random("arxiv_2026").shuffle(cand_ids)
    out: list[dict[str, Any]] = []
    for aid in cand_ids:
        if len(out) >= target_docs:
            break
        safe_id = aid.replace("/", "_").replace(".", "_")
        pdf_file = cache / f"{safe_id}.pdf"
        src_file = cache / f"{safe_id}.tar.gz"
        lic_file = cache / f"{safe_id}.lic"
        try:
            if lic_file.is_file():
                is_cc_by = lic_file.read_text().strip() == "cc-by-4.0"
            else:
                r_abs = http_get(s, f"https://arxiv.org/abs/{aid}", timeout=15, pause=0.7)
                is_cc_by = "creativecommons.org/licenses/by/4.0/" in r_abs.text
                lic_file.write_text("cc-by-4.0" if is_cc_by else "other")
            if not is_cc_by:
                continue

            if not pdf_file.is_file():
                r_pdf = http_get(s, f"https://arxiv.org/pdf/{aid}", timeout=30, pause=0.8)
                if r_pdf.content[:5] != b"%PDF-":
                    continue
                pdf_file.write_bytes(r_pdf.content)
            pages = pdf_page_count(pdf_file)
            if not (5 <= pages <= 14):
                continue

            if not src_file.is_file():
                r_src = http_get(s, f"https://arxiv.org/e-print/{aid}", timeout=30, pause=0.8)
                src_file.write_bytes(r_src.content)
            main_tex = extract_latex_main(src_file.read_bytes())
            if not main_tex:
                continue
            doc_id = f"arxiv_en_{safe_id}"
            gt_doc = parse_arxiv_latex_to_gt(main_tex, doc_id, pages)
            if not gt_doc:
                continue

            # Sanity-check token overlap between LaTeX GT and PDF text
            pdf_txt = pdftotext_extract(pdf_file)
            gt_words = set(re.findall(r"[a-zA-Z]{4,}", " ".join(b["text"] for b in gt_doc["blocks"]).lower()))
            pdf_words = set(re.findall(r"[a-zA-Z]{4,}", pdf_txt.lower()))
            if len(gt_words) < 50 or len(gt_words & pdf_words) / max(1, len(gt_words)) < 0.55:
                continue

            save_candidate(
                out,
                doc_id=doc_id,
                lang="en",
                source="arxiv_latex",
                source_url=f"https://arxiv.org/abs/{aid}",
                license_id="CC-BY-4.0",
                mode="digital",
                gt_kind="author_latex",
                book_group=doc_id,
                pdf_path=pdf_file,
                gt_doc=gt_doc,
                notes=f"Verified CC-BY 4.0 full arXiv paper ({pages}p) paired with author LaTeX source.",
            )
            if len(out) % 4 == 0 or len(out) == target_docs:
                print(f"  [arXiv] progress: {len(out)}/{target_docs} (last: {aid} {pages}p)")
        except Exception as e:
            print(f"  [arXiv] skip {aid}: {e}")
    return out


# ---------------------------------------------------------------------------
# 6. Zenodo & J-STAGE CC-BY 4.0 (JA / ZH-Hans / ZH-Hant digital-native PDFs)
#    Honestly labeled `dual_extracted_clean_pdf` (pdftotext + pypdf verified)
# ---------------------------------------------------------------------------

def extract_clean_pdf_gt(pdf_path: Path, doc_id: str, lang: str) -> dict[str, Any] | None:
    pages = pdf_page_count(pdf_path)
    if not (4 <= pages <= 16):
        return None
    pypdf_pages = pypdf_extract(pdf_path)
    pdftotext_all = pdftotext_extract(pdf_path)
    if len(pdftotext_all.strip()) < 300 * pages:
        return None

    # Compare character overlap (bag-of-chars/bigrams cosine) between pdftotext & pypdf
    # to reject broken CMaps or wildly scrambled multi-column PDFs.
    t1 = re.sub(r"\s+", "", clean_text(pdftotext_all))
    t2 = re.sub(r"\s+", "", clean_text("".join(pypdf_pages)))
    if len(t1) < 300 or len(t2) < 300:
        return None
    len_ratio = min(len(t1), len(t2)) / max(len(t1), len(t2))
    if len_ratio < 0.72:
        return None
    # Bigram F1
    b1 = collections.Counter(t1[i : i + 2] for i in range(len(t1) - 1))
    b2 = collections.Counter(t2[i : i + 2] for i in range(len(t2) - 1))
    inter = sum(min(v, b2.get(k, 0)) for k, v in b1.items())
    bf1 = (2.0 * inter) / max(1, sum(b1.values()) + sum(b2.values()))
    if bf1 < 0.80:
        return None

    # Split pdftotext by form-feed page delimiter
    raw_pages = pdftotext_all.split("\x0c")
    while raw_pages and not raw_pages[-1].strip():
        raw_pages.pop()
    if abs(len(raw_pages) - pages) > 1:
        return None

    # Detect repeating headers/footers across >= 3 pages
    edge_counts: collections.Counter[str] = collections.Counter()
    for pg in raw_pages:
        lines = [clean_text(l) for l in pg.splitlines() if clean_text(l)]
        if lines:
            edge_counts[lines[0]] += 1
            if len(lines) > 1:
                edge_counts[lines[-1]] += 1
    repeated_edges = {k for k, v in edge_counts.items() if v >= 3 and len(k) <= 90}
    noise_items = [{"kind": "header", "text": k, "count": edge_counts[k]} for k in sorted(repeated_edges) if not re.match(r"^\d+$", k)]

    blocks: list[dict[str, Any]] = []
    for p_idx, pg in enumerate(raw_pages, start=1):
        lines = pg.splitlines()
        cleaned_lines = []
        for l in lines:
            cl = clean_text(l)
            if not cl:
                cleaned_lines.append("")
                continue
            if cl in repeated_edges or re.match(r"^[-–—\s]*\d{1,3}[-–—\s]*$", cl):
                continue
            cleaned_lines.append(cl)
        # Re-group non-empty runs into paragraphs
        cur: list[str] = []
        def flush_cur(p_i: int) -> None:
            if not cur:
                return
            sep = "" if lang in ("ja", "zh_hans", "zh_hant") else " "
            txt = clean_text(sep.join(cur))
            cur.clear()
            if len(txt) < 3:
                return
            is_h = (
                len(txt) <= 45
                and (
                    re.match(r"^([一二三四五六七八九十]+、|\d+\.|제\s*\d+\s*장|第[一二三四五六七八九十\d]+[章節节])", txt)
                    or (p_i == 1 and len(blocks) == 0)
                )
            )
            blocks.append({
                "kind": "heading" if is_h else "paragraph",
                "level": 1 if (is_h and len(blocks) == 0) else (2 if is_h else None),
                "text": txt,
                "page": p_i,
                "col": 0,
            })
        for cl in cleaned_lines:
            if not cl:
                flush_cur(p_idx)
            else:
                cur.append(cl)
        flush_cur(p_idx)

    joined = " ".join(b["text"] for b in blocks)
    st = script_stats(joined)
    if lang == "ja" and st["kana_ratio"] < 0.14:
        return None
    if lang == "zh_hans" and (st["han_ratio"] < 0.40 or st["simp"] <= st["trad"]):
        return None
    if lang == "zh_hant" and (st["han_ratio"] < 0.40 or st["trad"] <= st["simp"]):
        return None
    if len(blocks) < 4 or len(joined) < 500:
        return None

    for i, b in enumerate(blocks):
        b["id"] = f"b{i+1}"
    return make_gt_doc(
        doc_id=doc_id,
        lang=lang,
        pages=pages,
        blocks=blocks,
        noise_items=noise_items,
    )


def collect_zenodo_lang(target_lang: str, queries: list[str], target_docs: int) -> list[dict[str, Any]]:
    print(f"[Zenodo:{target_lang}] Target: {target_docs} CC-BY digital PDFs (4-16p, dual-verified)")
    s = make_session(WS_UA)
    cache = CACHE_DIR / "zenodo" / target_lang
    cache.mkdir(parents=True, exist_ok=True)
    hits_by_id: dict[int, dict[str, Any]] = {}
    for q in queries:
        for page in (1, 2, 3, 4):
            try:
                url = "https://zenodo.org/api/records/?" + urllib.parse.urlencode({
                    "q": q,
                    "size": "25",
                    "page": str(page),
                    "type": "publication",
                    "access_right": "open",
                })
                d = http_get(s, url, timeout=20, pause=0.35).json()
                for h in d.get("hits", {}).get("hits", []):
                    hits_by_id[h["id"]] = h
                if len(d.get("hits", {}).get("hits", [])) < 25:
                    break
            except Exception as e:
                print(f"  [Zenodo:{target_lang}] query err: {e}")

    cands = list(hits_by_id.values())
    random.Random(f"zenodo_{target_lang}").shuffle(cands)
    print(f"  [Zenodo:{target_lang}] Screening {len(cands)} records")
    out: list[dict[str, Any]] = []
    for h in cands:
        if len(out) >= target_docs:
            break
        lic = str(h.get("metadata", {}).get("license", {}).get("id", "")).lower()
        if not lic.startswith("cc-by"):
            continue
        title = str(h.get("metadata", {}).get("title", ""))
        st_t = script_stats(title)
        if target_lang == "ja" and st_t["kana_ratio"] < 0.05 and st_t["han_ratio"] < 0.15:
            continue
        if target_lang in ("zh_hans", "zh_hant") and st_t["han_ratio"] < 0.15:
            continue
        pdf_files = [f for f in h.get("files", []) if str(f.get("key", "")).lower().endswith(".pdf") and 50_000 <= int(f.get("size", 0)) <= 12_000_000]
        if not pdf_files:
            continue
        finfo = pdf_files[0]
        rid = h["id"]
        pdf_file = cache / f"{rid}.pdf"
        try:
            if not pdf_file.is_file():
                dl = finfo.get("links", {}).get("self")
                if not dl:
                    continue
                r = http_get(s, dl, timeout=35, pause=0.3)
                if r.content[:5] != b"%PDF-":
                    continue
                pdf_file.write_bytes(r.content)
            doc_id = f"zenodo_{target_lang}_{rid}"
            gt_doc = extract_clean_pdf_gt(pdf_file, doc_id, target_lang)
            if not gt_doc:
                continue
            save_candidate(
                out,
                doc_id=doc_id,
                lang=target_lang,
                source="zenodo_cc_by",
                source_url=f"https://zenodo.org/records/{rid}",
                license_id=lic.upper(),
                mode="digital",
                gt_kind="dual_extracted_clean_pdf",
                book_group=f"zenodo_{rid}",
                pdf_path=pdf_file,
                gt_doc=gt_doc,
                notes=f"Zenodo {lic.upper()} digital PDF ({gt_doc['pages']}p); dual-verified pdftotext+pypdf bigram F1>=0.80.",
            )
            if len(out) % 5 == 0 or len(out) == target_docs:
                print(f"  [Zenodo:{target_lang}] progress: {len(out)}/{target_docs} (last: {rid} {gt_doc['pages']}p)")
        except Exception as e:
            print(f"  [Zenodo:{target_lang}] skip {rid}: {e}")
    return out


# ---------------------------------------------------------------------------
# Split, Materialize, Manifest, and FROZEN_CAMPAIGN_B.sha256
# ---------------------------------------------------------------------------

def assign_stratified_split(records: list[dict[str, Any]]) -> None:
    """Group by (lang, source, mode) and keep `book_group` indivisible across dev/test."""
    strata: dict[tuple[str, str, str], dict[str, list[dict[str, Any]]]] = collections.defaultdict(lambda: collections.defaultdict(list))
    for rec in records:
        key = (rec["lang"], rec["source"], rec["mode"])
        strata[key][rec["book_group"]].append(rec)

    lang_counts: dict[str, list[int]] = collections.defaultdict(lambda: [0, 0])
    for key in sorted(strata.keys()):
        lang = key[0]
        groups = strata[key]
        ordered_gids = sorted(groups.keys(), key=lambda g: sha256_bytes(f"split_v1:{key}:{g}".encode("utf-8")))
        dev_docs = test_docs = 0
        for gid in ordered_gids:
            items = groups[gid]
            if dev_docs < test_docs:
                split = "dev"
            elif test_docs < dev_docs:
                split = "test"
            else:
                split = "dev" if lang_counts[lang][0] <= lang_counts[lang][1] else "test"
            if split == "dev":
                dev_docs += len(items)
                lang_counts[lang][0] += len(items)
            else:
                test_docs += len(items)
                lang_counts[lang][1] += len(items)
            for rec in items:
                rec["split"] = split
                rec["gt_doc"]["split"] = split


def materialize_and_freeze(records: list[dict[str, Any]]) -> None:
    if DEV_DIR.exists():
        shutil.rmtree(DEV_DIR)
    if TEST_DIR.exists():
        shutil.rmtree(TEST_DIR)
    DEV_DIR.mkdir(parents=True, exist_ok=True)
    TEST_DIR.mkdir(parents=True, exist_ok=True)

    manifest_docs: list[dict[str, Any]] = []
    for rec in sorted(records, key=lambda r: (r["split"], r["lang"], r["doc_id"])):
        split_dir = DEV_DIR if rec["split"] == "dev" else TEST_DIR
        dst_pdf = split_dir / f"{rec['doc_id']}.pdf"
        dst_gt = split_dir / f"{rec['doc_id']}.ground_truth.json"
        shutil.copy2(rec["staging_pdf"], dst_pdf)
        dst_gt.write_text(json.dumps(rec["gt_doc"], ensure_ascii=False, indent=2) + "\n", encoding="utf-8")

        manifest_docs.append({
            "doc_id": rec["doc_id"],
            "lang": rec["lang"],
            "split": rec["split"],
            "source": rec["source"],
            "source_url": rec["source_url"],
            "license": rec["license"],
            "mode": rec["mode"],
            "gt_kind": rec["gt_kind"],
            "book_group": rec["book_group"],
            "pages": rec["pages"],
            "n_blocks": rec["n_blocks"],
            "n_tables": rec["n_tables"],
            "n_figures": rec["n_figures"],
            "n_assertions": rec["n_assertions"],
            "pdf_rel": f"data/layer_b/{rec['split']}/{rec['doc_id']}.pdf",
            "gt_rel": f"data/layer_b/{rec['split']}/{rec['doc_id']}.ground_truth.json",
            "pdf_sha256": sha256_file(dst_pdf),
            "gt_sha256": sha256_file(dst_gt),
            "notes": rec["notes"],
        })

    # Compute summary stats
    summary: dict[str, Any] = {
        "total_docs": len(manifest_docs),
        "total_pages": sum(d["pages"] for d in manifest_docs),
        "by_split": {},
        "by_lang": {},
        "by_source": {},
        "by_gt_kind": {},
        "by_mode": {},
    }
    for field in ("split", "lang", "source", "gt_kind", "mode"):
        key_map = f"by_{field}"
        agg: dict[str, dict[str, int]] = collections.defaultdict(lambda: {"docs": 0, "pages": 0, "digital_docs": 0, "scan_docs": 0, "dev_docs": 0, "test_docs": 0})
        for d in manifest_docs:
            st = agg[d[field]]
            st["docs"] += 1
            st["pages"] += d["pages"]
            st[f"{d['mode']}_docs"] += 1
            st[f"{d['split']}_docs"] += 1
        summary[key_map] = dict(sorted(agg.items()))

    manifest = {
        "corpus": "unspine-layer-b",
        "version": "1.0",
        "frozen_lockfile": "FROZEN_CAMPAIGN_B.sha256",
        "created_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "summary": summary,
        "documents": manifest_docs,
    }
    MANIFEST_PATH.write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")

    # Write FROZEN_CAMPAIGN_B.sha256 covering EVERY file in data/layer_b/test/
    test_files = sorted(p for p in TEST_DIR.rglob("*") if p.is_file())
    lines = []
    for p in test_files:
        rel = p.relative_to(ROOT).as_posix()
        lines.append(f"{sha256_file(p)}  {rel}")
    FROZEN_PATH.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"\n[DONE] Manifest: {MANIFEST_PATH} ({len(manifest_docs)} docs, {summary['total_pages']} pages)")
    print(f"[DONE] Frozen lockfile: {FROZEN_PATH} ({len(lines)} entries covering ALL files in data/layer_b/test/)")
    print(json.dumps(summary, ensure_ascii=False, indent=2))


def main() -> None:
    parser = argparse.ArgumentParser(description="Build Layer B multilingual ground-truth corpus")
    parser.add_argument("--skip-existing", action="store_true", help="Reuse cached downloads (always enabled for individual files)")
    args = parser.parse_args()
    _ = args

    CACHE_DIR.mkdir(parents=True, exist_ok=True)
    META_DIR.mkdir(parents=True, exist_ok=True)

    all_records: list[dict[str, Any]] = []

    def lane_phwr() -> list[dict[str, Any]]:
        return collect_phwr(target_digital=22, target_scan=12)

    def lane_ws_ko() -> list[dict[str, Any]]:
        return collect_wikisource_lang(
            ws_lang="ko",
            target_lang="ko",
            categories=["분류:검증됨", "분류:교정됨"],
            ns="250",
            target_docs=34,
            max_docs_per_book=4,
            min_chunk_pages=5,
            max_chunk_pages=9,
            max_scan_cat=3500,
        )

    def lane_ws_ja() -> list[dict[str, Any]]:
        return collect_wikisource_lang(
            ws_lang="ja",
            target_lang="ja",
            categories=["Category:検証済", "Category:校正済"],
            ns="250",
            target_docs=46,
            max_docs_per_book=3,
            min_chunk_pages=6,
            max_chunk_pages=10,
            max_scan_cat=4500,
        )

    def lane_ws_zh() -> list[dict[str, Any]]:
        r1 = collect_wikisource_lang(
            ws_lang="zh",
            target_lang="zh_hant",
            categories=["Category:已校对"],
            ns="104",
            target_docs=37,
            max_docs_per_book=3,
            min_chunk_pages=6,
            max_chunk_pages=10,
            max_scan_cat=5500,
        )
        r2 = collect_wikisource_lang(
            ws_lang="zh",
            target_lang="zh_hans",
            categories=["Category:已校对"],
            ns="104",
            target_docs=8,
            max_docs_per_book=2,
            min_chunk_pages=5,
            max_chunk_pages=9,
            max_scan_cat=5500,
        )
        return r1 + r2

    def lane_ws_en() -> list[dict[str, Any]]:
        return collect_wikisource_lang(
            ws_lang="en",
            target_lang="en",
            categories=["Category:Validated"],
            ns="104",
            target_docs=14,
            max_docs_per_book=2,
            min_chunk_pages=8,
            max_chunk_pages=12,
            max_scan_cat=3000,
        )

    def lane_hf() -> list[dict[str, Any]]:
        r1 = collect_omnidocbench({"zh_hant": 13, "zh_hans": 40, "en": 16})
        r2 = collect_olmocr({
            "old_scans": 6,
            "multi_column": 4,
            "headers_footers": 4,
            "table_tests": 4,
            "long_tiny_text": 2,
        })
        return r1 + r2

    def lane_arxiv() -> list[dict[str, Any]]:
        return collect_arxiv_cc_by(target_docs=22)

    def lane_zenodo() -> list[dict[str, Any]]:
        r1 = collect_zenodo_lang(
            target_lang="ja",
            queries=["language:jpn AND 研究", "language:jpn AND 分析", "language:jpn AND 設計"],
            target_docs=22,
        )
        r2 = collect_zenodo_lang(
            target_lang="zh_hant",
            queries=["language:zho AND 臺灣", "language:zho AND 研究", "language:zho AND 台灣", "language:zho AND 組織"],
            target_docs=18,
        )
        r3 = collect_zenodo_lang(
            target_lang="zh_hans",
            queries=["language:zho AND 研究", "language:zho AND 分析", "language:zho AND 中国"],
            target_docs=26,
        )
        return r1 + r2 + r3

    # One polite sequential lane per distinct upstream host.
    lanes = {
        "phwr": lane_phwr,
        "ws_ko": lane_ws_ko,
        "ws_ja": lane_ws_ja,
        "ws_zh": lane_ws_zh,
        "ws_en": lane_ws_en,
        "hf": lane_hf,
        "arxiv": lane_arxiv,
        "zenodo": lane_zenodo,
    }
    with ThreadPoolExecutor(max_workers=len(lanes)) as ex:
        futs = {ex.submit(fn): name for name, fn in lanes.items()}
        for fut in as_completed(futs):
            name = futs[fut]
            try:
                res = fut.result()
                print(f"[LANE DONE] {name}: {len(res)} docs")
                all_records.extend(res)
            except Exception as e:
                print(f"[LANE ERROR] {name}: {e}")

    # Deduplicate by doc_id and drop any stale zero-byte PDFs
    dedup: dict[str, dict[str, Any]] = {}
    for rec in all_records:
        if rec["doc_id"] in dedup:
            continue
        p = Path(rec["staging_pdf"])
        if not p.is_file() or p.stat().st_size < 1000:
            continue
        dedup[rec["doc_id"]] = rec
    records = list(dedup.values())

    assign_stratified_split(records)
    # Sanity check: zero book_group overlap between dev and test
    dev_g = {r["book_group"] for r in records if r["split"] == "dev"}
    test_g = {r["book_group"] for r in records if r["split"] == "test"}
    assert not (dev_g & test_g), f"book_group leakage between dev and test: {sorted(dev_g & test_g)[:5]}"
    materialize_and_freeze(records)


if __name__ == "__main__":
    main()
