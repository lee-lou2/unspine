#!/usr/bin/env python3
"""Multi-Family Judge Panel & Position-Swapped Blind A/B Harness.

Strict safeguards:
- Dynamically derives the Meta judge model prefix from UNSPINE_VISION_MODEL in .env.
  Never hardcodes internal endpoint URLs, vendor prefixes, or credentials.
- Enforces strict rate limiting: concurrency=1, >= 7.5s start-to-start interval (<= 8 RPM),
  and exponential backoff on HTTP 429 (30s -> 60s -> 120s).
- Resumable JSONL logging into bench/campaign/raw/judge/ (gitignored).
- Blind anonymization strips converter names, tool paths, CSS classes, generator metadata,
  and href filenames before any pairwise evaluation.
"""

from __future__ import annotations

import argparse
import base64
import hashlib
import io
import json
import os
import random
import re
import subprocess
import sys
import time
import urllib.error
import urllib.request
import xml.etree.ElementTree as ET
import zipfile
from collections import Counter
from pathlib import Path
from typing import Any

from bs4 import BeautifulSoup, Comment
from PIL import Image

REPO_ROOT = Path(__file__).resolve().parents[2]
CORPUS_ROOT = REPO_ROOT / "corpus" / "v1"
RESULTS_ROOT = REPO_ROOT / "bench" / "results"
RAW_DIR = REPO_ROOT / "bench" / "campaign" / "raw" / "judge"
PAGES_DIR = RAW_DIR / "pages"
PACKETS_DIR = RAW_DIR / "gemini_packets"

JUDGE_AXES = [
    "text_completeness",
    "reading_order",
    "structure_headings",
    "tables_figures",
    "toc_navigation",
    "reading_experience",
]

# Dynamic scrubbing list for blind anonymization (metadata/attributes only; never mutates body text)
TOOL_WATERMARK_RE = re.compile(
    r"(unspine|mineru|docling|marker|pdf[_-]?craft|pandoc|pymupdf|pdftotext|deepseek|indra|muse-ember|muse-wonder|muse-spark|raw[_-]?vlm)",
    re.IGNORECASE,
)

# Exact source lookup for (split, doc_id, tool)
SPLIT_SOURCES: dict[str, list[tuple[str, str]]] = {
    "test": [
        ("v1-test-20261219-all", "all"),
        ("v1-test-20261219", "pdf_craft_only"),
    ],
    "test-real": [
        ("v2-test-real-16", "all"),
    ],
    "test-book": [
        ("v3-test-book-unspine", "unspine_only"),
        ("v2-test-book-all", "non_unspine"),
    ],
}

ALL_TOOLS_SINGLE = [
    "unspine",
    "pdf_craft",
    "mineru_standard",
    "mineru_flash",
    "marker",
    "docling",
    "raw_vlm",
    "pymupdf4llm",
    "pdftotext_pandoc",
]

ALL_TOOLS_BOOK = [
    "unspine",
    "mineru_standard",
    "mineru_flash",
    "marker",
    "docling",
    "pdftotext_pandoc",
]

# Selected table/figure-rich reference page per test-book document
BOOK_REF_PAGE_CHOICE: dict[str, int] = {
    "book_en_geodiffusion": 5,     # table + figure
    "book_en_olmocr": 8,           # table
    "book_ja_matcha_scan": 10,     # table
    "book_ja_ruri": 9,             # table + figure
    "book_ko_phwr_pcr": 5,         # table
    "book_ko_phwr_travel_scan": 5, # table
    "book_zh_hans_capproxies": 45, # table
    "book_zh_hant_wp002": 1,       # table + figure
}


def load_env(env_path: Path) -> dict[str, str]:
    env: dict[str, str] = {}
    if not env_path.exists():
        return env
    for line in env_path.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line or line.startswith("#") or "=" not in line:
            continue
        k, v = line.split("=", 1)
        env[k.strip()] = v.strip().strip('"').strip("'")
    return env


def resolve_meta_judge_model(env: dict[str, str], suffix: str) -> tuple[str, str, str]:
    """Return (base_url, api_key, full_model_id) dynamically without hardcoding prefixes."""
    base_url = (os.environ.get("UNSPINE_VISION_API_BASE") or env.get("UNSPINE_VISION_API_BASE", "")).rstrip("/")
    api_key = os.environ.get("UNSPINE_VISION_API_KEY") or env.get("UNSPINE_VISION_API_KEY", "")
    vision_model = os.environ.get("UNSPINE_VISION_MODEL") or env.get("UNSPINE_VISION_MODEL", "")
    if not base_url or not api_key or not vision_model:
        raise RuntimeError("Missing UNSPINE_VISION_API_BASE / API_KEY / MODEL in environment or .env")
    prefix = f"{vision_model.split('/', 1)[0]}/" if "/" in vision_model else ""
    if suffix == vision_model.split("/", 1)[-1]:
        raise RuntimeError(f"Refusing to use transcription model {suffix} as judge")
    return base_url, api_key, f"{prefix}{suffix}"


def find_converter_artifact(split: str, doc_id: str, tool: str) -> dict[str, Any]:
    """Locate the best EPUB and/or MD artifact for (split, doc_id, tool)."""
    candidates: list[tuple[Path, str]] = []
    if split == "test":
        if tool == "pdf_craft":
            p = RESULTS_ROOT / "v1-test-20261219" / "outputs" / "pdf_craft" / "test" / f"{doc_id}.epub"
            if p.exists():
                return {"run_dir": "v1-test-20261219", "epub": str(p), "md": None, "kind": "epub"}
        else:
            d = RESULTS_ROOT / "v1-test-20261219-all" / "outputs" / tool / "test" / doc_id
            candidates.append((d, "v1-test-20261219-all"))
    elif split == "test-real":
        d = RESULTS_ROOT / "v2-test-real-16" / "outputs" / tool / "test-real" / doc_id
        candidates.append((d, "v2-test-real-16"))
    elif split == "test-book":
        if tool == "unspine":
            d = RESULTS_ROOT / "v3-test-book-unspine" / "outputs" / "unspine" / "test-book" / doc_id
            candidates.append((d, "v3-test-book-unspine"))
        else:
            d = RESULTS_ROOT / "v2-test-book-all" / "outputs" / tool / "test-book" / doc_id
            candidates.append((d, "v2-test-book-all"))

    for d, run_dir in candidates:
        if not d.exists():
            continue
        epubs = sorted(d.glob("*.epub"))
        # Prefer out.epub over out_wrapped.epub if both exist
        epubs.sort(key=lambda p: (0 if p.name == "out.epub" else 1, p.name))
        mds = sorted(d.rglob("*.md"))
        # Filter out raw pages/*.md for raw_vlm so we take combined out.md
        mds_main = [m for m in mds if "pages" not in m.relative_to(d).parts]
        md_path = mds_main[0] if mds_main else (mds[0] if mds else None)
        if epubs:
            return {
                "run_dir": run_dir,
                "epub": str(epubs[0]),
                "md": str(md_path) if md_path else None,
                "kind": "epub",
            }
        if md_path:
            return {
                "run_dir": run_dir,
                "epub": None,
                "md": str(md_path),
                "kind": "md",
            }
    return {"run_dir": None, "epub": None, "md": None, "kind": "missing"}


def render_pdf_page(pdf_path: Path, page_num: int, out_stem: str, dpi: int = 120, max_edge: int = 1400) -> Path:
    """Render 1-indexed PDF page to cached JPEG under PAGES_DIR."""
    PAGES_DIR.mkdir(parents=True, exist_ok=True)
    jpg_path = PAGES_DIR / f"{out_stem}_p{page_num}.jpg"
    if jpg_path.exists() and jpg_path.stat().st_size > 1000:
        return jpg_path
    png_prefix = PAGES_DIR / f"_tmp_{out_stem}_p{page_num}"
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
            str(png_prefix),
        ],
        check=True,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    png_path = Path(f"{png_prefix}.png")
    im = Image.open(png_path).convert("RGB")
    if max(im.size) > max_edge:
        im.thumbnail((max_edge, max_edge), Image.Resampling.LANCZOS)
    im.save(jpg_path, format="JPEG", quality=85, optimize=True)
    png_path.unlink(missing_ok=True)
    return jpg_path


def _local_name(tag: str) -> str:
    return tag.split("}", 1)[-1] if "}" in tag else tag


