#!/usr/bin/env python3
"""Gate-1 2-Family Position-Swapped Blind A/B Judge on all 10 dev-B holdout books.

Compares WAVEC Row A (wavec_cand_r1) vs BASE-v2.1 (base_v2_1_ember) across all 10
dev-B holdout books in BOTH position orders:
  - Order 1: A = WAVEC Row A, B = BASE-v2.1
  - Order 2: A = BASE-v2.1,   B = WAVEC Row A

Safeguards:
- Strict anonymization: strips OPF metadata, tool names, filenames, CSS classes,
  comments, data-* attrs, IDs, and image hashes before any packet is written.
- Routes all API calls through bench/research/api_client.py (hard-capped, locked
  logging to bench/spend.jsonl) with dynamic UNSPINE_VISION_MODEL prefix resolution.
- Sequential pacing: >= 10.5s start-to-start (<= 5.7 RPM, strictly <= 6 RPM)
  and explicit HTTP 429 exponential backoff (30s -> 60s -> 120s).
- Hard experiment spend cap <= $0.45 USD (aborts at $0.445 projected).
- Zero references to corpus/v2/test/.
"""

from __future__ import annotations

import argparse
import io
import json
import math
import os
import random
import re
import subprocess
import sys
import time
import xml.etree.ElementTree as ET
import zipfile
from collections import Counter
from pathlib import Path
from typing import Any

from bs4 import BeautifulSoup, Comment
from PIL import Image, ImageDraw, ImageFont

REPO_ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO_ROOT / "bench" / "research"))
import api_client  # noqa: E402

DEV_SPLIT_PATH = REPO_ROOT / "corpus" / "v2" / "dev_split.json"
DEV_CORPUS_DIR = REPO_ROOT / "corpus" / "v2" / "dev"
WAVEC_DIR = REPO_ROOT / "bench" / "research" / "raw" / "wavec_cand_r1"
BASE_DIR = REPO_ROOT / "bench" / "research" / "raw" / "base_v2_1_ember"
WAVEC_R2_DIR = REPO_ROOT / "bench" / "research" / "raw" / "wavec_cand_r2"
BASE_R2_DIR = REPO_ROOT / "bench" / "research" / "raw" / "base_v2_1_r2"

OUT_DIR = REPO_ROOT / "bench" / "research" / "raw" / "gate1_blind_judge"
PAGES_DIR = OUT_DIR / "pages"
PACKETS_DIR = OUT_DIR / "packets"
KEY_PATH = OUT_DIR / "blind_key.json"
MANIFEST_PATH = OUT_DIR / "manifest.json"
META_JSONL = OUT_DIR / "meta_ab.jsonl"
GEMINI_JSONL = OUT_DIR / "gemini_ab.jsonl"
REPORT_MD = REPO_ROOT / "docs" / "research" / "p1_gate1_blind_judge_devb.md"

EXP_ID = "GATE1-BLIND-JUDGE-DEVB"
MAX_EXP_SPEND_USD = 0.448  # strict margin below $0.45 cap
META_MODEL_SUFFIX = "muse-wonder-full-1.0"
MIN_INTERVAL_S = 10.5  # <= 5.71 RPM (strictly <= 6 RPM)

CALIBRATED_AXES = [
    "text_completeness",
    "reading_order",
    "tables_figures",
    "reading_experience",
]
ALL_AXES = CALIBRATED_AXES + ["toc_navigation"]

# Objective source-PDF-driven selection: 2 representative content pages per dev-B book
# (chosen purely from truth metadata / pdfimages before inspecting candidate outputs).
DEVB_PAGE_PLAN: dict[str, dict[str, Any]] = {
    "v2d_ja_tategaki_scan": {
        "pages": [1, 5],
        "notes": "p1 vertical heading/opening + seam 1->2; p5 dense vertical scan body + seam 5->6",
    },
    "v2d_ko_tables_report": {
        "pages": [2, 5],
        "notes": "p2 Table 1 + seam 2->3; p5 Table 4 + Figure 2",
    },
    "v2d_ko_twoup_scan": {
        "pages": [1, 3],
        "notes": "p1 2-up spread opening + seam 1->2; p3 2-up spread body + intra-spread & cross-spread seams",
    },
    "v2d_real_en_genzh_scan": {
        "pages": [2, 6],
        "notes": "p2 authentic scan opening + seam 2->3; p6 dense scan body + seam 6->7",
    },
    "v2d_real_en_sae_annot": {
        "pages": [1, 9],
        "notes": "p1 title/abstract/heading; p9 figure-heavy page (48 PDF images) + seam 9->10",
    },
    "v2d_real_ko_althusius_scan": {
        "pages": [1, 10],
        "notes": "p1 authentic aged scan/footnotes + seam 1->2; p10 dense Hanja/footnote scan + seams 9->10/10->11",
    },
    "v2d_real_ko_local_creators": {
        "pages": [4, 7],
        "notes": "p4 figure page + seam 4->5; p7 dense body + seams 6->7/7->8",
    },
    "v2d_real_ko_phwr_walk_scan": {
        "pages": [1, 11],
        "notes": "p1 KO abstract/heading scan + seam 1->2; p11 dense EN/KO scan + seams 10->11/11->12",
    },
    "v2d_real_zhs_pubchoice": {
        "pages": [1, 9],
        "notes": "p1 title/abstract/heading + seam 1->2; p9 dense body/model section + seam 9->10",
    },
    "v2d_zht_book_digital": {
        "pages": [2, 4],
        "notes": "p2 Table 1-1 + seam 2->3; p4 Figure 2-1 + seams 3->4/4->5",
    },
}

LEAK_PATTERNS = [
    re.compile(r"unspine", re.I),
    re.compile(r"wavec", re.I),
    re.compile(r"base_v2", re.I),
    re.compile(r"muse[-_ ]?(ember|spark|wonder)", re.I),
    re.compile(r"d1\.3[-_ ]?ultra", re.I),
    re.compile(r"table-fallback-text", re.I),
    re.compile(r"OEBPS/", re.I),
    re.compile(r"\.epub\b", re.I),
    re.compile(r"\ba_(?:p\d{4}_(?:tbl|fig)|fig_\d+)_[0-9a-f]{6,}\b", re.I),
    re.compile(r"\b(?:meta|proxy)\d+/", re.I),
    re.compile(r"\b(?:10|100)\.\d{1,3}\.\d{1,3}\.\d{1,3}\b"),
    re.compile(r"/Users/"),
]

# Also dynamically forbid the configured API host (if any) without hardcoding internal names.
_env_api_base = api_client._load_dotenv().get("UNSPINE_VISION_API_BASE", "")
if "://" in _env_api_base:
    _host = _env_api_base.split("://", 1)[1].split("/", 1)[0].split(":", 1)[0]
    if _host:
        LEAK_PATTERNS.append(re.compile(re.escape(_host), re.I))

SYSTEM_PROMPT = """You are a strict, impartial blind pairwise judge comparing two anonymized PDF-to-EPUB conversions (Candidate A vs Candidate B) against a side-by-side image of two representative pages from the source PDF.

You do NOT know which system produced Candidate A or Candidate B. Judge solely on fidelity to the source pages and reflowable EPUB reading quality.

Score BOTH candidates (1-5 integer) on:
- 4 calibrated page-level axes (scored from the 2 shown page excerpts & cross-page seam excerpts):
  1. reading_order: Columns, 2-up spreads, vertical text, captions, footnotes, and cross-page seam paragraph boundaries match natural source order.
  2. reading_experience: Reflowable readability, CJK/Latin spacing, encoding (no mojibake/garbling/TC-SC drift/stray markup/running header-footer leaks).
  3. tables_figures: Tables retain semantic XML <table>/<tr>/<th>/<td> structure & values (vs flattened/image-only/dropped), figures keep [EMBEDDED_IMAGE] + caption. If the shown pages genuinely contain neither tables nor figures and neither candidate hallucinated them, score 5 (tie). If output is empty/unusable, score 1 on ALL axes.
  4. text_completeness: All visible body text preserved without omission, truncation, duplication across seams, or hallucination.
- 1 separate full-book axis:
  5. toc_navigation: Compare the FULL nav.xhtml TOC tree of A vs B against the apparent book structure & headings (cleanliness, missing/spurious chapters, author/subtitle leaks, hierarchy nesting, truncated/corrupted titles). Note this separately from the 4 page axes.

Scale: 1=severely broken, 2=major flaws, 3=acceptable with flaws, 4=good/minor issues, 5=faithful/near-perfect.
Do NOT favor longer outputs unless the extra text belongs on the page. Do NOT favor Candidate A by default. Use "TIE" only when quality is genuinely indistinguishable.
Keep rationale concise (1-2 short sentences citing concrete evidence).

Respond ONLY with valid JSON matching this exact schema:
{
  "winner": "A" | "B" | "TIE",
  "margin": "decisive" | "slight" | "tie",
  "axis_winners": {
    "text_completeness": "A" | "B" | "TIE",
    "reading_order": "A" | "B" | "TIE",
    "tables_figures": "A" | "B" | "TIE",
    "reading_experience": "A" | "B" | "TIE",
    "toc_navigation": "A" | "B" | "TIE"
  },
  "scores_A": {
    "text_completeness": <1-5>,
    "reading_order": <1-5>,
    "tables_figures": <1-5>,
    "reading_experience": <1-5>,
    "toc_navigation": <1-5>
  },
  "scores_B": {
    "text_completeness": <1-5>,
    "reading_order": <1-5>,
    "tables_figures": <1-5>,
    "reading_experience": <1-5>,
    "toc_navigation": <1-5>
  },
  "rationale": "<1-2 concise sentences citing concrete differences>"
}"""


