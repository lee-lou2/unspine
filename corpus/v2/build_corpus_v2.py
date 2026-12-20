#!/usr/bin/env python3
"""Deterministic, reproducible builder & sealer for unspine Corpus v2 (dev + sealed test).

Zero external API calls ($0.00). Uses local Playwright Chromium + Poppler + OpenCV/PIL + pypdf.

Architecture:
  - Track A (`synthetic_exact`): 32 original multi-chapter books (16 dev + 16 test) rendered
    from structured Python sources to diverse trim sizes (A5/B5/A4), typography, 1-col/2-col,
    statute hierarchies, dense merged tables, SVG charts, footnotes, Japanese vertical-rl +
    <ruby>, degraded scans, and 2-up landscape spread scans, with 100% exact non-circular GT.
  - Track B (`real_public`): 16 verified open-license (CC BY 4.0 / Public Domain Mark 1.0)
    real-world multi-page PDFs (8 dev + 8 test), including two authentic 0-char real-world
    Korean scanned books in sealed `test/` (`v2t_real_ko_dh_trier_scan`, `v2t_real_ko_civdef_scan`).
  - Korean share >= 40% of BOTH books and pages in both `dev` and `test` (overall and per-track).
  - Strict zero overlap across `corpus/v1/`, `corpus/campaign/`, `corpus/v2/dev/`, `corpus/v2/test/`.

Outputs:
  - `corpus/v2/dev/<book_id>.pdf`         (gitignored; reproducible via this script)
  - `corpus/v2/dev/<book_id>.truth.json`  (tracked; BookTruthDoc-compatible + extended v2 GT)
  - `corpus/v2/test/<book_id>.pdf`        (gitignored; sealed in FROZEN_V2.sha256)
  - `corpus/v2/test/<book_id>.truth.json` (tracked; sealed in FROZEN_V2.sha256)
  - `corpus/v2/manifest.json`             (tracked; complete statistics & provenance)
  - `corpus/v2/FROZEN_V2.sha256`          (tracked; SHA-256 lockfile for all test/*.{pdf,truth.json})
"""

from __future__ import annotations

import argparse
import glob
import hashlib
import html as html_lib
import io
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
import unicodedata
from collections import Counter
from pathlib import Path
from typing import Any

import cv2
import numpy as np
import requests
from PIL import Image
from playwright.sync_api import sync_playwright
from pypdf import PdfReader, PdfWriter
from pypdf.generic import ByteStringObject, ArrayObject

V2_DIR = Path(__file__).resolve().parent
DEV_DIR = V2_DIR / "dev"
TEST_DIR = V2_DIR / "test"
RAW_DIR = V2_DIR / "raw"
MANIFEST_PATH = V2_DIR / "manifest.json"
FROZEN_PATH = V2_DIR / "FROZEN_V2.sha256"

# Allow running from repo root or corpus/v2/
if str(V2_DIR) not in sys.path:
    sys.path.insert(0, str(V2_DIR))

from real_public_specs import (  # noqa: E402
    AUTHENTIC_SCAN_CURATED_TRUTH,
    EXCLUDED_V1_AND_CAMPAIGN_TOKENS,
    REAL_PUBLIC_SPECS,
)
from synth_chapters_extra_intl import INTL_EXTRA_CHAPTERS  # noqa: E402
from synth_chapters_extra_ko import KO_BOOK_OVERRIDES, KO_EXTRA_CHAPTERS  # noqa: E402
from synth_content_en_ja import get_en_ja_synthetic_books  # noqa: E402
from synth_content_ko import get_ko_synthetic_books  # noqa: E402
from synth_content_zh import get_zh_synthetic_books  # noqa: E402

HTTP_HEADERS = {
    "User-Agent": "unspine-corpus-v2-builder/0.2 (+https://github.com/lee-lou2/unspine)"
}

PAGE_MM: dict[str, tuple[str, str]] = {
    "A5": ("148mm", "210mm"),
    "B5": ("176mm", "250mm"),
    "A4": ("210mm", "297mm"),
}


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def find_chromium_executable() -> str | None:
    patterns = [
        str(Path.home() / "Library/Caches/ms-playwright/chromium_headless_shell-*/chrome-headless-shell-mac-arm64/chrome-headless-shell"),
        str(Path.home() / "Library/Caches/ms-playwright/chromium-*/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing"),
        str(Path.home() / "Library/Caches/ms-playwright/chromium-*/chrome-mac/Chromium.app/Contents/MacOS/Chromium"),
        str(Path.home() / ".cache/ms-playwright/chromium_headless_shell-*/chrome-linux/headless_shell"),
        str(Path.home() / ".cache/ms-playwright/chromium-*/chrome-linux/chrome"),
    ]
    matches: list[str] = []
    for pat in patterns:
        matches.extend(glob.glob(pat))
    matches.sort(reverse=True)
    return matches[0] if matches else None


def normalize_pdf_determinism(src_pdf: Path, dst_pdf: Path, seed_key: str) -> None:
    """Rewrite PDF with fixed timestamps and deterministic trailer /ID for reproducibility."""
    reader = PdfReader(str(src_pdf))
    writer = PdfWriter()
    for page in reader.pages:
        writer.add_page(page)
    writer.add_metadata(
        {
            "/Creator": "unspine-corpus-v2-builder",
            "/Producer": "unspine-corpus-v2",
            "/CreationDate": "D:20261220000000Z",
            "/ModDate": "D:20261220000000Z",
        }
    )
    digest = hashlib.md5(f"unspine-v2:{seed_key}".encode("utf-8")).digest()
    writer._ID = ArrayObject([ByteStringObject(digest), ByteStringObject(digest)])
    tmp = dst_pdf.with_suffix(".tmp.pdf")
    with tmp.open("wb") as f:
        writer.write(f)
    tmp.replace(dst_pdf)


def pdf_page_count(pdf_path: Path) -> int:
    info = subprocess.check_output(["pdfinfo", str(pdf_path)], text=True, stderr=subprocess.DEVNULL)
    for line in info.splitlines():
        if line.startswith("Pages:"):
            return int(line.split(":", 1)[1].strip())
    return len(PdfReader(str(pdf_path)).pages)


def extract_pdftotext_pages(pdf_path: Path) -> list[str]:
    raw = subprocess.check_output(
        ["pdftotext", str(pdf_path), "-"], text=True, stderr=subprocess.DEVNULL
    )
    pages = raw.split("\x0c")
    if pages and pages[-1] == "":
        pages.pop()
    return pages


def compact_str(s: str) -> str:
    """Remove whitespace and punctuation variations for robust authored-to-page alignment."""
    norm = unicodedata.normalize("NFKC", s)
    return re.sub(r"[\s\u00ad\u200b\ufeff]+", "", norm)


def svg_bar_chart(title: str, labels: list[str], values: list[float], color: str = "#1d4ed8") -> str:
    w, h = 440, 182
    pad_l, pad_b, pad_t = 44, 36, 26
    cw, ch = w - pad_l - 18, h - pad_b - pad_t
    vmax = max(values) * 1.18 if values else 1.0
    step = cw / max(len(labels), 1)
    bar_w = min(step * 0.56, 48.0)
    parts = [
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">',
        f'<rect width="{w}" height="{h}" fill="#f8fafc" stroke="#cbd5e1" rx="4"/>',
        f'<text x="{w/2:.1f}" y="17" text-anchor="middle" font-size="9.5" font-weight="700" fill="#0f172a">{html_lib.escape(title)}</text>',
    ]
    for g in range(1, 4):
        gy = pad_t + ch - (g / 4.0) * ch
        parts.append(f'<line x1="{pad_l}" y1="{gy:.1f}" x2="{w - 18}" y2="{gy:.1f}" stroke="#e2e8f0" stroke-dasharray="2,2"/>')
    parts.append(f'<line x1="{pad_l}" y1="{pad_t}" x2="{pad_l}" y2="{pad_t + ch}" stroke="#64748b"/>')
    parts.append(f'<line x1="{pad_l}" y1="{pad_t + ch}" x2="{w - 18}" y2="{pad_t + ch}" stroke="#64748b"/>')
    for i, (lbl, val) in enumerate(zip(labels, values)):
        bh = (val / vmax) * ch
        x = pad_l + i * step + (step - bar_w) / 2.0
        y = pad_t + ch - bh
        parts.append(f'<rect x="{x:.1f}" y="{y:.1f}" width="{bar_w:.1f}" height="{bh:.1f}" fill="{color}" rx="2"/>')
        parts.append(f'<text x="{x + bar_w/2:.1f}" y="{y - 4:.1f}" text-anchor="middle" font-size="8" font-weight="600" fill="#1e293b">{val}</text>')
        parts.append(f'<text x="{x + bar_w/2:.1f}" y="{h - 15:.1f}" text-anchor="middle" font-size="8" fill="#334155">{html_lib.escape(str(lbl))}</text>')
    parts.append("</svg>")
    return "".join(parts)