def _read_epub_spine_and_toc(epub_path: Path) -> tuple[list[tuple[str, bytes]], list[tuple[int, str]], dict[str, tuple[int, int]], list[str]]:
    """Return (spine_docs, toc_entries, image_dims, opf_errors)."""
    image_dims: dict[str, tuple[int, int]] = {}
    toc_entries: list[tuple[int, str]] = []
    spine_docs: list[tuple[str, bytes]] = []
    errors: list[str] = []

    try:
        with zipfile.ZipFile(epub_path) as z:
            names = set(z.namelist())
            # Measure embedded raster/svg images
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
                opf_candidates = sorted(n for n in names if n.endswith(".opf"))
                opf_path = opf_candidates[0] if opf_candidates else None

            if opf_path and opf_path in names:
                opf_dir = str(Path(opf_path).parent)
                if opf_dir == ".":
                    opf_dir = ""
                oroot = ET.fromstring(z.read(opf_path))
                manifest: dict[str, tuple[str, str, str]] = {}
                spine_ids: list[str] = []
                nav_href = None
                ncx_href = None
                for el in oroot.iter():
                    ln = _local_name(el.tag)
                    if ln == "item":
                        iid = el.attrib.get("id", "")
                        href = el.attrib.get("href", "")
                        mtype = el.attrib.get("media-type", "")
                        props = el.attrib.get("properties", "")
                        full = f"{opf_dir}/{href}" if opf_dir else href
                        full = os.path.normpath(full).replace("\\", "/")
                        manifest[iid] = (full, mtype, props)
                        if "nav" in props.split():
                            nav_href = full
                        if mtype == "application/x-dtbncx+xml":
                            ncx_href = full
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

                if not spine_docs:
                    for n in sorted(names):
                        if n.endswith((".xhtml", ".html", ".htm")) and "nav" not in n.lower():
                            spine_docs.append((n, z.read(n)))

                # Parse NAV TOC
                if nav_href and nav_href in names:
                    soup = BeautifulSoup(z.read(nav_href), "html.parser")
                    nav_el = None
                    for cand in soup.find_all("nav"):
                        et_attr = cand.get("epub:type", "") or cand.get("role", "")
                        if "toc" in str(et_attr).lower():
                            nav_el = cand
                            break
                    if nav_el is None:
                        nav_el = soup.find("nav")
                    if nav_el:
                        def walk_ol(ol: Any, depth: int) -> None:
                            for li in ol.find_all("li", recursive=False):
                                a = li.find("a", recursive=False) or li.find("span", recursive=False)
                                if a:
                                    txt = " ".join(a.get_text(" ", strip=True).split())
                                    if txt:
                                        toc_entries.append((depth, txt))
                                sub = li.find("ol", recursive=False)
                                if sub:
                                    walk_ol(sub, depth + 1)
                        top_ol = nav_el.find("ol")
                        if top_ol:
                            walk_ol(top_ol, 1)

                # Fallback to NCX
                if not toc_entries and ncx_href and ncx_href in names:
                    nroot = ET.fromstring(z.read(ncx_href))
                    def walk_np(parent: ET.Element, depth: int) -> None:
                        for ch in list(parent):
                            if _local_name(ch.tag) == "navPoint":
                                label = ""
                                for sub in list(ch):
                                    if _local_name(sub.tag) == "navLabel":
                                        for t in sub.iter():
                                            if _local_name(t.tag) == "text" and t.text:
                                                label = " ".join(t.text.split())
                                                break
                                if label:
                                    toc_entries.append((depth, label))
                                walk_np(ch, depth + 1)
                    for el in nroot.iter():
                        if _local_name(el.tag) == "navMap":
                            walk_np(el, 1)
                            break
            else:
                for n in sorted(names):
                    if n.endswith((".xhtml", ".html", ".htm")) and "nav" not in n.lower():
                        spine_docs.append((n, z.read(n)))
    except Exception as exc:
        errors.append(f"{type(exc).__name__}: {exc}")

    return spine_docs, toc_entries, image_dims, errors


def _normalize_block_html(el: Any, img_counter: list[int], image_dims: dict[str, tuple[int, int]], doc_path: str) -> str:
    """Convert a BeautifulSoup block element to clean, anonymized semantic markup."""
    tag = el.name.lower() if el.name else ""
    if tag in ("h1", "h2", "h3", "h4", "h5", "h6"):
        txt = " ".join(el.get_text(" ", strip=True).split())
        return f"<{tag}>{txt}</{tag}>" if txt else ""
    if tag == "table":
        parts_t = []
        cap = el.find("caption", recursive=False)
        if cap:
            ct = " ".join(cap.get_text(" ", strip=True).split())
            if ct:
                parts_t.append(f"<caption>{ct}</caption>")
        rows_out = []
        for tr in el.find_all("tr"):
            cells = []
            for cell in tr.find_all(["th", "td"], recursive=False):
                ctag = cell.name.lower()
                ctxt = " ".join(cell.get_text(" ", strip=True).split())
                span_attrs = []
                if cell.get("colspan") and str(cell.get("colspan")).isdigit() and int(cell.get("colspan")) > 1:
                    span_attrs.append(f'colspan="{cell.get("colspan")}"')
                if cell.get("rowspan") and str(cell.get("rowspan")).isdigit() and int(cell.get("rowspan")) > 1:
                    span_attrs.append(f'rowspan="{cell.get("rowspan")}"')
                sa = (" " + " ".join(span_attrs)) if span_attrs else ""
                cells.append(f"<{ctag}{sa}>{ctxt}</{ctag}>")
            if cells:
                rows_out.append("<tr>" + "".join(cells) + "</tr>")
        if rows_out:
            return "<table>" + "".join(parts_t) + "".join(rows_out) + "</table>"
        return ""
    if tag == "figure":
        parts = []
        for im in el.find_all("img"):
            src = im.get("src", "")
            alt = " ".join((im.get("alt") or "").split())
            resolved = os.path.normpath(os.path.join(str(Path(doc_path).parent), src)).replace("\\", "/")
            dims = image_dims.get(resolved) or image_dims.get(Path(src).name)
            img_counter[0] += 1
            if dims == (-1, -1):
                dim_str = "vector-SVG"
            elif dims and dims != (0, 0):
                dim_str = f"{dims[0]}x{dims[1]}px"
            else:
                dim_str = "missing-or-unreadable"
            alt_str = f' alt="{alt[:120]}"' if alt else ""
            parts.append(f"[EMBEDDED_IMAGE #{img_counter[0]}: {dim_str}{alt_str}]")
        for tbl in el.find_all("table"):
            t_html = _normalize_block_html(tbl, img_counter, image_dims, doc_path)
            if t_html:
                parts.append(t_html)
        for sub_tag in ("pre", "math"):
            for sub_el in el.find_all(sub_tag):
                st = " ".join(sub_el.get_text(" ", strip=True).split())
                if st:
                    parts.append(f"<equation>{st}</equation>" if sub_tag == "math" else f"<pre>{st}</pre>")
        cap = el.find("figcaption")
        if cap:
            ct = " ".join(cap.get_text(" ", strip=True).split())
            if ct:
                parts.append(f"<figcaption>{ct}</figcaption>")
        # Fallback if a figure wraps prose without img/table/figcaption
        if not parts:
            txt = " ".join(el.get_text(" ", strip=True).split())
            if txt:
                parts.append(f"<p>{txt}</p>")
        return "<figure>" + " ".join(parts) + "</figure>" if parts else ""
    if tag == "math":
        txt = " ".join(el.get_text(" ", strip=True).split())
        return f"<equation>{txt}</equation>" if txt else ""
    if tag == "img":
        src = el.get("src", "")
        alt = " ".join((el.get("alt") or "").split())
        resolved = os.path.normpath(os.path.join(str(Path(doc_path).parent), src)).replace("\\", "/")
        dims = image_dims.get(resolved) or image_dims.get(Path(src).name)
        img_counter[0] += 1
        if dims == (-1, -1):
            dim_str = "vector-SVG"
        elif dims and dims != (0, 0):
            dim_str = f"{dims[0]}x{dims[1]}px"
        else:
            dim_str = "missing-or-unreadable"
        alt_str = f' alt="{alt[:120]}"' if alt else ""
        return f"[EMBEDDED_IMAGE #{img_counter[0]}: {dim_str}{alt_str}]"
    if tag in ("ul", "ol"):
        items = ["<li>" + " ".join(li.get_text(" ", strip=True).split()) + "</li>" for li in el.find_all("li", recursive=False)]
        items = [x for x in items if x != "<li></li>"]
        return f"<{tag}>" + "".join(items) + f"</{tag}>" if items else ""
    if tag in ("pre", "blockquote"):
        txt = el.get_text("\n", strip=True) if tag == "pre" else " ".join(el.get_text(" ", strip=True).split())
        return f"<{tag}>{txt}</{tag}>" if txt else ""
    if tag == "aside":
        txt = " ".join(el.get_text(" ", strip=True).split())
        return f"<footnote>{txt}</footnote>" if txt else ""
    if tag == "p":
        # Preserve inline images inside paragraphs
        imgs = el.find_all("img")
        img_notes = []
        for im in imgs:
            src = im.get("src", "")
            alt = " ".join((im.get("alt") or "").split())
            resolved = os.path.normpath(os.path.join(str(Path(doc_path).parent), src)).replace("\\", "/")
            dims = image_dims.get(resolved) or image_dims.get(Path(src).name)
            img_counter[0] += 1
            dim_str = "vector-SVG" if dims == (-1, -1) else (f"{dims[0]}x{dims[1]}px" if dims and dims != (0, 0) else "missing-or-unreadable")
            alt_str = f' alt="{alt[:120]}"' if alt else ""
            img_notes.append(f"[EMBEDDED_IMAGE #{img_counter[0]}: {dim_str}{alt_str}]")
        txt = " ".join(el.get_text(" ", strip=True).split())
        combined = " ".join(img_notes + ([txt] if txt else []))
        return f"<p>{combined}</p>" if combined else ""
    return ""