def _local_name(tag: str) -> str:
    return tag.split("}", 1)[-1] if "}" in tag else tag


def _clean_ws(s: str) -> str:
    return " ".join(s.split())


def _render_pdf_png(pdf_path: Path, page_num: int, out_path: Path, dpi: int = 150) -> Path:
    if out_path.is_file() and out_path.stat().st_size > 2000:
        return out_path
    out_path.parent.mkdir(parents=True, exist_ok=True)
    prefix = out_path.with_suffix("")
    subprocess.run(
        [
            "pdftoppm",
            "-png",
            "-r",
            str(dpi),
            "-f",
            str(page_num),
            "-l",
            str(page_num),
            "-singlefile",
            str(pdf_path),
            str(prefix),
        ],
        check=True,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    return out_path


def _make_pair_composite(
    p1_path: Path, p1_num: int, p2_path: Path, p2_num: int, out_path: Path, target_h: int = 960, max_w: int = 1560
) -> Path:
    """Create a crisp side-by-side PNG/JPEG pair canvas so both judges see both pages identically."""
    if out_path.is_file() and out_path.stat().st_size > 2000:
        return out_path
    im1 = Image.open(p1_path).convert("RGB")
    im2 = Image.open(p2_path).convert("RGB")
    hdr_h = 34
    gap = 12
    pad = 8

    def scale_to_h(im: Image.Image, h: int) -> Image.Image:
        ratio = h / im.height
        return im.resize((max(1, int(round(im.width * ratio))), h), Image.Resampling.LANCZOS)

    s1 = scale_to_h(im1, target_h)
    s2 = scale_to_h(im2, target_h)
    total_w = pad * 2 + s1.width + gap + s2.width
    if total_w > max_w:
        shrink = (max_w - pad * 2 - gap) / (s1.width + s2.width)
        s1 = s1.resize((max(1, int(s1.width * shrink)), max(1, int(s1.height * shrink))), Image.Resampling.LANCZOS)
        s2 = s2.resize((max(1, int(s2.width * shrink)), max(1, int(s2.height * shrink))), Image.Resampling.LANCZOS)
        total_w = pad * 2 + s1.width + gap + s2.width
    canvas_h = hdr_h + max(s1.height, s2.height) + pad

    canvas = Image.new("RGB", (total_w, canvas_h), (242, 244, 247))
    draw = ImageDraw.Draw(canvas)
    try:
        font = ImageFont.truetype("/System/Library/Fonts/Helvetica.ttc", 20)
    except Exception:
        font = ImageFont.load_default()

    x1 = pad
    x2 = pad + s1.width + gap
    draw.rectangle([x1, 4, x1 + s1.width, hdr_h - 4], fill=(32, 39, 49))
    draw.rectangle([x2, 4, x2 + s2.width, hdr_h - 4], fill=(32, 39, 49))
    draw.text((x1 + 10, 7), f"Source PDF — Page {p1_num}", fill=(255, 255, 255), font=font)
    draw.text((x2 + 10, 7), f"Source PDF — Page {p2_num}", fill=(255, 255, 255), font=font)
    canvas.paste(s1, (x1, hdr_h))
    canvas.paste(s2, (x2, hdr_h))
    draw.rectangle([x1, hdr_h, x1 + s1.width - 1, hdr_h + s1.height - 1], outline=(160, 165, 175), width=1)
    draw.rectangle([x2, hdr_h, x2 + s2.width - 1, hdr_h + s2.height - 1], outline=(160, 165, 175), width=1)

    out_path.parent.mkdir(parents=True, exist_ok=True)
    if out_path.suffix.lower() in (".jpg", ".jpeg"):
        canvas.save(out_path, format="JPEG", quality=86, optimize=True)
    else:
        canvas.save(out_path, format="PNG", optimize=True)
    return out_path


def _sanitize_alt(alt: str) -> str:
    alt = _clean_ws(alt)
    if not alt:
        return ""
    for pat in LEAK_PATTERNS:
        alt = pat.sub("[redacted]", alt)
    return alt[:90]


def _render_inline_with_noterefs(el: Any) -> str:
    """Serialize inline text while preserving <noteref> links and superscripts neutrally."""
    parts: list[str] = []
    for node in el.descendants:
        if isinstance(node, Comment):
            continue
        if isinstance(node, str):
            # Avoid duplicating text inside already-handled <a>/<sup> tags
            parent_names = {p.name.lower() for p in node.parents if getattr(p, "name", None)}
            if "a" in parent_names and any(
                "noteref" in str(p.get("epub:type", "")).lower() or p.get("role") == "doc-noteref"
                for p in node.parents
                if getattr(p, "name", None) == "a"
            ):
                continue
            parts.append(node)
        elif getattr(node, "name", None) == "a":
            et = str(node.get("epub:type", "")).lower()
            rl = str(node.get("role", "")).lower()
            if "noteref" in et or rl == "doc-noteref":
                parts.append(f"[noteref:{_clean_ws(node.get_text(' ', strip=True))}]")
    return _clean_ws("".join(parts))


def _format_img(im: Any, img_counter: list[int], image_dims: dict[str, tuple[int, int]], doc_path: str) -> str:
    src = im.get("src", "")
    resolved = os.path.normpath(os.path.join(str(Path(doc_path).parent), src)).replace("\\", "/")
    dims = image_dims.get(resolved) or image_dims.get(Path(src).name)
    img_counter[0] += 1
    if dims == (-1, -1):
        dim_str = "vector-SVG"
    elif dims and dims != (0, 0):
        dim_str = f"{dims[0]}x{dims[1]}px"
    else:
        dim_str = "missing"
    alt = _sanitize_alt(im.get("alt") or "")
    alt_s = f' alt="{alt}"' if alt else ""
    return f"[EMBEDDED_IMAGE #{img_counter[0]}: {dim_str}{alt_s}]"


def _normalize_block(el: Any, img_counter: list[int], image_dims: dict[str, tuple[int, int]], doc_path: str) -> str:
    tag = (el.name or "").lower()
    if tag in ("h1", "h2", "h3", "h4", "h5", "h6"):
        txt = _clean_ws(el.get_text(" ", strip=True))
        return f"<{tag}>{txt}</{tag}>" if txt else ""
    if tag == "table":
        parts = []
        cap = el.find("caption", recursive=False)
        if cap:
            ct = _clean_ws(cap.get_text(" ", strip=True))
            if ct:
                parts.append(f"<caption>{ct}</caption>")
        for tr in el.find_all("tr"):
            cells = []
            for cell in tr.find_all(["th", "td"], recursive=False):
                ctag = cell.name.lower()
                ctxt = _clean_ws(cell.get_text(" ", strip=True))
                spans = []
                for attr in ("colspan", "rowspan"):
                    val = cell.get(attr)
                    if val and str(val).isdigit() and int(val) > 1:
                        spans.append(f'{attr}="{val}"')
                sa = (" " + " ".join(spans)) if spans else ""
                cells.append(f"<{ctag}{sa}>{ctxt}</{ctag}>")
            if cells:
                parts.append("<tr>" + "".join(cells) + "</tr>")
        return "<table>" + "".join(parts) + "</table>" if parts else ""
    if tag == "details":
        sum_el = el.find("summary", recursive=False)
        st = _clean_ws(sum_el.get_text(" ", strip=True)) if sum_el else "Details"
        inner_parts = []
        for tbl in el.find_all("table"):
            th = _normalize_block(tbl, img_counter, image_dims, doc_path)
            if th:
                inner_parts.append(th)
        if inner_parts:
            return f"<details><summary>{st}</summary>" + " ".join(inner_parts) + "</details>"
        body_txt = _clean_ws(el.get_text(" ", strip=True))
        if sum_el and body_txt.startswith(st):
            body_txt = body_txt[len(st):].strip()
        return f"<details><summary>{st}</summary>{body_txt[:500]}</details>" if body_txt else ""
    if tag == "figure":
        parts = []
        for im in el.find_all("img"):
            parts.append(_format_img(im, img_counter, image_dims, doc_path))
        for tbl in el.find_all("table"):
            th = _normalize_block(tbl, img_counter, image_dims, doc_path)
            if th:
                parts.append(th)
        for sub_tag in ("math", "pre"):
            for sub in el.find_all(sub_tag):
                st = _clean_ws(sub.get_text(" ", strip=True))
                if st:
                    parts.append(f"<equation>{st}</equation>" if sub_tag == "math" else f"<pre>{st}</pre>")
        cap = el.find("figcaption")
        if cap:
            ct = _clean_ws(cap.get_text(" ", strip=True))
            if ct:
                parts.append(f"<figcaption>{ct}</figcaption>")
        if not parts:
            txt = _clean_ws(el.get_text(" ", strip=True))
            if txt:
                parts.append(f"<p>{txt}</p>")
        return "<figure>" + " ".join(parts) + "</figure>" if parts else ""
    if tag == "math":
        txt = _clean_ws(el.get_text(" ", strip=True))
        return f"<equation>{txt}</equation>" if txt else ""
    if tag == "img":
        return _format_img(el, img_counter, image_dims, doc_path)
    if tag in ("ul", "ol"):
        items = [f"<li>{_clean_ws(li.get_text(' ', strip=True))}</li>" for li in el.find_all("li", recursive=False)]
        items = [x for x in items if x != "<li></li>"]
        return f"<{tag}>" + "".join(items) + f"</{tag}>" if items else ""
    if tag in ("pre", "blockquote"):
        txt = el.get_text("\n", strip=True) if tag == "pre" else _clean_ws(el.get_text(" ", strip=True))
        return f"<{tag}>{txt}</{tag}>" if txt else ""
    if tag == "aside":
        txt = _clean_ws(el.get_text(" ", strip=True))
        has_fn = "footnote" in str(el.get("epub:type", "")).lower() or el.get("role") == "doc-footnote"
        label = "footnote" if has_fn else "aside"
        return f"<{label}>{txt}</{label}>" if txt else ""
    if tag == "p":
        imgs = [_format_img(im, img_counter, image_dims, doc_path) for im in el.find_all("img")]
        txt = _render_inline_with_noterefs(el)
        combined = " ".join(imgs + ([txt] if txt else []))
        return f"<p>{combined}</p>" if combined else ""
    return ""


def extract_epub_anonymized(epub_path: Path) -> dict[str, Any]:
    """Read an EPUB into pure anonymized semantic blocks + full nav.xhtml TOC tree."""
    image_dims: dict[str, tuple[int, int]] = {}
    toc_entries: list[tuple[int, str]] = []
    spine_docs: list[tuple[str, bytes]] = []
    noteref_count = 0
    footnote_count = 0
    table_count = 0
    details_fallback_count = 0

    with zipfile.ZipFile(epub_path) as z:
        names = set(z.namelist())
        for name in sorted(names):
            low = name.lower()
            if low.endswith((".png", ".jpg", ".jpeg", ".webp", ".gif", ".bmp")):
                try:
                    with Image.open(io.BytesIO(z.read(name))) as im:
                        image_dims[name] = im.size
                        image_dims[Path(name).name] = im.size
                except Exception:
                    image_dims[name] = (0, 0)
            elif low.endswith(".svg"):
                image_dims[name] = (-1, -1)

        opf_path = None
        if "META-INF/container.xml" in names:
            croot = ET.fromstring(z.read("META-INF/container.xml"))
            for el in croot.iter():
                if _local_name(el.tag) == "rootfile" and el.attrib.get("full-path"):
                    opf_path = el.attrib["full-path"]
                    break
        if not opf_path:
            opf_path = sorted(n for n in names if n.endswith(".opf"))[0]

        opf_dir = str(Path(opf_path).parent)
        opf_dir = "" if opf_dir == "." else opf_dir
        oroot = ET.fromstring(z.read(opf_path))
        manifest: dict[str, tuple[str, str, str]] = {}
        spine_ids: list[str] = []
        nav_href = None
        for el in oroot.iter():
            ln = _local_name(el.tag)
            if ln == "item":
                iid = el.attrib.get("id", "")
                href = el.attrib.get("href", "")
                mtype = el.attrib.get("media-type", "")
                props = el.attrib.get("properties", "")
                full = os.path.normpath(f"{opf_dir}/{href}" if opf_dir else href).replace("\\", "/")
                manifest[iid] = (full, mtype, props)
                if "nav" in props.split():
                    nav_href = full
            elif ln == "itemref":
                spine_ids.append(el.attrib.get("idref", ""))

        for iid in spine_ids:
            if iid not in manifest:
                continue
            full, mtype, props = manifest[iid]
            if "nav" in props.split():
                continue
            if full in names and ("html" in mtype or full.endswith((".xhtml", ".html", ".htm"))):
                spine_docs.append((full, z.read(full)))

        if nav_href and nav_href in names:
            nsoup = BeautifulSoup(z.read(nav_href), "html.parser")
            toc_nav = None
            for cand in nsoup.find_all("nav"):
                et_attr = str(cand.get("epub:type", "") or cand.get("role", "")).lower()
                if "toc" in et_attr:
                    toc_nav = cand
                    break
            if toc_nav is None:
                toc_nav = nsoup.find("nav")
            if toc_nav:
                def walk_ol(ol: Any, depth: int) -> None:
                    for li in ol.find_all("li", recursive=False):
                        a = li.find("a", recursive=False) or li.find("span", recursive=False)
                        if a:
                            txt = _clean_ws(a.get_text(" ", strip=True))
                            if txt:
                                toc_entries.append((depth, txt))
                        sub = li.find("ol", recursive=False)
                        if sub:
                            walk_ol(sub, depth + 1)

                top_ol = toc_nav.find("ol")
                if top_ol:
                    walk_ol(top_ol, 1)

    blocks: list[str] = []
    plain_blocks: list[str] = []
    img_counter = [0]
    block_tags = {
        "h1", "h2", "h3", "h4", "h5", "h6", "p", "table", "figure",
        "ul", "ol", "pre", "blockquote", "aside", "img", "math", "details",
    }
    container_tags = {"div", "section", "article", "main", "header", "footer"}

    for doc_path, raw in spine_docs:
        soup = BeautifulSoup(raw, "html.parser")
        for c in soup.find_all(string=lambda t: isinstance(t, Comment)):
            c.extract()
        for bad in soup.find_all(["script", "style", "head"]):
            bad.decompose()
        for a in soup.find_all("a"):
            et = str(a.get("epub:type", "")).lower()
            rl = str(a.get("role", "")).lower()
            if "noteref" in et or rl == "doc-noteref":
                noteref_count += 1
        for aside in soup.find_all("aside"):
            if "footnote" in str(aside.get("epub:type", "")).lower() or aside.get("role") == "doc-footnote":
                footnote_count += 1
        details_fallback_count += len(soup.find_all("details"))
        body = soup.find("body") or soup

        def walk(node: Any) -> None:
            nonlocal table_count
            for child in getattr(node, "children", []):
                if not getattr(child, "name", None):
                    continue
                nm = child.name.lower()
                if nm in block_tags:
                    rendered = _normalize_block(child, img_counter, image_dims, doc_path)
                    if rendered:
                        table_count += len(re.findall(r"<table\b", rendered, re.I))
                        blocks.append(rendered)
                        plain_blocks.append(_clean_ws(BeautifulSoup(rendered, "html.parser").get_text(" ", strip=True)))
                elif nm in container_tags and not child.find(list(block_tags | container_tags)):
                    txt = _clean_ws(child.get_text(" ", strip=True))
                    if txt:
                        cls = " ".join(child.get("class") or []).lower()
                        tag_out = "equation" if ("equation" in cls or "math" in cls) else "p"
                        blocks.append(f"<{tag_out}>{txt}</{tag_out}>")
                        plain_blocks.append(txt)
                else:
                    walk(child)

        walk(body)

    unique_imgs = len({k for k in image_dims if "/" in k})
    return {
        "blocks": blocks,
        "plain_blocks": plain_blocks,
        "toc": toc_entries,
        "embedded_image_files": unique_imgs,
        "table_count": table_count,
        "details_fallback_count": details_fallback_count,
        "noteref_count": noteref_count,
        "footnote_count": footnote_count,
        "spine_xhtml_count": len(spine_docs),
    }


def _char_ngrams(text: str, n: int = 4) -> Counter[str]:
    compact = re.sub(r"\s+", "", text.lower())
    if len(compact) < n:
        return Counter([compact]) if compact else Counter()
    return Counter(compact[i : i + n] for i in range(len(compact) - n + 1))


def _page_ref_text(pdf_path: Path, truth: dict[str, Any], page_num: int) -> str:
    """Return reference text for matching EPUB blocks (truth reference_text_pages, else pdftotext)."""
    for rp in truth.get("reference_text_pages", []):
        if rp.get("page_num") == page_num and len((rp.get("text") or "").strip()) >= 120:
            return rp["text"]
    if truth.get("all_pages_clean_text") and len(truth["all_pages_clean_text"]) >= page_num:
        t = truth["all_pages_clean_text"][page_num - 1]
        if isinstance(t, str) and len(t.strip()) >= 120:
            return t
    if not truth.get("is_scanned"):
        res = subprocess.run(
            ["pdftotext", "-f", str(page_num), "-l", str(page_num), str(pdf_path), "-"],
            capture_output=True,
            text=True,
        )
        if res.returncode == 0 and len(res.stdout.strip()) >= 80:
            return res.stdout
    for rp in truth.get("reference_text_pages", []):
        if rp.get("page_num") == page_num and (rp.get("text") or "").strip():
            return rp["text"]
    return ""


def _slice_blocks_for_text(extracted: dict[str, Any], ref_text: str, max_chars: int = 1650) -> tuple[str, tuple[int, int]]:
    """Locate the contiguous block span best covering ref_text, keeping XML tables intact."""
    blocks = extracted["blocks"]
    plain = extracted["plain_blocks"]
    if not blocks:
        return "[EMPTY OUTPUT]", (0, 0)
    ref_ng = _char_ngrams(ref_text, 4)
    if not ref_ng:
        return "\n".join(blocks)[:max_chars], (0, min(len(blocks), 6))

    ref_len = max(200, len(re.sub(r"\s+", "", ref_text)))
    n = len(blocks)
    b_scores: list[float] = []
    b_lens: list[int] = []
    for pb in plain:
        p_compact = re.sub(r"\s+", "", pb.lower())
        bl = len(p_compact)
        b_lens.append(bl)
        if bl < 6:
            b_scores.append(0.0)
            continue
        ng = _char_ngrams(pb, 4)
        overlap = sum((ng & ref_ng).values())
        b_scores.append(overlap / max(1, sum(ng.values())))

    seeds = [i for i, sc in enumerate(b_scores) if sc >= 0.18]
    if not seeds:
        seeds = sorted(range(n), key=lambda i: b_scores[i], reverse=True)[:5]

    best_score = -1.0
    best_span = (0, min(n, 8))
    for start in seeds:
        cur_chars = 0
        end = start
        covered: Counter[str] = Counter()
        while end < n and cur_chars < ref_len * 1.4:
            covered += _char_ngrams(plain[end], 4)
            cur_chars += b_lens[end]
            end += 1
            hit = sum((covered & ref_ng).values())
            rec = hit / max(1, sum(ref_ng.values()))
            prec = hit / max(1, sum(covered.values()))
            f1 = (2 * rec * prec / (rec + prec)) if (rec + prec) > 0 else 0.0
            if f1 > best_score:
                best_score = f1
                best_span = (start, end)
            if cur_chars > ref_len * 1.15 and rec > 0.72:
                break

    lo, hi = best_span
    # Include an immediately adjacent heading/figure/table/caption if it belongs to this page slice
    if lo > 0 and (blocks[lo - 1].startswith(("<h", "<figure", "<table"))):
        lo -= 1
    out = "\n".join(blocks[lo:hi])
    if len(out) > max_chars:
        # Preserve start and end of slice rather than blindly clipping XML tables mid-row when possible
        kept = []
        used = 0
        for b in blocks[lo:hi]:
            if used + len(b) + 1 <= max_chars - 40:
                kept.append(b)
                used += len(b) + 1
            elif not kept:
                kept.append(b[: max_chars - 40] + "...[CUT]")
                break
            else:
                kept.append("...[TRUNCATED]")
                break
        out = "\n".join(kept)
    return out if out.strip() else "[NO MATCHING SLICE]", (lo, hi)


def _extract_seam_excerpt(extracted: dict[str, Any], seam: dict[str, Any], max_chars: int = 420) -> str:
    """Extract candidate block(s) around an unlabeled page seam (tail -> head)."""
    blocks = extracted["blocks"]
    plain = extracted["plain_blocks"]
    tail = _clean_ws(seam.get("tail", ""))
    head = _clean_ws(seam.get("head", ""))
    if not blocks or (not tail and not head):
        return "[NO SEAM DATA]"

    def best_idx(phrase: str) -> tuple[int, float]:
        if not phrase:
            return -1, 0.0
        ng = _char_ngrams(phrase, 3)
        if not ng:
            return -1, 0.0
        best_i, best_sc = -1, 0.0
        denom = max(1, sum(ng.values()))
        for i, pb in enumerate(plain):
            hit = sum((ng & _char_ngrams(pb, 3)).values())
            sc = hit / denom
            if sc > best_sc:
                best_sc = sc
                best_i = i
        return best_i, best_sc

    ti, tsc = best_idx(tail)
    hi, hsc = best_idx(head)
    if tsc < 0.35 and hsc < 0.35:
        return f"[SEAM NOT FOUND IN OUTPUT (tail_match={tsc:.2f}, head_match={hsc:.2f})]"
    indices = [i for i, sc in ((ti, tsc), (hi, hsc)) if sc >= 0.35]
    lo = min(indices)
    hi_i = max(indices)
    if hi_i - lo > 2:
        snippet = f"{blocks[lo]}\n  [...{hi_i - lo - 1} block(s) between...]\n{blocks[hi_i]}"
    else:
        snippet = "\n".join(blocks[lo : hi_i + 1])
    if len(snippet) > max_chars:
        snippet = snippet[: max_chars - 16] + "...[TRUNCATED]"
    return f"[tail_match={tsc:.2f}, head_match={hsc:.2f}, same_block={'YES' if (ti == hi and tsc >= 0.35 and hsc >= 0.35) else 'NO'}]\n{snippet}"


def _pick_unlabeled_seams(truth: dict[str, Any], chosen_pages: list[int], max_seams: int = 2) -> list[dict[str, Any]]:
    """Select up to max_seams seams touching chosen_pages without exposing GT stitch labels."""
    all_seams = []
    for s in truth.get("sample_cross_page_seams", []):
        all_seams.append({"page_from": s.get("page_from"), "page_to": s.get("page_to"), "tail": s.get("tail", ""), "head": s.get("head", "")})
    for s in truth.get("negative_non_stitch_seams", []):
        all_seams.append({"page_from": s.get("page_from"), "page_to": s.get("page_to"), "tail": s.get("tail", ""), "head": s.get("head", "")})
    p_set = set(chosen_pages)
    # Prioritize seams whose page_from is in chosen_pages (deterministic order)
    primary = [s for s in all_seams if s["page_from"] in p_set]
    secondary = [s for s in all_seams if s["page_from"] not in p_set and s["page_to"] in p_set]
    picked: list[dict[str, Any]] = []
    seen: set[tuple[Any, Any, str]] = set()
    for s in primary + secondary:
        key = (s["page_from"], s["page_to"], s["tail"][:16])
        if key in seen:
            continue
        seen.add(key)
        picked.append(s)
        if len(picked) >= max_seams:
            break
    return picked


def _format_candidate_packet(
    extracted: dict[str, Any],
    pdf_path: Path,
    truth: dict[str, Any],
    chosen_pages: list[int],
    seams: list[dict[str, Any]],
) -> str:
    toc_lines = ["  " * (max(1, d) - 1) + f"- {t}" for d, t in extracted["toc"]]
    toc_str = "\n".join(toc_lines) if toc_lines else "  [EMPTY TOC]"
    parts = [
        "=== FULL-BOOK STATS ===",
        f"Spine XHTML files: {extracted['spine_xhtml_count']} | HTML <table>: {extracted['table_count']} | "
        f"<details> fallbacks: {extracted['details_fallback_count']} | Embedded images: {extracted['embedded_image_files']} | "
        f"<noteref>/<footnote>: {extracted['noteref_count']}/{extracted['footnote_count']} | TOC entries: {len(extracted['toc'])}",
        "=== FULL nav.xhtml TOC TREE ===",
        toc_str,
    ]
    for pn in chosen_pages:
        ref = _page_ref_text(pdf_path, truth, pn)
        sliced, _ = _slice_blocks_for_text(extracted, ref, max_chars=1500)
        parts.append(f"=== PAGE {pn} EXCERPT ===\n{sliced}")
    for s in seams:
        ex = _extract_seam_excerpt(extracted, s, max_chars=380)
        parts.append(f"=== BOUNDARY p{s['page_from']}->p{s['page_to']} (tail='{s['tail'][:24]}' | head='{s['head'][:24]}') ===\n{ex}")

    text = "\n".join(parts)
    # Final scrub of any accidental path/tool strings in metadata/alt/comments
    for pat in LEAK_PATTERNS:
        if pat.search(text):
            raise RuntimeError(f"ANONYMIZATION LEAK detected matching {pat.pattern!r} in packet for {pdf_path.name}!")
    return text


def _load_book_scores(scores_path: Path) -> dict[str, dict[str, Any]]:
    data = json.loads(scores_path.read_text(encoding="utf-8"))
    return {b["book_id"]: b for b in data["books"]}


def cmd_prepare(_args: argparse.Namespace) -> None:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    PAGES_DIR.mkdir(parents=True, exist_ok=True)
    PACKETS_DIR.mkdir(parents=True, exist_ok=True)
    (PACKETS_DIR / "meta_o1").mkdir(parents=True, exist_ok=True)
    (PACKETS_DIR / "meta_o2").mkdir(parents=True, exist_ok=True)
    (PACKETS_DIR / "gemini_blind").mkdir(parents=True, exist_ok=True)

    split = json.loads(DEV_SPLIT_PATH.read_text(encoding="utf-8"))
    dev_b = split["dev_B"]["book_ids"]
    assert len(dev_b) == 10, f"Expected 10 dev-B books, got {len(dev_b)}"

    manifest_books = []
    parity_checks = []
    for idx, bid in enumerate(dev_b, start=1):
        plan = DEVB_PAGE_PLAN[bid]
        chosen_pages = plan["pages"]
        pdf_path = DEV_CORPUS_DIR / f"{bid}.pdf"
        truth = json.loads((DEV_CORPUS_DIR / f"{bid}.truth.json").read_text(encoding="utf-8"))
        wavec_epub = WAVEC_DIR / "epubs" / f"{bid}.epub"
        base_epub = BASE_DIR / "epubs" / f"{bid}.epub"
        assert wavec_epub.is_file() and base_epub.is_file(), f"Missing EPUB for {bid}"

        # Render full-res individual PNGs + side-by-side JPEG (Meta) + PNG (Gemini)
        p1_png = _render_pdf_png(pdf_path, chosen_pages[0], PAGES_DIR / f"{bid}_p{chosen_pages[0]}.png", dpi=150)
        p2_png = _render_pdf_png(pdf_path, chosen_pages[1], PAGES_DIR / f"{bid}_p{chosen_pages[1]}.png", dpi=150)
        pair_jpg = _make_pair_composite(p1_png, chosen_pages[0], p2_png, chosen_pages[1], PAGES_DIR / f"{bid}_pair.jpg", target_h=920, max_w=1480)
        pair_png = _make_pair_composite(p1_png, chosen_pages[0], p2_png, chosen_pages[1], PAGES_DIR / f"{bid}_pair.png", target_h=960, max_w=1560)

        seams = _pick_unlabeled_seams(truth, chosen_pages, max_seams=2)
        ext_w = extract_epub_anonymized(wavec_epub)
        ext_b = extract_epub_anonymized(base_epub)

        # Verify XML <table> count parity directly against raw ZIP XHTML
        def raw_table_count(ep: Path) -> int:
            cnt = 0
            with zipfile.ZipFile(ep) as z:
                for n in z.namelist():
                    if n.endswith(".xhtml") and "nav" not in n.lower():
                        soup = BeautifulSoup(z.read(n), "html.parser")
                        cnt += len(soup.find_all("table"))
            return cnt

        raw_wt = raw_table_count(wavec_epub)
        raw_bt = raw_table_count(base_epub)
        parity_checks.append((bid, ext_w["table_count"], raw_wt, ext_b["table_count"], raw_bt))

        txt_w = _format_candidate_packet(ext_w, pdf_path, truth, chosen_pages, seams)
        txt_b = _format_candidate_packet(ext_b, pdf_path, truth, chosen_pages, seams)

        hdr_common = (
            f"LANG: {truth['lang']} | SCANNED: {bool(truth.get('is_scanned'))} | "
            f"TWO_UP_SPREAD: {bool(truth.get('is_two_up_spread'))} | "
            f"TOTAL_PDF_PAGES: {truth['pages']} (logical: {truth.get('logical_pages', truth['pages'])}) | "
            f"SHOWN_PAGES: {chosen_pages[0]}, {chosen_pages[1]}\n"
        )
        # Order 1: A = WAVEC, B = BASE-v2.1; Order 2: A = BASE-v2.1, B = WAVEC
        o1_txt = (
            hdr_common
            + f"\n#################### CANDIDATE A ####################\n{txt_w}\n"
            + f"\n#################### CANDIDATE B ####################\n{txt_b}\n"
        )
        o2_txt = (
            hdr_common
            + f"\n#################### CANDIDATE A ####################\n{txt_b}\n"
            + f"\n#################### CANDIDATE B ####################\n{txt_w}\n"
        )
        (PACKETS_DIR / "meta_o1" / f"{bid}.txt").write_text(o1_txt, encoding="utf-8")
        (PACKETS_DIR / "meta_o2" / f"{bid}.txt").write_text(o2_txt, encoding="utf-8")

        manifest_books.append({
            "idx": idx,
            "book_id": bid,
            "lang": truth["lang"],
            "is_scanned": bool(truth.get("is_scanned")),
            "is_two_up_spread": bool(truth.get("is_two_up_spread")),
            "scan_authenticity": truth.get("scan_authenticity"),
            "pages": truth["pages"],
            "logical_pages": truth.get("logical_pages", truth["pages"]),
            "chosen_pages": chosen_pages,
            "page_plan_notes": plan["notes"],
            "seams_shown": [{"page_from": s["page_from"], "page_to": s["page_to"]} for s in seams],
            "p1_png": str(p1_png),
            "p2_png": str(p2_png),
            "pair_jpg": str(pair_jpg),
            "pair_png": str(pair_png),
            "o1_packet": str(PACKETS_DIR / "meta_o1" / f"{bid}.txt"),
            "o2_packet": str(PACKETS_DIR / "meta_o2" / f"{bid}.txt"),
            "wavec_chars": len(txt_w),
            "base_chars": len(txt_b),
            "wavec_toc_count": len(ext_w["toc"]),
            "base_toc_count": len(ext_b["toc"]),
            "wavec_tables": ext_w["table_count"],
            "base_tables": ext_b["table_count"],
        })

    # Create randomized, strictly blinded Gemini packets (Batch 1 = 10 books random A/B; Batch 2 = swapped)
    rng = random.Random(2026122021)
    b1_items = []
    b2_items = []
    for mb in manifest_books:
        first_order = rng.choice([1, 2])
        second_order = 2 if first_order == 1 else 1
        b1_items.append((mb, first_order))
        b2_items.append((mb, second_order))
    rng.shuffle(b1_items)
    rng.shuffle(b2_items)

    blind_key: list[dict[str, Any]] = []
    pid_counter = 0
    for batch_num, batch_list in ((1, b1_items), (2, b2_items)):
        for mb, order_num in batch_list:
            pid_counter += 1
            code = f"G{pid_counter:02d}"
            raw_txt = Path(mb[f"o{order_num}_packet"]).read_text(encoding="utf-8")
            pkt_path = PACKETS_DIR / "gemini_blind" / f"{code}.txt"
            pkt_path.write_text(f"BLIND_ID: {code} | IMAGE_P1: {mb['p1_png']} | IMAGE_P2: {mb['p2_png']} | PAIR_IMAGE: {mb['pair_png']}\n" + raw_txt, encoding="utf-8")
            blind_key.append({
                "blind_id": code,
                "batch": batch_num,
                "book_id": mb["book_id"],
                "order_num": order_num,  # 1: A=WAVEC,B=BASE ; 2: A=BASE,B=WAVEC
                "A_sys": "WAVEC" if order_num == 1 else "BASE",
                "B_sys": "BASE" if order_num == 1 else "WAVEC",
                "packet_path": str(pkt_path),
                "p1_png": mb["p1_png"],
                "p2_png": mb["p2_png"],
                "pair_png": mb["pair_png"],
            })

    MANIFEST_PATH.write_text(json.dumps(manifest_books, ensure_ascii=False, indent=2), encoding="utf-8")
    KEY_PATH.write_text(json.dumps(blind_key, ensure_ascii=False, indent=2), encoding="utf-8")

    # Summary print (does NOT expose Gxx -> WAVEC/BASE mapping)
    print(f"Prepared {len(manifest_books)} dev-B books x 2 orders = 20 Meta + 20 Gemini blind packets.")
    print("XML <table> extraction parity (extracted vs raw XHTML):")
    for bid, ew, rw, eb, rb in parity_checks:
        ok = "OK" if (ew == rw and eb == rb) else "MISMATCH"
        print(f"  {bid}: WAVEC {ew}/{rw}, BASE {eb}/{rb} [{ok}]")
    assert all(ew == rw and eb == rb for _, ew, rw, eb, rb in parity_checks), "XML table parity mismatch!"
    avg_chars = sum(m["wavec_chars"] + m["base_chars"] for m in manifest_books) / len(manifest_books)
    max_chars = max(m["wavec_chars"] + m["base_chars"] for m in manifest_books)
    print(f"Packet body chars (A+B): avg={avg_chars:.0f}, max={max_chars}")
    print("Leak scan: PASS (0 hits across all 20 packets).")


def _parse_json_object(content: str) -> dict[str, Any]:
    s = content.strip()
    if s.startswith("```"):
        s = re.sub(r"^```(?:json)?\s*", "", s)
        s = re.sub(r"\s*```$", "", s)
    try:
        obj = json.loads(s)
        if isinstance(obj, dict):
            return obj
    except json.JSONDecodeError:
        pass
    m = re.search(r"\{.*\}", s, re.DOTALL)
    if m:
        return json.loads(m.group(0))
    raise ValueError(f"Cannot parse JSON: {s[:200]}")


META_LEAN_SYSTEM_PROMPT = """Blind PDF-to-EPUB pairwise judge. Think very briefly (<300 reasoning tokens). Compare A vs B vs source 2-page image. Ignore order/length. TIE only if indistinguishable. Empty/unusable=1 all axes.
4 calibrated page axes (1-5): ro=reading_order (cols/2up/vertical/seams), re=reading_experience (spacing/CJK/H-F), tf=tables_figures (XML table/img+cap; 5 if none), tc=text_completeness.
Separate full-book axis: tn=toc_navigation (full nav.xhtml tree cleanliness/nesting/accuracy vs book structure).
Return ONLY compact JSON:
{"w":"A"|"B"|"TIE","m":"decisive"|"slight"|"tie","aw":{"tc":"A|B|TIE","ro":"A|B|TIE","tf":"A|B|TIE","re":"A|B|TIE","tn":"A|B|TIE"},"sA":{"tc":1-5,"ro":1-5,"tf":1-5,"re":1-5,"tn":1-5},"sB":{"tc":1-5,"ro":1-5,"tf":1-5,"re":1-5,"tn":1-5},"r":"<=16 words concrete reason"}"""

META_LEAN_DIR = OUT_DIR / "meta_lean"


def _expand_compact_verdict(v: dict[str, Any]) -> dict[str, Any]:
    if "winner" in v and "scores_A" in v:
        return v
    kmap = {
        "tc": "text_completeness",
        "ro": "reading_order",
        "tf": "tables_figures",
        "re": "reading_experience",
        "tn": "toc_navigation",
    }
    return {
        "winner": v["w"],
        "margin": v.get("m", ""),
        "axis_winners": {kmap[k]: val for k, val in v["aw"].items()},
        "scores_A": {kmap[k]: int(val) for k, val in v["sA"].items()},
        "scores_B": {kmap[k]: int(val) for k, val in v["sB"].items()},
        "rationale": v.get("r", ""),
    }


def _trim_packet_for_budget(raw_pkt: str, prose_cap: int = 680, media_cap: int = 1050, seam_cap: int = 230) -> str:
    """Trim page excerpts & seams symmetrically while keeping full nav.xhtml TOC & XML tables intact."""
    lines = raw_pkt.splitlines()
    out: list[str] = []
    section = ""
    buf: list[str] = []

    def flush() -> None:
        nonlocal buf
        if not buf:
            return
        body = "\n".join(buf)
        if section.startswith("=== PAGE "):
            cap = media_cap if ("<table" in body or "<figure" in body or "[EMBEDDED_IMAGE" in body) else prose_cap
            if len(body) > cap:
                body = body[:cap].rsplit("\n", 1)[0] if "\n" in body[:cap] else body[:cap]
                body += "\n...[CUT]"
        elif section.startswith("=== BOUNDARY "):
            if len(body) > seam_cap:
                body = body[:seam_cap] + "...[CUT]"
        out.append(body)
        buf = []

    for ln in lines:
        if ln.startswith("=== ") or ln.startswith("####"):
            flush()
            section = ln
            out.append(ln)
        else:
            buf.append(ln)
    flush()
    return "\n".join(out)


def cmd_prepare_meta_lean(_args: argparse.Namespace) -> None:
    manifest = json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))
    (META_LEAN_DIR / "o1").mkdir(parents=True, exist_ok=True)
    (META_LEAN_DIR / "o2").mkdir(parents=True, exist_ok=True)
    (META_LEAN_DIR / "img").mkdir(parents=True, exist_ok=True)
    total_chars = 0
    for mb in manifest:
        bid = mb["book_id"]
        p1, p2 = Path(mb["p1_png"]), Path(mb["p2_png"])
        c1, c2 = mb["chosen_pages"]
        ljpg = META_LEAN_DIR / "img" / f"{bid}_pair.jpg"
        if ljpg.exists():
            ljpg.unlink()
        _make_pair_composite(p1, c1, p2, c2, ljpg, target_h=540, max_w=768)
        for o in (1, 2):
            raw = Path(mb[f"o{o}_packet"]).read_text(encoding="utf-8")
            trimmed = _trim_packet_for_budget(raw, prose_cap=400, media_cap=750, seam_cap=160)
            for pat in LEAK_PATTERNS:
                if pat.search(trimmed):
                    raise RuntimeError(f"Leak in meta_lean {bid} o{o}: {pat.pattern}")
            (META_LEAN_DIR / f"o{o}" / f"{bid}.txt").write_text(trimmed, encoding="utf-8")
            if o == 1:
                total_chars += len(trimmed)
        im = Image.open(ljpg)
        print(f"  {bid:28s} lean_chars={len(trimmed):4d} img={im.size[0]}x{im.size[1]} ({ljpg.stat().st_size//1024}KB)")
    print(f"Prepared meta_lean packets: avg_chars={total_chars/len(manifest):.0f}, 0 leak hits.")