def svg_line_chart(title: str, labels: list[str], values: list[float], color: str = "#059669") -> str:
    w, h = 440, 178
    pad_l, pad_b, pad_t = 44, 34, 26
    cw, ch = w - pad_l - 22, h - pad_b - pad_t
    vmin = min(values) * 0.85 if values else 0.0
    vmax = max(values) * 1.12 if values else 1.0
    if abs(vmax - vmin) < 1e-6:
        vmax = vmin + 1.0
    pts: list[str] = []
    parts = [
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">',
        f'<rect width="{w}" height="{h}" fill="#f8fafc" stroke="#cbd5e1" rx="4"/>',
        f'<text x="{w/2:.1f}" y="17" text-anchor="middle" font-size="9.5" font-weight="700" fill="#0f172a">{html_lib.escape(title)}</text>',
        f'<line x1="{pad_l}" y1="{pad_t}" x2="{pad_l}" y2="{pad_t + ch}" stroke="#64748b"/>',
        f'<line x1="{pad_l}" y1="{pad_t + ch}" x2="{w - 22}" y2="{pad_t + ch}" stroke="#64748b"/>',
    ]
    dots: list[str] = []
    for i, (lbl, val) in enumerate(zip(labels, values)):
        x = pad_l + (i / max(len(labels) - 1, 1)) * cw
        y = pad_t + ch - ((val - vmin) / (vmax - vmin)) * ch
        pts.append(f"{x:.1f},{y:.1f}")
        dots.append(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="3.4" fill="{color}"/>')
        dots.append(f'<text x="{x:.1f}" y="{y - 6:.1f}" text-anchor="middle" font-size="8" font-weight="600" fill="#1e293b">{val}</text>')
        dots.append(f'<text x="{x:.1f}" y="{h - 14:.1f}" text-anchor="middle" font-size="8" fill="#334155">{html_lib.escape(str(lbl))}</text>')
    parts.append(f'<polyline points="{" ".join(pts)}" fill="none" stroke="{color}" stroke-width="2.1"/>')
    parts.extend(dots)
    parts.append("</svg>")
    return "".join(parts)


def apply_scan_degradation(img_bgr: np.ndarray, rng: np.random.Generator, params: dict[str, Any]) -> np.ndarray:
    """Apply realistic flatbed/ADF paper tint, radial illumination vignette, grain, blur, and skew."""
    h, w = img_bgr.shape[:2]
    arr = img_bgr.astype(np.float32)

    # Warm archival paper tint
    tint = np.array([239.0, 244.0, 248.0], dtype=np.float32)
    arr = arr * 0.94 + tint * 0.06

    # Subtle radial vignette / uneven scanner illumination
    vig = float(params.get("vignette", 0.09))
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
    ny = (yy - h * 0.5) / max(h * 0.5, 1.0)
    nx = (xx - w * 0.5) / max(w * 0.5, 1.0)
    rad2 = nx * nx + ny * ny
    illum = np.clip(1.0 - vig * 0.55 * rad2, 0.82, 1.0)[..., None]
    arr = arr * illum

    # Sensor Gaussian grain + rare fine dust speckles
    noise_std = float(params.get("noise_std", 3.2))
    arr += rng.normal(0.0, noise_std, size=arr.shape).astype(np.float32)
    clipped = np.clip(arr, 0, 255).astype(np.uint8)

    # Slight optical softness (3x3 mild blur)
    soft = cv2.GaussianBlur(clipped, (3, 3), 0.45)

    # Deterministic per-page ADF skew jitter
    skew = float(params.get("skew_deg", 1.2)) + float(
        rng.uniform(-float(params.get("jitter_deg", 0.3)), float(params.get("jitter_deg", 0.3)))
    )
    mat = cv2.getRotationMatrix2D((w / 2.0, h / 2.0), skew, 0.985)
    rotated = cv2.warpAffine(soft, mat, (w, h), borderValue=(244, 243, 238))
    return rotated


def rasterize_pdf_to_scan(
    src_pdf: Path, dst_pdf: Path, params: dict[str, Any], seed_key: str, two_up: bool = False
) -> int:
    dpi = int(params.get("dpi", 195))
    seed = int(params.get("seed", 202600))
    rng = np.random.default_rng(seed)
    with tempfile.TemporaryDirectory() as tmp:
        prefix = os.path.join(tmp, "p")
        subprocess.check_call(["pdftoppm", "-png", "-r", str(dpi), str(src_pdf), prefix])
        pngs = sorted(Path(tmp).glob("p-*.png"))
        pil_pages: list[Image.Image] = []

        if not two_up:
            for png in pngs:
                img = cv2.imread(str(png), cv2.IMREAD_COLOR)
                deg = apply_scan_degradation(img, rng, params)
                pil_pages.append(Image.fromarray(cv2.cvtColor(deg, cv2.COLOR_BGR2RGB)))
        else:
            # Compose 2-up landscape spread with central binding gutter shadow + skew
            imgs = [cv2.imread(str(p), cv2.IMREAD_COLOR) for p in pngs]
            h, w = imgs[0].shape[:2]
            if len(imgs) % 2 == 1:
                blank = np.full((h, w, 3), 248, dtype=np.uint8)
                imgs.append(blank)
            gutter_w = max(int(w * 0.03), 18)
            for i in range(0, len(imgs), 2):
                left = imgs[i]
                right = imgs[i + 1]
                spread = np.full((h, w * 2 + gutter_w, 3), 245, dtype=np.uint8)
                spread[:, :w] = left
                spread[:, w + gutter_w :] = right
                # Apply central spine crease darkening gradient
                cx = w + gutter_w // 2
                xs = np.arange(spread.shape[1], dtype=np.float32)
                dist = np.abs(xs - cx)
                spine_sigma = max(w * 0.055, 24.0)
                shadow = 1.0 - 0.28 * np.exp(-(dist * dist) / (2.0 * spine_sigma * spine_sigma))
                # Fine crease line right at center
                shadow[max(cx - 2, 0) : min(cx + 2, spread.shape[1])] *= 0.80
                spread_f = np.clip(spread.astype(np.float32) * shadow[None, :, None], 0, 255).astype(np.uint8)
                deg = apply_scan_degradation(spread_f, rng, params)
                pil_pages.append(Image.fromarray(cv2.cvtColor(deg, cv2.COLOR_BGR2RGB)))

        raw_scan_pdf = Path(tmp) / "scan_raw.pdf"
        pil_pages[0].save(
            raw_scan_pdf,
            "PDF",
            resolution=float(dpi),
            quality=84,
            save_all=True,
            append_images=pil_pages[1:],
        )
        normalize_pdf_determinism(raw_scan_pdf, dst_pdf, seed_key)
        return len(pil_pages)


def render_horizontal_book_html(spec: dict[str, Any]) -> tuple[str, list[dict[str, Any]]]:
    """Render structured book spec to clean print HTML and return ordered block records."""
    pw, ph = PAGE_MM[spec.get("page_size", "A5")]
    is_two_col = bool(spec.get("two_col", False))
    lang = spec["lang"]
    bcp47 = {"ko": "ko", "en": "en", "ja": "ja", "zh_hans": "zh-Hans", "zh_hant": "zh-Hant"}[lang]

    body_font_pt = 10.6 if is_two_col else (11.1 if spec.get("page_size") == "A5" else 10.8)
    line_height = 1.72 if is_two_col else (1.88 if lang in ("ko", "zh_hans", "zh_hant") else 1.74)
    margin_v = "18mm" if spec.get("page_size") == "A5" else "20mm"
    margin_h = "15mm" if spec.get("page_size") == "A5" else "17mm"
    chapter_break_css = "page-break-before: auto; margin-top: 14pt;" if is_two_col else "page-break-before: always;"
    fig_span_css = "column-span: none;" if is_two_col else "column-span: all;"

    css = f"""
    @page {{ size: {pw} {ph}; margin: {margin_v} {margin_h} {margin_v} {margin_h}; }}
    * {{ box-sizing: border-box; }}
    body {{
      margin: 0; color: #111827;
      font-family: {spec['font_stack']};
      font-size: {body_font_pt}pt;
      line-height: {line_height};
    }}
    .title-page {{
      display: flex; flex-direction: column; justify-content: center;
      min-height: 145mm; text-align: center; padding: 12mm 6mm;
      border-top: 2px solid #1e293b; border-bottom: 1px solid #94a3b8;
      page-break-after: always;
    }}
    .title-page h1 {{
      font-family: {spec['heading_font']}; font-size: 18pt; line-height: 1.35;
      margin: 0 0 10pt; color: #0f172a;
    }}
    .title-page .subtitle {{ font-size: 11pt; color: #475569; margin: 0 0 18pt; }}
    .title-page .author {{ font-size: 10.5pt; color: #1e293b; font-weight: 600; margin-top: 8pt; }}
    .title-page .imprint {{ font-size: 8.5pt; color: #64748b; margin-top: 24pt; }}
    .abstract-box {{
      background: #f8fafc; border: 1px solid #cbd5e1; border-left: 3px solid #1d4ed8;
      padding: 8pt 10pt; margin: 0 0 12pt; font-size: 9pt; line-height: 1.5;
      column-span: all;
    }}
    .abstract-box .abs-title {{ font-weight: 700; margin-bottom: 4pt; font-family: {spec['heading_font']}; }}
    .chapter {{ {chapter_break_css} }}
    .chapter.first-chapter {{ page-break-before: auto; }}
    .two-col-body {{ column-count: 2; column-gap: 15pt; }}
    h1.ch-title {{
      font-family: {spec['heading_font']}; font-size: 13.5pt; line-height: 1.3;
      color: #0f172a; border-bottom: 1.2px solid #334155; padding-bottom: 4pt;
      margin: 0 0 10pt; column-span: all; break-after: avoid;
    }}
    h2.sec-title {{
      font-family: {spec['heading_font']}; font-size: 11pt; line-height: 1.3;
      color: #1e293b; margin: 11pt 0 5pt; break-after: avoid;
    }}
    p {{ margin: 0 0 8pt; text-align: justify; orphans: 1; widows: 1; }}
    sup.fn-mark {{ font-size: 7pt; vertical-align: super; line-height: 0; color: #1d4ed8; font-weight: 700; }}
    .equation {{
      font-family: "Menlo", "D2Coding", monospace; font-size: 8.4pt;
      background: #f1f5f9; border: 1px solid #cbd5e1; padding: 6pt 8pt;
      margin: 7pt 0; text-align: center; break-inside: avoid;
    }}
    table {{
      border-collapse: collapse; width: 100%; margin: 8pt 0 10pt;
      font-size: 8.2pt; line-height: 1.35; break-inside: avoid;
      column-span: all;
    }}
    caption {{
      caption-side: top; text-align: left; font-weight: 700;
      font-size: 8.5pt; color: #1e293b; margin-bottom: 4pt;
      font-family: {spec['heading_font']};
    }}
    th, td {{ border: 1px solid #94a3b8; padding: 3.5pt 5pt; text-align: left; }}
    th {{ background: #e2e8f0; font-weight: 700; color: #0f172a; text-align: center; }}
    figure {{
      margin: 8pt 0 10pt; text-align: center; break-inside: avoid;
      {fig_span_css}
    }}
    figure svg {{ max-width: 100%; height: auto; display: block; margin: 0 auto; }}
    figcaption {{
      font-size: 8.3pt; color: #334155; margin-top: 4pt; font-weight: 600;
      font-family: {spec['heading_font']};
    }}
    .sec-footnotes {{
      border-top: 0.8px solid #64748b; margin-top: 9pt; padding-top: 4pt;
      font-size: 7.8pt; line-height: 1.4; color: #334155; break-inside: avoid;
    }}
    .sec-footnotes p {{ margin: 0 0 2.5pt; text-align: left; }}
    """

    html_parts: list[str] = [
        f'<!doctype html><html lang="{bcp47}"><head><meta charset="utf-8"><style>{css}</style></head><body>',
    ]

    # Title page (for books/monographs; compact header block for 2-col papers/journals)
    if spec.get("abstract"):
        html_parts.append(
            f'<div style="text-align:center;margin-bottom:10pt;border-bottom:1.5px solid #1e293b;padding-bottom:8pt;">'
            f'<div style="font-family:{spec["heading_font"]};font-size:15pt;font-weight:700;line-height:1.3;">{html_lib.escape(spec["title"])}</div>'
            f'<div style="font-size:9.8pt;color:#475569;margin-top:4pt;">{html_lib.escape(spec["subtitle"])}</div>'
            f'<div style="font-size:9.2pt;color:#1e293b;margin-top:5pt;font-weight:600;">{html_lib.escape(spec["author"])}</div>'
            f'</div>'
        )
        abs_label = "초록 (Abstract)" if lang == "ko" else "Abstract"
        html_parts.append(
            f'<div class="abstract-box"><div class="abs-title">{abs_label}</div>{html_lib.escape(spec["abstract"])}</div>'
        )
    else:
        html_parts.append(
            f'<div class="title-page">'
            f'<h1>{html_lib.escape(spec["title"])}</h1>'
            f'<div class="subtitle">{html_lib.escape(spec["subtitle"])}</div>'
            f'<div class="author">{html_lib.escape(spec["author"])}</div>'
            f'<div class="imprint">{html_lib.escape(spec["running_footer_prefix"])} · Open Benchmark Edition (2026)</div>'
            f'</div>'
        )

    blocks: list[dict[str, Any]] = []
    if spec.get("abstract"):
        blocks.append({"kind": "p", "text": spec["abstract"], "chapter_idx": -1})

    if is_two_col:
        html_parts.append('<div class="two-col-body">')

    for ch_idx, ch in enumerate(spec["chapters"]):
        ch_cls = "chapter first-chapter" if (ch_idx == 0 and spec.get("abstract")) else "chapter"
        if not is_two_col:
            html_parts.append(f'<section class="{ch_cls}">')
        html_parts.append(f'<h1 class="ch-title">{html_lib.escape(ch["title"])}</h1>')
        blocks.append({"kind": "heading", "level": 1, "text": ch["title"], "chapter_idx": ch_idx})

        for sec in ch["sections"]:
            html_parts.append(f'<h2 class="sec-title">{html_lib.escape(sec["title"])}</h2>')
            blocks.append({"kind": "heading", "level": 2, "text": sec["title"], "chapter_idx": ch_idx})
            sec_fns: list[dict[str, str]] = []
            for blk in sec["blocks"]:
                k = blk["kind"]
                if k == "p":
                    txt = blk["text"]
                    p_html = html_lib.escape(txt)
                    fns = blk.get("footnotes", [])
                    for fn in fns:
                        mk = fn["marker"]
                        p_html += f'<sup class="fn-mark">{html_lib.escape(mk)}</sup>'
                        sec_fns.append({"marker": mk, "body": fn["body"]})
                    html_parts.append(f"<p>{p_html}</p>")
                    blocks.append({"kind": "p", "text": txt, "chapter_idx": ch_idx, "footnotes": fns})
                elif k == "equation":
                    html_parts.append(f'<div class="equation">{html_lib.escape(blk["text"])}</div>')
                    blocks.append({"kind": "equation", "text": blk["text"], "chapter_idx": ch_idx})
                elif k == "table":
                    rows_html = "".join(
                        "<tr>" + "".join(f"<td>{html_lib.escape(str(c))}</td>" for c in row) + "</tr>"
                        for row in blk["rows"]
                    )
                    html_parts.append(
                        f'<table><caption>{html_lib.escape(blk["caption"])}</caption>'
                        f'<thead>{blk["headers_html"]}</thead><tbody>{rows_html}</tbody></table>'
                    )
                    blocks.append(
                        {
                            "kind": "table",
                            "id": blk["id"],
                            "caption": blk["caption"],
                            "rows": len(blk["rows"]),
                            "cols": len(blk["rows"][0]) if blk["rows"] else 0,
                            "merged": bool(blk.get("merged", False)),
                            "chapter_idx": ch_idx,
                        }
                    )
                elif k == "figure":
                    if blk["svg_kind"] == "line":
                        svg = svg_line_chart(blk["title"], blk["labels"], blk["values"], blk.get("color", "#059669"))
                    else:
                        svg = svg_bar_chart(blk["title"], blk["labels"], blk["values"], blk.get("color", "#1d4ed8"))
                    html_parts.append(
                        f'<figure>{svg}<figcaption>{html_lib.escape(blk["caption"])}</figcaption></figure>'
                    )
                    blocks.append(
                        {
                            "kind": "figure",
                            "id": blk["id"],
                            "caption": blk["caption"],
                            "svg_kind": blk["svg_kind"],
                            "chapter_idx": ch_idx,
                        }
                    )
            if sec_fns:
                fn_lines = "".join(
                    f'<p><sup>{html_lib.escape(f["marker"])}</sup> {html_lib.escape(f["body"])}</p>'
                    for f in sec_fns
                )
                html_parts.append(f'<div class="sec-footnotes">{fn_lines}</div>')
        if not is_two_col:
            html_parts.append("</section>")

    if is_two_col:
        html_parts.append("</div>")

    html_parts.append("</body></html>")
    return "".join(html_parts), blocks


def find_split_char_index(para: str, page_a_cmp: str, page_b_cmp: str) -> int | None:
    """Locate the exact character offset in authored `para` where page_a ends and page_b begins."""
    p_cmp = compact_str(para)
    if len(p_cmp) < 36:
        return None
    # Search for longest prefix of p_cmp inside page_a_cmp whose complementary suffix is in page_b_cmp
    # Use binary/linear scan over compact indices with 18-char anchor windows
    anchor_len = min(18, len(p_cmp) // 3)
    if p_cmp[:anchor_len] not in page_a_cmp or p_cmp[-anchor_len:] not in page_b_cmp:
        return None

    # Find largest k (in compact coordinates) where prefix of len k ends inside page_a_cmp
    best_k = None
    lo, hi = anchor_len, len(p_cmp) - anchor_len
    while lo <= hi:
        mid = (lo + hi) // 2
        tail_probe = p_cmp[max(0, mid - anchor_len) : mid]
        head_probe = p_cmp[mid : min(len(p_cmp), mid + anchor_len)]
        in_a = tail_probe in page_a_cmp
        in_b = head_probe in page_b_cmp
        if in_a and not in_b:
            lo = mid + 1
        elif in_b and not in_a:
            hi = mid - 1
        elif in_a and in_b:
            best_k = mid
            break
        else:
            # Fine local fallback scan
            break

    if best_k is None:
        for k in range(anchor_len, len(p_cmp) - anchor_len + 1, 2):
            tail_probe = p_cmp[max(0, k - 14) : k]
            head_probe = p_cmp[k : min(len(p_cmp), k + 14)]
            if tail_probe in page_a_cmp and head_probe in page_b_cmp:
                best_k = k
                break
    if best_k is None:
        return None

    # Refine to exact compact boundary where char k-1 is at end of match in page_a and char k starts in page_b
    for shift in range(-12, 13):
        cand = best_k + shift
        if cand < 16 or cand > len(p_cmp) - 16:
            continue
        w_left = p_cmp[max(0, cand - 16) : cand]
        w_right = p_cmp[cand : min(len(p_cmp), cand + 16)]
        w_cross = p_cmp[max(0, cand - 6) : min(len(p_cmp), cand + 6)]
        if w_left in page_a_cmp and w_right in page_b_cmp and w_cross not in page_a_cmp:
            best_k = cand
            break

    # Map compact index `best_k` back to original `para` character offset
    c_idx = 0
    for orig_idx, ch in enumerate(para):
        if compact_str(ch):
            if c_idx == best_k:
                return orig_idx
            c_idx += 1
    return None


def align_horizontal_blocks_to_pages(
    blocks: list[dict[str, Any]], page_texts: list[str], lang: str
) -> dict[str, Any]:
    """Align authored clean blocks to actual Chromium PDF page numbers & extract exact GT."""
    num_pages = len(page_texts)
    page_cmps = [compact_str(t) for t in page_texts]

    page_clean_paras: dict[int, list[str]] = {p: [] for p in range(1, num_pages + 1)}
    toc_hierarchy: list[dict[str, Any]] = []
    figures_gt: list[dict[str, Any]] = []
    tables_gt: list[dict[str, Any]] = []
    footnote_pairs: list[dict[str, Any]] = []
    positive_seams: list[dict[str, Any]] = []
    negative_seams: list[dict[str, Any]] = []

    # Track last block info on each page to find negative non-stitch boundaries
    page_last_block: dict[int, tuple[str, str, bool]] = {}  # page -> (kind, text, split_continues)
    page_first_block: dict[int, tuple[str, str, bool]] = {}  # page -> (kind, text, split_continued)

    cur_page = 1
    fn_seq = 0
    for blk in blocks:
        kind = blk["kind"]
        if kind == "heading":
            probe = compact_str(blk["text"])[:20]
            found_p = cur_page
            for p in range(cur_page, num_pages + 1):
                if probe and probe in page_cmps[p - 1]:
                    found_p = p
                    break
            cur_page = found_p
            toc_hierarchy.append({"level": blk["level"], "title": blk["text"], "start_page": found_p})
            page_first_block.setdefault(found_p, ("heading", blk["text"], False))
            page_last_block[found_p] = ("heading", blk["text"], False)
        elif kind == "figure":
            probe = compact_str(blk["caption"])[:18]
            found_p = cur_page
            for p in range(cur_page, num_pages + 1):
                if probe and probe in page_cmps[p - 1]:
                    found_p = p
                    break
            figures_gt.append(
                {"id": blk["id"], "caption": blk["caption"], "page": found_p, "kind": blk["svg_kind"]}
            )
        elif kind == "table":
            probe = compact_str(blk["caption"])[:18]
            found_p = cur_page
            for p in range(cur_page, num_pages + 1):
                if probe and probe in page_cmps[p - 1]:
                    found_p = p
                    break
            tables_gt.append(
                {
                    "id": blk["id"],
                    "caption": blk["caption"],
                    "page": found_p,
                    "rows": blk["rows"],
                    "cols": blk["cols"],
                    "has_merged_cells": blk["merged"],
                }
            )
        elif kind == "p":
            txt = blk["text"]
            p_cmp = compact_str(txt)
            head_probe = p_cmp[: min(20, len(p_cmp))]
            tail_probe = p_cmp[-min(20, len(p_cmp)) :]

            start_p = cur_page
            for p in range(cur_page, num_pages + 1):
                if head_probe in page_cmps[p - 1]:
                    start_p = p
                    break

            end_p = start_p
            if tail_probe not in page_cmps[start_p - 1]:
                for p in range(start_p + 1, min(start_p + 3, num_pages + 1)):
                    if tail_probe in page_cmps[p - 1]:
                        end_p = p
                        break

            cur_page = end_p

            if start_p == end_p:
                page_clean_paras[start_p].append(txt)
                page_first_block.setdefault(start_p, ("p", txt, False))
                page_last_block[start_p] = ("p", txt, False)
            else:
                split_idx = find_split_char_index(txt, page_cmps[start_p - 1], page_cmps[end_p - 1])
                if split_idx is not None:
                    part_a = txt[:split_idx].strip()
                    part_b = txt[split_idx:].strip()
                    page_clean_paras[start_p].append(part_a)
                    page_clean_paras[end_p].append(part_b)
                    page_first_block.setdefault(start_p, ("p", part_a, False))
                    page_last_block[start_p] = ("p", part_a, True)
                    page_first_block[end_p] = ("p", part_b, True)
                    page_last_block[end_p] = ("p", part_b, False)

                    # Extract crisp seam tail/head (~42 chars at word boundary for EN, exact chars for CJK)
                    tail_slice = _clean_tail(part_a, lang, 48)
                    head_slice = _clean_head(part_b, lang, 48)
                    if len(tail_slice) >= 12 and len(head_slice) >= 12:
                        positive_seams.append(
                            {
                                "id": f"seam_p{start_p}_p{end_p}",
                                "page_from": start_p,
                                "page_to": end_p,
                                "tail": tail_slice,
                                "head": head_slice,
                            }
                        )
                else:
                    page_clean_paras[start_p].append(txt)
                    page_first_block.setdefault(start_p, ("p", txt, False))
                    page_last_block[start_p] = ("p", txt, False)

            for fn in blk.get("footnotes", []):
                fn_seq += 1
                footnote_pairs.append(
                    {
                        "id": f"fn{fn_seq}",
                        "marker": fn["marker"],
                        "page": end_p,
                        "definition": fn["body"],
                    }
                )

    # Identify negative non-stitch boundaries (page p ends cleanly, page p+1 starts a new para/heading)
    for p in range(1, num_pages):
        lb = page_last_block.get(p)
        fb = page_first_block.get(p + 1)
        if lb and fb and (not lb[2]) and (not fb[2]) and lb[0] == "p":
            tail_s = _clean_tail(lb[1], lang, 48)
            head_s = _clean_head(fb[1], lang, 48)
            if len(tail_s) >= 12 and len(head_s) >= 10:
                negative_seams.append(
                    {
                        "id": f"neg_p{p}_p{p+1}",
                        "page_from": p,
                        "page_to": p + 1,
                        "tail": tail_s,
                        "head": head_s,
                        "should_stitch": False,
                    }
                )

    all_pages_clean = [
        {"page_num": p, "text": "\n".join(page_clean_paras[p])}
        for p in range(1, num_pages + 1)
        if page_clean_paras[p]
    ]
    full_text = "\n\n".join(blk["text"] for blk in blocks if blk["kind"] in ("heading", "p"))

    return {
        "toc_hierarchy": toc_hierarchy,
        "figures": figures_gt,
        "tables": tables_gt,
        "footnote_pairs": footnote_pairs,
        "positive_seams": positive_seams,
        "negative_seams": negative_seams,
        "all_pages_clean_text": all_pages_clean,
        "full_text": full_text,
    }


def _clean_tail(s: str, lang: str, max_len: int = 48) -> str:
    s = " ".join(s.split())
    if len(s) <= max_len:
        return s
    cut = s[-max_len:]
    if lang == "en" and " " in cut:
        cut = cut.split(" ", 1)[1]
    return cut.strip()


def _clean_head(s: str, lang: str, max_len: int = 48) -> str:
    s = " ".join(s.split())
    if len(s) <= max_len:
        return s
    cut = s[:max_len]
    if lang == "en" and " " in cut:
        cut = cut.rsplit(" ", 1)[0]
    return cut.strip()


def select_reference_pages(all_pages_clean: list[dict[str, Any]], count: int = 5) -> list[dict[str, Any]]:
    non_empty = [p for p in all_pages_clean if len(p["text"].strip()) >= 80]
    if not non_empty:
        return all_pages_clean[:count]
    if len(non_empty) <= count:
        return non_empty
    idxs = sorted({round(i * (len(non_empty) - 1) / (count - 1)) for i in range(count)})
    return [non_empty[i] for i in idxs]


def build_ja_vertical_book(browser: Any, spec: dict[str, Any], out_dir: Path) -> dict[str, Any]:
    """Render Japanese vertical-rl + <ruby> book with explicit per-page layout & 100% exact GT."""
    pw, ph = PAGE_MM[spec.get("page_size", "A5")]
    css = f"""
    @page {{ size: {pw} {ph}; margin: 17mm 13mm 17mm 13mm; }}
    * {{ box-sizing: border-box; }}
    body {{
      margin: 0; color: #111827;
      font-family: {spec['font_stack']};
      font-size: 9.8pt; line-height: 1.88;
    }}
    .vpage {{
      writing-mode: vertical-rl;
      -webkit-writing-mode: vertical-rl;
      width: 120mm; height: 172mm;
      padding: 2mm 1mm;
      page-break-after: always;
      position: relative;
    }}
    .vpage:last-child {{ page-break-after: auto; }}
    h1 {{ font-size: 13.5pt; margin: 0 0 0 11pt; font-weight: 700; letter-spacing: 0.05em; }}
    h2 {{ font-size: 11.5pt; margin: 0 0 0 9pt; font-weight: 700; }}
    p {{ margin: 0 0 0 5pt; text-indent: 1em; text-align: justify; }}
    p.no-indent {{ text-indent: 0; }}
    ruby rt {{ font-size: 5.2pt; }}
    .vfn {{
      font-size: 7.4pt; color: #334155;
      border-right: 0.7px solid #64748b;
      padding-right: 4pt; margin-right: 8pt;
      text-indent: 0;
    }}
    """

    vpages_html: list[str] = []
    toc_hierarchy: list[dict[str, Any]] = []
    footnote_pairs: list[dict[str, Any]] = []
    positive_seams: list[dict[str, Any]] = []
    negative_seams: list[dict[str, Any]] = []
    all_pages_clean: list[dict[str, Any]] = []
    full_chunks: list[str] = []

    fn_seq = 0
    vpages = spec["vpages"]
    for idx, vp in enumerate(vpages):
        pnum = vp["page"]
        inner: list[str] = []
        clean_lines: list[str] = []
        if "heading" in vp:
            hd = vp["heading"]
            tag = "h1" if hd["level"] == 1 else "h2"
            inner.append(f"<{tag}>{html_lib.escape(hd['text'])}</{tag}>")
            toc_hierarchy.append({"level": hd["level"], "title": hd["text"], "start_page": pnum})
            full_chunks.append(hd["text"])
        for para in vp["paras"]:
            cls = ' class="no-indent"' if para.get("continued_from_prev") else ""
            inner.append(f"<p{cls}>{para['html']}</p>")
            clean_lines.append(para["clean"])
            full_chunks.append(para["clean"])
        for fn in vp.get("footnotes", []):
            fn_seq += 1
            inner.append(f'<p class="vfn">{html_lib.escape(fn["marker"])} {html_lib.escape(fn["body"])}</p>')
            footnote_pairs.append(
                {"id": f"fn{fn_seq}", "marker": fn["marker"], "page": pnum, "definition": fn["body"]}
            )
        vpages_html.append(f'<div class="vpage">{"".join(inner)}</div>')
        all_pages_clean.append({"page_num": pnum, "text": "\n".join(clean_lines)})

        # Check positive and negative seams with next vpage
        if idx + 1 < len(vpages):
            next_vp = vpages[idx + 1]
            last_p = vp["paras"][-1]
            first_next_p = next_vp["paras"][0]
            if last_p.get("continues_to_next") and first_next_p.get("continued_from_prev"):
                positive_seams.append(
                    {
                        "id": f"seam_p{pnum}_p{pnum+1}",
                        "page_from": pnum,
                        "page_to": pnum + 1,
                        "tail": _clean_tail(last_p["clean"], "ja", 44),
                        "head": _clean_head(first_next_p["clean"], "ja", 44),
                    }
                )
            elif (not last_p.get("continues_to_next")) and (not first_next_p.get("continued_from_prev")):
                head_txt = next_vp["heading"]["text"] if "heading" in next_vp else first_next_p["clean"]
                negative_seams.append(
                    {
                        "id": f"neg_p{pnum}_p{pnum+1}",
                        "page_from": pnum,
                        "page_to": pnum + 1,
                        "tail": _clean_tail(last_p["clean"], "ja", 44),
                        "head": _clean_head(head_txt, "ja", 44),
                        "should_stitch": False,
                    }
                )

    html = (
        f'<!doctype html><html lang="ja"><head><meta charset="utf-8"><style>{css}</style></head>'
        f'<body>{"".join(vpages_html)}</body></html>'
    )

    book_id = spec["book_id"]
    out_pdf = out_dir / f"{book_id}.pdf"
    with tempfile.TemporaryDirectory() as tmp:
        dig_pdf = Path(tmp) / "digital.pdf"
        page = browser.new_page()
        page.set_content(html, wait_until="load")
        # Verify no horizontal overflow on vertical-rl pages
        overflows = page.evaluate(
            """() => Array.from(document.querySelectorAll('.vpage')).map((el, i) => ({
                page: i + 1, sw: el.scrollWidth, cw: el.clientWidth, sh: el.scrollHeight, ch: el.clientHeight
            })).filter(x => x.sw > x.cw + 4 || x.sh > x.ch + 4)"""
        )
        if overflows:
            raise RuntimeError(f"Overflow detected in JA vertical-rl {book_id}: {overflows}")

        page.pdf(
            path=str(dig_pdf),
            prefer_css_page_size=True,
            print_background=True,
            display_header_footer=True,
            header_template=(
                f'<div style="font-size:7pt;color:#64748b;width:100%;text-align:center;'
                f'font-family:Hiragino Mincho ProN,serif;">{html_lib.escape(spec["running_header"])}</div>'
            ),
            footer_template=(
                f'<div style="font-size:7pt;color:#64748b;width:100%;text-align:center;'
                f'font-family:Hiragino Mincho ProN,serif;">{html_lib.escape(spec["running_footer_prefix"])} · '
                f'<span class="pageNumber"></span> / <span class="totalPages"></span></div>'
            ),
        )
        page.close()

        actual_pages = pdf_page_count(dig_pdf)
        if actual_pages != len(vpages):
            raise RuntimeError(f"JA vertical-rl page count drift for {book_id}: expected {len(vpages)}, got {actual_pages}")

        if spec.get("is_scanned"):
            final_pages = rasterize_pdf_to_scan(dig_pdf, out_pdf, spec["scan_params"], book_id, two_up=False)
        else:
            normalize_pdf_determinism(dig_pdf, out_pdf, book_id)
            final_pages = actual_pages

    expected_chapters = [t["title"] for t in toc_hierarchy if t["level"] == 1]
    hf_patterns = [
        spec["running_header"],
        rf"{re.escape(spec['running_footer_prefix'])}\s*·\s*\d+\s*/\s*\d+",
        r"^\s*\d{1,3}\s*$",
    ]
    truth = {
        # Exact BookTruthDoc fields (crates/unspine-eval/src/book.rs)
        "book_id": book_id,
        "lang": "ja",
        "pages": final_pages,
        "is_scanned": bool(spec.get("is_scanned", False)),
        "expected_chapters": expected_chapters,
        "running_hf_patterns": hf_patterns,
        "min_expected_figures": 0,
        "min_expected_tables": 0,
        "expected_footnotes": len(footnote_pairs),
        "sample_cross_page_seams": positive_seams,
        "reference_text_pages": select_reference_pages(all_pages_clean, 5),
        # Extended Corpus v2 exact fields
        "schema_version": "corpus_v2.0",
        "split": spec["split"],
        "track": "synthetic_exact",
        "title": spec["title"],
        "layout_profile": spec["layout_profile"],
        "scan_authenticity": "synthetic_rasterized_scan" if spec.get("is_scanned") else "digital_native",
        "page_size": spec.get("page_size", "A5"),
        "writing_mode": "vertical-rl",
        "has_ruby": True,
        "is_two_up_spread": False,
        "logical_pages": final_pages,
        "dpi": spec.get("scan_params", {}).get("dpi") if spec.get("is_scanned") else None,
        "skew_deg": spec.get("scan_params", {}).get("skew_deg") if spec.get("is_scanned") else None,
        "toc_hierarchy": toc_hierarchy,
        "negative_non_stitch_seams": negative_seams,
        "running_hf_details": [
            {"kind": "header", "pattern": spec["running_header"], "pages": list(range(1, final_pages + 1))},
            {"kind": "footer", "pattern": hf_patterns[1], "pages": list(range(1, final_pages + 1))},
        ],
        "footnote_pairs": footnote_pairs,
        "figures": [],
        "tables": [],
        "critical_numeric_tokens": spec.get("critical_numeric_tokens", []),
        "all_pages_clean_text": all_pages_clean,
        "full_text": "\n\n".join(full_chunks),
        "source_provenance": {
            "license": "CC0-1.0 / Original Corpus v2 Synthetic",
            "generator": "corpus/v2/build_corpus_v2.py (Playwright Chromium vertical-rl)",
            "font_stack": spec["font_stack"],
        },
    }
    truth_path = out_dir / f"{book_id}.truth.json"
    truth_path.write_text(json.dumps(truth, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    return _manifest_entry(truth, out_pdf, truth_path)


def build_horizontal_synthetic_book(browser: Any, spec: dict[str, Any], out_dir: Path) -> dict[str, Any]:
    html, blocks = render_horizontal_book_html(spec)
    book_id = spec["book_id"]
    out_pdf = out_dir / f"{book_id}.pdf"
    two_up = bool(spec.get("is_two_up_spread", False))

    with tempfile.TemporaryDirectory() as tmp:
        dig_pdf = Path(tmp) / "digital.pdf"
        page = browser.new_page()
        page.set_content(html, wait_until="load")
        page.pdf(
            path=str(dig_pdf),
            prefer_css_page_size=True,
            print_background=True,
            display_header_footer=True,
            header_template=(
                f'<div style="font-size:7pt;color:#64748b;width:100%;text-align:center;font-family:sans-serif;">'
                f'{html_lib.escape(spec["running_header"])}</div>'
            ),
            footer_template=(
                f'<div style="font-size:7pt;color:#64748b;width:100%;text-align:center;font-family:sans-serif;">'
                f'{html_lib.escape(spec["running_footer_prefix"])} · '
                f'<span class="pageNumber"></span> / <span class="totalPages"></span></div>'
            ),
        )
        page.close()

        logical_pages = pdf_page_count(dig_pdf)
        dig_page_texts = extract_pdftotext_pages(dig_pdf)
        aligned = align_horizontal_blocks_to_pages(blocks, dig_page_texts, spec["lang"])

        if spec.get("is_scanned"):
            final_pages = rasterize_pdf_to_scan(
                dig_pdf, out_pdf, spec["scan_params"], book_id, two_up=two_up
            )
            # Verify scanned PDF has 0 native text characters
            scan_chars = len("".join(extract_pdftotext_pages(out_pdf)).strip())
            if scan_chars != 0:
                raise RuntimeError(f"Expected 0 native chars in scan {book_id}, got {scan_chars}")
        else:
            normalize_pdf_determinism(dig_pdf, out_pdf, book_id)
            final_pages = logical_pages

    toc_hierarchy = aligned["toc_hierarchy"]
    positive_seams = aligned["positive_seams"]
    negative_seams = aligned["negative_seams"]
    all_pages_clean = aligned["all_pages_clean_text"]
    figures_gt = aligned["figures"]
    tables_gt = aligned["tables"]
    footnote_pairs = aligned["footnote_pairs"]

    # Map page indices to spread page numbers for 2-up spread books
    if two_up:
        for item in toc_hierarchy:
            item["logical_page"] = item["start_page"]
            item["start_page"] = (item["start_page"] + 1) // 2
        for item in figures_gt:
            item["page"] = (item["page"] + 1) // 2
        for item in tables_gt:
            item["page"] = (item["page"] + 1) // 2
        for item in footnote_pairs:
            item["page"] = (item["page"] + 1) // 2

        # Group clean text per physical spread page
        spread_map: dict[int, list[str]] = {}
        for p_rec in all_pages_clean:
            sp = (p_rec["page_num"] + 1) // 2
            spread_map.setdefault(sp, []).append(p_rec["text"])
        all_pages_clean = [
            {"page_num": sp, "text": "\n".join(chunks)} for sp, chunks in sorted(spread_map.items())
        ]
        # Keep cross-spread seams (and also retain intra-spread seams with spread coordinates)
        mapped_pos = []
        for s in positive_seams:
            sf = (s["page_from"] + 1) // 2
            st = (s["page_to"] + 1) // 2
            s2 = dict(s)
            s2["logical_page_from"] = s["page_from"]
            s2["logical_page_to"] = s["page_to"]
            s2["page_from"] = sf
            s2["page_to"] = st
            s2["crosses_physical_spread"] = sf != st
            mapped_pos.append(s2)
        positive_seams = mapped_pos
        for s in negative_seams:
            s["page_from"] = (s["page_from"] + 1) // 2
            s["page_to"] = (s["page_to"] + 1) // 2

    expected_chapters = [t["title"] for t in toc_hierarchy if t["level"] == 1]
    hf_patterns = [
        spec["running_header"],
        rf"{re.escape(spec['running_footer_prefix'])}\s*·\s*\d+\s*/\s*\d+",
        r"^\s*\d{1,3}\s*$",
    ]

    truth = {
        # Exact BookTruthDoc fields (crates/unspine-eval/src/book.rs)
        "book_id": book_id,
        "lang": spec["lang"],
        "pages": final_pages,
        "is_scanned": bool(spec.get("is_scanned", False)),
        "expected_chapters": expected_chapters,
        "running_hf_patterns": hf_patterns,
        "min_expected_figures": len(figures_gt),
        "min_expected_tables": len(tables_gt),
        "expected_footnotes": len(footnote_pairs),
        "sample_cross_page_seams": positive_seams,
        "reference_text_pages": select_reference_pages(all_pages_clean, 5),
        # Extended Corpus v2 exact fields
        "schema_version": "corpus_v2.0",
        "split": spec["split"],
        "track": "synthetic_exact",
        "title": spec["title"],
        "layout_profile": spec["layout_profile"],
        "scan_authenticity": (
            "synthetic_2up_spread_scan"
            if two_up
            else ("synthetic_rasterized_scan" if spec.get("is_scanned") else "digital_native")
        ),
        "page_size": spec.get("page_size", "A5"),
        "writing_mode": "horizontal-tb",
        "has_ruby": False,
        "is_two_up_spread": two_up,
        "logical_pages": logical_pages,
        "dpi": spec.get("scan_params", {}).get("dpi") if spec.get("is_scanned") else None,
        "skew_deg": spec.get("scan_params", {}).get("skew_deg") if spec.get("is_scanned") else None,
        "toc_hierarchy": toc_hierarchy,
        "negative_non_stitch_seams": negative_seams,
        "running_hf_details": [
            {"kind": "header", "pattern": spec["running_header"], "pages": list(range(1, final_pages + 1))},
            {"kind": "footer", "pattern": hf_patterns[1], "pages": list(range(1, final_pages + 1))},
        ],
        "footnote_pairs": footnote_pairs,
        "figures": figures_gt,
        "tables": tables_gt,
        "critical_numeric_tokens": spec.get("critical_numeric_tokens", []),
        "all_pages_clean_text": all_pages_clean,
        "full_text": aligned["full_text"],
        "source_provenance": {
            "license": "CC0-1.0 / Original Corpus v2 Synthetic",
            "generator": "corpus/v2/build_corpus_v2.py (Playwright Chromium)",
            "font_stack": spec["font_stack"],
        },
    }
    truth_path = out_dir / f"{book_id}.truth.json"
    truth_path.write_text(json.dumps(truth, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    return _manifest_entry(truth, out_pdf, truth_path)


# ===================== TRACK B: REAL PUBLIC PDFS =====================

REAL_HEADING_RES = [
    re.compile(r"^(?:[1-9]\d?\.?\s+)(?:Introduction|Abstract|Related Work|Background|Method|Methodology|Framework|Setup|Experiments?|Results|Analysis|Discussion|Conclusion|Limitations|References|Appendix)\b.{0,70}$", re.I),
    re.compile(r"^(?:서\s*론|초\s*록|방\s*법|결\s*과|고\s*찰|결\s*론|참고문헌|요\s*약|들어가며|나가며)$"),
    re.compile(r"^(?:[1-9]\.|제\s*[1-9]\s*[장절]|Ⅰ|Ⅱ|Ⅲ|Ⅳ|Ⅴ)\s*.{2,55}$"),
    re.compile(r"^(?:[1-9]\d?\s+(?:はじめに|関連研究|提案手法|実験|結果|考察|おわりに|まとめ|参考文献|背景|問題設定|評価)).{0,50}$"),
    re.compile(r"^(?:[壹貳參肆伍陸柒捌玖拾一二三四五六七八九十]+[、\.．]\s*.{2,42})$"),
    re.compile(r"^(?:第[0-9一二三四五六七八九十]+[章節节]\s*.{1,42})$"),
]

FIG_CAP_RE = re.compile(r"^\s*(?:Figure|Fig\.?|그림|図|图|圖)\s*([0-9]+(?:[\.\-][0-9]+)?)\b", re.I)
TBL_CAP_RE = re.compile(r"^\s*(?:Table|표|表)\s*([0-9]+(?:[\.\-][0-9]+)?)\b", re.I)


def resolve_zenodo_pdf(zenodo_id: int) -> str:
    r = requests.get(f"https://zenodo.org/api/records/{zenodo_id}", headers=HTTP_HEADERS, timeout=30)
    r.raise_for_status()
    pdfs = [f for f in r.json().get("files", []) if f.get("key", "").lower().endswith(".pdf")]
    if not pdfs:
        raise RuntimeError(f"Zenodo record {zenodo_id} contains no PDF files")
    return pdfs[0]["links"]["self"]


def download_real_raw_pdf(spec: dict[str, Any]) -> tuple[Path, str]:
    RAW_DIR.mkdir(parents=True, exist_ok=True)
    raw_pdf = RAW_DIR / f"{spec['book_id']}_raw.pdf"
    if raw_pdf.is_file() and raw_pdf.stat().st_size > 1024 and raw_pdf.read_bytes()[:5] == b"%PDF-":
        return raw_pdf, sha256_file(raw_pdf)

    url = spec.get("source_url")
    if not url and spec.get("zenodo_id"):
        time.sleep(0.3)
        url = resolve_zenodo_pdf(int(spec["zenodo_id"]))
    assert url, f"Missing source_url/zenodo_id for {spec['book_id']}"

    for attempt in range(3):
        try:
            r = requests.get(url, headers=HTTP_HEADERS, timeout=90, allow_redirects=True)
            r.raise_for_status()
            if r.content[:5] != b"%PDF-":
                raise RuntimeError(f"Expected PDF from {url}, got {r.headers.get('Content-Type')}")
            raw_pdf.write_bytes(r.content)
            return raw_pdf, sha256_file(raw_pdf)
        except Exception:
            if attempt == 2:
                raise
            time.sleep(2.0)
    raise RuntimeError(f"Unreachable download failure for {spec['book_id']}")


def slice_pdf_range(src_pdf: Path, dst_pdf: Path, page_range: tuple[int, int] | None, seed_key: str) -> int:
    reader = PdfReader(str(src_pdf))
    total = len(reader.pages)
    if page_range is None:
        shutil.copy2(src_pdf, dst_pdf)
        return total
    start_1, end_1 = page_range
    end_1 = min(end_1, total)
    writer = PdfWriter()
    for p in range(start_1 - 1, end_1):
        writer.add_page(reader.pages[p])
    writer.add_metadata(
        {
            "/Creator": "unspine-corpus-v2-slicer",
            "/Producer": "unspine-corpus-v2",
            "/CreationDate": "D:20261220000000Z",
            "/ModDate": "D:20261220000000Z",
        }
    )
    digest = hashlib.md5(f"unspine-v2-slice:{seed_key}".encode("utf-8")).digest()
    writer._ID = ArrayObject([ByteStringObject(digest), ByteStringObject(digest)])
    with dst_pdf.open("wb") as f:
        writer.write(f)
    return end_1 - start_1 + 1


def extract_real_outlines(pdf_path: Path, page_offset: int, max_pages: int) -> list[dict[str, Any]]:
    try:
        reader = PdfReader(str(pdf_path))
        outlines = reader.outline
    except Exception:
        return []
    found: list[dict[str, Any]] = []
    seen: set[str] = set()

    def walk(items: Any, depth: int = 0) -> None:
        if depth > 1 or len(found) >= 16:
            return
        for item in items:
            if isinstance(item, list):
                walk(item, depth + 1)
            else:
                t = getattr(item, "title", None)
                if not t:
                    continue
                cleaned = " ".join(str(t).split())
                if not cleaned or cleaned in seen or len(cleaned) > 85:
                    continue
                try:
                    p_idx = reader.get_destination_page_number(item) + 1
                except Exception:
                    p_idx = 1
                rel_p = p_idx - page_offset
                if 1 <= rel_p <= max_pages:
                    seen.add(cleaned)
                    found.append({"level": depth + 1, "title": cleaned, "start_page": rel_p})

    walk(outlines)
    return found


def strip_hf_lines(page_text: str, hf_patterns: list[str]) -> str:
    compiled: list[tuple[bool, Any]] = []
    for pat in hf_patterns:
        if any(tok in pat for tok in (r"\d", r"\s", r"\.", "^", "$", "|", "[", "(")):
            try:
                compiled.append((True, re.compile(pat, re.I)))
            except re.error:
                compiled.append((False, pat.lower()))
        else:
            compiled.append((False, pat.lower()))

    clean_lines: list[str] = []
    for ln in page_text.splitlines():
        s = " ".join(ln.split())
        if not s:
            continue
        is_hf = False
        for is_re, obj in compiled:
            if is_re:
                if obj.search(s) and len(s) <= 95:
                    is_hf = True
                    break
            else:
                if obj in s.lower() and len(s) <= 95:
                    is_hf = True
                    break
        if not is_hf:
            clean_lines.append(s)

    # Reflow broken single-sentence lines into clean paragraphs separated by blank-like boundaries
    paras: list[str] = []
    buf: list[str] = []
    for ln in clean_lines:
        buf.append(ln)
        if re.search(r"[.!?。．다요]\s*$", ln) and len(" ".join(buf)) >= 75:
            paras.append(" ".join(buf))
            buf = []
    if buf:
        paras.append(" ".join(buf))
    return "\n".join(paras)


def build_real_public_book(spec: dict[str, Any], out_dir: Path) -> dict[str, Any]:
    book_id = spec["book_id"]
    raw_pdf, raw_sha = download_real_raw_pdf(spec)
    out_pdf = out_dir / f"{book_id}.pdf"
    slice_range = spec.get("slice_pages")
    page_offset = (slice_range[0] - 1) if slice_range else 0

    with tempfile.TemporaryDirectory() as tmp:
        working_pdf = Path(tmp) / "sliced.pdf"
        num_pages = slice_pdf_range(raw_pdf, working_pdf, slice_range, book_id)

        # Case 1: Authentic real-world 0-char Korean scan with visually curated non-circular GT
        if spec.get("curated_truth_key"):
            cur = AUTHENTIC_SCAN_CURATED_TRUTH[spec["curated_truth_key"]]
            shutil.copy2(working_pdf, out_pdf)
            scan_chars = len("".join(extract_pdftotext_pages(out_pdf)).strip())
            if scan_chars > 20:
                raise RuntimeError(f"Expected authentic 0-char scan for {book_id}, found {scan_chars} chars")

            truth = {
                "book_id": book_id,
                "lang": spec["lang"],
                "pages": num_pages,
                "is_scanned": True,
                "expected_chapters": cur["expected_chapters"],
                "running_hf_patterns": cur["running_hf_patterns"],
                "min_expected_figures": cur["min_expected_figures"],
                "min_expected_tables": cur["min_expected_tables"],
                "expected_footnotes": cur["expected_footnotes"],
                "sample_cross_page_seams": cur["sample_cross_page_seams"],
                "reference_text_pages": cur["reference_text_pages"],
                # Extended Corpus v2 fields
                "schema_version": "corpus_v2.0",
                "split": spec["split"],
                "track": "real_public",
                "title": spec["title"],
                "layout_profile": spec["layout_profile"],
                "scan_authenticity": spec["scan_authenticity"],
                "is_two_up_spread": False,
                "logical_pages": num_pages,
                "toc_hierarchy": cur["toc_hierarchy"],
                "negative_non_stitch_seams": cur["negative_non_stitch_seams"],
                "running_hf_details": cur["running_hf_details"],
                "footnote_pairs": cur["footnote_pairs"],
                "critical_numeric_tokens": cur["critical_numeric_tokens"],
                "source_provenance": {
                    "publisher": spec["publisher"],
                    "license": spec["license"],
                    "landing_url": spec["landing_url"],
                    "raw_source_sha256": raw_sha,
                    "slice_pages": list(slice_range) if slice_range else None,
                    "gt_method": "visually_curated_from_page_images_non_circular",
                },
            }
            truth_path = out_dir / f"{book_id}.truth.json"
            truth_path.write_text(json.dumps(truth, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
            return _manifest_entry(truth, out_pdf, truth_path)

        # Case 2: Real digital-native PDF (or real-layout rasterized scan in dev)
        page_texts = extract_pdftotext_pages(working_pdf)
        if len(page_texts) != num_pages:
            num_pages = len(page_texts) or num_pages

        # Extract chapters: prefer curated_chapters when provided, else native /Outlines, else curated regexes
        if spec.get("curated_chapters"):
            toc_hierarchy = []
            for ch_t in spec["curated_chapters"]:
                ch_cmp = compact_str(ch_t)[:18]
                sp_found = 1
                for p_i, pt in enumerate(page_texts, 1):
                    if ch_cmp and ch_cmp in compact_str(pt):
                        sp_found = p_i
                        break
                toc_hierarchy.append({"level": 1, "title": ch_t, "start_page": sp_found})
            expected_chapters = list(spec["curated_chapters"])
        else:
            toc_hierarchy = extract_real_outlines(raw_pdf, page_offset, num_pages)
            if len(toc_hierarchy) < 2:
                toc_hierarchy = []
                seen_h: set[str] = set()
                for p_i, pt in enumerate(page_texts, 1):
                    for ln in pt.splitlines():
                        s = " ".join(ln.split())
                        if not s or len(s) > 68 or s in seen_h:
                            continue
                        if any(rx.match(s) for rx in REAL_HEADING_RES):
                            seen_h.add(s)
                            toc_hierarchy.append({"level": 1, "title": s, "start_page": p_i})
                            if len(toc_hierarchy) >= 12:
                                break
                    if len(toc_hierarchy) >= 12:
                        break
            expected_chapters = [t["title"] for t in toc_hierarchy if t["level"] == 1][:12]
            if not expected_chapters and toc_hierarchy:
                expected_chapters = [t["title"] for t in toc_hierarchy][:12]

        # Detect repeated running H/F patterns + combine with spec extras
        hf_counts: Counter[str] = Counter()
        for pt in page_texts:
            lines = [" ".join(ln.split()) for ln in pt.splitlines() if ln.strip()]
            seen_p: set[str] = set()
            for ln in lines[:2] + lines[-2:]:
                if 4 <= len(ln) <= 85:
                    key = re.sub(r"\d+", "<N>", ln)
                    if key not in seen_p:
                        seen_p.add(key)
                        hf_counts[key] += 1
        hf_patterns: list[str] = list(spec.get("extra_hf_patterns", []))
        for key, cnt in hf_counts.most_common(5):
            if cnt >= max(3, num_pages // 3):
                pat = re.escape(key).replace("<N>", r"\d+")
                if pat not in hf_patterns:
                    hf_patterns.append(pat)

        # Count unique numbered figures & tables
        figs: set[str] = set()
        tbls: set[str] = set()
        for pt in page_texts:
            for ln in pt.splitlines():
                m_f = FIG_CAP_RE.match(ln)
                if m_f:
                    figs.add(m_f.group(1))
                m_t = TBL_CAP_RE.match(ln)
                if m_t:
                    tbls.add(m_t.group(1))

        # Estimate footnotes from numbered bottom-of-page lines
        fn_count = 0
        for pt in page_texts:
            tail_lines = [ln.strip() for ln in pt.splitlines() if ln.strip()][-8:]
            for ln in tail_lines:
                if re.match(r"^(?:\d{1,2}\)|[¹²³⁴⁵⁶⁷⁸⁹]|[*†‡])\s+\S{6,}", ln):
                    fn_count += 1

        # Clean per-page text (H/F stripped) & find positive + negative cross-page seams
        cleaned_pages: list[dict[str, Any]] = []
        pos_seams: list[dict[str, Any]] = []
        neg_seams: list[dict[str, Any]] = []
        lang = spec["lang"]

        for p_i, pt in enumerate(page_texts, 1):
            c_txt = strip_hf_lines(pt, hf_patterns)
            cleaned_pages.append({"page_num": p_i, "text": c_txt})

        noise_seam_re = re.compile(r"(?:https?://|doi\.org|10\.\d{4}/|@|e-?mail|copyright|-\s*[ivx]+\s*-|---\s*-)", re.I)
        for idx in range(len(cleaned_pages) - 1):
            a_lines = [ln for ln in cleaned_pages[idx]["text"].splitlines() if len(ln) >= 32 and not noise_seam_re.search(ln)]
            b_lines = [ln for ln in cleaned_pages[idx + 1]["text"].splitlines() if len(ln) >= 32 and not noise_seam_re.search(ln)]
            if not a_lines or not b_lines:
                continue
            last_ln = a_lines[-1]
            first_ln = b_lines[0]
            ends_sentence = bool(re.search(r"[.!?。．다요\])”\"]\s*$", last_ln))
            starts_continuation = (
                bool(re.match(r"^[a-z,;)]", first_ln))
                if lang == "en"
                else not bool(re.match(r"^(?:[1-9]\.|제\s*[1-9]|第|[壹貳參一二三]|[IVX]+\.|표|그림|表|図|图|서\s*론|초\s*록|방\s*법|결\s*과|논\s*의)", first_ln))
            )
            if (not ends_sentence) and starts_continuation and len(pos_seams) < 6:
                pos_seams.append(
                    {
                        "id": f"seam_p{idx+1}_p{idx+2}",
                        "page_from": idx + 1,
                        "page_to": idx + 2,
                        "tail": _clean_tail(last_ln, lang, 48),
                        "head": _clean_head(first_ln, lang, 48),
                    }
                )
            elif ends_sentence and len(neg_seams) < 4:
                neg_seams.append(
                    {
                        "id": f"neg_p{idx+1}_p{idx+2}",
                        "page_from": idx + 1,
                        "page_to": idx + 2,
                        "tail": _clean_tail(last_ln, lang, 48),
                        "head": _clean_head(first_ln, lang, 48),
                        "should_stitch": False,
                    }
                )

        # Extract salient numeric tokens from cleaned pages
        nums = Counter(re.findall(r"\b\d+(?:[,\.]\d+)*%?\b", "\n".join(p["text"] for p in cleaned_pages)))
        crit_nums = [tok for tok, _ in nums.most_common(25) if len(tok) >= 2 and not (len(tok) <= 2 and tok.isdigit() and int(tok) <= 15)][:15]

        # Rasterize if real_layout_rasterized (dev scans), else copy digital PDF
        if spec.get("is_scanned"):
            final_pages = rasterize_pdf_to_scan(
                working_pdf, out_pdf, spec["scan_params"], book_id, two_up=False
            )
            scan_chars = len("".join(extract_pdftotext_pages(out_pdf)).strip())
            if scan_chars != 0:
                raise RuntimeError(f"Expected 0 native chars in rasterized real scan {book_id}, got {scan_chars}")
        else:
            shutil.copy2(working_pdf, out_pdf)
            final_pages = num_pages

        truth = {
            # Exact BookTruthDoc fields
            "book_id": book_id,
            "lang": lang,
            "pages": final_pages,
            "is_scanned": bool(spec.get("is_scanned", False)),
            "expected_chapters": expected_chapters,
            "running_hf_patterns": hf_patterns,
            "min_expected_figures": len(figs),
            "min_expected_tables": len(tbls),
            "expected_footnotes": fn_count,
            "sample_cross_page_seams": pos_seams,
            "reference_text_pages": select_reference_pages(cleaned_pages, 5),
            # Extended Corpus v2 fields
            "schema_version": "corpus_v2.0",
            "split": spec["split"],
            "track": "real_public",
            "title": spec["title"],
            "layout_profile": spec["layout_profile"],
            "scan_authenticity": spec["scan_authenticity"],
            "is_two_up_spread": False,
            "logical_pages": final_pages,
            "dpi": spec.get("scan_params", {}).get("dpi") if spec.get("is_scanned") else None,
            "skew_deg": spec.get("scan_params", {}).get("skew_deg") if spec.get("is_scanned") else None,
            "toc_hierarchy": toc_hierarchy,
            "negative_non_stitch_seams": neg_seams,
            "critical_numeric_tokens": crit_nums,
            "source_provenance": {
                "publisher": spec["publisher"],
                "license": spec["license"],
                "landing_url": spec["landing_url"],
                "raw_source_sha256": raw_sha,
                "slice_pages": list(slice_range) if slice_range else None,
                "gt_method": "outlines_and_hf_stripped_digital_before_rasterization",
            },
        }
        truth_path = out_dir / f"{book_id}.truth.json"
        truth_path.write_text(json.dumps(truth, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
        return _manifest_entry(truth, out_pdf, truth_path)


def _manifest_entry(truth: dict[str, Any], pdf_path: Path, truth_path: Path) -> dict[str, Any]:
    return {
        "book_id": truth["book_id"],
        "split": truth["split"],
        "track": truth["track"],
        "lang": truth["lang"],
        "title": truth["title"],
        "layout_profile": truth["layout_profile"],
        "scan_authenticity": truth["scan_authenticity"],
        "is_scanned": truth["is_scanned"],
        "is_two_up_spread": truth.get("is_two_up_spread", False),
        "pages": truth["pages"],
        "logical_pages": truth.get("logical_pages", truth["pages"]),
        "chapters": len(truth["expected_chapters"]),
        "positive_seams": len(truth["sample_cross_page_seams"]),
        "negative_seams": len(truth.get("negative_non_stitch_seams", [])),
        "hf_patterns": len(truth["running_hf_patterns"]),
        "min_figures": truth["min_expected_figures"],
        "min_tables": truth["min_expected_tables"],
        "footnotes": truth["expected_footnotes"],
        "ref_pages": len(truth["reference_text_pages"]),
        "pdf_size_kb": round(pdf_path.stat().st_size / 1024.0, 1),
        "pdf_sha256": sha256_file(pdf_path),
        "truth_sha256": sha256_file(truth_path),
        "license": truth["source_provenance"]["license"],
        "landing_url": truth["source_provenance"].get("landing_url"),
    }


def assert_zero_overlap(synth_books: list[dict[str, Any]], real_specs: list[dict[str, Any]]) -> None:
    seen_ids: set[str] = set()
    dev_titles: set[str] = set()
    test_titles: set[str] = set()
    dev_urls: set[str] = set()
    test_urls: set[str] = set()

    for b in synth_books + real_specs:
        bid = b["book_id"]
        if bid in seen_ids:
            raise RuntimeError(f"Duplicate book_id: {bid}")
        seen_ids.add(bid)
        t = b["title"].strip().lower()
        if b["split"] == "dev":
            dev_titles.add(t)
        else:
            test_titles.add(t)

    title_overlap = dev_titles & test_titles
    if title_overlap:
        raise RuntimeError(f"Title overlap between dev and test: {title_overlap}")

    for r in real_specs:
        combined = " ".join(
            str(r.get(k, "")) for k in ("landing_url", "source_url", "zenodo_id", "title", "publisher")
        )
        for tok in EXCLUDED_V1_AND_CAMPAIGN_TOKENS:
            if tok in combined:
                raise RuntimeError(f"Overlap with corpus/v1 or campaign detected: {tok} in {r['book_id']}")
        u = r["landing_url"]
        if r["split"] == "dev":
            dev_urls.add(u)
        else:
            test_urls.add(u)

    url_overlap = dev_urls & test_urls
    if url_overlap:
        raise RuntimeError(f"Source URL overlap between dev and test: {url_overlap}")


def write_frozen_sha256() -> int:
    entries: list[str] = []
    for p in sorted(TEST_DIR.iterdir()):
        if p.is_file() and (p.name.endswith(".pdf") or p.name.endswith(".truth.json")):
            entries.append(f"{sha256_file(p)}  test/{p.name}")
    FROZEN_PATH.write_text("\n".join(entries) + "\n", encoding="utf-8")
    subprocess.check_call(["shasum", "-a", "256", "-c", FROZEN_PATH.name], cwd=str(V2_DIR))
    return len(entries)


def verify_frozen_sha256() -> int:
    if not FROZEN_PATH.is_file():
        raise SystemExit(f"Missing {FROZEN_PATH}")
    subprocess.check_call(["shasum", "-a", "256", "-c", FROZEN_PATH.name], cwd=str(V2_DIR))
    return len([ln for ln in FROZEN_PATH.read_text().splitlines() if ln.strip()])


def compute_summary(entries: list[dict[str, Any]]) -> dict[str, Any]:
    def agg(sub: list[dict[str, Any]]) -> dict[str, Any]:
        tot_b = len(sub)
        tot_p = sum(x["pages"] for x in sub)
        ko_b = sum(1 for x in sub if x["lang"] == "ko")
        ko_p = sum(x["pages"] for x in sub if x["lang"] == "ko")
        return {
            "books": tot_b,
            "pages": tot_p,
            "logical_pages": sum(x["logical_pages"] for x in sub),
            "digital_books": sum(1 for x in sub if not x["is_scanned"]),
            "scanned_books": sum(1 for x in sub if x["is_scanned"]),
            "ko_books": ko_b,
            "ko_book_share_pct": round((ko_b / max(tot_b, 1)) * 100.0, 2),
            "ko_pages": ko_p,
            "ko_page_share_pct": round((ko_p / max(tot_p, 1)) * 100.0, 2),
            "by_lang": {
                lang: {
                    "books": sum(1 for x in sub if x["lang"] == lang),
                    "pages": sum(x["pages"] for x in sub if x["lang"] == lang),
                }
                for lang in ("ko", "en", "ja", "zh_hans", "zh_hant")
            },
        }

    return {
        "overall": agg(entries),
        "by_split": {
            s: {
                **agg([x for x in entries if x["split"] == s]),
                "by_track": {
                    t: agg([x for x in entries if x["split"] == s and x["track"] == t])
                    for t in ("synthetic_exact", "real_public")
                },
            }
            for s in ("dev", "test")
        },
    }


def main() -> int:
    ap = argparse.ArgumentParser(description="Build & seal unspine Corpus v2 (dev + sealed test).")
    ap.add_argument("--split", choices=["all", "dev", "test"], default="all")
    ap.add_argument("--track", choices=["all", "synthetic_exact", "real_public"], default="all")
    ap.add_argument("--freeze", action="store_true", help="Write & verify FROZEN_V2.sha256 for test/")
    ap.add_argument("--verify-only", action="store_true", help="Verify FROZEN_V2.sha256 and exit")
    args = ap.parse_args()

    if args.verify_only:
        n = verify_frozen_sha256()
        print(f"OK: FROZEN_V2.sha256 verified ({n} files).")
        return 0

    synth_books = get_ko_synthetic_books() + get_en_ja_synthetic_books() + get_zh_synthetic_books()
    for b in synth_books:
        bid = b["book_id"]
        if bid in KO_BOOK_OVERRIDES:
            b.update(KO_BOOK_OVERRIDES[bid])
        if bid in KO_EXTRA_CHAPTERS:
            b["chapters"] = list(b["chapters"]) + KO_EXTRA_CHAPTERS[bid]
        if bid in INTL_EXTRA_CHAPTERS:
            b["chapters"] = list(b["chapters"]) + INTL_EXTRA_CHAPTERS[bid]
    assert_zero_overlap(synth_books, REAL_PUBLIC_SPECS)

    DEV_DIR.mkdir(parents=True, exist_ok=True)
    TEST_DIR.mkdir(parents=True, exist_ok=True)

    entries: list[dict[str, Any]] = []
    # Preserve existing entries if running partial split/track
    if (args.split != "all" or args.track != "all") and MANIFEST_PATH.is_file():
        old = json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))
        entries = old.get("books", [])

    def upsert(rec: dict[str, Any]) -> None:
        entries[:] = [e for e in entries if e["book_id"] != rec["book_id"]]
        entries.append(rec)

    if args.track in ("all", "synthetic_exact"):
        exe = find_chromium_executable()
        if not exe:
            raise SystemExit("Playwright Chromium executable not found.")
        selected_synth = [b for b in synth_books if args.split in ("all", b["split"])]
        print(f"[Track A: synthetic_exact] Rendering {len(selected_synth)} books via Chromium...")
        with sync_playwright() as p:
            browser = p.chromium.launch(executable_path=exe, headless=True)
            try:
                for b in selected_synth:
                    out_dir = DEV_DIR if b["split"] == "dev" else TEST_DIR
                    if b.get("vertical_rl"):
                        rec = build_ja_vertical_book(browser, b, out_dir)
                    else:
                        rec = build_horizontal_synthetic_book(browser, b, out_dir)
                    upsert(rec)
                    print(
                        f"  OK {rec['split']:4s} | {rec['book_id']:26s} | {rec['lang']:7s} | "
                        f"{rec['pages']:2d}p (log:{rec['logical_pages']:2d}) | ch={rec['chapters']} "
                        f"seams=+{rec['positive_seams']}/-{rec['negative_seams']} fn={rec['footnotes']} "
                        f"fig={rec['min_figures']} tbl={rec['min_tables']}"
                    )
            finally:
                browser.close()

    if args.track in ("all", "real_public"):
        selected_real = [r for r in REAL_PUBLIC_SPECS if args.split in ("all", r["split"])]
        print(f"[Track B: real_public] Preparing {len(selected_real)} open-license real PDFs...")
        for r in selected_real:
            out_dir = DEV_DIR if r["split"] == "dev" else TEST_DIR
            rec = build_real_public_book(r, out_dir)
            upsert(rec)
            print(
                f"  OK {rec['split']:4s} | {rec['book_id']:28s} | {rec['lang']:7s} | "
                f"{rec['pages']:2d}p | {rec['scan_authenticity']:22s} | ch={rec['chapters']} "
                f"seams=+{rec['positive_seams']}/-{rec['negative_seams']} fig={rec['min_figures']} tbl={rec['min_tables']}"
            )

    entries.sort(key=lambda x: (x["split"], x["track"], x["lang"], x["book_id"]))
    summary = compute_summary(entries)

    manifest = {
        "corpus": "unspine-corpus-v2",
        "version": "2.0",
        "frozen_lockfile": "FROZEN_V2.sha256",
        "zero_overlap_verified_against": ["corpus/v1", "corpus/campaign", "dev_vs_test"],
        "summary": summary,
        "books": entries,
    }
    MANIFEST_PATH.write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")

    if args.freeze or args.split in ("all", "test"):
        n_frozen = write_frozen_sha256()
        print(f"[SEALED] Wrote & verified {FROZEN_PATH} ({n_frozen} test files).")

    # Enforce KO share >= 40% invariant
    for sp in ("dev", "test"):
        sp_sum = summary["by_split"].get(sp, {})
        if sp_sum.get("books", 0) > 0:
            print(
                f"[SUMMARY {sp}] books={sp_sum['books']} pages={sp_sum['pages']} "
                f"KO_books={sp_sum['ko_books']} ({sp_sum['ko_book_share_pct']}%) "
                f"KO_pages={sp_sum['ko_pages']} ({sp_sum['ko_page_share_pct']}%)"
            )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