def extract_epub_blocks(epub_path: Path) -> dict[str, Any]:
    spine_docs, toc_entries, image_dims, errors = _read_epub_spine_and_toc(epub_path)
    blocks: list[str] = []
    plain_blocks: list[str] = []
    img_counter = [0]
    table_count = 0
    for doc_path, raw in spine_docs:
        soup = BeautifulSoup(raw, "html.parser")
        for c in soup.find_all(string=lambda t: isinstance(t, Comment)):
            c.extract()
        for bad in soup.find_all(["script", "style", "head"]):
            bad.decompose()
        body = soup.find("body") or soup

        BLOCK_TAGS = {"h1", "h2", "h3", "h4", "h5", "h6", "p", "table", "figure", "ul", "ol", "pre", "blockquote", "aside", "img", "math"}
        CONTAINER_TAGS = {"div", "section", "article", "main", "header", "footer"}

        def walk(node: Any) -> None:
            nonlocal table_count
            for child in getattr(node, "children", []):
                if not getattr(child, "name", None):
                    continue
                nm = child.name.lower()
                if nm in BLOCK_TAGS:
                    rendered = _normalize_block_html(child, img_counter, image_dims, doc_path)
                    if rendered:
                        table_count += len(re.findall(r"<table\b", rendered, re.I))
                        blocks.append(rendered)
                        plain_blocks.append(" ".join(BeautifulSoup(rendered, "html.parser").get_text(" ", strip=True).split()))
                elif nm in CONTAINER_TAGS and not child.find(list(BLOCK_TAGS | CONTAINER_TAGS)):
                    txt = " ".join(child.get_text(" ", strip=True).split())
                    if txt:
                        cls = " ".join(child.get("class") or []).lower()
                        tag_out = "equation" if ("equation" in cls or "math" in cls) else "p"
                        blocks.append(f"<{tag_out}>{txt}</{tag_out}>")
                        plain_blocks.append(txt)
                else:
                    walk(child)
        walk(body)

    # Filter pandoc synthetic wrapper heading matching raw doc_id (e.g. real_en_geodiffusion_digital)
    filtered_blocks = []
    filtered_plain = []
    for b, pb in zip(blocks, plain_blocks):
        if re.match(r"^<h1[^>]*>(real|book|adv|en|ko|ja|zh)_[a-z0-9_]+</h1>$", b, re.IGNORECASE):
            continue
        filtered_blocks.append(b)
        filtered_plain.append(pb)

    # Scrub any TOC entries that are pure raw doc_id
    clean_toc = [
        (d, t) for d, t in toc_entries
        if not re.match(r"^(real|book|adv|en|ko|ja|zh)_[a-z0-9_]+$", t.strip(), re.IGNORECASE)
    ]

    unique_imgs = len({k for k in image_dims if "/" in k}) or len(image_dims)
    return {
        "format": "epub",
        "blocks": filtered_blocks,
        "plain_blocks": filtered_plain,
        "toc": clean_toc,
        "embedded_image_files": unique_imgs,
        "table_count": table_count,
        "errors": errors,
    }


def extract_md_blocks(md_path: Path) -> dict[str, Any]:
    raw = md_path.read_text(encoding="utf-8", errors="replace")
    # Convert markdown into anonymized pseudo-semantic blocks
    blocks: list[str] = []
    plain_blocks: list[str] = []
    lines = raw.splitlines()
    buf: list[str] = []
    in_code = False
    img_idx = 0
    table_count = 0
    toc: list[tuple[int, str]] = []

    def flush_buf(kind: str = "p") -> None:
        nonlocal buf
        if not buf:
            return
        text = "\n".join(buf).strip()
        buf = []
        if not text:
            return
        if kind == "table":
            rows = []
            for ln in text.splitlines():
                s = ln.strip()
                if re.match(r"^\|?[\s:\-]+\|[\s:\-|]+$", s):
                    continue
                cells = [c.strip() for c in s.strip("|").split("|")]
                rows.append("<tr>" + "".join(f"<td>{c}</td>" for c in cells) + "</tr>")
            if rows:
                nonlocal table_count
                table_count += 1
                blocks.append("<table>" + "".join(rows) + "</table>")
                plain_blocks.append(" ".join(text.replace("|", " ").split()))
        elif kind == "pre":
            blocks.append(f"<pre>{text}</pre>")
            plain_blocks.append(" ".join(text.split()))
        else:
            joined = " ".join(text.split())
            blocks.append(f"<p>{joined}</p>")
            plain_blocks.append(joined)

    i = 0
    while i < len(lines):
        ln = lines[i]
        stripped = ln.strip()
        if stripped.startswith("```"):
            if in_code:
                flush_buf("pre")
                in_code = False
            else:
                flush_buf("p")
                in_code = True
            i += 1
            continue
        if in_code:
            buf.append(ln)
            i += 1
            continue
        if not stripped:
            flush_buf("p")
            i += 1
            continue
        m_h = re.match(r"^(#{1,6})\s+(.*)$", stripped)
        if m_h:
            flush_buf("p")
            lvl = len(m_h.group(1))
            ht = m_h.group(2).strip()
            blocks.append(f"<h{lvl}>{ht}</h{lvl}>")
            plain_blocks.append(ht)
            toc.append((lvl, ht))
            i += 1
            continue
        if stripped.startswith("|") and stripped.count("|") >= 2:
            flush_buf("p")
            tlines = []
            while i < len(lines) and lines[i].strip().startswith("|"):
                tlines.append(lines[i])
                i += 1
            buf = tlines
            flush_buf("table")
            continue
        if re.match(r"^!\[.*?\]\(.*?\)", stripped):
            flush_buf("p")
            for m_im in re.finditer(r"!\[(.*?)\]\((.*?)\)", stripped):
                img_idx += 1
                alt = m_im.group(1).strip()
                target = m_im.group(2).strip()
                if target.startswith("data:image/"):
                    try:
                        _, b64part = target.split(",", 1)
                        with Image.open(io.BytesIO(base64.b64decode(b64part))) as im:
                            dim_str = f"{im.size[0]}x{im.size[1]}px"
                    except Exception:
                        dim_str = "inline-image"
                else:
                    try:
                        resolved = (md_path.parent / target).resolve()
                        exists = resolved.exists()
                    except OSError:
                        resolved = None
                        exists = False
                    if exists and resolved is not None:
                        try:
                            with Image.open(resolved) as im:
                                dim_str = f"{im.size[0]}x{im.size[1]}px"
                        except Exception:
                            dim_str = "unreadable"
                    else:
                        dim_str = "external-or-missing-file"
                alt_str = f' alt="{alt[:120]}"' if alt else ""
                blocks.append(f"[EMBEDDED_IMAGE #{img_idx}: {dim_str}{alt_str}]")
                plain_blocks.append(alt or "[image]")
            i += 1
            continue
        buf.append(stripped)
        i += 1
    flush_buf("p")

    return {
        "format": "md",
        "blocks": blocks,
        "plain_blocks": plain_blocks,
        "toc": toc,
        "embedded_image_files": img_idx,
        "table_count": table_count,
        "errors": [],
    }


def extract_artifact(artifact: dict[str, Any]) -> dict[str, Any]:
    if artifact["kind"] == "epub" and artifact["epub"]:
        return extract_epub_blocks(Path(artifact["epub"]))
    if artifact["kind"] == "md" and artifact["md"]:
        return extract_md_blocks(Path(artifact["md"]))
    return {"format": "missing", "blocks": [], "plain_blocks": [], "toc": [], "embedded_image_files": 0, "table_count": 0, "errors": ["missing artifact"]}