def _validate_verdict(v: dict[str, Any]) -> None:
    if v.get("winner") not in ("A", "B", "TIE"):
        raise ValueError(f"Invalid winner: {v.get('winner')}")
    aw = v.get("axis_winners") or {}
    for ax in ALL_AXES:
        if aw.get(ax) not in ("A", "B", "TIE"):
            raise ValueError(f"Invalid axis_winners[{ax}]: {aw.get(ax)}")
    for side in ("scores_A", "scores_B"):
        sc = v.get(side) or {}
        for ax in ALL_AXES:
            val = sc.get(ax)
            if not isinstance(val, int) or not (1 <= val <= 5):
                raise ValueError(f"Invalid {side}[{ax}]: {val}")


def _exp_spend_so_far() -> tuple[float, int]:
    if not api_client.SPEND_LOG.is_file():
        return 0.0, 0
    total = 0.0
    calls = 0
    for line in api_client.SPEND_LOG.read_text(encoding="utf-8", errors="ignore").splitlines():
        if not line.strip():
            continue
        try:
            r = json.loads(line)
        except Exception:
            continue
        if r.get("exp_id") == EXP_ID:
            total += float(r.get("cost_usd", 0.0) or 0.0)
            if r.get("status") == 200:
                calls += 1
    return total, calls