def _char_ngrams(text: str, n: int = 3) -> Counter[str]:
    compact = re.sub(r"\s+", "", text.lower())
    if len(compact) < n:
        return Counter([compact]) if compact else Counter()
    return Counter(compact[i:i + n] for i in range(len(compact) - n + 1))


def slice_book_page(extracted: dict[str, Any], ref_text: str, max_chars: int = 5500) -> str:
    """Locate the contiguous slice of blocks in a book EPUB that best matches the target PDF page."""
    blocks = extracted["blocks"]
    plain = extracted["plain_blocks"]
    if not blocks:
        return "[EMPTY OUTPUT]"
    ref_ng = _char_ngrams(ref_text, 4)
    if not ref_ng:
        return "\n".join(blocks)[:max_chars]
    ref_len = max(200, len(re.sub(r"\s+", "", ref_text)))

    # Score each block by precision-weighted overlap with target page n-grams
    b_scores: list[float] = []
    b_lens: list[int] = []
    for pb in plain:
        p_compact = re.sub(r"\s+", "", pb.lower())
        bl = len(p_compact)
        b_lens.append(bl)
        if bl < 8:
            b_scores.append(0.0)
            continue
        ng = _char_ngrams(pb, 4)
        overlap = sum((ng & ref_ng).values())
        denom = max(1, sum(ng.values()))
        b_scores.append(overlap / denom)

    # Best contiguous span covering roughly 1.0x–1.5x of target page length
    best_score = -1.0
    best_span = (0, min(len(blocks), 12))
    n = len(blocks)
    # Use seed blocks with strong overlap to keep runtime fast even on 60-page books
    seeds = [i for i, sc in enumerate(b_scores) if sc >= 0.20]
    if not seeds:
        seeds = sorted(range(n), key=lambda i: b_scores[i], reverse=True)[:5]

    for start in seeds:
        cur_chars = 0
        end = start
        covered = Counter()
        while end < n and cur_chars < ref_len * 1.45:
            ng = _char_ngrams(plain[end], 4)
            covered += ng
            cur_chars += b_lens[end]
            end += 1
            hit = sum((covered & ref_ng).values())
            rec = hit / max(1, sum(ref_ng.values()))
            prec = hit / max(1, sum(covered.values()))
            f1 = (2 * rec * prec / (rec + prec)) if (rec + prec) > 0 else 0.0
            if f1 > best_score:
                best_score = f1
                best_span = (start, end)
            if cur_chars > ref_len * 1.2 and rec > 0.70:
                break

    lo = max(0, best_span[0] - 1)
    hi = min(n, best_span[1] + 1)
    # Also ensure any immediately adjacent figure/table right next to the slice stays visible
    out = "\n".join(blocks[lo:hi])
    if len(out) > max_chars:
        out = out[:max_chars] + "\n...[TRUNCATED]"
    if not out.strip():
        return "[NO MATCHING PAGE SLICE FOUND]"
    return out


def format_candidate_text(extracted: dict[str, Any], is_book: bool, ref_text: str | None = None, max_chars: int = 5500) -> str:
    """Format anonymized candidate content + TOC + neutral image/table stats."""
    parts = []
    if is_book and ref_text is not None:
        body = slice_book_page(extracted, ref_text, max_chars=max_chars)
        parts.append(f"=== DOCUMENT STATS ===\nTotal embedded images in book: {extracted['embedded_image_files']}\nTotal HTML tables in book: {extracted['table_count']}\nBook TOC entries ({len(extracted['toc'])}):")
        if extracted["toc"]:
            toc_lines = ["  " * (max(1, d) - 1) + f"- {t}" for d, t in extracted["toc"][:40]]
            if len(extracted["toc"]) > 40:
                toc_lines.append(f"  ... (+{len(extracted['toc']) - 40} more)")
            parts.append("\n".join(toc_lines))
        else:
            parts.append("  [NO TOC]")
        parts.append(f"=== ALIGNED TARGET PAGE SLICE ===\n{body}")
    else:
        body = "\n".join(extracted["blocks"])
        if len(body) > max_chars:
            body = body[:max_chars] + "\n...[TRUNCATED]"
        parts.append(
            f"=== DOCUMENT STATS ===\nEmbedded images: {extracted['embedded_image_files']}\n"
            f"HTML tables: {extracted['table_count']}\n"
            f"TOC entries: {len(extracted['toc'])}"
        )
        if extracted["toc"]:
            toc_lines = ["  " * (max(1, d) - 1) + f"- {t}" for d, t in extracted["toc"][:15]]
            parts.append("TOC:\n" + "\n".join(toc_lines))
        parts.append(f"=== CONVERTED CONTENT ===\n{body if body.strip() else '[EMPTY OUTPUT]'}")

    text = "\n\n".join(parts)
    # Final safety scrub: only redact obvious artifact metadata tokens like "out_wrapped" or file extensions
    text = re.sub(r"\b(out_wrapped|out\.epub|raw\.md|raw\.txt|OEBPS/|EPUB/text/|EPUB/media/)\S*", "[REDACTED_PATH]", text)
    return text


def build_calibration_manifest() -> list[dict[str, Any]]:
    """Build deterministic stratified N=112 calibration manifest across 3 splits, 4 langs, 9 tools."""
    rng = random.Random(20261219)
    items: list[dict[str, Any]] = []

    # 1. test split (32 items): ALL 9 tools on adv_ko_scanned_skew (table!), 4 each on 2 figure docs, 3 each on 5 other docs
    test_docs = sorted(p.stem.replace(".ground_truth", "") for p in (CORPUS_ROOT / "test").glob("*.ground_truth.json"))
    rot_idx = 0
    for doc_id in test_docs:
        gt = json.loads((CORPUS_ROOT / "test" / f"{doc_id}.ground_truth.json").read_text(encoding="utf-8"))
        if doc_id == "adv_ko_scanned_skew":
            chosen = list(ALL_TOOLS_SINGLE)  # 9 tools -> full variance on GT table!
        elif doc_id in ("en_magazine_mixed_test",):
            chosen = ["unspine", "mineru_standard", "pdf_craft", "pdftotext_pandoc"]
        elif doc_id in ("ko_headers_footnotes_test",):
            chosen = ["unspine", "docling", "marker", "pdftotext_pandoc"]
        else:
            # 3 tools covering high, mid, low tiers
            high = ["unspine", "pdf_craft", "mineru_standard", "raw_vlm"]
            mid = ["marker", "mineru_flash", "docling"]
            low = ["pymupdf4llm", "pdftotext_pandoc"]
            chosen = [high[rot_idx % len(high)], mid[rot_idx % len(mid)], low[rot_idx % len(low)]]
            rot_idx += 1
        for tool in chosen:
            art = find_converter_artifact("test", doc_id, tool)
            if art["kind"] == "missing":
                continue
            items.append({
                "item_id": f"cal_test__{doc_id}__{tool}",
                "split": "test",
                "doc_id": doc_id,
                "lang": gt.get("lang", "unknown"),
                "page_num": 1,
                "is_book": False,
                "has_table_gt": bool(gt.get("tables")),
                "has_figure_gt": bool(gt.get("figures")),
                "is_scan": "scan" in doc_id,
                "tool": tool,
                "artifact": art,
                "pdf_path": str(CORPUS_ROOT / "test" / f"{doc_id}.pdf"),
                "gt_path": str(CORPUS_ROOT / "test" / f"{doc_id}.ground_truth.json"),
            })

    # 2. test-real split (48 items): all 16 docs x 3 tools, balanced across all 9 tools & high/mid/low
    real_docs = sorted(p.stem.replace(".ground_truth", "") for p in (CORPUS_ROOT / "test-real").glob("*.ground_truth.json"))
    high_pool = ["unspine", "pdf_craft", "mineru_standard", "raw_vlm"]
    mid_pool = ["marker", "mineru_flash", "docling"]
    low_pool = ["pymupdf4llm", "pdftotext_pandoc"]
    # Build balanced triples so every tool appears 5–6 times across 16 docs
    for idx, doc_id in enumerate(real_docs):
        gt = json.loads((CORPUS_ROOT / "test-real" / f"{doc_id}.ground_truth.json").read_text(encoding="utf-8"))
        # Guarantee unspine + pdf_craft appear on rich figure docs too
        if doc_id in ("real_en_geodiffusion_digital", "real_ko_breakfast_digital"):
            chosen = ["unspine", "pdf_craft", "pdftotext_pandoc"]
        elif doc_id in ("real_en_olmocr_scan", "real_ko_hypertension_scan"):
            chosen = ["unspine", "docling", "pymupdf4llm"]
        else:
            t1 = high_pool[idx % len(high_pool)]
            t2 = mid_pool[idx % len(mid_pool)]
            t3 = low_pool[idx % len(low_pool)]
            # Also sprinkle mineru_standard & marker evenly
            if idx % 4 == 3:
                t3 = "mineru_standard" if t1 != "mineru_standard" else "pdftotext_pandoc"
            chosen = [t1, t2, t3]
        for tool in chosen:
            art = find_converter_artifact("test-real", doc_id, tool)
            if art["kind"] == "missing":
                continue
            items.append({
                "item_id": f"cal_real__{doc_id}__{tool}",
                "split": "test-real",
                "doc_id": doc_id,
                "lang": gt.get("lang", "unknown"),
                "page_num": 1,
                "is_book": False,
                "has_table_gt": bool(gt.get("tables")),
                "has_figure_gt": bool(gt.get("figures")),
                "is_scan": "scan" in doc_id,
                "tool": tool,
                "artifact": art,
                "pdf_path": str(CORPUS_ROOT / "test-real" / f"{doc_id}.pdf"),
                "gt_path": str(CORPUS_ROOT / "test-real" / f"{doc_id}.ground_truth.json"),
            })

    # 3. test-book split (32 items): all 8 books x 4 tools covering all 6 book tools
    book_docs = sorted(p.stem.replace(".book_truth", "") for p in (CORPUS_ROOT / "test-book").glob("*.book_truth.json"))
    book_rot = [
        ["unspine", "mineru_standard", "docling", "pdftotext_pandoc"],
        ["unspine", "mineru_standard", "marker", "pdftotext_pandoc"],
        ["unspine", "mineru_flash", "docling", "pdftotext_pandoc"],
        ["unspine", "mineru_standard", "mineru_flash", "marker"],
    ]
    for idx, doc_id in enumerate(book_docs):
        bt = json.loads((CORPUS_ROOT / "test-book" / f"{doc_id}.book_truth.json").read_text(encoding="utf-8"))
        page_num = BOOK_REF_PAGE_CHOICE[doc_id]
        chosen = book_rot[idx % len(book_rot)]
        for tool in chosen:
            art = find_converter_artifact("test-book", doc_id, tool)
            if art["kind"] == "missing":
                continue
            items.append({
                "item_id": f"cal_book__{doc_id}_p{page_num}__{tool}",
                "split": "test-book",
                "doc_id": doc_id,
                "lang": bt.get("lang", "unknown"),
                "page_num": page_num,
                "is_book": True,
                "has_table_gt": bt.get("min_expected_tables", 0) > 0,
                "has_figure_gt": bt.get("min_expected_figures", 0) > 0,
                "is_scan": bool(bt.get("is_scanned", False)),
                "tool": tool,
                "artifact": art,
                "pdf_path": str(CORPUS_ROOT / "test-book" / f"{doc_id}.pdf"),
                "gt_path": str(CORPUS_ROOT / "test-book" / f"{doc_id}.book_truth.json"),
            })

    # Fixed shuffle for unbiased API call ordering
    rng.shuffle(items)
    return items


def build_gemini_cal_subset(cal_items: list[dict[str, Any]], target_n: int = 32) -> list[dict[str, Any]]:
    """Select stratified 32 calibration items for Family 2 Gemini Helium direct visual inspection."""
    chosen_ids: set[str] = set()
    selected: list[dict[str, Any]] = []

    def add_match(pred: Any) -> bool:
        for it in cal_items:
            if it["item_id"] not in chosen_ids and pred(it):
                chosen_ids.add(it["item_id"])
                selected.append(it)
                return True
        return False

    # Priority coverage: table doc (3 tools), figure docs, vertical/RTL/Kangxi, all 4 langs x digital/scan, books
    for tool in ["unspine", "mineru_standard", "pdftotext_pandoc", "pdf_craft"]:
        add_match(lambda x, t=tool: x["doc_id"] == "adv_ko_scanned_skew" and x["tool"] == t)
    for did in ["en_magazine_mixed_test", "ko_headers_footnotes_test", "ja_tategaki_novel_test", "adv_zh_kangxi"]:
        add_match(lambda x, d=did: x["doc_id"] == d and x["tool"] in ("unspine", "mineru_standard", "pdf_craft", "marker"))
        add_match(lambda x, d=did: x["doc_id"] == d and x["tool"] in ("pdftotext_pandoc", "pymupdf4llm", "docling"))

    # test-real: 12 items covering KO/EN/JA/ZH, digital+scan, high/mid/low
    for did in [
        "real_ko_breakfast_digital", "real_ko_hypertension_scan",
        "real_en_geodiffusion_digital", "real_en_olmocr_scan",
        "real_ja_matcha_digital", "real_ja_nlp2024_scan",
        "real_zh_hans_optbound_scan", "real_zh_hant_wp070_digital",
    ]:
        add_match(lambda x, d=did: x["doc_id"] == d and x["tool"] in ("unspine", "pdf_craft", "mineru_standard"))
        if len(selected) < 24:
            add_match(lambda x, d=did: x["doc_id"] == d and x["tool"] not in ("unspine", "pdf_craft", "mineru_standard"))

    # test-book: 8 items covering all 4 langs x unspine vs competitor/baseline
    for did in ["book_ko_phwr_pcr", "book_en_geodiffusion", "book_ja_ruri", "book_zh_hant_wp002"]:
        add_match(lambda x, d=did: x["doc_id"] == d and x["tool"] == "unspine")
        add_match(lambda x, d=did: x["doc_id"] == d and x["tool"] in ("pdftotext_pandoc", "docling", "mineru_standard"))

    for it in cal_items:
        if len(selected) >= target_n:
            break
        if it["item_id"] not in chosen_ids:
            chosen_ids.add(it["item_id"])
            selected.append(it)
    return selected[:target_n]


def build_ab_manifest() -> list[dict[str, Any]]:
    """Build 24 stratified blind pairwise A/B pairs (8 per opponent, KO/EN/JA/ZH)."""
    specs: list[tuple[str, str, str, int, bool]] = [
        # Pair group 1: unspine vs mineru_standard (4 test-real + 4 test-book)
        ("mineru_standard", "test-real", "real_ko_hypertension_scan", 1, False),
        ("mineru_standard", "test-real", "real_en_geodiffusion_digital", 1, False),
        ("mineru_standard", "test-real", "real_ja_nlp2024_scan", 1, False),
        ("mineru_standard", "test-real", "real_zh_hant_wp070_digital", 1, False),
        ("mineru_standard", "test-book", "book_ko_phwr_pcr", 5, True),
        ("mineru_standard", "test-book", "book_en_geodiffusion", 5, True),
        ("mineru_standard", "test-book", "book_ja_ruri", 9, True),
        ("mineru_standard", "test-book", "book_zh_hant_wp002", 1, True),
        # Pair group 2: unspine vs docling (4 test-real + 4 test-book)
        ("docling", "test-real", "real_ko_breakfast_digital", 1, False),
        ("docling", "test-real", "real_en_olmocr_scan", 1, False),
        ("docling", "test-real", "real_ja_matcha_digital", 1, False),
        ("docling", "test-real", "real_zh_hans_optbound_scan", 1, False),
        ("docling", "test-book", "book_ko_phwr_travel_scan", 5, True),
        ("docling", "test-book", "book_en_olmocr", 8, True),
        ("docling", "test-book", "book_ja_matcha_scan", 10, True),
        ("docling", "test-book", "book_zh_hans_capproxies", 45, True),
        # Pair group 3: unspine vs pdf_craft 2.7.1 (8 test-real; 0/8 full books completed for pdf_craft)
        ("pdf_craft", "test-real", "real_ko_breakfast_digital", 1, False),
        ("pdf_craft", "test-real", "real_ko_hypertension_scan", 1, False),
        ("pdf_craft", "test-real", "real_en_geodiffusion_digital", 1, False),
        ("pdf_craft", "test-real", "real_en_olmocr_scan", 1, False),
        ("pdf_craft", "test-real", "real_ja_matcha_digital", 1, False),
        ("pdf_craft", "test-real", "real_ja_nlp2024_scan", 1, False),
        ("pdf_craft", "test-real", "real_zh_hans_optbound_scan", 1, False),
        ("pdf_craft", "test-real", "real_zh_hant_wp070_digital", 1, False),
    ]

    rng = random.Random(20261220)
    pairs: list[dict[str, Any]] = []
    for idx, (opp, split, doc_id, page_num, is_book) in enumerate(specs, start=1):
        art_u = find_converter_artifact(split, doc_id, "unspine")
        art_o = find_converter_artifact(split, doc_id, opp)
        if art_u["kind"] == "missing" or art_o["kind"] == "missing":
            raise RuntimeError(f"Missing artifact for AB pair {split}/{doc_id} unspine vs {opp}")
        gt_ext = ".book_truth.json" if is_book else ".ground_truth.json"
        gt_path = CORPUS_ROOT / split / f"{doc_id}{gt_ext}"
        gt = json.loads(gt_path.read_text(encoding="utf-8"))
        # Randomize which order goes first to avoid deterministic pattern
        first_is_unspine = rng.choice([True, False])
        pairs.append({
            "pair_id": f"ab_{idx:02d}_{doc_id}_p{page_num}_vs_{opp}",
            "opponent": opp,
            "split": split,
            "doc_id": doc_id,
            "lang": gt.get("lang", "unknown"),
            "page_num": page_num,
            "is_book": is_book,
            "pdf_path": str(CORPUS_ROOT / split / f"{doc_id}.pdf"),
            "gt_path": str(gt_path),
            "tool_x": "unspine",
            "tool_y": opp,
            "artifact_x": art_u,
            "artifact_y": art_o,
            "order1_A": "unspine" if first_is_unspine else opp,
            "order1_B": opp if first_is_unspine else "unspine",
            "order2_A": opp if first_is_unspine else "unspine",
            "order2_B": "unspine" if first_is_unspine else opp,
        })
    return pairs