def _load_done_ids(jsonl_path: Path, key: str) -> set[str]:
    done: set[str] = set()
    if not jsonl_path.is_file():
        return done
    for line in jsonl_path.read_text(encoding="utf-8").splitlines():
        if not line.strip():
            continue
        try:
            r = json.loads(line)
            if r.get("ok") and r.get(key):
                done.add(r[key])
        except Exception:
            continue
    return done


def _append_jsonl(path: Path, rec: dict[str, Any]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("a", encoding="utf-8") as f:
        f.write(json.dumps(rec, ensure_ascii=False) + "\n")
        f.flush()


def cmd_run_meta(args: argparse.Namespace) -> None:
    manifest = json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))
    env = api_client._load_dotenv()
    resolved = api_client.resolve_vision_model(META_MODEL_SUFFIX, env)
    assert resolved.endswith(META_MODEL_SUFFIX)
    print(f"Resolved judge model suffix={META_MODEL_SUFFIX} (prefix dynamically pinned from env).")

    done = _load_done_ids(META_JSONL, "eval_id")
    tasks: list[tuple[dict[str, Any], int, str]] = []
    for mb in manifest:
        for order_num in (1, 2):
            eval_id = f"{mb['book_id']}__order{order_num}"
            if eval_id not in done:
                tasks.append((mb, order_num, eval_id))

    if args.probe_one:
        tasks = tasks[:1]
    elif args.limit > 0:
        tasks = tasks[: args.limit]

    spent, ok_calls = _exp_spend_so_far()
    print(f"[META] pending={len(tasks)} done={len(done)} exp_spend=${spent:.4f} / ${MAX_EXP_SPEND_USD:.3f} ({ok_calls} ok calls)")

    last_start = 0.0
    backoff_429 = [30, 60, 120]

    for idx, (mb, order_num, eval_id) in enumerate(tasks, start=1):
        spent, ok_calls = _exp_spend_so_far()
        avg_cost = 0.019 if ok_calls == 0 else (spent / ok_calls)
        # Use conservative $0.018 floor when estimating next call on lean format
        est_next = 0.020 if args.lean else max(0.018, avg_cost)
        if spent + est_next > MAX_EXP_SPEND_USD:
            raise RuntimeError(
                f"ABORT: projected spend ${spent + est_next:.4f} exceeds local cap ${MAX_EXP_SPEND_USD:.3f}"
            )

        if args.lean:
            img_path = META_LEAN_DIR / "img" / f"{mb['book_id']}_pair.jpg"
            pkt_text = (META_LEAN_DIR / f"o{order_num}" / f"{mb['book_id']}.txt").read_text(encoding="utf-8")
            sys_prompt = META_LEAN_SYSTEM_PROMPT
        else:
            img_path = Path(mb["pair_jpg"])
            pkt_text = Path(mb[f"o{order_num}_packet"]).read_text(encoding="utf-8")
            sys_prompt = SYSTEM_PROMPT
        img_url = api_client.encode_image_data_url(img_path.read_bytes(), mime="image/jpeg")
        # Final runtime leak guard before sending over API
        for pat in LEAK_PATTERNS:
            if pat.search(pkt_text):
                raise RuntimeError(f"Runtime leak guard triggered for {eval_id}")

        messages = [
            {"role": "system", "content": sys_prompt},
            {
                "role": "user",
                "content": [
                    {"type": "image_url", "image_url": {"url": img_url}},
                    {"type": "text", "text": pkt_text},
                ],
            },
        ]

        res = None
        last_err = None
        attempts = 0
        for attempt in range(4):
            attempts = attempt + 1
            now = time.monotonic()
            if last_start > 0 and (now - last_start) < MIN_INTERVAL_S:
                time.sleep(MIN_INTERVAL_S - (now - last_start))
            last_start = time.monotonic()
            try:
                res = api_client.chat_completion(
                    exp_id=EXP_ID,
                    model=META_MODEL_SUFFIX,
                    messages=messages,
                    reasoning_effort=args.reasoning_effort,
                    max_tokens=args.max_tokens,
                    temperature=0.0,
                    response_format={"type": "json_object"},
                    timeout_s=180,
                    min_interval_s=0.0,
                    max_retries=0,  # handled explicitly below with 30/60/120s backoff
                )
                break
            except Exception as e:
                last_err = str(e)
                if "HTTP 429" in last_err and attempt < len(backoff_429):
                    wait_s = backoff_429[attempt]
                    print(f"  [429] attempt {attempt+1}, sleeping {wait_s}s...", flush=True)
                    time.sleep(wait_s)
                    continue
                if any(f"HTTP {c}" in last_err for c in (500, 502, 503, 504)) and attempt < 2:
                    wait_s = 20 * (attempt + 1)
                    print(f"  [TRANSIENT] {last_err[:60]}, sleeping {wait_s}s...", flush=True)
                    time.sleep(wait_s)
                    continue
                break

        if res is None:
            rec = {
                "eval_id": eval_id,
                "book_id": mb["book_id"],
                "order_num": order_num,
                "A_sys": "WAVEC" if order_num == 1 else "BASE",
                "B_sys": "BASE" if order_num == 1 else "WAVEC",
                "ok": False,
                "error": last_err,
                "attempts": attempts,
                "ts_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
            }
            _append_jsonl(META_JSONL, rec)
            print(f"  [{idx}/{len(tasks)}] {eval_id} -> ERR: {last_err[:80]}", flush=True)
            continue

        parsed_raw = _parse_json_object(res["content"])
        parsed = _expand_compact_verdict(parsed_raw)
        _validate_verdict(parsed)
        raw_w = parsed["winner"]
        A_sys = "WAVEC" if order_num == 1 else "BASE"
        B_sys = "BASE" if order_num == 1 else "WAVEC"
        mapped_w = A_sys if raw_w == "A" else (B_sys if raw_w == "B" else "TIE")
        rec = {
            "eval_id": eval_id,
            "book_id": mb["book_id"],
            "order_num": order_num,
            "A_sys": A_sys,
            "B_sys": B_sys,
            "judge_family": "meta",
            "judge_model_suffix": META_MODEL_SUFFIX,
            "ok": True,
            "raw_winner": raw_w,
            "mapped_winner": mapped_w,
            "verdict": parsed,
            "prompt_tokens": res["prompt_tokens"],
            "completion_tokens": res["completion_tokens"],
            "reasoning_tokens": res["reasoning_tokens"],
            "cost_usd": round(res["cost_usd"], 6),
            "latency_ms": res["latency_ms"],
            "finish_reason": res["finish_reason"],
            "attempts": attempts,
            "ts_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        }
        _append_jsonl(META_JSONL, rec)
        spent_now, _ = _exp_spend_so_far()
        print(
            f"  [{idx}/{len(tasks)}] {eval_id} -> {raw_w}->{mapped_w} | "
            f"pt={res['prompt_tokens']} ct={res['completion_tokens']} rt={res['reasoning_tokens']} "
            f"${res['cost_usd']:.5f} (cum=${spent_now:.4f}) {res['latency_ms']}ms",
            flush=True,
        )


def _rankdata(vals: list[float]) -> list[float]:
    n = len(vals)
    order = sorted(range(n), key=lambda i: vals[i])
    ranks = [0.0] * n
    i = 0
    while i < n:
        j = i
        while j + 1 < n and vals[order[j + 1]] == vals[order[i]]:
            j += 1
        avg_r = (i + j) / 2.0 + 1.0
        for k in range(i, j + 1):
            ranks[order[k]] = avg_r
        i = j + 1
    return ranks


def _pearson(xs: list[float], ys: list[float]) -> float:
    n = len(xs)
    if n < 2:
        return 0.0
    mx = sum(xs) / n
    my = sum(ys) / n
    num = sum((x - mx) * (y - my) for x, y in zip(xs, ys))
    dx = math.sqrt(sum((x - mx) ** 2 for x in xs))
    dy = math.sqrt(sum((y - my) ** 2 for y in ys))
    return (num / (dx * dy)) if (dx > 0 and dy > 0) else 0.0


def _spearman(xs: list[float], ys: list[float]) -> float:
    return _pearson(_rankdata(xs), _rankdata(ys))


def _cohens_kappa(xs: list[str], ys: list[str]) -> float:
    n = len(xs)
    if n == 0:
        return 0.0
    po = sum(1 for a, b in zip(xs, ys) if a == b) / n
    labels = sorted(set(xs) | set(ys))
    pe = sum((xs.count(lb) / n) * (ys.count(lb) / n) for lb in labels)
    if abs(1.0 - pe) < 1e-12:
        return 1.0 if abs(po - 1.0) < 1e-12 else 0.0
    return (po - pe) / (1.0 - pe)


def _unmask_family(records: list[dict[str, Any]], key_by_blind: dict[str, dict[str, Any]] | None = None) -> dict[str, dict[int, dict[str, Any]]]:
    out: dict[str, dict[int, dict[str, Any]]] = {}
    for r in records:
        if not r.get("ok"):
            continue
        if key_by_blind is not None:
            meta = key_by_blind[r["blind_id"]]
            bid = meta["book_id"]
            onum = meta["order_num"]
            A_sys = meta["A_sys"]
            B_sys = meta["B_sys"]
        else:
            bid = r["book_id"]
            onum = int(r["order_num"])
            A_sys = r["A_sys"]
            B_sys = r["B_sys"]
        v = r["verdict"]
        _validate_verdict(v)
        rw = v["winner"]
        mw = A_sys if rw == "A" else (B_sys if rw == "B" else "TIE")
        axis_mapped = {}
        for ax in ALL_AXES:
            aw = v["axis_winners"][ax]
            axis_mapped[ax] = A_sys if aw == "A" else (B_sys if aw == "B" else "TIE")
        s_w = v["scores_A"] if A_sys == "WAVEC" else v["scores_B"]
        s_b = v["scores_B"] if A_sys == "WAVEC" else v["scores_A"]
        out.setdefault(bid, {})[onum] = {
            "raw_winner": rw,
            "mapped_winner": mw,
            "margin": v.get("margin", ""),
            "axis_mapped": axis_mapped,
            "scores_WAVEC": s_w,
            "scores_BASE": s_b,
            "rationale": v.get("rationale", ""),
            "cost_usd": float(r.get("cost_usd", 0.0) or 0.0),
            "latency_ms": int(r.get("latency_ms", 0) or 0),
        }
    return out


def _consistent_verdict(w1: str, w2: str) -> str:
    if w1 == w2:
        return w1  # WAVEC, BASE, or TIE
    return "Pos-Inc"


def cmd_report(_args: argparse.Namespace) -> None:
    manifest = json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))
    blind_key = json.loads(KEY_PATH.read_text(encoding="utf-8"))
    key_by_blind = {k["blind_id"]: k for k in blind_key}

    meta_rows = [json.loads(l) for l in META_JSONL.read_text(encoding="utf-8").splitlines() if l.strip()]
    gem_rows = [json.loads(l) for l in GEMINI_JSONL.read_text(encoding="utf-8").splitlines() if l.strip()]
    meta_ok = [r for r in meta_rows if r.get("ok")]
    gem_ok = [r for r in gem_rows if r.get("ok")]
    assert len(meta_ok) == 20, f"Expected 20 OK Meta rows, got {len(meta_ok)}"
    assert len(gem_ok) == 20, f"Expected 20 OK Gemini rows, got {len(gem_ok)}"

    m_data = _unmask_family(meta_ok, None)
    g_data = _unmask_family(gem_ok, key_by_blind)

    b_r1 = _load_book_scores(BASE_DIR / "scores.json")
    w_r1 = _load_book_scores(WAVEC_DIR / "scores.json")
    b_r2 = _load_book_scores(BASE_R2_DIR / "scores.json") if (BASE_R2_DIR / "scores.json").is_file() else {}
    w_r2 = _load_book_scores(WAVEC_R2_DIR / "scores.json") if (WAVEC_R2_DIR / "scores.json").is_file() else {}

    def fam_stats(data: dict[str, dict[int, dict[str, Any]]]) -> dict[str, Any]:
        pos_c = Counter()
        verdicts = {}
        axis_wtl = {ax: Counter() for ax in ALL_AXES}
        axis_deltas = {ax: [] for ax in ALL_AXES}
        consistent = 0
        for mb in manifest:
            bid = mb["book_id"]
            o1, o2 = data[bid][1], data[bid][2]
            pos_c[o1["raw_winner"]] += 1
            pos_c[o2["raw_winner"]] += 1
            cv = _consistent_verdict(o1["mapped_winner"], o2["mapped_winner"])
            verdicts[bid] = cv
            if cv != "Pos-Inc":
                consistent += 1
            for ax in ALL_AXES:
                acv = _consistent_verdict(o1["axis_mapped"][ax], o2["axis_mapped"][ax])
                axis_wtl[ax][acv] += 1
                d1 = o1["scores_WAVEC"][ax] - o1["scores_BASE"][ax]
                d2 = o2["scores_WAVEC"][ax] - o2["scores_BASE"][ax]
                axis_deltas[ax].append((d1 + d2) / 2.0)
        vc = Counter(verdicts.values())
        return {
            "pos_c": dict(pos_c),
            "verdicts": verdicts,
            "vc": dict(vc),
            "consistent": consistent,
            "axis_wtl": {ax: dict(c) for ax, c in axis_wtl.items()},
            "axis_mean_delta": {ax: round(sum(vs) / len(vs), 3) for ax, vs in axis_deltas.items()},
        }

    ms = fam_stats(m_data)
    gs = fam_stats(g_data)

    # Cross-family agreement
    mv_list = [ms["verdicts"][mb["book_id"]] for mb in manifest]
    gv_list = [gs["verdicts"][mb["book_id"]] for mb in manifest]
    exact_agree = sum(1 for a, b in zip(mv_list, gv_list) if a == b)
    kappa_4 = _cohens_kappa(mv_list, gv_list)
    # 3-class (merge TIE & Pos-Inc as Non-Directional)
    def fold3(x: str) -> str:
        return x if x in ("WAVEC", "BASE") else "TIE/INC"
    kappa_3 = _cohens_kappa([fold3(x) for x in mv_list], [fold3(x) for x in gv_list])
    agree_3 = sum(1 for a, b in zip(mv_list, gv_list) if fold3(a) == fold3(b))

    # Axis-level agreement (exact consistent verdict)
    axis_agree = {}
    for ax in ALL_AXES:
        ma = [_consistent_verdict(m_data[mb["book_id"]][1]["axis_mapped"][ax], m_data[mb["book_id"]][2]["axis_mapped"][ax]) for mb in manifest]
        ga = [_consistent_verdict(g_data[mb["book_id"]][1]["axis_mapped"][ax], g_data[mb["book_id"]][2]["axis_mapped"][ax]) for mb in manifest]
        axis_agree[ax] = {
            "exact": sum(1 for a, b in zip(ma, ga) if a == b),
            "kappa": round(_cohens_kappa(ma, ga), 3),
        }

    # Correlation with eval-ruler-v2.1 delta (R1 exact EPUBs compared + 2x mean context)
    r1_deltas = [w_r1[mb["book_id"]]["book_composite_100"] - b_r1[mb["book_id"]]["book_composite_100"] for mb in manifest]
    r1_toc_deltas = [w_r1[mb["book_id"]]["toc_chapter_f1"] - b_r1[mb["book_id"]]["toc_chapter_f1"] for mb in manifest]
    mean2x_deltas = []
    if b_r2 and w_r2:
        for mb in manifest:
            bid = mb["book_id"]
            bm = 0.5 * (b_r1[bid]["book_composite_100"] + b_r2[bid]["book_composite_100"])
            wm = 0.5 * (w_r1[bid]["book_composite_100"] + w_r2[bid]["book_composite_100"])
            mean2x_deltas.append(wm - bm)

    def cal4_delta(data: dict[str, dict[int, dict[str, Any]]], bid: str) -> float:
        vals = []
        for onum in (1, 2):
            for ax in CALIBRATED_AXES:
                vals.append(data[bid][onum]["scores_WAVEC"][ax] - data[bid][onum]["scores_BASE"][ax])
        return sum(vals) / len(vals)

    def toc_delta(data: dict[str, dict[int, dict[str, Any]]], bid: str) -> float:
        return 0.5 * (
            (data[bid][1]["scores_WAVEC"]["toc_navigation"] - data[bid][1]["scores_BASE"]["toc_navigation"])
            + (data[bid][2]["scores_WAVEC"]["toc_navigation"] - data[bid][2]["scores_BASE"]["toc_navigation"])
        )

    def ord_verdict(v: str) -> float:
        return 1.0 if v == "WAVEC" else (-1.0 if v == "BASE" else 0.0)

    m_cal4 = [cal4_delta(m_data, mb["book_id"]) for mb in manifest]
    g_cal4 = [cal4_delta(g_data, mb["book_id"]) for mb in manifest]
    m_toc = [toc_delta(m_data, mb["book_id"]) for mb in manifest]
    g_toc = [toc_delta(g_data, mb["book_id"]) for mb in manifest]
    m_ord = [ord_verdict(ms["verdicts"][mb["book_id"]]) for mb in manifest]
    g_ord = [ord_verdict(gs["verdicts"][mb["book_id"]]) for mb in manifest]

    total_meta_cost, ok_meta_calls = _exp_spend_so_far()
    avg_meta_lat = sum(r.get("latency_ms", 0) for r in meta_ok) / len(meta_ok) / 1000.0
    pos_flip_details = []
    for fam_name, data in (("Meta", m_data), ("Gemini", g_data)):
        for mb in manifest:
            bid = mb["book_id"]
            if data[bid][1]["mapped_winner"] != data[bid][2]["mapped_winner"]:
                pos_flip_details.append((fam_name, bid, data[bid][1]["mapped_winner"], data[bid][2]["mapped_winner"]))

    summary = {
        "meta_stats": ms,
        "gemini_stats": gs,
        "cross_family": {
            "exact_agree": exact_agree,
            "pct_agree": round(100.0 * exact_agree / 10.0, 1),
            "kappa_4class": round(kappa_4, 3),
            "agree_3class": agree_3,
            "kappa_3class": round(kappa_3, 3),
            "axis_agree": axis_agree,
        },
        "correlations": {
            "meta_cal4_vs_r1_ruler": {"spearman": round(_spearman(m_cal4, r1_deltas), 3), "pearson": round(_pearson(m_cal4, r1_deltas), 3)},
            "gemini_cal4_vs_r1_ruler": {"spearman": round(_spearman(g_cal4, r1_deltas), 3), "pearson": round(_pearson(g_cal4, r1_deltas), 3)},
            "meta_ord_vs_r1_ruler": {"spearman": round(_spearman(m_ord, r1_deltas), 3), "pearson": round(_pearson(m_ord, r1_deltas), 3)},
            "gemini_ord_vs_r1_ruler": {"spearman": round(_spearman(g_ord, r1_deltas), 3), "pearson": round(_pearson(g_ord, r1_deltas), 3)},
            "meta_toc_vs_r1_toc": {"spearman": round(_spearman(m_toc, r1_toc_deltas), 3), "pearson": round(_pearson(m_toc, r1_toc_deltas), 3)},
            "gemini_toc_vs_r1_toc": {"spearman": round(_spearman(g_toc, r1_toc_deltas), 3), "pearson": round(_pearson(g_toc, r1_toc_deltas), 3)},
            "meta_vs_gemini_cal4": {"spearman": round(_spearman(m_cal4, g_cal4), 3), "pearson": round(_pearson(m_cal4, g_cal4), 3)},
        },
        "spend_usd": round(total_meta_cost, 6),
        "ok_meta_calls": ok_meta_calls,
        "avg_meta_latency_s": round(avg_meta_lat, 2),
        "pos_flips": pos_flip_details,
        "per_book": [],
    }
    if mean2x_deltas:
        summary["correlations"]["meta_cal4_vs_2x_ruler"] = {"spearman": round(_spearman(m_cal4, mean2x_deltas), 3), "pearson": round(_pearson(m_cal4, mean2x_deltas), 3)}
        summary["correlations"]["gemini_cal4_vs_2x_ruler"] = {"spearman": round(_spearman(g_cal4, mean2x_deltas), 3), "pearson": round(_pearson(g_cal4, mean2x_deltas), 3)}

    for mb in manifest:
        bid = mb["book_id"]
        mo1, mo2 = m_data[bid][1], m_data[bid][2]
        go1, go2 = g_data[bid][1], g_data[bid][2]
        def avg_d(d1: dict[str, Any], d2: dict[str, Any]) -> dict[str, float]:
            return {ax: round(0.5 * ((d1["scores_WAVEC"][ax] - d1["scores_BASE"][ax]) + (d2["scores_WAVEC"][ax] - d2["scores_BASE"][ax])), 2) for ax in ALL_AXES}

        row = {
            "book_id": bid,
            "lang": mb["lang"],
            "is_scanned": mb["is_scanned"],
            "is_two_up_spread": mb["is_two_up_spread"],
            "pages": mb["pages"],
            "chosen_pages": mb["chosen_pages"],
            "seams_shown": mb["seams_shown"],
            "base_r1": round(b_r1[bid]["book_composite_100"], 2),
            "wavec_r1": round(w_r1[bid]["book_composite_100"], 2),
            "ruler_r1_delta": round(w_r1[bid]["book_composite_100"] - b_r1[bid]["book_composite_100"], 2),
            "ruler_r1_toc_delta": round(w_r1[bid]["toc_chapter_f1"] - b_r1[bid]["toc_chapter_f1"], 3),
            "meta": {
                "o1": mo1["mapped_winner"], "o2": mo2["mapped_winner"],
                "consistent": ms["verdicts"][bid],
                "axis_deltas": avg_d(mo1, mo2),
                "o1_rationale": mo1["rationale"], "o2_rationale": mo2["rationale"],
            },
            "gemini": {
                "o1": go1["mapped_winner"], "o2": go2["mapped_winner"],
                "consistent": gs["verdicts"][bid],
                "axis_deltas": avg_d(go1, go2),
                "o1_rationale": go1["rationale"], "o2_rationale": go2["rationale"],
            },
            "agree": ms["verdicts"][bid] == gs["verdicts"][bid],
        }
        summary["per_book"].append(row)

    (OUT_DIR / "summary.json").write_text(json.dumps(summary, ensure_ascii=False, indent=2), encoding="utf-8")
    print(json.dumps({
        "meta_wtl": ms["vc"],
        "meta_consistency": f"{ms['consistent']}/10",
        "meta_pos": ms["pos_c"],
        "gemini_wtl": gs["vc"],
        "gemini_consistency": f"{gs['consistent']}/10",
        "gemini_pos": gs["pos_c"],
        "cross_family": summary["cross_family"],
        "correlations": summary["correlations"],
        "spend_usd": summary["spend_usd"],
    }, indent=2))


def main() -> None:
    p = argparse.ArgumentParser(description="Gate-1 2-Family Blind A/B Judge on dev-B")
    sub = p.add_subparsers(dest="cmd", required=True)
    sub.add_parser("prepare")
    pm = sub.add_parser("run-meta")
    pm.add_argument("--probe-one", action="store_true")
    pm.add_argument("--limit", type=int, default=0)
    pm.add_argument("--reasoning-effort", default="low")
    pm.add_argument("--max-tokens", type=int, default=1536)
    pm.add_argument("--lean", action="store_true")
    sub.add_parser("prepare-meta-lean")
    sub.add_parser("report")
    args = p.parse_args()
    if args.cmd == "prepare":
        cmd_prepare(args)
    elif args.cmd == "prepare-meta-lean":
        cmd_prepare_meta_lean(args)
    elif args.cmd == "run-meta":
        cmd_run_meta(args)
    elif args.cmd == "report":
        cmd_report(args)


if __name__ == "__main__":
    main()