def _get_ref_text(gt_path: str, page_num: int, is_book: bool) -> str | None:
    if not is_book:
        return None
    bt = json.loads(Path(gt_path).read_text(encoding="utf-8"))
    for rp in bt.get("reference_text_pages", []):
        if rp["page"] == page_num:
            return rp["text"]
    return None


def cmd_prepare(_args: argparse.Namespace) -> None:
    RAW_DIR.mkdir(parents=True, exist_ok=True)
    PAGES_DIR.mkdir(parents=True, exist_ok=True)
    PACKETS_DIR.mkdir(parents=True, exist_ok=True)

    cal_items = build_calibration_manifest()
    cal_path = RAW_DIR / "calibration_manifest.json"
    cal_path.write_text(json.dumps(cal_items, ensure_ascii=False, indent=2), encoding="utf-8")

    # Cache rendered images & extracted anonymized texts
    text_cache: dict[str, str] = {}
    img_map: dict[str, str] = {}
    for it in cal_items:
        stem = f"{it['split']}_{it['doc_id']}"
        jpg = render_pdf_page(Path(it["pdf_path"]), it["page_num"], stem)
        img_map[it["item_id"]] = str(jpg)
        ext = extract_artifact(it["artifact"])
        ref_text = _get_ref_text(it["gt_path"], it["page_num"], it["is_book"])
        text_cache[it["item_id"]] = format_candidate_text(ext, it["is_book"], ref_text=ref_text)

    # Save Gemini 32-item calibration packets (anonymized — no converter name inside!)
    gemini_cal = build_gemini_cal_subset(cal_items, target_n=32)
    gem_cal_dir = PACKETS_DIR / "cal"
    gem_cal_dir.mkdir(parents=True, exist_ok=True)
    gem_cal_index = []
    for idx, it in enumerate(gemini_cal, start=1):
        pid = f"GC{idx:02d}"
        pkt_path = gem_cal_dir / f"{pid}.txt"
        header = (
            f"PACKET: {pid}\n"
            f"LANG: {it['lang']} | TYPE: {'multi-page book slice' if it['is_book'] else 'single/2-page doc'} | "
            f"PDF_IMAGE: {img_map[it['item_id']]}\n"
            "---\n"
        )
        pkt_path.write_text(header + text_cache[it["item_id"]], encoding="utf-8")
        gem_cal_index.append({
            "packet_id": pid,
            "item_id": it["item_id"],
            "image_path": img_map[it["item_id"]],
            "packet_path": str(pkt_path),
            "is_book": it["is_book"],
            "lang": it["lang"],
        })
    (RAW_DIR / "gemini_cal_key.json").write_text(json.dumps(gem_cal_index, ensure_ascii=False, indent=2), encoding="utf-8")

    # Build AB manifest & render/extract anonymized packets for BOTH orderings
    ab_pairs = build_ab_manifest()
    (RAW_DIR / "ab_manifest.json").write_text(json.dumps(ab_pairs, ensure_ascii=False, indent=2), encoding="utf-8")

    ab_texts: dict[str, dict[str, str]] = {}
    ab_images: dict[str, str] = {}
    for p in ab_pairs:
        stem = f"{p['split']}_{p['doc_id']}"
        jpg = render_pdf_page(Path(p["pdf_path"]), p["page_num"], stem)
        ab_images[p["pair_id"]] = str(jpg)
        ref_text = _get_ref_text(p["gt_path"], p["page_num"], p["is_book"])
        tx = format_candidate_text(extract_artifact(p["artifact_x"]), p["is_book"], ref_text=ref_text, max_chars=4500)
        ty = format_candidate_text(extract_artifact(p["artifact_y"]), p["is_book"], ref_text=ref_text, max_chars=4500)
        ab_texts[p["pair_id"]] = {p["tool_x"]: tx, p["tool_y"]: ty}

    (RAW_DIR / "cal_texts_cache.json").write_text(json.dumps(text_cache, ensure_ascii=False), encoding="utf-8")
    (RAW_DIR / "cal_images_cache.json").write_text(json.dumps(img_map, ensure_ascii=False), encoding="utf-8")
    (RAW_DIR / "ab_texts_cache.json").write_text(json.dumps(ab_texts, ensure_ascii=False), encoding="utf-8")
    (RAW_DIR / "ab_images_cache.json").write_text(json.dumps(ab_images, ensure_ascii=False), encoding="utf-8")

    # Select 20 stratified AB pairs for Gemini Helium direct blind inspection (7+7+6 across 3 opponents)
    gem_ab_indices = [0, 1, 2, 3, 4, 5, 6, 8, 9, 10, 11, 12, 13, 14, 16, 17, 18, 19, 20, 22]
    gem_ab_pairs = [ab_pairs[i] for i in gem_ab_indices]
    for order_num in (1, 2):
        odir = PACKETS_DIR / f"ab_order{order_num}"
        odir.mkdir(parents=True, exist_ok=True)
        for idx, p in enumerate(gem_ab_pairs, start=1):
            code = f"AB{idx:02d}_O{order_num}"
            tA = p[f"order{order_num}_A"]
            tB = p[f"order{order_num}_B"]
            pkt = (
                f"BLIND PAIR: {code}\n"
                f"LANG: {p['lang']} | TYPE: {'multi-page book slice' if p['is_book'] else 'single-page doc'} | "
                f"PDF_IMAGE: {ab_images[p['pair_id']]}\n"
                f"\n#################### CANDIDATE A ####################\n{ab_texts[p['pair_id']][tA]}\n"
                f"\n#################### CANDIDATE B ####################\n{ab_texts[p['pair_id']][tB]}\n"
            )
            (odir / f"{code}.txt").write_text(pkt, encoding="utf-8")

    gem_ab_key = [
        {
            "code_prefix": f"AB{idx:02d}",
            "pair_id": p["pair_id"],
            "opponent": p["opponent"],
            "split": p["split"],
            "doc_id": p["doc_id"],
            "lang": p["lang"],
            "page_num": p["page_num"],
            "image_path": ab_images[p["pair_id"]],
            "order1_A": p["order1_A"],
            "order1_B": p["order1_B"],
            "order2_A": p["order2_A"],
            "order2_B": p["order2_B"],
        }
        for idx, p in enumerate(gem_ab_pairs, start=1)
    ]
    (RAW_DIR / "ab_blind_key.json").write_text(json.dumps(gem_ab_key, ensure_ascii=False, indent=2), encoding="utf-8")

    # Summary stats
    by_split = Counter(x["split"] for x in cal_items)
    by_lang = Counter(x["lang"] for x in cal_items)
    by_tool = Counter(x["tool"] for x in cal_items)
    print(f"Prepared calibration manifest: N={len(cal_items)}")
    print(f"  by_split: {dict(by_split)}")
    print(f"  by_lang:  {dict(by_lang)}")
    print(f"  by_tool:  {dict(by_tool)}")
    print(f"  tables={sum(x['has_table_gt'] for x in cal_items)}, figs={sum(x['has_figure_gt'] for x in cal_items)}")
    print(f"Prepared AB manifest: {len(ab_pairs)} pairs ({len(ab_pairs)*2} swapped evaluations)")
    print(f"Prepared Gemini packets: {len(gemini_cal)} cal + {len(gem_ab_pairs)} AB pairs (2 anonymized orders)")


class RateLimitedJudgeClient:
    """Strict concurrency=1, <= 8 RPM (>= 7.5s interval), 429 backoff 30s -> 60s -> 120s."""

    def __init__(self, base_url: str, api_key: str, model_id: str, min_interval_sec: float = 7.6):
        self.base_url = base_url.rstrip("/")
        self.api_key = api_key
        self.model_id = model_id
        self.min_interval_sec = max(7.5, min_interval_sec)
        self.last_start = 0.0

    def _wait_slot(self) -> None:
        now = time.monotonic()
        elapsed = now - self.last_start
        if self.last_start > 0 and elapsed < self.min_interval_sec:
            time.sleep(self.min_interval_sec - elapsed)
        self.last_start = time.monotonic()

    def call_json(self, system_prompt: str, user_text: str, image_path: Path, max_tokens: int = 2048) -> dict[str, Any]:
        img_b64 = base64.b64encode(image_path.read_bytes()).decode("ascii")
        payload = {
            "model": self.model_id,
            "messages": [
                {"role": "system", "content": system_prompt},
                {
                    "role": "user",
                    "content": [
                        {"type": "text", "text": user_text},
                        {"type": "image_url", "image_url": {"url": f"data:image/jpeg;base64,{img_b64}"}},
                    ],
                },
            ],
            "temperature": 0.0,
            "max_tokens": max_tokens,
            "response_format": {"type": "json_object"},
        }
        body_bytes = json.dumps(payload).encode("utf-8")
        backoff_schedule = [30, 60, 120]
        last_err = None

        for attempt in range(4):
            self._wait_slot()
            t0 = time.monotonic()
            req = urllib.request.Request(
                f"{self.base_url}/chat/completions",
                data=body_bytes,
                headers={
                    "Authorization": f"Bearer {self.api_key}",
                    "Content-Type": "application/json",
                    "User-Agent": "unspine-judge/0.1",
                },
                method="POST",
            )
            try:
                with urllib.request.urlopen(req, timeout=180) as resp:
                    raw = resp.read().decode("utf-8", errors="replace")
                dt = time.monotonic() - t0
                data = json.loads(raw)
                choice = data["choices"][0]
                content = choice["message"].get("content", "") or ""
                parsed = _parse_json_object(content)
                return {
                    "ok": True,
                    "parsed": parsed,
                    "raw_content": content,
                    "finish_reason": choice.get("finish_reason"),
                    "usage": data.get("usage", {}),
                    "latency_sec": round(dt, 3),
                    "attempts": attempt + 1,
                }
            except urllib.error.HTTPError as e:
                dt = time.monotonic() - t0
                err_body = e.read().decode("utf-8", errors="replace")[:300]
                last_err = f"HTTP {e.code}: {err_body}"
                if e.code == 429 and attempt < len(backoff_schedule):
                    retry_after = e.headers.get("Retry-After")
                    wait_s = backoff_schedule[attempt]
                    if retry_after and retry_after.strip().isdigit():
                        wait_s = max(wait_s, int(retry_after.strip()))
                    print(f"[RATE-LIMIT] 429 on attempt {attempt+1}, sleeping {wait_s}s...", flush=True)
                    time.sleep(wait_s)
                    continue
                if e.code in (500, 502, 503, 504) and attempt < 2:
                    wait_s = 15 * (attempt + 1)
                    print(f"[TRANSIENT] HTTP {e.code}, sleeping {wait_s}s...", flush=True)
                    time.sleep(wait_s)
                    continue
                return {"ok": False, "error": last_err, "latency_sec": round(dt, 3), "attempts": attempt + 1}
            except Exception as e:
                dt = time.monotonic() - t0
                last_err = f"{type(e).__name__}: {e}"
                if attempt < 2:
                    time.sleep(15 * (attempt + 1))
                    continue
                return {"ok": False, "error": last_err, "latency_sec": round(dt, 3), "attempts": attempt + 1}

        return {"ok": False, "error": last_err or "unknown error", "attempts": 4}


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
    raise ValueError(f"Could not parse JSON object from: {s[:200]}")


CAL_SYSTEM_PROMPT = """You are a strict, impartial multimodal PDF-to-EPUB quality auditor.
Compare the provided source PDF page image against the converted EPUB/Markdown output.
Score each of the 6 rubric axes on an integer 1-5 scale:
1 = severely broken / missing / unusable
2 = major errors or omissions
3 = acceptable with notable flaws
4 = good with only minor issues
5 = near-perfect / faithful

Axes:
1. text_completeness: All visible body text preserved without omission, duplication, garbling, or hallucination.
2. reading_order: Columns, footnotes, captions, and paragraph flow follow the natural reading order of the source page.
3. structure_headings: Headings (h1-h6), paragraphs, lists are semantically structured AND running headers/footers/page numbers are cleanly removed.
4. tables_figures: If the page has tables, cells/rows/columns/alignment match the image. If it has figures, `[EMBEDDED_IMAGE]` tags and captions are present and correctly placed. (If the page genuinely has neither tables nor figures, score 5 if none were hallucinated, or lower if spurious images/tables were inserted.)
5. toc_navigation: For multi-page books, evaluate whether the TOC accurately lists major chapters/sections cleanly without junk/page-number noise. For single/2-page docs, score N/A as null (JSON null).
6. reading_experience: Overall reflowable EPUB readability, CJK spacing/encoding (no mojibake/broken ligatures/TC-to-SC drift/raw markdown syntax).

Respond ONLY with a valid JSON object matching this exact schema:
{
  "text_completeness": <int 1-5>,
  "reading_order": <int 1-5>,
  "structure_headings": <int 1-5>,
  "tables_figures": <int 1-5>,
  "toc_navigation": <int 1-5 or null>,
  "reading_experience": <int 1-5>,
  "confidence": <float 0.0-1.0>,
  "key_defects": ["<concise defect 1>", "<concise defect 2>"],
  "rationale": "<1-2 concise sentences>"
}"""

AB_SYSTEM_PROMPT = """You are a strict, impartial blind pairwise judge comparing two anonymized PDF-to-EPUB conversions (Candidate A vs Candidate B) against the source PDF page image.
You do NOT know which tool produced A or B. Judge solely on fidelity to the source page image and reflowable EPUB reading quality:
- text completeness & accuracy (no omission, garbling, hallucination)
- reading order (multi-column, vertical, RTL, caption/footnote flow)
- structure & cleanup (headings, paragraphs, lists, running headers/footers removed)
- tables & figures (table structure/alignment; `[EMBEDDED_IMAGE]` presence and caption placement)
- for multi-page books: TOC cleanliness and cross-page continuity
- CJK spacing/encoding & overall reading experience

Do NOT favor longer outputs unless the extra content actually belongs on the page. Do NOT favor Candidate A by default.
Choose "A", "B", or "TIE" (only if quality is genuinely indistinguishable).

Respond ONLY with a valid JSON object matching this exact schema:
{
  "winner": "A" | "B" | "TIE",
  "margin": "decisive" | "slight" | "tie",
  "axis_winners": {
    "text_completeness": "A" | "B" | "TIE",
    "reading_order": "A" | "B" | "TIE",
    "structure_headings": "A" | "B" | "TIE",
    "tables_figures": "A" | "B" | "TIE",
    "toc_navigation": "A" | "B" | "TIE" | "NA",
    "reading_experience": "A" | "B" | "TIE"
  },
  "scores_A": {
    "text_completeness": <1-5>,
    "reading_order": <1-5>,
    "structure_headings": <1-5>,
    "tables_figures": <1-5>,
    "toc_navigation": <1-5 or null>,
    "reading_experience": <1-5>
  },
  "scores_B": {
    "text_completeness": <1-5>,
    "reading_order": <1-5>,
    "structure_headings": <1-5>,
    "tables_figures": <1-5>,
    "toc_navigation": <1-5 or null>,
    "reading_experience": <1-5>
  },
  "rationale": "<1-2 concise sentences citing concrete evidence from the image>"
}"""


def _load_done_keys(jsonl_path: Path, key_field: str) -> set[str]:
    done: set[str] = set()
    if not jsonl_path.exists():
        return done
    for line in jsonl_path.read_text(encoding="utf-8").splitlines():
        if not line.strip():
            continue
        try:
            rec = json.loads(line)
            if rec.get("ok") and rec.get(key_field):
                done.add(rec[key_field])
        except json.JSONDecodeError:
            continue
    return done


def _append_jsonl(jsonl_path: Path, rec: dict[str, Any]) -> None:
    jsonl_path.parent.mkdir(parents=True, exist_ok=True)
    with jsonl_path.open("a", encoding="utf-8") as f:
        f.write(json.dumps(rec, ensure_ascii=False) + "\n")


def run_calibration(args: argparse.Namespace, model_suffix: str, out_file: Path, subset_ids: set[str] | None = None) -> None:
    env = load_env(REPO_ROOT / ".env")
    base_url, api_key, full_model = resolve_meta_judge_model(env, model_suffix)
    client = RateLimitedJudgeClient(base_url, api_key, full_model, min_interval_sec=args.min_interval)

    cal_items = json.loads((RAW_DIR / "calibration_manifest.json").read_text(encoding="utf-8"))
    text_cache = json.loads((RAW_DIR / "cal_texts_cache.json").read_text(encoding="utf-8"))
    img_map = json.loads((RAW_DIR / "cal_images_cache.json").read_text(encoding="utf-8"))

    if subset_ids is not None:
        cal_items = [it for it in cal_items if it["item_id"] in subset_ids]
    if args.limit > 0:
        cal_items = cal_items[:args.limit]

    done = _load_done_keys(out_file, "item_id")
    pending = [it for it in cal_items if it["item_id"] not in done]
    print(f"[CALIBRATION:{model_suffix}] total={len(cal_items)} done={len(done)} pending={len(pending)}", flush=True)

    for idx, it in enumerate(pending, start=1):
        iid = it["item_id"]
        doc_kind = "multi-page book slice (page " + str(it["page_num"]) + " + TOC)" if it["is_book"] else "single/2-page document"
        user_text = (
            f"Source language: {it['lang']}\n"
            f"Document type: {doc_kind}\n"
            f"Note on toc_navigation: {'score 1-5 using the Book TOC list below' if it['is_book'] else 'return null (not a multi-page book)'}\n\n"
            f"{text_cache[iid]}"
        )
        res = client.call_json(CAL_SYSTEM_PROMPT, user_text, Path(img_map[iid]), max_tokens=2048)
        rec = {
            "item_id": iid,
            "judge_family": "meta",
            "judge_model_suffix": model_suffix,
            "split": it["split"],
            "doc_id": it["doc_id"],
            "lang": it["lang"],
            "page_num": it["page_num"],
            "is_book": it["is_book"],
            "tool": it["tool"],
            "ok": res["ok"],
            "scores": res.get("parsed"),
            "error": res.get("error"),
            "finish_reason": res.get("finish_reason"),
            "usage": res.get("usage"),
            "latency_sec": res.get("latency_sec"),
            "attempts": res.get("attempts"),
            "ts": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        }
        _append_jsonl(out_file, rec)
        status = "OK" if res["ok"] else f"ERR({res.get('error','')[:60]})"
        print(f"  [{idx}/{len(pending)}] {iid} -> {status} ({res.get('latency_sec')}s)", flush=True)


def run_ab(args: argparse.Namespace) -> None:
    env = load_env(REPO_ROOT / ".env")
    base_url, api_key, full_model = resolve_meta_judge_model(env, args.model_suffix)
    client = RateLimitedJudgeClient(base_url, api_key, full_model, min_interval_sec=args.min_interval)

    ab_pairs = json.loads((RAW_DIR / "ab_manifest.json").read_text(encoding="utf-8"))
    ab_texts = json.loads((RAW_DIR / "ab_texts_cache.json").read_text(encoding="utf-8"))
    ab_images = json.loads((RAW_DIR / "ab_images_cache.json").read_text(encoding="utf-8"))
    if args.limit > 0:
        ab_pairs = ab_pairs[:args.limit]

    out_file = RAW_DIR / "ab_meta.jsonl"
    done = _load_done_keys(out_file, "eval_id")

    tasks = []
    for p in ab_pairs:
        for order_num in (1, 2):
            eval_id = f"{p['pair_id']}__order{order_num}"
            if eval_id not in done:
                tasks.append((p, order_num, eval_id))

    print(f"[BLIND-AB:{args.model_suffix}] pairs={len(ab_pairs)} total_calls={len(ab_pairs)*2} done={len(done)} pending={len(tasks)}", flush=True)

    for idx, (p, order_num, eval_id) in enumerate(tasks, start=1):
        tA = p[f"order{order_num}_A"]
        tB = p[f"order{order_num}_B"]
        doc_kind = f"multi-page book slice (page {p['page_num']} + TOC)" if p["is_book"] else "single-page document"
        user_text = (
            f"Source language: {p['lang']}\n"
            f"Document type: {doc_kind}\n"
            f"Note: toc_navigation should be scored only for multi-page books (use 'NA' / null otherwise).\n\n"
            f"#################### CANDIDATE A ####################\n{ab_texts[p['pair_id']][tA]}\n\n"
            f"#################### CANDIDATE B ####################\n{ab_texts[p['pair_id']][tB]}\n"
        )
        res = client.call_json(AB_SYSTEM_PROMPT, user_text, Path(ab_images[p["pair_id"]]), max_tokens=2048)
        raw_winner = (res.get("parsed") or {}).get("winner") if res["ok"] else None
        mapped_winner = None
        if raw_winner == "A":
            mapped_winner = tA
        elif raw_winner == "B":
            mapped_winner = tB
        elif raw_winner == "TIE":
            mapped_winner = "TIE"

        rec = {
            "eval_id": eval_id,
            "pair_id": p["pair_id"],
            "order_num": order_num,
            "opponent": p["opponent"],
            "split": p["split"],
            "doc_id": p["doc_id"],
            "lang": p["lang"],
            "page_num": p["page_num"],
            "is_book": p["is_book"],
            "A_tool": tA,
            "B_tool": tB,
            "judge_family": "meta",
            "judge_model_suffix": args.model_suffix,
            "ok": res["ok"],
            "raw_winner": raw_winner,
            "mapped_winner": mapped_winner,
            "verdict": res.get("parsed"),
            "error": res.get("error"),
            "finish_reason": res.get("finish_reason"),
            "usage": res.get("usage"),
            "latency_sec": res.get("latency_sec"),
            "attempts": res.get("attempts"),
            "ts": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        }
        _append_jsonl(out_file, rec)
        status = f"OK(win={raw_winner}->{mapped_winner})" if res["ok"] else f"ERR({res.get('error','')[:60]})"
        print(f"  [{idx}/{len(tasks)}] {eval_id} -> {status} ({res.get('latency_sec')}s)", flush=True)


def main() -> None:
    parser = argparse.ArgumentParser(description="Multi-family judge harness for unspine validation")
    sub = parser.add_subparsers(dest="cmd", required=True)

    sub.add_parser("prepare", help="Build manifests, render images, extract anonymized text caches & Gemini packets")

    p_cal = sub.add_parser("run-calibration", help="Run Meta judge calibration (resumable)")
    p_cal.add_argument("--model-suffix", default="muse-wonder-full-1.0")
    p_cal.add_argument("--min-interval", type=float, default=7.6)
    p_cal.add_argument("--limit", type=int, default=0)

    p_ab = sub.add_parser("run-ab", help="Run Meta blind position-swapped A/B evaluation (resumable)")
    p_ab.add_argument("--model-suffix", default="muse-wonder-full-1.0")
    p_ab.add_argument("--min-interval", type=float, default=7.6)
    p_ab.add_argument("--limit", type=int, default=0)

    p_sp = sub.add_parser("run-spark-spot", help="Optional muse-spark-1.3 spot-check on stratified subset")
    p_sp.add_argument("--min-interval", type=float, default=7.6)
    p_sp.add_argument("--n", type=int, default=12)

    p_all = sub.add_parser("all", help="Run prepare + calibration + blind AB")
    p_all.add_argument("--model-suffix", default="muse-wonder-full-1.0")
    p_all.add_argument("--min-interval", type=float, default=7.6)
    p_all.add_argument("--limit", type=int, default=0)
    p_all.add_argument("--spark-spot", type=int, default=0)

    args = parser.parse_args()
    if args.cmd == "prepare":
        cmd_prepare(args)
    elif args.cmd == "run-calibration":
        run_calibration(args, args.model_suffix, RAW_DIR / "calibration_meta.jsonl")
    elif args.cmd == "run-ab":
        run_ab(args)
    elif args.cmd == "run-spark-spot":
        gem_key = json.loads((RAW_DIR / "gemini_cal_key.json").read_text(encoding="utf-8"))
        subset = {x["item_id"] for x in gem_key[:args.n]}
        args.limit = 0
        run_calibration(args, "muse-spark-1.3", RAW_DIR / "calibration_spark_spot.jsonl", subset_ids=subset)
    elif args.cmd == "all":
        cmd_prepare(args)
        run_calibration(args, args.model_suffix, RAW_DIR / "calibration_meta.jsonl")
        run_ab(args)
        if args.spark_spot > 0:
            gem_key = json.loads((RAW_DIR / "gemini_cal_key.json").read_text(encoding="utf-8"))
            subset = {x["item_id"] for x in gem_key[:args.spark_spot]}
            run_calibration(args, "muse-spark-1.3", RAW_DIR / "calibration_spark_spot.jsonl", subset_ids=subset)


if __name__ == "__main__":
    main()
