#!/usr/bin/env python3
"""Layer D-2 controlled parametric suite: tables, forms, invoices, multi-page & compound faults.

Generates 60 synthetic copyright-clean PDFs (40 dev / 20 test) with exact `.ground_truth.json`
files tagged `"track": "controlled_experiment"`. Supports offline replay conversion,
rate-limited live VLM conversion (max 12 dev docs), and comprehensive evaluation (TEDS, TEDS-S,
Cell-Matrix F1, Span F1, table+body CritTok_F1, sign-flip audit, NES, reading order, HF/watermark
leaks, footnote recovery, and W3C EPUBCheck 5.4.0).

Exclusive paths:
  - corpus/campaign/data/layer_d/d2_tables/{dev,test}/
  - bench/campaign/raw/d2_tables/{offline,live}/
"""

from __future__ import annotations

import argparse
import glob
import html as html_mod
import io
import json
import math
import os
import random
import re
import subprocess
import sys
import tempfile
import time
import unicodedata
import zipfile
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any
from xml.etree import ElementTree as ET

import cv2
import numpy as np
from bs4 import BeautifulSoup
from PIL import Image
from playwright.sync_api import sync_playwright
from pypdf import PageObject, PdfReader, PdfWriter, Transformation

REPO_ROOT = Path(__file__).resolve().parents[2]
DATA_ROOT = REPO_ROOT / "corpus" / "campaign" / "data" / "layer_d" / "d2_tables"
RAW_ROOT = REPO_ROOT / "bench" / "campaign" / "raw" / "d2_tables"
UNSPINE_BIN = REPO_ROOT / "target" / "release" / "unspine"
EPUBCHECK_JAR = REPO_ROOT / "bench" / ".tools" / "epubcheck" / "epubcheck.jar"

TRACK = "controlled_experiment"
SEED = 20261219

# Selected 12 hardest dev docs for rate-limited live VLM evaluation.
LIVE_DEV_IDS: list[str] = [
    "d2_span_02_en_matrix_depth4",
    "d2_bdr_02_ko_balance_borderless",
    "d2_bdr_04_en_zebra_portfolio",
    "d2_rot_02_ko_10col_rot90",
    "d2_mp_02_ko_norepeat_hdr_3p",
    "d2_mp_03_ko_midrow_break_2p",
    "d2_frm_01_ko_tax_application",
    "d2_cmp_01_ko_2col_span_fn_hf",
    "d2_cmp_03_ko_mp_chart_xpage_prose",
    "d2_scn_01_ko_borderless_wm_scan",
    "d2_scn_03_ko_taxform_wm_scan",
    "d2_rcj_01_ko_rot90_12col_math_fn",
]


def find_chromium_executable() -> str | None:
    patterns = [
        str(Path.home() / "Library/Caches/ms-playwright/chromium-*/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing"),
        str(Path.home() / "Library/Caches/ms-playwright/chromium-*/chrome-mac/Chromium.app/Contents/MacOS/Chromium"),
        str(Path.home() / "Library/Caches/ms-playwright/chromium_headless_shell-*/chrome-headless-shell-mac-arm64/chrome-headless-shell"),
        str(Path.home() / ".cache/ms-playwright/chromium-*/chrome-linux/chrome"),
    ]
    matches: list[str] = []
    for pat in patterns:
        matches.extend(glob.glob(pat))
    matches.sort(reverse=True)
    return matches[0] if matches else None


def font_family_for(lang: str) -> str:
    return {
        "ko": '"Noto Sans CJK KR", "Apple SD Gothic Neo", "AppleGothic", sans-serif',
        "ja": '"Noto Sans CJK JP", "Hiragino Kaku Gothic ProN", "Hiragino Sans", sans-serif',
        "zh_hans": '"Noto Sans CJK SC", "Hiragino Sans GB", "STHeiti", sans-serif',
        "zh_hant": '"Noto Sans CJK TC", "PingFang TC", "Arial Unicode MS", sans-serif',
        "en": '"Helvetica Neue", "Arial", "Noto Sans CJK KR", sans-serif',
    }.get(lang, '"Noto Sans CJK KR", "Helvetica Neue", sans-serif')


def esc(s: str) -> str:
    return html_mod.escape(s, quote=True)


# ---------------------------------------------------------------------------
# Table model -> exact HTML + expanded cell matrix + metadata
# ---------------------------------------------------------------------------

@dataclass
class Cell:
    text: str
    colspan: int = 1
    rowspan: int = 1
    is_header: bool = False
    align: str = ""
    cls: str = ""

    def to_html(self) -> str:
        tag = "th" if self.is_header else "td"
        attrs = []
        if self.colspan > 1:
            attrs.append(f'colspan="{self.colspan}"')
        if self.rowspan > 1:
            attrs.append(f'rowspan="{self.rowspan}"')
        styles = []
        if self.align:
            styles.append(f"text-align:{self.align}")
        if styles:
            attrs.append(f'style="{";".join(styles)}"')
        if self.cls:
            attrs.append(f'class="{self.cls}"')
        attr_str = (" " + " ".join(attrs)) if attrs else ""
        return f"<{tag}{attr_str}>{esc(self.text)}</{tag}>"


@dataclass
class TableSpec:
    id: str
    head_rows: list[list[Cell]]
    body_rows: list[list[Cell]]
    caption: str = ""
    footnotes: list[tuple[str, str]] = field(default_factory=list)
    border_style: str = "grid"  # grid | borderless | rules_only | zebra | zebra_borderless | form | double_rule
    cross_page: bool = False
    header_repeats: bool = True
    mid_row_break: bool = False
    rotated: bool = False
    font_size_pt: float = 8.4
    table_cls: str = ""

    def gt_html(self) -> str:
        parts = ["<table>"]
        if self.head_rows:
            parts.append("<thead>")
            for r in self.head_rows:
                parts.append("<tr>" + "".join(_clean_cell_html(c) for c in r) + "</tr>")
            parts.append("</thead>")
        parts.append("<tbody>")
        for r in self.body_rows:
            parts.append("<tr>" + "".join(_clean_cell_html(c) for c in r) + "</tr>")
        parts.append("</tbody></table>")
        return "".join(parts)

    def render_html(self, head: bool = True, rows: list[list[Cell]] | None = None,
                    caption: str | None = None, extra_cls: str = "") -> str:
        cls = " ".join(x for x in [f"tbl-{self.border_style}", self.table_cls, extra_cls] if x)
        fs = f' style="font-size:{self.font_size_pt}pt;"'
        parts = [f'<div class="tbl-wrap">']
        cap = self.caption if caption is None else caption
        if cap:
            parts.append(f'<div class="tbl-caption">{esc(cap)}</div>')
        parts.append(f'<table class="{cls}"{fs}>')
        if head and self.head_rows:
            parts.append("<thead>")
            for r in self.head_rows:
                parts.append("<tr>" + "".join(c.to_html() for c in r) + "</tr>")
            parts.append("</thead>")
        parts.append("<tbody>")
        use_rows = self.body_rows if rows is None else rows
        for r in use_rows:
            parts.append("<tr>" + "".join(c.to_html() for c in r) + "</tr>")
        parts.append("</tbody></table></div>")
        return "".join(parts)

    def expanded_matrix(self) -> list[list[str]]:
        all_rows = self.head_rows + self.body_rows
        grid: dict[tuple[int, int], str] = {}
        max_r = 0
        max_c = 0
        for ri, row in enumerate(all_rows):
            ci = 0
            for cell in row:
                while (ri, ci) in grid:
                    ci += 1
                for dr in range(cell.rowspan):
                    for dc in range(cell.colspan):
                        grid[(ri + dr, ci + dc)] = cell.text
                        max_r = max(max_r, ri + dr + 1)
                        max_c = max(max_c, ci + dc + 1)
                ci += cell.colspan
        return [[grid.get((r, c), "") for c in range(max_c)] for r in range(max_r)]

    def metadata(self, page_span: list[int]) -> dict[str, Any]:
        mat = self.expanded_matrix()
        all_cells = [c for r in (self.head_rows + self.body_rows) for c in r]
        has_merged = any(c.colspan > 1 or c.rowspan > 1 for c in all_cells)
        return {
            "id": self.id,
            "track": TRACK,
            "html": self.gt_html(),
            "cell_matrix": mat,
            "cross_page": self.cross_page,
            "has_merged_cells": has_merged,
            "max_header_depth": len(self.head_rows),
            "cols": len(mat[0]) if mat else 0,
            "rows": len(mat),
            "border_style": self.border_style,
            "header_repeats": self.header_repeats,
            "mid_row_break": self.mid_row_break,
            "page_span": page_span,
            "rotated": self.rotated,
        }


def _clean_cell_html(c: Cell) -> str:
    tag = "th" if c.is_header else "td"
    attrs = []
    if c.colspan > 1:
        attrs.append(f'colspan="{c.colspan}"')
    if c.rowspan > 1:
        attrs.append(f'rowspan="{c.rowspan}"')
    attr_str = (" " + " ".join(attrs)) if attrs else ""
    return f"<{tag}{attr_str}>{esc(c.text)}</{tag}>"


def make_cell_row(vals: list[str], header: bool = False, num_from: int = 1) -> list[Cell]:
    out = []
    for i, v in enumerate(vals):
        align = "right" if (not header and i >= num_from and re.search(r"[\d%₩$¥€£]", v)) else ("center" if header else "left")
        out.append(Cell(v, is_header=header, align=align))
    return out


# ---------------------------------------------------------------------------
# Visual CSS & SVG helpers
# ---------------------------------------------------------------------------

def base_css(lang: str, watermark: str = "") -> str:
    ff = font_family_for(lang)
    wm_css = ""
    if watermark:
        wm_css = f"""
  .wm-overlay {{
    position: fixed;
    top: 15%;
    left: -14%;
    width: 128%;
    text-align: center;
    transform: rotate(-28deg);
    font-size: 62pt;
    font-weight: 800;
    letter-spacing: 0.14em;
    color: rgba(185, 28, 28, 0.17);
    pointer-events: none;
    z-index: 99;
    white-space: nowrap;
  }}
  .wm-overlay-2 {{
    top: 48%;
    color: rgba(185, 28, 28, 0.12);
  }}
"""
    return f"""
  * {{ box-sizing: border-box; }}
  body {{
    margin: 0;
    color: #111827;
    font-family: {ff};
    font-size: 9.6pt;
    line-height: 1.48;
  }}
  h1 {{ font-size: 15.5pt; margin: 0.2em 0 0.35em; line-height: 1.25; break-after: avoid; }}
  h2 {{ font-size: 11.6pt; margin: 0.7em 0 0.3em; border-bottom: 1px solid #cbd5e1; padding-bottom: 2px; break-after: avoid; }}
  h3 {{ font-size: 9.8pt; margin: 0.5em 0 0.2em; break-after: avoid; }}
  p {{ margin: 0 0 0.5em; text-align: justify; }}
  .two-col {{ column-count: 2; column-gap: 16pt; }}
  .span-all {{ column-span: all; }}
  .tbl-wrap {{ margin: 0.55em 0; }}
  .tbl-caption {{ font-size: 8.6pt; font-weight: 700; color: #1f2937; margin: 0 0 3px; }}
  table {{ border-collapse: collapse; width: 100%; font-size: 8.2pt; line-height: 1.3; }}
  th, td {{ padding: 3px 5px; vertical-align: middle; word-break: break-word; }}
  th {{ font-weight: 700; }}

  /* Grid table */
  table.tbl-grid th, table.tbl-grid td {{ border: 1px solid #64748b; }}
  table.tbl-grid thead th {{ background: #e2e8f0; color: #0f172a; }}
  table.tbl-grid tr.total-row td {{ background: #f1f5f9; font-weight: 700; }}

  /* Pure borderless financial table (whitespace only) */
  table.tbl-borderless th, table.tbl-borderless td {{ border: none; padding: 3.5px 6px; }}
  table.tbl-borderless thead th {{ border-bottom: none; background: transparent; color: #0f172a; padding-bottom: 5px; }}
  table.tbl-borderless tbody tr td.total, table.tbl-borderless tr td.dbl {{ font-weight: 700; }}

  /* Rules-only financial table (horizontal thin rules, no vertical lines) */
  table.tbl-rules_only th, table.tbl-rules_only td {{ border: none; padding: 3.5px 5px; }}
  table.tbl-rules_only thead tr:first-child th {{ border-top: 1.4px solid #0f172a; }}
  table.tbl-rules_only thead tr:last-child th {{ border-bottom: 1px solid #334155; }}
  table.tbl-rules_only tbody tr:last-child td {{ border-bottom: 2.5px double #0f172a; font-weight: 700; }}
  table.tbl-rules_only tbody tr td.sub {{ border-top: 0.7px solid #94a3b8; font-weight: 600; }}

  /* Double-rule style */
  table.tbl-double_rule th, table.tbl-double_rule td {{ border: none; border-bottom: 0.5px solid #e2e8f0; padding: 3px 5px; }}
  table.tbl-double_rule thead tr:first-child th {{ border-top: 1.5px solid #1e293b; }}
  table.tbl-double_rule thead tr:last-child th {{ border-bottom: 1.1px solid #1e293b; }}
  table.tbl-double_rule tbody tr:last-child td {{ border-bottom: 3px double #1e293b; font-weight: 700; }}

  /* Zebra-striped without vertical borders */
  table.tbl-zebra th, table.tbl-zebra td {{ border: none; padding: 3.5px 5px; }}
  table.tbl-zebra thead th {{ background: #1e3a5f; color: #ffffff; }}
  table.tbl-zebra tbody tr:nth-child(even) td {{ background: #eef2f7; }}
  table.tbl-zebra tbody tr:nth-child(odd) td {{ background: #ffffff; }}

  /* Faint zebra completely borderless */
  table.tbl-zebra_borderless th, table.tbl-zebra_borderless td {{ border: none; padding: 3.5px 6px; }}
  table.tbl-zebra_borderless thead th {{ background: #f1f5f9; color: #0f172a; }}
  table.tbl-zebra_borderless tbody tr:nth-child(even) td {{ background: #f3f6fa; }}

  /* Official government form */
  table.tbl-form th, table.tbl-form td {{ border: 1.1px solid #334155; padding: 4px 6px; }}
  table.tbl-form th {{ background: #f8fafc; font-weight: 600; color: #0f172a; }}
  .form-banner {{ border: 1.6px solid #0f172a; padding: 6px 10px; margin-bottom: 6px; display: flex; justify-content: space-between; align-items: baseline; }}
  .form-code {{ font-size: 7.8pt; color: #334155; }}
  .form-title {{ font-size: 13.5pt; font-weight: 800; letter-spacing: 0.04em; }}
  .sig-row {{ margin-top: 8px; padding: 6px 8px; border: 1px solid #475569; display: flex; justify-content: space-between; align-items: center; font-size: 8.8pt; }}
  .seal-wrap {{ display: inline-block; vertical-align: middle; margin-left: 6px; }}

  /* Mid-row visual break */
  table.split-open-bottom tbody tr:last-child td {{ border-bottom: none; }}
  table.split-open-top tbody tr:first-child td {{ border-top: none; }}

  .footnotes {{ border-top: 0.8px solid #64748b; margin-top: 0.7em; padding-top: 0.35em; font-size: 7.8pt; color: #334155; line-height: 1.38; }}
  .footnotes p {{ margin: 0 0 0.2em; text-align: left; }}
  .page-break {{ break-before: page; }}
  .mono {{ font-variant-numeric: tabular-nums; }}
  figure {{ margin: 0.55em 0; text-align: center; break-inside: avoid; }}
  figure svg {{ max-width: 100%; height: auto; display: block; margin: 0 auto; }}
  figcaption {{ font-size: 8pt; color: #334155; margin-top: 3px; }}
  .meta-line {{ font-size: 8pt; color: #475569; margin-bottom: 6px; }}
  .num-r {{ text-align: right; font-variant-numeric: tabular-nums; }}
  .total-cell {{ font-weight: 700; border-top: 1px solid #0f172a !important; }}
  .dbl-cell {{ font-weight: 700; border-bottom: 2.8px double #0f172a !important; }}
  {wm_css}
"""


def svg_bar_chart(title: str, labels: list[str], values: list[float], color: str = "#1d4ed8") -> str:
    w, h = 440, 150
    pl, pb, pt = 44, 28, 22
    cw, ch = w - pl - 16, h - pb - pt
    vmax = max(abs(v) for v in values) * 1.2 or 1.0
    step = cw / max(len(labels), 1)
    bw = step * 0.56
    parts = [
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">',
        f'<rect width="{w}" height="{h}" fill="#f8fafc" stroke="#cbd5e1" rx="3"/>',
        f'<text x="{w/2}" y="14" text-anchor="middle" font-size="9.5" font-weight="700" fill="#0f172a">{esc(title)}</text>',
        f'<line x1="{pl}" y1="{pt}" x2="{pl}" y2="{pt + ch}" stroke="#475569"/>',
        f'<line x1="{pl}" y1="{pt + ch}" x2="{w - 16}" y2="{pt + ch}" stroke="#475569"/>',
    ]
    for i, (lbl, val) in enumerate(zip(labels, values)):
        bh = (abs(val) / vmax) * ch
        x = pl + i * step + (step - bw) / 2
        y = pt + ch - bh
        parts.append(f'<rect x="{x:.1f}" y="{y:.1f}" width="{bw:.1f}" height="{bh:.1f}" fill="{color}" rx="1.5"/>')
        parts.append(f'<text x="{x + bw/2:.1f}" y="{y - 3:.1f}" text-anchor="middle" font-size="7.5" fill="#0f172a">{val:g}</text>')
        parts.append(f'<text x="{x + bw/2:.1f}" y="{h - 12:.1f}" text-anchor="middle" font-size="7.8" fill="#334155">{esc(lbl)}</text>')
    parts.append("</svg>")
    return "".join(parts)


def svg_line_chart(title: str, xs: list[str], ys: list[float], color: str = "#047857") -> str:
    w, h = 440, 145
    pl, pb, pt = 44, 28, 22
    cw, ch = w - pl - 18, h - pb - pt
    ymin, ymax = min(ys) * 0.85, max(ys) * 1.15
    if abs(ymax - ymin) < 1e-6:
        ymax = ymin + 1.0
    pts, dots = [], []
    for i, (xl, yv) in enumerate(zip(xs, ys)):
        x = pl + (i / max(len(xs) - 1, 1)) * cw
        y = pt + ch - ((yv - ymin) / (ymax - ymin)) * ch
        pts.append(f"{x:.1f},{y:.1f}")
        dots.append(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="3" fill="{color}"/>')
        dots.append(f'<text x="{x:.1f}" y="{y - 5:.1f}" text-anchor="middle" font-size="7.5" fill="#0f172a">{yv:g}</text>')
        dots.append(f'<text x="{x:.1f}" y="{h - 12:.1f}" text-anchor="middle" font-size="7.8" fill="#334155">{esc(xl)}</text>')
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">'
        f'<rect width="{w}" height="{h}" fill="#f8fafc" stroke="#cbd5e1" rx="3"/>'
        f'<text x="{w/2}" y="14" text-anchor="middle" font-size="9.5" font-weight="700" fill="#0f172a">{esc(title)}</text>'
        f'<line x1="{pl}" y1="{pt}" x2="{pl}" y2="{pt + ch}" stroke="#475569"/>'
        f'<line x1="{pl}" y1="{pt + ch}" x2="{w - 18}" y2="{pt + ch}" stroke="#475569"/>'
        f'<polyline points="{" ".join(pts)}" fill="none" stroke="{color}" stroke-width="1.8"/>'
        + "".join(dots)
        + "</svg>"
    )


def svg_seal(label: str = "인") -> str:
    return (
        '<svg xmlns="http://www.w3.org/2000/svg" width="34" height="34" viewBox="0 0 36 36">'
        '<circle cx="18" cy="18" r="15" fill="none" stroke="#b91c1c" stroke-width="2.2" opacity="0.82"/>'
        '<circle cx="18" cy="18" r="12" fill="none" stroke="#b91c1c" stroke-width="0.7" opacity="0.75"/>'
        f'<text x="18" y="23" text-anchor="middle" font-size="15" font-weight="700" fill="#b91c1c" opacity="0.85">{esc(label)}</text>'
        '</svg>'
    )


def wrap_html_doc(body: str, lang: str, watermark: str = "") -> str:
    wm = (
        f'<div class="wm-overlay">{esc(watermark)}</div>'
        f'<div class="wm-overlay wm-overlay-2">{esc(watermark)}</div>'
        if watermark else ""
    )
    return f'<!DOCTYPE html><html lang="{lang.replace("_", "-")}"><head><meta charset="utf-8"><style>{base_css(lang, watermark)}</style></head><body>{wm}{body}</body></html>'


# ---------------------------------------------------------------------------
# PDF rendering, rotation merging, and scan rasterization
# ---------------------------------------------------------------------------

def render_pdf_bytes(browser: Any, html: str, landscape: bool = False,
                     header_text: str = "", footer_text: str = "",
                     margin_mm: tuple[int, int, int, int] = (17, 13, 17, 13)) -> bytes:
    page = browser.new_page()
    page.set_content(html, wait_until="load")
    mt, mr, mb, ml = margin_mm
    opts: dict[str, Any] = {
        "format": "A4",
        "landscape": landscape,
        "print_background": True,
        "margin": {"top": f"{mt}mm", "right": f"{mr}mm", "bottom": f"{mb}mm", "left": f"{ml}mm"},
    }
    if header_text or footer_text:
        opts["display_header_footer"] = True
        opts["header_template"] = (
            f'<div style="font-size:7pt;color:#64748b;width:100%;padding:0 13mm;display:flex;justify-content:space-between;font-family:sans-serif;">'
            f'<span>{esc(header_text)}</span><span>{esc("REV 2026.12" if header_text else "")}</span></div>'
        )
        opts["footer_template"] = (
            f'<div style="font-size:7pt;color:#64748b;width:100%;text-align:center;font-family:sans-serif;">'
            f'{esc(footer_text)} <span class="pageNumber"></span> / <span class="totalPages"></span></div>'
        )
    data = page.pdf(**opts)
    page.close()
    return data


def make_rotated_pdf_pages(landscape_bytes: bytes, rotate_deg: int) -> list[PageObject]:
    """Convert landscape PDF bytes (W>H) into portrait MediaBox pages with /Rotate 90 or 270
    so viewers render them upright in landscape while raw coordinates remain rotated."""
    reader = PdfReader(io.BytesIO(landscape_bytes))
    out: list[PageObject] = []
    for src in reader.pages:
        w = float(src.mediabox.width)
        h = float(src.mediabox.height)
        if rotate_deg == 0:
            out.append(src)
            continue
        dst = PageObject.create_blank_page(width=h, height=w)
        if rotate_deg == 90:
            op = Transformation((0, 1, -1, 0, h, 0))
        elif rotate_deg == 270:
            op = Transformation((0, -1, 1, 0, 0, w))
        else:
            raise ValueError(f"Unsupported rotate_deg: {rotate_deg}")
        dst.merge_transformed_page(src, op)
        dst.rotate(rotate_deg)
        out.append(dst)
    return out


def merge_page_segments(segments: list[tuple[bytes, int]], dst_pdf: Path) -> int:
    """segments: list of (pdf_bytes, rotate_deg) where rotate_deg in {0, 90, 270}."""
    writer = PdfWriter()
    for pdf_bytes, rot in segments:
        if rot == 0:
            r = PdfReader(io.BytesIO(pdf_bytes))
            for p in r.pages:
                writer.add_page(p)
        else:
            for p in make_rotated_pdf_pages(pdf_bytes, rot):
                writer.add_page(p)
    with open(dst_pdf, "wb") as f:
        writer.write(f)
    return len(writer.pages)


def rasterize_scanned_pdf(src_pdf: Path, dst_pdf: Path, seed: int, dpi: int = 180,
                          skew_deg: float = 1.4, jpeg_q: int = 80) -> int:
    with tempfile.TemporaryDirectory() as tmp:
        prefix = os.path.join(tmp, "p")
        subprocess.check_call(["pdftoppm", "-png", "-r", str(dpi), str(src_pdf), prefix])
        pngs = sorted(glob.glob(f"{prefix}-*.png"))
        rng = np.random.default_rng(seed)
        pil_pages: list[Image.Image] = []
        for idx, png in enumerate(pngs):
            img = cv2.imread(png, cv2.IMREAD_COLOR)
            h, w = img.shape[:2]
            tint = np.array([240, 245, 248], dtype=np.float32)
            blended = np.clip(img.astype(np.float32) * 0.93 + tint * 0.07, 0, 255)
            noise = rng.normal(0.0, 2.8, size=blended.shape).astype(np.float32)
            noisy = np.clip(blended + noise, 0, 255).astype(np.uint8)
            ang = skew_deg if idx % 2 == 0 else -skew_deg * 0.75
            mat = cv2.getRotationMatrix2D((w / 2.0, h / 2.0), ang, 0.975)
            rot = cv2.warpAffine(noisy, mat, (w, h), borderValue=(245, 243, 238))
            rgb = cv2.cvtColor(rot, cv2.COLOR_BGR2RGB)
            buf = io.BytesIO()
            Image.fromarray(rgb).save(buf, format="JPEG", quality=jpeg_q)
            buf.seek(0)
            pil_pages.append(Image.open(buf).convert("RGB"))
        pil_pages[0].save(dst_pdf, "PDF", resolution=float(dpi), save_all=True, append_images=pil_pages[1:])
        return len(pil_pages)


def pdf_page_count(path: Path) -> int:
    info = subprocess.check_output(["pdfinfo", str(path)], text=True)
    for line in info.splitlines():
        if line.startswith("Pages:"):
            return int(line.split(":", 1)[1].strip())
    return 1


# ---------------------------------------------------------------------------
# Reusable Document Spec
# ---------------------------------------------------------------------------

@dataclass
class DocSpec:
    doc_id: str
    split: str  # dev | test
    category: str
    lang: str
    faults: list[str]
    segments: list[tuple[str, bool, int]]  # (html_body, is_landscape, rotate_deg)
    gt_blocks: list[dict[str, Any]]
    gt_tables: list[dict[str, Any]]
    critical_tokens: list[str]
    header_text: str = ""
    footer_text: str = ""
    watermark: str = ""
    scanned: bool = False
    skew_deg: float = 1.4
    dpi: int = 180
    figures: list[dict[str, Any]] = field(default_factory=list)
    footnotes: list[dict[str, str]] = field(default_factory=list)
    noise_items: list[dict[str, Any]] = field(default_factory=list)
    assertions: list[dict[str, Any]] = field(default_factory=list)


def blk(bid: str, kind: str, text: str, page: int = 1, col: int = 0, level: int | None = None) -> dict[str, Any]:
    d: dict[str, Any] = {"id": bid, "kind": kind, "text": text, "page": page, "col": col}
    if level is not None:
        d["level"] = level
    return d


# ---------------------------------------------------------------------------
# Builders for all 8 categories (40 dev + 20 test = 60 docs)
# ---------------------------------------------------------------------------

def _nested_span_table_data(lang: str, depth: int, variant: int) -> tuple[TableSpec, str, str, list[str]]:
    r = random.Random(SEED + variant * 131 + depth * 17)
    def fmt_amt(sym: str, lo: int, hi: int, dec: int = 0) -> str:
        val = r.uniform(lo, hi)
        if dec == 0:
            return f"{sym}{int(round(val)):,}"
        return f"{sym}{val:,.{dec}f}"

    if lang == "ko":
        sym = "₩" if variant % 2 == 0 else "$"
        dec = 0 if sym == "₩" else 2
        lo, hi = (120000, 980000) if sym == "₩" else (1200, 9800)
        title = f"2026년 제{variant+1}차 사업부문별 복합 성과 분석표"
        intro = f"본 문서는 {depth}단계 병합 헤더(rowspan·colspan) 구조를 포함한 한국어 재무 실적표다. 총괄 매출 목표 대비 달성률은 104.8%이며 단위 환산 오차를 검증한다."
        depts = ["클라우드인프라", "데이터플랫폼", "커머스솔루션", "보안관제센터", "글로벌운영본부"]
        if depth == 3:
            head = [
                [Cell("사업부문", rowspan=3, is_header=True), Cell("2026년 상반기 실적", colspan=4, is_header=True), Cell("연간 전망", colspan=2, is_header=True)],
                [Cell("1분기", colspan=2, is_header=True), Cell("2분기", colspan=2, is_header=True), Cell("목표", rowspan=2, is_header=True), Cell("달성률", rowspan=2, is_header=True)],
                [Cell("매출액", is_header=True), Cell("영업이익", is_header=True), Cell("매출액", is_header=True), Cell("영업이익", is_header=True)],
            ]
            body = []
            toks = ["104.8%"]
            for d in depts:
                a1, a2, a3, a4, a5 = [fmt_amt(sym, lo, hi, dec) for _ in range(5)]
                pct = f"{r.uniform(91.0, 118.5):.1f}%"
                body.append(make_cell_row([d, a1, a2, a3, a4, a5, pct]))
                toks.extend([a1, pct])
            tot = [fmt_amt(sym, lo * 5, hi * 5, dec) for _ in range(5)]
            body.append(make_cell_row(["합계", *tot, "104.8%"]))
            toks.append(tot[0])
        else:
            head = [
                [Cell("교역 권역", rowspan=4, is_header=True), Cell("연도별 수출입 집계 (단위: 천달러)", colspan=8, is_header=True)],
                [Cell("2025년", colspan=4, is_header=True), Cell("2026년", colspan=4, is_header=True)],
                [Cell("수출", colspan=2, is_header=True), Cell("수입", colspan=2, is_header=True), Cell("수출", colspan=2, is_header=True), Cell("수입", colspan=2, is_header=True)],
                [Cell("금액", is_header=True), Cell("증감", is_header=True), Cell("금액", is_header=True), Cell("증감", is_header=True),
                 Cell("금액", is_header=True), Cell("증감", is_header=True), Cell("금액", is_header=True), Cell("증감", is_header=True)],
            ]
            regions = ["동아시아", "북미", "유럽연합", "동남아", "중동"]
            body = []
            toks = ["104.8%"]
            for rg in regions:
                row = [rg]
                for _ in range(4):
                    amt = fmt_amt("$", 1200, 9500, 1)
                    pct = f"{r.uniform(-8.5, 19.2):+.1f}%"
                    row.extend([amt, pct])
                    if len(toks) < 10:
                        toks.extend([amt, pct])
                body.append(make_cell_row(row))
        tbl = TableSpec("t1", head, body, caption=f"표 1. {title}", border_style="grid", font_size_pt=7.8 if depth == 4 else 8.4)
        return tbl, title, intro, toks[:10]

    if lang == "en":
        if depth == 4:
            title = "Four-Level Nested Multi-Region Scientific Matrix"
            intro = "This specification validates 4-deep header nesting with overlapping rowspan=3 and colspan=4 headers across benchmark metrics. Peak throughput reached 98.7% efficiency."
            head = [
                [Cell("Model Family", rowspan=4, is_header=True), Cell("Evaluation Suite v4.2", colspan=8, is_header=True)],
                [Cell("Accuracy (%)", colspan=4, is_header=True), Cell("Latency (ms)", colspan=4, is_header=True)],
                [Cell("Text Track", colspan=2, is_header=True), Cell("Table Track", colspan=2, is_header=True), Cell("P50", colspan=2, is_header=True), Cell("P99", colspan=2, is_header=True)],
                [Cell("Clean", is_header=True), Cell("Noisy", is_header=True), Cell("TEDS", is_header=True), Cell("Span", is_header=True),
                 Cell("CPU", is_header=True), Cell("GPU", is_header=True), Cell("CPU", is_header=True), Cell("GPU", is_header=True)],
            ]
            fams = ["Baseline-S", "Hybrid-M", "Vision-L", "Dense-XL", "Sparse-XXL"]
            body = []
            toks = ["98.7%"]
            for fm in fams:
                vals = [f"{r.uniform(82, 99):.1f}%", f"{r.uniform(68, 95):.1f}%", f"{r.uniform(0.72, 0.98):.3f}", f"{r.uniform(0.65, 0.96):.3f}",
                        f"{r.uniform(12, 95):.1f}", f"{r.uniform(3, 28):.1f}", f"{r.uniform(45, 240):.1f}", f"{r.uniform(9, 64):.1f}"]
                body.append(make_cell_row([fm, *vals]))
                toks.extend(vals[:2])
        else:
            title = "Phase III Clinical Efficacy Summary Table"
            intro = "Three-level nested clinical headers test preservation of p-values, confidence bounds, and standard deviation tokens (±SD). Overall primary endpoint achieved p=0.0024."
            head = [
                [Cell("Cohort Arm", rowspan=3, is_header=True), Cell("Primary Endpoint (Week 24)", colspan=4, is_header=True), Cell("Safety Profile", colspan=2, is_header=True)],
                [Cell("Responder Rate", colspan=2, is_header=True), Cell("Delta vs Placebo", colspan=2, is_header=True), Cell("AE (%)", rowspan=2, is_header=True), Cell("SAE (%)", rowspan=2, is_header=True)],
                [Cell("Mean ± SD", is_header=True), Cell("95% CI", is_header=True), Cell("Score", is_header=True), Cell("p-value", is_header=True)],
            ]
            body = [
                make_cell_row(["Placebo (n=142)", "28.4% ± 4.1%", "22.1–34.7%", "0.0", "1.0000", "14.8%", "1.4%"]),
                make_cell_row(["Dose 50mg (n=145)", "49.7% ± 3.9%", "43.0–56.4%", "+21.3", "0.0112", "17.2%", "2.1%"]),
                make_cell_row(["Dose 100mg (n=144)", "63.2% ± 3.6%", "56.8–69.6%", "+34.8", "0.0024", "19.4%", "2.8%"]),
                make_cell_row(["Dose 200mg (n=141)", "65.9% ± 3.5%", "59.5–72.3%", "+37.5", "0.0009", "24.1%", "4.3%"]),
            ]
            toks = ["p=0.0024", "28.4%", "63.2%", "0.0024", "0.0009", "24.1%", "4.3%"]
        tbl = TableSpec("t1", head, body, caption=f"Table 1. {title}", border_style="grid", font_size_pt=7.7 if depth == 4 else 8.2)
        return tbl, title, intro, toks[:10]

    if lang == "ja":
        title = "自治体別歳入・歳出予算複合表" if depth == 3 else "地域別売上・前年比4階層分析表"
        intro = f"本表は{depth}階層の結合ヘッダーと△負数記号を含む日本語予算資料である。合計差異は△¥12,480千円となり、桁落ちを厳密に検査する。"
        if depth == 3:
            head = [
                [Cell("会計区分", rowspan=3, is_header=True), Cell("2026年度予算 (千円)", colspan=4, is_header=True), Cell("前年度比較", colspan=2, is_header=True)],
                [Cell("上半期", colspan=2, is_header=True), Cell("下半期", colspan=2, is_header=True), Cell("増減額", rowspan=2, is_header=True), Cell("増減率", rowspan=2, is_header=True)],
                [Cell("歳入", is_header=True), Cell("歳出", is_header=True), Cell("歳入", is_header=True), Cell("歳出", is_header=True)],
            ]
            rows_lbl = ["一般会計", "国民健康保険", "介護保険", "水道事業", "交通事業"]
            body, toks = [], ["△¥12,480"]
            for lb in rows_lbl:
                v1, v2, v3, v4 = [f"¥{r.randint(15000, 95000):,}" for _ in range(4)]
                df = f"△¥{r.randint(400, 9800):,}" if r.random() < 0.5 else f"+¥{r.randint(400, 9800):,}"
                pc = f"{r.uniform(-6.5, 9.8):+.1f}%"
                body.append(make_cell_row([lb, v1, v2, v3, v4, df, pc]))
                toks.extend([v1, pc])
        else:
            head = [
                [Cell("地域", rowspan=4, is_header=True), Cell("製品群別売上 (万円)", colspan=8, is_header=True)],
                [Cell("クラウド", colspan=4, is_header=True), Cell("ハードウェア", colspan=4, is_header=True)],
                [Cell("Q1", colspan=2, is_header=True), Cell("Q2", colspan=2, is_header=True), Cell("Q1", colspan=2, is_header=True), Cell("Q2", colspan=2, is_header=True)],
                [Cell("実績", is_header=True), Cell("YoY", is_header=True), Cell("実績", is_header=True), Cell("YoY", is_header=True),
                 Cell("実績", is_header=True), Cell("YoY", is_header=True), Cell("実績", is_header=True), Cell("YoY", is_header=True)],
            ]
            body, toks = [], ["△¥12,480"]
            for rg in ["関東", "関西", "中部", "九州", "北海道"]:
                row = [rg]
                for _ in range(4):
                    a = f"¥{r.randint(1100, 8900):,}"
                    p = f"{r.uniform(-4.0, 22.0):+.1f}%"
                    row.extend([a, p])
                    if len(toks) < 10:
                        toks.extend([a, p])
                body.append(make_cell_row(row))
        tbl = TableSpec("t1", head, body, caption=f"表1. {title}", border_style="grid", font_size_pt=7.6 if depth == 4 else 8.2)
        return tbl, title, intro, toks[:10]

    if lang == "zh_hans":
        title = "2026年季度KPI三级合并表头报表"
        intro = "本文件用于验证简体中文三级合并表头与括号负数的提取准确率。综合利润率为18.7%，汇总调整额为(1,240.5)万元。"
        head = [
            [Cell("业务单元", rowspan=3, is_header=True), Cell("2026年核心指标 (万元)", colspan=4, is_header=True), Cell("年度偏差", colspan=2, is_header=True)],
            [Cell("第一季度", colspan=2, is_header=True), Cell("第二季度", colspan=2, is_header=True), Cell("差异额", rowspan=2, is_header=True), Cell("利润率", rowspan=2, is_header=True)],
            [Cell("营收", is_header=True), Cell("净利", is_header=True), Cell("营收", is_header=True), Cell("净利", is_header=True)],
        ]
        body, toks = [], ["18.7%", "(1,240.5)"]
        for u in ["云计算", "人工智能", "工业互联", "智能终端", "其他调整"]:
            vals = [f"¥{r.uniform(800, 6200):,.1f}" for _ in range(4)]
            diff = "(1,240.5)" if u == "其他调整" else f"+{r.uniform(120, 980):,.1f}"
            mg = f"{r.uniform(8.2, 29.4):.1f}%"
            body.append(make_cell_row([u, *vals, diff, mg]))
            toks.extend([vals[0], mg])
        tbl = TableSpec("t1", head, body, caption=f"表1. {title}", border_style="grid", font_size_pt=8.2)
        return tbl, title, intro, toks[:10]

    # zh_hant depth 4
    title = "ESG永續發展四階層資訊揭露表"
    intro = "本報告驗證繁體中文四階層合併表頭與碳排數值完整性，總減量目標為24.6%，範圍一直接排放為18,420.5公噸。"
    head = [
        [Cell("營運據點", rowspan=4, is_header=True), Cell("環境與治理指標 (2025–2026)", colspan=8, is_header=True)],
        [Cell("溫室氣體 (tCO2e)", colspan=4, is_header=True), Cell("能源使用", colspan=4, is_header=True)],
        [Cell("範圍一", colspan=2, is_header=True), Cell("範圍二", colspan=2, is_header=True), Cell("再生電力", colspan=2, is_header=True), Cell("節能率", colspan=2, is_header=True)],
        [Cell("2025", is_header=True), Cell("2026", is_header=True), Cell("2025", is_header=True), Cell("2026", is_header=True),
         Cell("度數", is_header=True), Cell("占比", is_header=True), Cell("目標", is_header=True), Cell("達成", is_header=True)],
    ]
    body, toks = [], ["24.6%", "18,420.5"]
    for site in ["臺北總部", "新竹廠區", "臺中園區", "高雄港區", "海外中心"]:
        v1 = f"{r.uniform(1200, 9500):,.1f}"
        v2 = f"{r.uniform(1000, 8800):,.1f}"
        v3 = f"{r.uniform(2500, 14000):,.1f}"
        v4 = f"{r.uniform(2000, 12500):,.1f}"
        v5 = f"{r.randint(800, 6400):,}"
        v6 = f"{r.uniform(18, 62):.1f}%"
        v7 = f"{r.uniform(10, 28):.1f}%"
        v8 = f"{r.uniform(9, 27):.1f}%"
        body.append(make_cell_row([site, v1, v2, v3, v4, v5, v6, v7, v8]))
        toks.extend([v1, v6])
    tbl = TableSpec("t1", head, body, caption=f"表1. {title}", border_style="grid", font_size_pt=7.5)
    return tbl, title, intro, toks[:10]


def build_nested_spans() -> list[DocSpec]:
    configs = [
        ("d2_span_01_ko_fin_depth3", "dev", "ko", 3, 1),
        ("d2_span_02_en_matrix_depth4", "dev", "en", 4, 2),
        ("d2_span_03_ja_budget_depth3", "dev", "ja", 3, 3),
        ("d2_span_04_zh_hans_kpi_depth3", "dev", "zh_hans", 3, 4),
        ("d2_span_05_zh_hant_esg_depth4", "dev", "zh_hant", 4, 5),
        ("d2_span_06_ko_trade_depth4", "test", "ko", 4, 6),
        ("d2_span_07_en_clinical_depth3", "test", "en", 3, 7),
        ("d2_span_08_ja_sales_depth4", "test", "ja", 4, 8),
    ]
    docs: list[DocSpec] = []
    for did, split, lang, depth, var in configs:
        tbl, title, intro, toks = _nested_span_table_data(lang, depth, var)
        body = f"<h1>{esc(title)}</h1><p>{esc(intro)}</p>{tbl.render_html()}"
        closing = {
            "ko": "위 수치와 병합 헤더 계층은 2026-12-01 기준 내부 감사 결과와 일치한다.",
            "en": "All merged cells and numeric totals reconcile to the 2026-12-01 control ledger.",
            "ja": "上記の結合ヘッダーと数値合計は2026-12-01時点の監査台帳と一致している。",
            "zh_hans": "以上合并表头与合计数值均已与2026-12-01审计台账核对一致。",
            "zh_hant": "以上合併表頭與合計數值均已與2026-12-01稽核總帳核對一致。",
        }[lang]
        body += f"<p>{esc(closing)}</p>"
        toks = list(dict.fromkeys(toks + ["2026-12-01"]))
        docs.append(DocSpec(
            doc_id=did, split=split, category="nested_spans", lang=lang,
            faults=[f"nested_header_{depth}d", "colspan_rowspan"],
            segments=[(body, False, 0)],
            gt_blocks=[blk("b1", "heading", title, level=1), blk("b2", "paragraph", intro), blk("b3", "paragraph", closing)],
            gt_tables=[tbl.metadata([1])],
            critical_tokens=toks,
        ))
    return docs


def build_borderless_zebra() -> list[DocSpec]:
    docs: list[DocSpec] = []
    specs = [
        ("d2_bdr_01_en_income_borderless", "dev", "en", "borderless", "Consolidated Statement of Income (Borderless)",
         "Pure whitespace-aligned financial statement with zero horizontal or vertical ruling lines. Net margin stood at 14.3% after restructuring costs of ($18,450.20).",
         [Cell("Line Item", is_header=True), Cell("FY2025 ($)", is_header=True, align="right"), Cell("FY2026 ($)", is_header=True, align="right"), Cell("YoY (%)", is_header=True, align="right")],
         [["Product Revenue", "$1,248,900.00", "$1,412,350.50", "+13.1%"],
          ["Service Revenue", "$482,110.25", "$564,890.75", "+17.2%"],
          ["Cost of Goods Sold", "($742,300.00)", "($819,420.40)", "+10.4%"],
          ["Gross Profit", "$988,710.25", "$1,157,820.85", "+17.1%"],
          ["Operating Expenses", "($612,480.00)", "($684,110.15)", "+11.7%"],
          ["Restructuring Charge", "($9,200.00)", "($18,450.20)", "+100.5%"],
          ["Income Tax Provision", "($86,110.10)", "($108,390.00)", "+25.9%"],
          ["Net Income", "$280,920.15", "$346,870.50", "+23.5%"]],
         ["$1,412,350.50", "($18,450.20)", "14.3%", "$346,870.50", "+23.5%", "($819,420.40)"]),

        ("d2_bdr_02_ko_balance_borderless", "dev", "ko", "borderless", "요약 재무상태표 (무테두리 정렬)",
         "세로선과 가로선을 모두 제거하고 공백 정렬만으로 구성한 한국어 재무상태표다. 부채비율은 68.4%이며 자산총계는 ₩48,920,500천원이다.",
         [Cell("계정과목", is_header=True), Cell("제12기 (천원)", is_header=True, align="right"), Cell("제13기 (천원)", is_header=True, align="right"), Cell("증감률", is_header=True, align="right")],
         [["유동자산", "₩16,240,100", "₩19,850,400", "+22.2%"],
          ["현금및현금성자산", "₩5,120,000", "₩6,480,300", "+26.6%"],
          ["매출채권", "₩7,840,600", "₩9,110,200", "+16.2%"],
          ["비유동자산", "₩25,410,000", "₩29,070,100", "+14.4%"],
          ["자산총계", "₩41,650,100", "₩48,920,500", "+17.5%"],
          ["유동부채", "₩9,820,400", "₩10,640,900", "+8.4%"],
          ["비유동부채", "₩8,110,000", "₩9,215,300", "+13.6%"],
          ["자본총계", "₩23,719,700", "₩29,064,300", "+22.5%"]],
         ["₩48,920,500", "68.4%", "₩29,064,300", "₩6,480,300", "+22.5%", "+17.5%"]),

        ("d2_bdr_03_zh_hans_cashflow_rule", "dev", "zh_hans", "rules_only", "现金流量简表（无竖线横线版）",
         "仅保留表头与合计数双下划线的简体中文财务报表，无任何垂直分隔线。期末现金余额为¥84,620.45万元。",
         [Cell("项目", is_header=True), Cell("2025年 (万元)", is_header=True, align="right"), Cell("2026年 (万元)", is_header=True, align="right"), Cell("变动率", is_header=True, align="right")],
         [["经营活动现金流入", "¥142,300.00", "¥168,450.25", "+18.4%"],
          ["经营活动现金流出", "(¥98,420.50)", "(¥112,880.10)", "+14.7%"],
          ["投资活动现金净额", "(¥24,110.20)", "(¥19,640.80)", "-18.5%"],
          ["筹资活动现金净额", "¥11,500.00", "(¥8,320.00)", "-172.3%"],
          ["汇率变动影响", "¥312.40", "(¥145.60)", "-146.6%"],
          ["期末现金余额", "¥57,156.70", "¥84,620.45", "+48.1%"]],
         ["¥84,620.45", "¥168,450.25", "(¥112,880.10)", "-18.5%", "-146.6%", "+48.1%"]),

        ("d2_bdr_04_en_zebra_portfolio", "dev", "en", "zebra_borderless", "Multi-Currency Portfolio Valuation (Zebra)",
         "Alternating shaded rows with zero grid borders across USD, EUR, JPY, and KRW holdings. Portfolio net yield equals 7.82% with FX drag of -0.45%.",
         [Cell("Asset Class", is_header=True), Cell("Market Value", is_header=True, align="right"), Cell("Weight", is_header=True, align="right"), Cell("Return", is_header=True, align="right"), Cell("Risk VaR", is_header=True, align="right")],
         [["US Equities", "$245,810.40", "32.4%", "+11.2%", "($9,832.10)"],
          ["EU Sovereign Bonds", "€142,600.80", "21.8%", "+3.6%", "($2,410.50)"],
          ["JP Tech Index", "¥18,450,000", "19.1%", "+8.9%", "($6,120.00)"],
          ["KR Dividend ETF", "₩164,320,000", "16.5%", "+6.4%", "($4,580.30)"],
          ["Cash Reserve", "$78,420.15", "10.2%", "+4.8%", "($0.00)"],
          ["FX Hedging Overlay", "($3,412.60)", "0.0%", "-0.45%", "($1,102.40)"]],
         ["$245,810.40", "€142,600.80", "¥18,450,000", "₩164,320,000", "7.82%", "-0.45%"]),

        ("d2_bdr_05_ko_zebra_payroll", "dev", "ko", "zebra", "부서별 급여·수당 정산 내역 (줄무늬 음영)",
         "어두운 헤더와 교차 음영만으로 행을 구분한 정산표다. 총 실지급액은 ₩184,920,400이며 평균 공제율은 16.8%다.",
         [Cell("부서", is_header=True), Cell("인원", is_header=True, align="right"), Cell("기본급", is_header=True, align="right"), Cell("연장수당", is_header=True, align="right"), Cell("공제액", is_header=True, align="right"), Cell("실지급액", is_header=True, align="right")],
         [["플랫폼개발", "14", "₩68,400,000", "₩6,120,000", "₩12,519,360", "₩62,000,640"],
          ["데이터엔지니어링", "8", "₩41,200,000", "₩3,450,000", "₩7,501,200", "₩37,148,800"],
          ["제품디자인", "6", "₩26,800,000", "₩1,280,000", "₩4,717,440", "₩23,362,560"],
          ["사업개발", "9", "₩38,900,000", "₩2,140,000", "₩6,894,720", "₩34,145,280"],
          ["경영지원", "7", "₩31,500,000", "₩980,000", "₩5,456,640", "₩27,023,360"],
          ["합계", "44", "₩206,800,000", "₩13,970,000", "₩37,089,360", "₩184,920,400"]],
         ["₩184,920,400", "16.8%", "₩68,400,000", "₩62,000,640", "₩37,089,360"]),

        ("d2_bdr_06_ja_balance_borderless", "test", "ja", "borderless", "貸借対照表（罫線なし）",
         "罫線を一切使用しない空白整列の日本語貸借対照表。純資産合計は¥312,480千円、自己資本比率は54.2%である。",
         [Cell("勘定科目", is_header=True), Cell("前期 (千円)", is_header=True, align="right"), Cell("当期 (千円)", is_header=True, align="right"), Cell("増減", is_header=True, align="right")],
         [["流動資産", "¥218,400", "¥246,920", "+¥28,520"],
          ["固定資産", "¥298,100", "¥329,510", "+¥31,410"],
          ["資産合計", "¥516,500", "¥576,430", "+¥59,930"],
          ["負債合計", "¥241,200", "¥263,950", "+¥22,750"],
          ["評価換算差額", "△¥4,120", "△¥2,840", "+¥1,280"],
          ["純資産合計", "¥275,300", "¥312,480", "+¥37,180"]],
         ["¥312,480", "54.2%", "¥576,430", "△¥2,840", "+¥59,930"]),

        ("d2_bdr_07_ko_zebra_expense", "test", "ko", "zebra_borderless", "법인카드 경비 집행 내역 (연한 줄무늬)",
         "테두리 없이 연한 배경 음영만 있는 경비 내역표다. 부가세 합계는 ₩1,428,600이며 총 청구금액은 ₩15,714,600이다.",
         [Cell("일자", is_header=True), Cell("항목", is_header=True), Cell("공급가액", is_header=True, align="right"), Cell("부가세", is_header=True, align="right"), Cell("합계", is_header=True, align="right")],
         [["2026-11-04", "클라우드 호스팅", "₩6,240,000", "₩624,000", "₩6,864,000"],
          ["2026-11-11", "외부 번역 용역", "₩3,180,000", "₩318,000", "₩3,498,000"],
          ["2026-11-19", "장비 임차료", "₩2,850,000", "₩285,000", "₩3,135,000"],
          ["2026-11-26", "출장 항공권", "₩2,016,000", "₩201,600", "₩2,217,600"],
          ["합계", "4건", "₩14,286,000", "₩1,428,600", "₩15,714,600"]],
         ["₩15,714,600", "₩1,428,600", "2026-11-04", "₩6,864,000"]),
    ]
    for did, split, lang, bstyle, title, intro, head, rows, toks in specs:
        tbl = TableSpec("t1", [head], [make_cell_row(r) for r in rows], caption=title, border_style=bstyle, font_size_pt=8.4)
        body = f"<h1>{esc(title)}</h1><p>{esc(intro)}</p>{tbl.render_html()}"
        faults = [bstyle, "no_vertical_rules", "financial_numbers"]
        docs.append(DocSpec(
            doc_id=did, split=split, category="borderless_zebra", lang=lang, faults=faults,
            segments=[(body, False, 0)],
            gt_blocks=[blk("b1", "heading", title, level=1), blk("b2", "paragraph", intro)],
            gt_tables=[tbl.metadata([1])],
            critical_tokens=toks,
        ))
    return docs


def _wide_cols_table(lang: str, ncols: int, variant: int, border: str = "grid") -> tuple[TableSpec, list[str]]:
    r = random.Random(SEED + 700 + variant * 41)
    if lang == "ko":
        months = [f"{i}월" for i in range(1, ncols - 1)]
        hdr = [Cell("항목", is_header=True), *[Cell(m, is_header=True, align="right") for m in months], Cell("합계", is_header=True, align="right")]
        labels = ["구독매출", "라이선스", "유지보수", "인프라비용", "인건비", "영업이익"]
        sym = "₩"
    elif lang == "ja":
        months = [f"{i}月" for i in range(1, ncols - 1)]
        hdr = [Cell("科目", is_header=True), *[Cell(m, is_header=True, align="right") for m in months], Cell("合計", is_header=True, align="right")]
        labels = ["月額課金", "導入支援", "保守料", "通信費", "開発費", "営業損益"]
        sym = "¥"
    elif lang in ("zh_hans", "zh_hant"):
        months = [f"{i}月" for i in range(1, ncols - 1)]
        tot_lbl = "合计" if lang == "zh_hans" else "合計"
        hdr = [Cell("科目", is_header=True), *[Cell(m, is_header=True, align="right") for m in months], Cell(tot_lbl, is_header=True, align="right")]
        labels = ["云服务" if lang == "zh_hans" else "雲服務", "授权收入" if lang == "zh_hans" else "授權收入", "运维" if lang == "zh_hans" else "維運", "成本", "研发" if lang == "zh_hans" else "研發", "利润" if lang == "zh_hans" else "利潤"]
        sym = "¥"
    else:
        months = [f"M{i:02d}" for i in range(1, ncols - 1)]
        hdr = [Cell("Metric", is_header=True), *[Cell(m, is_header=True, align="right") for m in months], Cell("Total", is_header=True, align="right")]
        labels = ["ARR ($k)", "Services", "Support", "Cloud COGS", "R&D", "EBITDA"]
        sym = "$"

    body = []
    toks = []
    for lb in labels:
        vals = [r.randint(120, 980) for _ in months]
        row = [lb, *[f"{sym}{v:,}" for v in vals], f"{sym}{sum(vals):,}"]
        body.append(make_cell_row(row))
        toks.append(f"{sym}{sum(vals):,}")
    tbl = TableSpec("t1", [hdr], body, caption=f"Wide {ncols}-Column Schedule", border_style=border, rotated=True, font_size_pt=7.2)
    return tbl, toks


def build_rotated_landscape() -> list[DocSpec]:
    specs = [
        ("d2_rot_01_en_12col_rot90", "dev", "en", 12, 90, 1),
        ("d2_rot_02_ko_10col_rot90", "dev", "ko", 10, 90, 2),
        ("d2_rot_03_ja_14col_landscape", "dev", "ja", 14, 0, 3),
        ("d2_rot_04_zh_hans_12col_rot270", "dev", "zh_hans", 12, 270, 4),
        ("d2_rot_05_ko_14col_rot90", "test", "ko", 14, 90, 5),
        ("d2_rot_06_en_11col_rot90", "test", "en", 11, 90, 6),
    ]
    docs: list[DocSpec] = []
    for did, split, lang, ncols, rot, var in specs:
        tbl, toks = _wide_cols_table(lang, ncols, var)
        titles = {
            "en": (f"Annual Report with {ncols}-Column Rotated Annex", "Portrait overview precedes the landscape wide schedule on page 2.", "Concluding portrait commentary confirms variance stayed below 2.4%."),
            "ko": (f"{ncols}열 가로 회전 별첨 포함 연간 실적서", "1쪽 세로 요약에 이어 2쪽에 회전된 가로 넓은 표가 수록되어 있다.", "3쪽 세로 결론부에서 예산 대비 편차 2.4% 이내를 확인한다."),
            "ja": (f"{ncols}列横向き表を含む月次実績報告書", "1ページの縦向き概要に続き、2ページに横向き14列一覧表を配置した。", "3ページでは年間予算との差異2.4%以内であることを確認した。"),
            "zh_hans": (f"含{ncols}列旋转横表的年度运营报告", "第1页为纵向摘要，第2页为旋转270度的宽幅横向表格。", "第3页结论确认全年预算偏差控制在2.4%以内。"),
        }[lang]
        t, p1, p3 = titles
        seg1 = f"<h1>{esc(t)}</h1><p>{esc(p1)}</p>"
        seg2 = f"<h2>{esc(t)} — Annex ({ncols} cols)</h2>{tbl.render_html()}"
        seg3 = f"<h2>Summary</h2><p>{esc(p3)}</p>"
        faults = [f"rotated_{rot}" if rot else "true_landscape", f"wide_{ncols}col", "mixed_orientation", "running_hf"]
        docs.append(DocSpec(
            doc_id=did, split=split, category="rotated_landscape", lang=lang, faults=faults,
            segments=[(seg1, False, 0), (seg2, True, rot), (seg3, False, 0)],
            gt_blocks=[blk("b1", "heading", t, page=1, level=1), blk("b2", "paragraph", p1, page=1), blk("b3", "heading", "Summary", page=3, level=2), blk("b4", "paragraph", p3, page=3)],
            gt_tables=[tbl.metadata([2])],
            critical_tokens=toks + ["2.4%"],
            header_text=f"Wide Table Annex · {did}",
            footer_text="Synthetic D2 Report",
            noise_items=[{"kind": "header", "text": f"Wide Table Annex · {did}", "count": 3}, {"kind": "footer", "regex": r"Synthetic D2 Report\s+\d+\s*/\s*\d+", "count": 3}],
        ))
    return docs


def _split_table_doc(did: str, split: str, lang: str, pages: int, repeat_hdr: bool,
                     mid_row: bool, with_chart_p2: bool = False, xpage_prose: bool = False,
                     category: str = "multipage_split", extra_faults: list[str] | None = None) -> DocSpec:
    r = random.Random(SEED + sum(ord(c) for c in did))
    rows_per_page = 6 if pages == 4 else 7
    total_rows = rows_per_page * pages
    if lang == "ko":
        title = f"다중 페이지 분할 표 ({pages}쪽 · {'헤더반복' if repeat_hdr else '헤더미반복'}{' · 행중간분할' if mid_row else ''})"
        hdr = [Cell("번호", is_header=True), Cell("항목명", is_header=True), Cell("담당부서", is_header=True), Cell("집행금액", is_header=True, align="right"), Cell("비고 및 산출근거", is_header=True)]
        fn_marker = "주1)"
        fn_text = "주1) 모든 금액은 부가세 별도 기준이며 환율 변동에 따라 최대 ±1.5% 조정될 수 있다."
        fn_marker2 = "주2)"
        fn_text2 = "주2) 미정산 항목은 2026-12-31 결산일에 최종 반영한다."
        sym = "₩"
        depts = ["플랫폼팀", "데이터팀", "인프라팀", "보안팀"]
        caption = f"표 1. {pages}쪽 연속 예산 집행 내역"
        p_a = "본 절은 페이지 경계에 걸친 연속 문단의 앞부분으로, 규칙 기반 추출기가 표와 본문을 혼동하지 않고 "
        p_b = "페이지 2의 뒷부분과 자연스럽게 하나의 단락으로 연결하는지 검증하며 기준 목표치는 96.4%이다."
    elif lang == "ja":
        title = f"複数ページ分割表 ({pages}頁・{'見出し繰返' if repeat_hdr else '見出しなし'})"
        hdr = [Cell("ID", is_header=True), Cell("品目名", is_header=True), Cell("部門", is_header=True), Cell("金額", is_header=True, align="right"), Cell("備考", is_header=True)]
        fn_marker, fn_text = "※1", "※1 金額は税抜表示とし、為替差損益は±1.5%以内で調整する。"
        fn_marker2, fn_text2 = "※2", "※2 未確定分は2026-12-31決算時に確定反映する。"
        sym = "¥"
        depts = ["開発部", "運用部", "営業部", "経理部"]
        caption = f"表1. {pages}ページ継続資産明細"
        p_a, p_b = "前ページから続く説明文の前半部分であり、", "改ページ後も同一段落として結合されるべきである。目標値は96.4%とする。"
    elif lang in ("zh_hans", "zh_hant"):
        is_t = lang == "zh_hant"
        title = ("多頁分割清單" if is_t else "多页分割表") + f" ({pages}p)"
        hdr = [Cell("編號" if is_t else "编号", is_header=True), Cell("項目" if is_t else "项目", is_header=True), Cell("部門" if is_t else "部门", is_header=True), Cell("金額" if is_t else "金额", is_header=True, align="right"), Cell("備註" if is_t else "备注", is_header=True)]
        fn_marker = "註1" if is_t else "注1"
        fn_text = ("註1：所有金額均未含稅，匯率波動範圍±1.5%。" if is_t else "注1：所有金额均为不含税口径，汇率波动范围±1.5%。")
        fn_marker2 = "註2" if is_t else "注2"
        fn_text2 = ("註2：未結算項目於2026-12-31最終入帳。" if is_t else "注2：未结算项目于2026-12-31最终入账。")
        sym = "¥"
        depts = ["研發部", "資訊部", "法務部", "財務部"] if is_t else ["研发部", "信息部", "法务部", "财务部"]
        caption = f"表1. {'多頁跨頁監管明細' if is_t else '多页跨页执行明细'}"
        p_a = ("本段前半部跨頁延伸至次頁，" if is_t else "本段前半部跨页延伸至次页，")
        p_b = ("須正確接合為單一段落，目標達成率96.4%。" if is_t else "须正确接合为单一段落，目标达成率96.4%。")
    else:
        title = f"Multi-Page Split Table ({pages}p, {'Repeating Header' if repeat_hdr else 'No Repeat Header'}{', Mid-Row Break' if mid_row else ''})"
        hdr = [Cell("No.", is_header=True), Cell("Line Item", is_header=True), Cell("Owner", is_header=True), Cell("Amount", is_header=True, align="right"), Cell("Audit Note", is_header=True)]
        fn_marker, fn_text = "*1", "*1 Amounts exclude VAT and may fluctuate up to ±1.5% on settlement."
        fn_marker2, fn_text2 = "*2", "*2 Open accruals close on 2026-12-31."
        sym = "$"
        depts = ["Platform", "DataOps", "Infra", "Security"]
        caption = f"Table 1. {pages}-Page Budget Execution Schedule"
        p_a = "This narrative paragraph deliberately spans across the page break boundary so evaluators can verify "
        p_b = "whether cross-page prose stitches cleanly around the embedded chart without fragmenting at 96.4% target fidelity."

    all_rows: list[list[Cell]] = []
    toks = ["±1.5%", "2026-12-31"]
    if xpage_prose:
        toks.append("96.4%")
    for i in range(total_rows):
        amt = f"{sym}{r.randint(1200, 98500):,}"
        note = f"Ref-{(i+1):03d} {fn_marker if i == 2 else (fn_marker2 if i == total_rows - 2 else '')}".strip()
        if mid_row and i == rows_per_page - 1:
            note = (
                "첫째 줄: 장기 계약 분할 정산 상세 설명이며 이 행은 페이지 경계에서 물리적으로 두 조각으로 절단된다. "
                "둘째 줄: 절단된 셀의 하단 문장과 금액이 다음 페이지 첫 행으로 이어질 때 병합 복원이 필요하다."
                if lang == "ko"
                else "Part A: Extended multi-line covenant explanation intentionally broken across the physical page seam. "
                     "Part B: Continuation lines on the top of the next page must stitch back into the exact same table row."
            )
        all_rows.append(make_cell_row([f"{i+1:02d}", f"Item-{i+1:02d}", depts[i % len(depts)], amt, note], num_from=3))
        if i in (0, 2, rows_per_page, total_rows - 1):
            toks.append(amt)

    tbl = TableSpec("t1", [hdr], all_rows, caption=caption, border_style="grid", cross_page=True,
                    header_repeats=repeat_hdr, mid_row_break=mid_row, font_size_pt=8.0)

    segments_html: list[str] = []
    gt_blocks = [blk("b1", "heading", title, page=1, level=1)]
    figures: list[dict[str, Any]] = []
    for p in range(pages):
        lo = p * rows_per_page
        hi = min((p + 1) * rows_per_page, total_rows)
        chunk = [list(row) for row in all_rows[lo:hi]]
        chunk_html = ""
        if p == 0:
            chunk_html += f"<h1>{esc(title)}</h1>"
        else:
            chunk_html += '<div class="page-break"></div>'
        if xpage_prose and p == 1:
            chunk_html += f"<p>{esc(p_b)}</p>"
        if with_chart_p2 and p == 1:
            fig_cap = f"Figure 1. Page-2 Budget Allocation" if lang == "en" else f"그림 1. 페이지 2 예산 배분 현황"
            svg = svg_bar_chart(fig_cap, ["Q1", "Q2", "Q3", "Q4"], [24.5, 31.2, 28.8, 36.4])
            chunk_html += f'<figure>{svg}<figcaption>{esc(fig_cap)}</figcaption></figure>'
            figures.append({"id": "f1", "source_kind": "vector_path", "caption": fig_cap, "anchor_block": "b1"})
        extra_cls = ""
        if mid_row and p == 0:
            # Slice last cell visually into part A on page 1 and part B on page 2.
            full_txt = chunk[-1][4].text
            sep = "둘째 줄:" if "둘째 줄:" in full_txt else "Part B:"
            a_txt, b_txt = full_txt.split(sep, 1)
            chunk[-1][4] = Cell(a_txt.strip())
            extra_cls = "split-open-bottom"
        elif mid_row and p == 1:
            full_txt = all_rows[rows_per_page - 1][4].text
            sep = "둘째 줄:" if "둘째 줄:" in full_txt else "Part B:"
            _, b_txt = full_txt.split(sep, 1)
            cont_row = [Cell(""), Cell(""), Cell(""), Cell(""), Cell((sep + b_txt).strip())]
            chunk = [cont_row] + chunk
            extra_cls = "split-open-top"
        use_head = (p == 0) or repeat_hdr
        cap = caption if p == 0 else ""
        chunk_html += tbl.render_html(head=use_head, rows=chunk, caption=cap, extra_cls=extra_cls)
        if xpage_prose and p == 0:
            chunk_html += f"<p>{esc(p_a)}</p>"
        if p == pages - 1:
            chunk_html += f'<div class="footnotes"><p>{esc(fn_text)}</p><p>{esc(fn_text2)}</p></div>'
        segments_html.append(chunk_html)

    if xpage_prose:
        gt_blocks.append(blk("b2", "paragraph", p_a + p_b, page=1))
    faults = ["multipage_split", "repeating_header" if repeat_hdr else "no_repeat_hdr", "footnote", "running_hf"]
    if mid_row:
        faults.append("mid_row_break")
    if with_chart_p2:
        faults.append("embedded_chart")
    if xpage_prose:
        faults.append("cross_page_prose")
    if extra_faults:
        faults.extend(extra_faults)

    return DocSpec(
        doc_id=did, split=split, category=category, lang=lang, faults=list(dict.fromkeys(faults)),
        segments=[("".join(segments_html), False, 0)],
        gt_blocks=gt_blocks,
        gt_tables=[tbl.metadata(list(range(1, pages + 1)))],
        critical_tokens=list(dict.fromkeys(toks)),
        header_text=f"Schedule · {did}",
        footer_text="Continuous Table",
        figures=figures,
        footnotes=[{"id": "fn1", "text": fn_text}, {"id": "fn2", "text": fn_text2}],
        noise_items=[{"kind": "header", "text": f"Schedule · {did}", "count": pages}, {"kind": "footer", "regex": r"Continuous Table\s+\d+\s*/\s*\d+", "count": pages}],
    )


def build_multipage_split() -> list[DocSpec]:
    return [
        _split_table_doc("d2_mp_01_en_repeat_hdr_3p", "dev", "en", 3, True, False),
        _split_table_doc("d2_mp_02_ko_norepeat_hdr_3p", "dev", "ko", 3, False, False),
        _split_table_doc("d2_mp_03_ko_midrow_break_2p", "dev", "ko", 2, True, True),
        _split_table_doc("d2_mp_04_ja_repeat_4p_notes", "dev", "ja", 4, True, False),
        _split_table_doc("d2_mp_05_zh_hant_norepeat_3p", "dev", "zh_hant", 3, False, False),
        _split_table_doc("d2_mp_06_en_midrow_3p", "test", "en", 3, False, True),
        _split_table_doc("d2_mp_07_ko_repeat_4p", "test", "ko", 4, True, False),
        _split_table_doc("d2_mp_08_ja_norepeat_2p", "test", "ja", 2, False, False),
    ]


def _ko_official_form(did: str, split: str, title: str, code: str, scanned: bool = False, watermark: str = "") -> DocSpec:
    head = [[Cell("접수번호", is_header=True), Cell("2026-TAX-004812"), Cell("처리기간", is_header=True), Cell("7일")]]
    body = [
        [Cell("신청인\n인적사항", rowspan=3, is_header=True), Cell("성명(상호)", is_header=True), Cell("한빛클라우드㈜"), Cell("사업자등록번호 000-00-00000")],
        [Cell("대표자", is_header=True), Cell("김민수"), Cell("전화번호 02-0000-0000")],
        [Cell("주소", is_header=True), Cell("서울특별시 테스트구 가상대로 123 (예시빌딩 4층)", colspan=2)],
        [Cell("신청 구분", is_header=True), Cell("☑ 세액감면 신청   ☐ 기한연장   ☐ 경정청구   ☐ 납부유예", colspan=3)],
        [Cell("대상 세목", is_header=True), Cell("☑ 법인세   ☑ 부가가치세   ☐ 원천세   ☐ 인지세", colspan=3)],
        [Cell("신고 금액", is_header=True), Cell("공급가액 ₩148,500,000"), Cell("감면세액", is_header=True), Cell("₩14,850,000")],
        [Cell("첨부 서류", is_header=True), Cell("☑ 재무제표 사본  ☑ 세액계산명세서  ☐ 위임장  ☐ 기타 증빙", colspan=3)],
    ]
    tbl = TableSpec("t1", head, body, caption=f"{code} {title}", border_style="form", font_size_pt=8.6)
    decl = "위와 같이 관계 법령에 따라 신청서를 제출하며 기재 사항이 사실과 다름없음을 확인합니다. 접수 기준일: 2026-12-15."
    sig = '<div class="sig-row"><span>2026년 12월 15일</span><span>신청인: 한빛클라우드㈜ 대표 김민수 (서명 또는 인)<span class="seal-wrap">' + svg_seal("인") + '</span></span></div>'
    html = f'<div class="form-banner"><span class="form-code">{esc(code)}</span><span class="form-title">{esc(title)}</span><span class="form-code">합성 서식</span></div>{tbl.render_html(caption="")}<p>{esc(decl)}</p>{sig}'
    faults = ["official_form", "nested_boxes", "checkboxes", "seal_stamp"]
    cat = "business_forms_invoices"
    noise = []
    if scanned:
        faults.append("scanned")
        cat = "compound_scanned_wm"
    if watermark:
        faults.append("watermark")
        noise.append({"kind": "watermark", "text": watermark, "count": 1})
    return DocSpec(
        doc_id=did, split=split, category=cat, lang="ko", faults=faults,
        segments=[(html, False, 0)],
        gt_blocks=[blk("b1", "heading", title, level=1), blk("b2", "paragraph", decl)],
        gt_tables=[tbl.metadata([1])],
        critical_tokens=["2026-TAX-004812", "000-00-00000", "₩148,500,000", "₩14,850,000", "2026-12-15", "☑", "☐"],
        watermark=watermark, scanned=scanned, noise_items=noise,
    )


def _invoice_doc(did: str, split: str, lang: str, title: str, scanned: bool = False, watermark: str = "") -> DocSpec:
    hdr = [Cell("SKU", is_header=True), Cell("Description", is_header=True), Cell("Qty", is_header=True, align="right"), Cell("Unit Price", is_header=True, align="right"), Cell("Disc.", is_header=True, align="right"), Cell("Amount", is_header=True, align="right")]
    body = [
        make_cell_row(["SW-101", "Enterprise Cloud Node (KR)", "2", "₩1,234,567", "-0.05%", "₩2,467,900"], num_from=2),
        make_cell_row(["SW-204", "Data Lake Annual Seat (US)", "1", "$98,765.43", "0.00%", "$98,765.43"], num_from=2),
        make_cell_row(["SV-309", "On-Site Tuning (JP)", "4", "¥12,340", "-2.50%", "¥48,126"], num_from=2),
        make_cell_row(["SV-412", "Security Audit Module (EU)", "1", "€4,560.80", "-1.00%", "€4,515.19"], num_from=2),
        make_cell_row(["TAX-01", "VAT Adjustment / Credit", "1", "(1,250.00)", "-0.12%", "($1,250.00)"], num_from=2),
        make_cell_row(["TOTAL", "Net Payable Equivalent (USD)", "-", "-", "-", "$104,120.88"], num_from=2),
    ]
    tbl = TableSpec("t1", [hdr], body, caption="Invoice INV-2026-88412", border_style="zebra_borderless", font_size_pt=8.3)
    intro = f"Invoice INV-2026-88412 issued 2026-12-10 by Northwind Analytics LLC to Example Partner Corp. Payment due within 30 days."
    if lang == "ja":
        intro = "請求書 INV-2026-88412（発行日 2026-12-10）。複数通貨（₩・$・¥・€）と割引率-0.05%の精度検証用。"
    elif lang == "ko":
        intro = "청구서 INV-2026-88412 (발행일 2026-12-10). 다중 통화(₩·$·¥·€) 및 할인율 -0.05% 무결성 검증용."
    seal = '<div style="text-align:right;margin-top:8px;">Authorized Seal: ' + svg_seal("印" if lang == "ja" else "인") + '</div>'
    html = f"<h1>{esc(title)}</h1><p>{esc(intro)}</p>{tbl.render_html()}{seal}"
    faults = ["multi_currency", "zebra", "neg_pct"]
    cat = "business_forms_invoices"
    noise = []
    if scanned:
        faults.extend(["scanned", "seal_stamp"])
        cat = "compound_scanned_wm"
    if watermark:
        faults.append("watermark")
        noise.append({"kind": "watermark", "text": watermark, "count": 1})
    return DocSpec(
        doc_id=did, split=split, category=cat, lang=lang, faults=faults,
        segments=[(html, False, 0)],
        gt_blocks=[blk("b1", "heading", title, level=1), blk("b2", "paragraph", intro)],
        gt_tables=[tbl.metadata([1])],
        critical_tokens=["INV-2026-88412", "2026-12-10", "₩1,234,567", "$98,765.43", "¥12,340", "€4,560.80", "-0.05%", "$104,120.88"],
        watermark=watermark, scanned=scanned, noise_items=noise,
    )


def build_business_forms_invoices() -> list[DocSpec]:
    docs: list[DocSpec] = [
        _ko_official_form("d2_frm_01_ko_tax_application", "dev", "세액감면 신청서 (예시 서식)", "[별지 제14호 서식]"),
        _ko_official_form("d2_frm_02_ko_civil_petition", "dev", "민원 처리 변경 신고서", "[민원 제7호 서식]"),
        _invoice_doc("d2_frm_03_multi_currency_invoice", "dev", "en", "Multi-Currency Commercial Invoice"),
        _ko_official_form("d2_frm_07_ko_registration_form", "test", "사업자등록 정정 신고서", "[별지 제22호 서식]"),
        _invoice_doc("d2_frm_08_ja_zh_invoice", "test", "ja", "多通貨インボイス（合成サンプル）"),
    ]
    # Spec sheet
    spec_head = [
        [Cell("Parameter Group", rowspan=2, is_header=True), Cell("Specification", rowspan=2, is_header=True), Cell("Nominal", is_header=True), Cell("Tolerance", is_header=True), Cell("Unit", is_header=True)],
        [Cell("Value", is_header=True), Cell("Limit", is_header=True), Cell("SI", is_header=True)],
    ]
    spec_body = [
        [Cell("RF Front-End", rowspan=2, is_header=True), Cell("Center Frequency"), Cell("5.840"), Cell("±0.02%"), Cell("GHz")],
        [Cell("Output Power"), Cell("+18.5"), Cell("±0.5"), Cell("dBm")],
        [Cell("Mechanical", rowspan=2, is_header=True), Cell("Enclosure Width"), Cell("142.4"), Cell("±0.15"), Cell("mm")],
        [Cell("Pressure Rating"), Cell("310.0"), Cell("≤345.0"), Cell("kPa")],
    ]
    stbl = TableSpec("t1", spec_head, spec_body, caption="Table 1. Sensor Module NX-900 Spec Sheet", border_style="grid", font_size_pt=8.4)
    stitle = "Hardware Specification Sheet — NX-900"
    sintro = "Key operating parameters for model NX-900 including tight RF tolerance ±0.02% at 5.840 GHz and 310.0 kPa."
    docs.append(DocSpec(
        doc_id="d2_frm_04_en_spec_sheet", split="dev", category="business_forms_invoices", lang="en",
        faults=["spec_sheet", "rowspan_kv", "math_units"],
        segments=[(f"<h1>{esc(stitle)}</h1><p>{esc(sintro)}</p>{stbl.render_html()}", False, 0)],
        gt_blocks=[blk("b1", "heading", stitle, level=1), blk("b2", "paragraph", sintro)],
        gt_tables=[stbl.metadata([1])],
        critical_tokens=["5.840", "±0.02%", "+18.5", "310.0", "±0.15", "142.4"],
    ))
    # Dense 9-column comparison matrix
    chdr = [Cell(x, is_header=True, align="center") for x in ["기능", "Tier A", "Tier B", "Tier C", "Tier D", "Tier E", "Tier F", "Tier G", "Tier H"]]
    crows = [
        ["월 비용", "₩9,900", "₩29,000", "₩59,000", "₩99,000", "₩199,000", "₩390,000", "₩790,000", "협의"],
        ["SSO 인증", "✗", "✗", "△", "○", "✓", "✓", "✓", "✓"],
        ["감사 로그", "✗", "△", "○", "✓", "✓", "✓", "✓", "✓"],
        ["SLA 가동률", "99.0%", "99.5%", "99.7%", "99.9%", "99.95%", "99.95%", "99.99%", "99.99%"],
        ["전담 지원", "✗", "✗", "✗", "△", "○", "✓", "✓", "✓"],
    ]
    ctbl = TableSpec("t1", [chdr], [make_cell_row(r) for r in crows], caption="표 1. 플랜별 상세 기능 비교 매트릭스 (9열)", border_style="grid", font_size_pt=7.6)
    ctitle = "서비스 요금제 9열 비교 매트릭스"
    cintro = "기호(✓/✗/△/○)와 가격·SLA 수치가 밀집된 비교표다. 최고 등급 가동률은 99.99%다."
    docs.append(DocSpec(
        doc_id="d2_frm_05_ko_compare_matrix", split="dev", category="business_forms_invoices", lang="ko",
        faults=["dense_matrix", "symbols_check", "wide_9col"],
        segments=[(f"<h1>{esc(ctitle)}</h1><p>{esc(cintro)}</p>{ctbl.render_html()}", False, 0)],
        gt_blocks=[blk("b1", "heading", ctitle, level=1), blk("b2", "paragraph", cintro)],
        gt_tables=[ctbl.metadata([1])],
        critical_tokens=["₩9,900", "₩199,000", "99.95%", "99.99%", "✓", "✗", "△"],
    ))
    # Bilingual KO/EN contract
    bhdr = [Cell("조항", is_header=True), Cell("국문 (Korean)", is_header=True), Cell("영문 (English)", is_header=True)]
    brows = [
        ["제1조", "계약 금액은 총 ₩240,000,000이며 부가세는 별도이다.", "The total contract fee is KRW 240,000,000 excluding VAT."],
        ["제2조", "지연배상금은 일 0.15%를 적용하며 상한은 10.0%로 한다.", "Liquidated damages accrue at 0.15% per day, capped at 10.0%."],
        ["제3조", "계약 기간은 2026-01-01부터 2027-12-31까지 24개월로 한다.", "The term runs 24 months from 2026-01-01 through 2027-12-31."],
        ["제4조", "해지 통보는 최소 60일 전에 서면으로 전달하여야 한다.", "Termination requires at least 60 days prior written notice."],
    ]
    btbl = TableSpec("t1", [bhdr], [make_cell_row(r, num_from=9) for r in brows], caption="표 1. 한·영 병렬 계약 조항", border_style="grid", font_size_pt=8.4)
    btitle = "소프트웨어 공급 표준 계약서 (한·영 병렬)"
    bintro = "한국어와 영어 조항이 나란히 배치된 병렬 계약표에서 금액·일수·지연율(0.15%) 보존을 검증한다."
    docs.append(DocSpec(
        doc_id="d2_frm_06_bilingual_ko_en_contract", split="dev", category="business_forms_invoices", lang="ko",
        faults=["bilingual_contract", "parallel_clauses", "numeric_penalty"],
        segments=[(f"<h1>{esc(btitle)}</h1><p>{esc(bintro)}</p>{btbl.render_html()}", False, 0)],
        gt_blocks=[blk("b1", "heading", btitle, level=1), blk("b2", "paragraph", bintro)],
        gt_tables=[btbl.metadata([1])],
        critical_tokens=["₩240,000,000", "240,000,000", "0.15%", "10.0%", "2026-01-01", "2027-12-31"],
    ))
    # Bilingual JA/ZH-Hant contract (test)
    jh = [Cell("条項", is_header=True), Cell("日本語", is_header=True), Cell("繁體中文", is_header=True)]
    jr = [
        ["第1条", "契約総額は¥18,500,000（税抜）とする。", "合約總額為¥18,500,000（未稅）。"],
        ["第2条", "遅延損害金は年率14.6%を上限とする。", "遲延利息上限為年利率14.6%。"],
        ["第3条", "有効期間は2026-04-01より2028-03-31までとする。", "有效期間自2026-04-01起至2028-03-31止。"],
    ]
    jtbl = TableSpec("t1", [jh], [make_cell_row(r, num_from=9) for r in jr], caption="表1. 日中並列契約条項", border_style="grid", font_size_pt=8.4)
    jtitle = "日・繁中 並列契約書条項表"
    jintro = "日本語と繁體中文が共存する並列契約テーブルの字形保持（簡体化防止）および金額¥18,500,000の保持を検証する。"
    docs.append(DocSpec(
        doc_id="d2_frm_09_bilingual_ja_zh_contract", split="test", category="business_forms_invoices", lang="ja",
        faults=["bilingual_contract", "cjk_script_mix", "tc_preservation"],
        segments=[(f"<h1>{esc(jtitle)}</h1><p>{esc(jintro)}</p>{jtbl.render_html()}", False, 0)],
        gt_blocks=[blk("b1", "heading", jtitle, level=1), blk("b2", "paragraph", jintro)],
        gt_tables=[jtbl.metadata([1])],
        critical_tokens=["¥18,500,000", "14.6%", "2026-04-01", "2028-03-31"],
    ))
    return docs


def _twocol_span_compound(did: str, split: str, lang: str, border: str = "grid", with_chart: bool = False) -> DocSpec:
    tbl, title, intro, toks = _nested_span_table_data(lang, 3, sum(ord(c) for c in did) % 7 + 1)
    if lang == "ko":
        p1 = "좌측 단 첫 문단이다. 2단 레이아웃 중간에 전폭(column-span:all) 복합 표가 삽입될 때 읽기 순서가 좌단→표→우단으로 자연스럽게 이어져야 한다."
        p2 = "우측 단 본문이다. 표 하단의 각주 주1)과 머리글·바닥글이 본문에 섞이지 않고 분리되어야 하며 환산 오차는 0.05% 이하로 유지한다."
        fn = "주1) 전폭 표 수치는 2026-12-18 연결 마감 기준이며 미감사 수치다."
    elif lang == "ja":
        p1 = "左段の本文である。2段組の途中に全幅の結合表を挿入し、左段・表・右段の順で読まれることを検証する。"
        p2 = "右段の本文である。脚注※1やランニングヘッダーが混入せず、単位（万円・℃）と誤差0.05%以下を保持する。"
        fn = "※1 全幅表の数値は2026-12-18時点の速報値であり未監査。"
    elif lang == "zh_hant":
        p1 = "左欄內文說明：本頁於雙欄排版中插入全寬合併表格，測試閱讀順序是否保持左欄、表格、右欄。"
        p2 = "右欄內文說明：頁首頁尾與註腳須正確剝離，並保持繁體字形與0.05%誤差門檻。"
        fn = "註1：本表為2026-12-18初步彙整數據，尚未經會計師核閱。"
    else:
        p1 = "Left column narrative precedes the full-width spanning financial table placed across both columns. Reading order must serialize left prose, table, then right prose."
        p2 = "Right column narrative references footnote *1 and confirms variance stayed under 0.05% without pulling running headers into body paragraphs."
        fn = "*1 Preliminary consolidated figures as of 2026-12-18, subject to audit."
    tbl.border_style = border
    fig_html = ""
    figs = []
    if with_chart:
        fcap = "図1. 部門別比較グラフ" if lang == "ja" else "Figure 1. Segment Trend"
        fig_html = f'<figure class="span-all">{svg_line_chart(fcap, ["Q1", "Q2", "Q3", "Q4"], [12.4, 15.8, 19.2, 24.1])}<figcaption>{esc(fcap)}</figcaption></figure>'
        figs.append({"id": "f1", "source_kind": "vector_path", "caption": fcap, "anchor_block": "b2"})
    html = (
        f'<h1 class="span-all">{esc(title)}</h1>'
        f'<div class="two-col"><p>{esc(p1)}</p><p>{esc(intro)}</p>'
        f'<div class="span-all">{tbl.render_html()}</div>'
        f'{fig_html}'
        f'<p>{esc(p2)}</p></div>'
        f'<div class="footnotes"><p>{esc(fn)}</p></div>'
    )
    faults = ["2col", "spanning_table", border, "footnote", "running_hf"]
    if with_chart:
        faults.append("embedded_chart")
    return DocSpec(
        doc_id=did, split=split, category="compound_layout", lang=lang, faults=faults,
        segments=[(html, False, 0)],
        gt_blocks=[blk("b1", "heading", title, level=1), blk("b2", "paragraph", p1, col=1), blk("b3", "paragraph", intro, col=1), blk("b4", "paragraph", p2, col=2)],
        gt_tables=[tbl.metadata([1])],
        critical_tokens=list(dict.fromkeys(toks + ["0.05%", "2026-12-18"])),
        header_text=f"Compound 2-Col · {did}",
        footer_text="Layer D2 Compound",
        figures=figs,
        footnotes=[{"id": "fn1", "text": fn}],
        noise_items=[{"kind": "header", "text": f"Compound 2-Col · {did}", "count": 1}, {"kind": "footer", "regex": r"Layer D2 Compound\s+\d+\s*/\s*\d+", "count": 1}],
        assertions=[{"kind": "col_before", "a": "b2", "b": "b4"}],
    )


def build_compound_layout() -> list[DocSpec]:
    return [
        _twocol_span_compound("d2_cmp_01_ko_2col_span_fn_hf", "dev", "ko", border="grid"),
        _twocol_span_compound("d2_cmp_02_en_2col_borderless_fn_hf", "dev", "en", border="borderless"),
        _split_table_doc("d2_cmp_03_ko_mp_chart_xpage_prose", "dev", "ko", 3, True, False, with_chart_p2=True, xpage_prose=True, category="compound_layout"),
        _split_table_doc("d2_cmp_04_en_mp_norepeat_chart_xpage", "dev", "en", 3, False, False, with_chart_p2=True, xpage_prose=True, category="compound_layout", extra_faults=["zebra"]),
        _twocol_span_compound("d2_cmp_05_ja_2col_span_fn_chart", "dev", "ja", border="grid", with_chart=True),
        _split_table_doc("d2_cmp_06_zh_hans_mp_merged_chart_hf", "dev", "zh_hans", 2, True, False, with_chart_p2=True, xpage_prose=True, category="compound_layout", extra_faults=["merged_header"]),
        _twocol_span_compound("d2_cmp_07_ko_2col_compare_fn_hf", "test", "ko", border="zebra"),
        _split_table_doc("d2_cmp_08_en_mp_midrow_chart_xpage", "test", "en", 3, False, True, with_chart_p2=True, xpage_prose=True, category="compound_layout"),
        _twocol_span_compound("d2_cmp_09_zh_hant_2col_span_fn_hf", "test", "zh_hant", border="grid"),
    ]


def build_compound_scanned_wm() -> list[DocSpec]:
    docs: list[DocSpec] = []
    # 1: KO scanned borderless merged + watermark + multi-currency
    head1 = [
        [Cell("항목", rowspan=2, is_header=True), Cell("국내 사업", colspan=2, is_header=True), Cell("해외 사업", colspan=2, is_header=True)],
        [Cell("KRW", is_header=True, align="right"), Cell("비중", is_header=True, align="right"), Cell("USD", is_header=True, align="right"), Cell("증감", is_header=True, align="right")],
    ]
    body1 = [
        make_cell_row(["매출액", "₩18,450,000", "64.2%", "$98,420.50", "+12.8%"]),
        make_cell_row(["영업비용", "₩12,110,400", "61.5%", "$64,310.20", "+9.4%"]),
        make_cell_row(["영업이익", "₩6,339,600", "69.8%", "$34,110.30", "+19.6%"]),
    ]
    t1 = TableSpec("t1", head1, body1, caption="표 1. 스캔 무테두리 대외비 재무 요약", border_style="borderless", font_size_pt=8.4)
    docs.append(DocSpec(
        doc_id="d2_scn_01_ko_borderless_wm_scan", split="dev", category="compound_scanned_wm", lang="ko",
        faults=["scanned", "borderless", "merged_header", "watermark", "multi_currency"],
        segments=[(f"<h1>대외비 스캔 무테두리 재무표</h1><p>스캔 노이즈와 대각선 워터마크가 겹친 병합 헤더 무테두리 표다.</p>{t1.render_html()}", False, 0)],
        gt_blocks=[blk("b1", "heading", "대외비 스캔 무테두리 재무표", level=1), blk("b2", "paragraph", "스캔 노이즈와 대각선 워터마크가 겹친 병합 헤더 무테두리 표다.")],
        gt_tables=[t1.metadata([1])],
        critical_tokens=["₩18,450,000", "$98,420.50", "₩6,339,600", "$34,110.30", "+19.6%", "64.2%"],
        watermark="대외비", scanned=True, skew_deg=1.6,
        noise_items=[{"kind": "watermark", "text": "대외비", "count": 1}],
    ))
    # 2: EN scanned borderless DRAFT watermark + accounting negatives + footnote
    t2 = TableSpec("t1",
        [[Cell("Account", is_header=True), Cell("FY2025", is_header=True, align="right"), Cell("FY2026", is_header=True, align="right"), Cell("Delta", is_header=True, align="right")]],
        [make_cell_row(["Gross Revenue", "$4,820,100.00", "$5,310,450.25", "+10.2%"]),
         make_cell_row(["Refund Reserve", "($142,800.00)", "($188,920.50)", "+32.3%"]),
         make_cell_row(["FX Translation", "($19,450.10)", "($41,210.80)", "+111.9%"]),
         make_cell_row(["Operating Income", "$1,204,330.90", "$1,412,880.15", "+17.3%"])],
        caption="Table 1. Draft Unaudited Financial Extract", border_style="borderless", font_size_pt=8.4)
    fn2 = "*1 Parenthesized values indicate negative cash impact; unaudited draft."
    docs.append(DocSpec(
        doc_id="d2_scn_02_en_fin_draft_wm_scan", split="dev", category="compound_scanned_wm", lang="en",
        faults=["scanned", "borderless", "watermark", "neg_accounting", "footnote"],
        segments=[(f'<h1>Draft Scanned Income Extract</h1><p>Rasterized borderless statement overlaid with diagonal DRAFT watermark.</p>{t2.render_html()}<div class="footnotes"><p>{esc(fn2)}</p></div>', False, 0)],
        gt_blocks=[blk("b1", "heading", "Draft Scanned Income Extract", level=1), blk("b2", "paragraph", "Rasterized borderless statement overlaid with diagonal DRAFT watermark.")],
        gt_tables=[t2.metadata([1])],
        critical_tokens=["$5,310,450.25", "($188,920.50)", "($41,210.80)", "$1,412,880.15", "+17.3%"],
        watermark="DRAFT", scanned=True, skew_deg=1.9,
        footnotes=[{"id": "fn1", "text": fn2}],
        noise_items=[{"kind": "watermark", "text": "DRAFT", "count": 1}],
    ))
    # 3: KO scanned official form + watermark + seal
    docs.append(_ko_official_form("d2_scn_03_ko_taxform_wm_scan", "dev", "세액감면 신청서 (스캔 대외비)", "[별지 제14호 서식]", scanned=True, watermark="대외비"))
    # 4: JA scanned multi-currency invoice + zebra + watermark
    docs.append(_invoice_doc("d2_scn_04_ja_invoice_wm_scan", "dev", "ja", "社外秘 スキャン請求書", scanned=True, watermark="社外秘"))
    # 5: ZH-Hans scanned merged borderless + watermark + running HF
    t5 = TableSpec("t1",
        [[Cell("地区", rowspan=2, is_header=True), Cell("2026年业绩", colspan=2, is_header=True), Cell("利润率", rowspan=2, is_header=True)],
         [Cell("收入 (¥)", is_header=True, align="right"), Cell("净利 (¥)", is_header=True, align="right")]],
        [make_cell_row(["华东区", "¥42,810.5", "¥8,920.4", "20.8%"]),
         make_cell_row(["华南区", "¥31,420.0", "¥6,115.2", "19.5%"]),
         make_cell_row(["华北区", "¥28,990.8", "(¥1,240.6)", "-4.3%"])],
        caption="表1. 机密扫描财务汇总", border_style="borderless", font_size_pt=8.4)
    docs.append(DocSpec(
        doc_id="d2_scn_05_zh_hans_merged_wm_scan", split="dev", category="compound_scanned_wm", lang="zh_hans",
        faults=["scanned", "merged_header", "borderless", "watermark", "running_hf"],
        segments=[(f"<h1>机密扫描财务报表</h1><p>含斜向水印、无边框合并表头与负数括号。</p>{t5.render_html()}", False, 0)],
        gt_blocks=[blk("b1", "heading", "机密扫描财务报表", level=1), blk("b2", "paragraph", "含斜向水印、无边框合并表头与负数括号。")],
        gt_tables=[t5.metadata([1])],
        critical_tokens=["¥42,810.5", "¥8,920.4", "(¥1,240.6)", "-4.3%", "20.8%"],
        watermark="機密", scanned=True, skew_deg=1.5,
        header_text="Internal Audit Scan", footer_text="Confidential",
        noise_items=[{"kind": "watermark", "text": "機密", "count": 1}, {"kind": "header", "text": "Internal Audit Scan", "count": 1}],
    ))
    # 6 (test): KO scanned multi-currency invoice + watermark
    docs.append(_invoice_doc("d2_scn_06_ko_invoice_wm_scan", "test", "ko", "대외비 다중통화 청구서 (스캔)", scanned=True, watermark="대외비"))
    # 7 (test): EN scanned merged + watermark + footnote
    t7_head = [
        [Cell("Account Group", rowspan=2, is_header=True), Cell("Consolidated ($)", colspan=2, is_header=True), Cell("YoY", rowspan=2, is_header=True)],
        [Cell("FY2025", is_header=True, align="right"), Cell("FY2026", is_header=True, align="right")],
    ]
    t7 = TableSpec("t1", t7_head,
        [make_cell_row(["Gross Revenue", "$4,820,100.00", "$5,310,450.25", "+10.2%"]),
         make_cell_row(["Refund Reserve", "($142,800.00)", "($188,920.50)", "+32.3%"]),
         make_cell_row(["Operating Income", "$1,204,330.90", "$1,412,880.15", "+17.3%"])],
        caption="Table 1. Confidential Merged Financial Extract", border_style="grid", font_size_pt=8.4)
    docs.append(DocSpec(
        doc_id="d2_scn_07_en_merged_wm_scan", split="test", category="compound_scanned_wm", lang="en",
        faults=["scanned", "merged_header", "watermark", "running_hf", "footnote"],
        segments=[(f'<h1>Confidential Scanned Summary</h1><p>Merged header grid under diagonal watermark.</p>{t7.render_html()}<div class="footnotes"><p>{esc(fn2)}</p></div>', False, 0)],
        gt_blocks=[blk("b1", "heading", "Confidential Scanned Summary", level=1), blk("b2", "paragraph", "Merged header grid under diagonal watermark.")],
        gt_tables=[t7.metadata([1])],
        critical_tokens=["$5,310,450.25", "($188,920.50)", "$1,412,880.15"],
        watermark="CONFIDENTIAL", scanned=True, skew_deg=1.8,
        header_text="Board Pack Scan", footer_text="Confidential",
        footnotes=[{"id": "fn1", "text": fn2}],
        noise_items=[{"kind": "watermark", "text": "CONFIDENTIAL", "count": 1}, {"kind": "header", "text": "Board Pack Scan", "count": 1}],
    ))
    return docs


def _rot_compound(did: str, split: str, lang: str, ncols: int, rot: int,
                  watermark: str = "", multipage: bool = False, with_chart: bool = False,
                  merged_hdr: bool = False) -> DocSpec:
    tbl, toks = _wide_cols_table(lang, ncols, sum(ord(c) for c in did) % 19)
    if merged_hdr and ncols == 12:
        q_labels = ["Q1", "Q2", "Q3", "Q4"][:3] if lang == "en" else ["第1四半期", "第2四半期", "第3四半期"]
        m_sub = tbl.head_rows[0][1:-1]
        tbl.head_rows = [
            [Cell(tbl.head_rows[0][0].text, rowspan=2, is_header=True),
             Cell(q_labels[0], colspan=4, is_header=True),
             Cell(q_labels[1], colspan=3, is_header=True),
             Cell(q_labels[2], colspan=3, is_header=True),
             Cell(tbl.head_rows[0][-1].text, rowspan=2, is_header=True)],
            m_sub,
        ]
    # Add inline math/percentages into caption & text
    math_line = {
        "ko": "산출식: 달성률(%) = (∑실적 / 목표) × 100, 허용 오차 ±0.05%, 임계값 ≤ 1.2%.",
        "ja": "算出式: 達成率(%) = (∑実績 / 目標) × 100、許容誤差 ±0.05%、閾値 ≤ 1.2%。",
        "zh_hans": "计算式: 达成率(%) = (∑实际 / 目标) × 100，容差 ±0.05%，阈值 ≤ 1.2%。",
        "zh_hant": "計算式: 達成率(%) = (∑實際 / 目標) × 100，容差 ±0.05%，閾值 ≤ 1.2%。",
        "en": "Formula: Efficiency(%) = (∑Actual / Target) × 100, tolerance ±0.05%, bound ≤ 1.2%.",
    }[lang]
    fn = {
        "ko": "주1) 회전 가로 페이지의 모든 수치는 세무 조정 전 잠정치다.",
        "ja": "※1 回転横ページの数値は税務調整前の速報値である。",
        "zh_hans": "注1：旋转横向页所有数值均为税前暂定口径。",
        "zh_hant": "註1：旋轉橫向頁所有數值均為稅前暫定口徑。",
        "en": "*1 All figures on the rotated landscape annex are pre-tax estimates.",
    }[lang]
    t1 = f"Compound Rotated {ncols}-Col Annex ({did})"
    seg1 = f"<h1>{esc(t1)}</h1><p>{esc(math_line)}</p>"
    if multipage:
        half = len(tbl.body_rows) // 2
        seg2 = (
            f"<h2>Rotated Wide Table — Part 1</h2>{tbl.render_html(head=True, rows=tbl.body_rows[:half])}"
            f'<div class="page-break"></div><h2>Rotated Wide Table — Part 2</h2>{tbl.render_html(head=True, rows=tbl.body_rows[half:], caption="")}'
            f'<div class="footnotes"><p>{esc(fn)}</p></div>'
        )
        tbl.cross_page = True
        page_span = [2, 3]
    else:
        seg2 = f"<h2>Rotated Wide Table ({ncols} cols)</h2>{tbl.render_html()}<div class=\"footnotes\"><p>{esc(fn)}</p></div>"
        page_span = [2]
    figs = []
    if with_chart:
        seg1 += f'<figure>{svg_bar_chart("Latency Ratio (%)", ["A", "B", "C", "D"], [14.2, 22.8, 19.4, 28.6])}<figcaption>Figure 1. Latency Ratio</figcaption></figure>'
        figs.append({"id": "f1", "source_kind": "vector_path", "caption": "Figure 1. Latency Ratio", "anchor_block": "b2"})
    faults = [f"rotated_{rot}", f"wide_{ncols}col", "cjk_headers" if lang != "en" else "2col", "inline_math", "footnote", "running_hf"]
    if watermark:
        faults.append("watermark")
    if multipage:
        faults.append("multipage_split")
    if with_chart:
        faults.append("embedded_chart")
    return DocSpec(
        doc_id=did, split=split, category="compound_rotated_cjk", lang=lang, faults=faults,
        segments=[(seg1, False, 0), (seg2, True, rot)],
        gt_blocks=[blk("b1", "heading", t1, page=1, level=1), blk("b2", "paragraph", math_line, page=1)],
        gt_tables=[tbl.metadata(page_span)],
        critical_tokens=list(dict.fromkeys(toks + ["±0.05%", "1.2%"])),
        header_text=f"Rotated Compound · {did}", footer_text="Layer D2",
        watermark=watermark, figures=figs, footnotes=[{"id": "fn1", "text": fn}],
        noise_items=([{"kind": "watermark", "text": watermark, "count": 2 if not multipage else 3}] if watermark else [])
        + [{"kind": "header", "text": f"Rotated Compound · {did}", "count": 2 if not multipage else 3}],
    )


def build_compound_rotated_cjk() -> list[DocSpec]:
    return [
        _rot_compound("d2_rcj_01_ko_rot90_12col_math_fn", "dev", "ko", 12, 90),
        _rot_compound("d2_rcj_02_ja_rot90_12col_merged_wm", "dev", "ja", 12, 90, watermark="社外秘", merged_hdr=True),
        _rot_compound("d2_rcj_03_zh_hans_rot90_13col_mp_fn", "dev", "zh_hans", 13, 90, multipage=True),
        _rot_compound("d2_rcj_04_en_rot90_2col_12col_chart", "dev", "en", 12, 90, with_chart=True),
        _rot_compound("d2_rcj_05_ko_rot90_12col_mp_wm", "test", "ko", 12, 90, watermark="대외비", multipage=True),
        _rot_compound("d2_rcj_06_zh_hant_rot270_12col_fn_hf", "test", "zh_hant", 12, 270),
    ]


def collect_all_specs() -> list[DocSpec]:
    docs = (
        build_nested_spans()
        + build_borderless_zebra()
        + build_rotated_landscape()
        + build_multipage_split()
        + build_business_forms_invoices()
        + build_compound_layout()
        + build_compound_scanned_wm()
        + build_compound_rotated_cjk()
    )
    return docs


# ---------------------------------------------------------------------------
# Generate command
# ---------------------------------------------------------------------------

def cmd_generate() -> None:
    specs = collect_all_specs()
    n_dev = sum(1 for d in specs if d.split == "dev")
    n_test = sum(1 for d in specs if d.split == "test")
    n_cmp = sum(1 for d in specs if len(d.faults) >= 3)
    print(f"Generating {len(specs)} docs ({n_dev} dev / {n_test} test, {n_cmp} compound>=3 faults)...")

    for sp in ("dev", "test"):
        (DATA_ROOT / sp).mkdir(parents=True, exist_ok=True)

    exe = find_chromium_executable()
    manifest_rows = []
    with sync_playwright() as p:
        launch_kw: dict[str, Any] = {"args": ["--no-sandbox", "--disable-dev-shm-usage"]}
        if exe:
            launch_kw["executable_path"] = exe
        browser = p.chromium.launch(**launch_kw)
        try:
            for idx, d in enumerate(specs, 1):
                out_dir = DATA_ROOT / d.split
                pdf_path = out_dir / f"{d.doc_id}.pdf"
                gt_path = out_dir / f"{d.doc_id}.ground_truth.json"
                segs_bytes: list[tuple[bytes, int]] = []
                for html_body, is_land, rot in d.segments:
                    full_html = wrap_html_doc(html_body, d.lang, d.watermark)
                    pdf_bytes = render_pdf_bytes(
                        browser, full_html, landscape=is_land,
                        header_text=d.header_text, footer_text=d.footer_text,
                    )
                    segs_bytes.append((pdf_bytes, rot))
                if d.scanned:
                    with tempfile.NamedTemporaryFile(suffix=".pdf", delete=False) as tf:
                        tmp_pdf = Path(tf.name)
                    try:
                        merge_page_segments(segs_bytes, tmp_pdf)
                        pages = rasterize_scanned_pdf(tmp_pdf, pdf_path, seed=SEED + idx * 31, dpi=d.dpi, skew_deg=d.skew_deg)
                    finally:
                        tmp_pdf.unlink(missing_ok=True)
                else:
                    pages = merge_page_segments(segs_bytes, pdf_path)

                gt = {
                    "doc_id": d.doc_id,
                    "track": TRACK,
                    "category": d.category,
                    "faults": d.faults,
                    "compound": len(d.faults) >= 3,
                    "lang": d.lang,
                    "split": d.split,
                    "pages": pages,
                    "has_tables": bool(d.gt_tables),
                    "has_figures": bool(d.figures),
                    "noise_items": d.noise_items,
                    "blocks": d.gt_blocks,
                    "reading_order": [b["id"] for b in d.gt_blocks],
                    "critical_tokens": d.critical_tokens,
                    "tables": d.gt_tables,
                    "figures": d.figures,
                    "footnotes": d.footnotes,
                    "ruby_pairs": [],
                    "assertions": d.assertions,
                }
                gt_path.write_text(json.dumps(gt, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
                manifest_rows.append({
                    "doc_id": d.doc_id, "split": d.split, "category": d.category,
                    "lang": d.lang, "pages": pages, "faults": d.faults,
                    "compound": len(d.faults) >= 3, "scanned": d.scanned,
                    "track": TRACK, "tables": len(d.gt_tables),
                })
                if idx % 10 == 0 or idx == len(specs):
                    print(f"  [{idx}/{len(specs)}] generated {d.doc_id} ({pages}p)")
        finally:
            browser.close()

    (DATA_ROOT / "manifest.json").write_text(json.dumps(manifest_rows, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"Done. Manifest written to {DATA_ROOT / 'manifest.json'}")


# ---------------------------------------------------------------------------
# Conversion runners (offline replay + rate-limited live VLM)
# ---------------------------------------------------------------------------

def run_conversion(mode: str, doc_ids: list[str] | None = None) -> None:
    out_dir = RAW_ROOT / mode
    out_dir.mkdir(parents=True, exist_ok=True)
    dev_dir = DATA_ROOT / "dev"
    all_gts = sorted(dev_dir.glob("*.ground_truth.json"))
    if doc_ids is not None:
        allow = set(doc_ids)
        targets = [p for p in all_gts if p.name.replace(".ground_truth.json", "") in allow]
    else:
        targets = all_gts

    jsonl_path = out_dir / "runs.jsonl"
    existing: dict[str, dict[str, Any]] = {}
    if jsonl_path.exists():
        for line in jsonl_path.read_text(encoding="utf-8").splitlines():
            if line.strip():
                row = json.loads(line)
                existing[row["doc_id"]] = row

    env = os.environ.copy()
    if mode == "live":
        env["UNSPINE_VISION_CONCURRENCY"] = "1"
        env["UNSPINE_DECISIONS_PROVIDER"] = "none" if env.get("UNSPINE_DECISIONS_PROVIDER", "") == "" else env["UNSPINE_DECISIONS_PROVIDER"]
        # Let unspine load .env directly; force concurrency=1.
        env.pop("UNSPINE_DECISIONS_PROVIDER", None)

    print(f"Running {mode} conversion on {len(targets)} dev docs -> {out_dir}")
    for i, gt_path in enumerate(targets, 1):
        did = gt_path.name.replace(".ground_truth.json", "")
        pdf_path = dev_dir / f"{did}.pdf"
        epub_path = out_dir / f"{did}.epub"
        report_path = out_dir / f"{did}.report.json"
        if mode == "live" and epub_path.exists() and epub_path.stat().st_size > 0 and did in existing and existing[did].get("exit_code") == 0:
            print(f"  [{i}/{len(targets)}] skip cached {did}")
            continue

        cmd = [str(UNSPINE_BIN), "convert", str(pdf_path), "-o", str(epub_path), "--report", str(report_path)]
        if mode == "offline":
            cmd.append("--replay")
        else:
            cmd.extend(["--preset", "balanced"])

        t0 = time.monotonic()
        proc = subprocess.run(cmd, cwd=str(REPO_ROOT), env=env, capture_output=True, text=True, timeout=360)
        elapsed_ms = int((time.monotonic() - t0) * 1000)

        api_usd = 0.0
        pages_total = 0
        pages_vlm = 0
        if report_path.exists():
            try:
                rep = json.loads(report_path.read_text(encoding="utf-8"))
                api_usd = float(rep.get("cost_by_tier_usd", {}).get("total_usd", 0.0) or 0.0)
                pages_total = int(rep.get("telemetry", {}).get("pages_total", 0) or 0)
                pages_vlm = int(rep.get("telemetry", {}).get("pages_vlm", 0) or 0)
            except Exception:
                pass

        row = {
            "tool": f"unspine_{mode}",
            "split": "dev",
            "doc_id": did,
            "mode": mode,
            "track": TRACK,
            "exit_code": proc.returncode,
            "elapsed_ms": elapsed_ms,
            "api_usd": api_usd,
            "pages_total": pages_total,
            "pages_vlm": pages_vlm,
            "output_path": str(epub_path.relative_to(RAW_ROOT)) if epub_path.exists() else None,
            "stderr_tail": (proc.stderr or "")[-300:] if proc.returncode != 0 else "",
        }
        existing[did] = row
        with open(jsonl_path, "w", encoding="utf-8") as jf:
            for k in sorted(existing):
                jf.write(json.dumps(existing[k], ensure_ascii=False) + "\n")
        status = "OK" if proc.returncode == 0 else f"ERR({proc.returncode})"
        print(f"  [{i}/{len(targets)}] {did}: {status} {elapsed_ms}ms vlm={pages_vlm}/{pages_total} ${api_usd:.4f}")
        if proc.returncode != 0:
            print(f"    stderr: {(proc.stderr or '').strip()[-200:]}")


# ---------------------------------------------------------------------------
# Pure-Python evaluation: TEDS, TEDS-S, Cell-Matrix F1, Span F1, CritTok_F1,
# Sign-Flip, NES, Reading Order, HF/WM Leaks, Footnotes, EPUBCheck 5.4.0
# ---------------------------------------------------------------------------

def _is_cjk(ch: str) -> bool:
    cp = ord(ch)
    return (0x3400 <= cp <= 0x9FFF) or (0xF900 <= cp <= 0xFAFF) or (0x3040 <= cp <= 0x30FF) or (0xAC00 <= cp <= 0xD7AF)


def canon_text(text: str, lang: str) -> str:
    s = unicodedata.normalize("NFC", text).replace("\u00a0", " ")
    s = re.sub(r"\s+", " ", s).strip()
    if lang in ("ja", "zh_hans", "zh_hant"):
        # Collapse spaces between CJK chars and punctuation
        s = re.sub(r"(?<=[\u3000-\u9fff\uff00-\uffef])\s+(?=[\u3000-\u9fff\uff00-\uffef])", "", s)
    return s


def levenshtein(a: str, b: str) -> int:
    if a == b:
        return 0
    if not a:
        return len(b)
    if not b:
        return len(a)
    if len(a) > len(b):
        a, b = b, a
    prev = list(range(len(a) + 1))
    for i, cb in enumerate(b, 1):
        curr = [i]
        for j, ca in enumerate(a, 1):
            curr.append(min(prev[j] + 1, curr[j - 1] + 1, prev[j - 1] + (0 if ca == cb else 1)))
        prev = curr
    return prev[-1]


def nes_sym(a: str, b: str) -> float:
    if not a and not b:
        return 1.0
    m = max(len(a), len(b), 1)
    return max(0.0, 1.0 - levenshtein(a, b) / m)


def parse_table_tree(html_str: str, lang: str, keep_text: bool = True) -> dict[str, Any] | None:
    soup = BeautifulSoup(html_str, "html.parser")
    tbl = soup.find("table")
    if tbl is None:
        return None
    rows = []
    for tr in tbl.find_all("tr"):
        if tr.find_parent("table") is not tbl:
            continue
        cells = []
        for ch in tr.find_all(["td", "th"], recursive=False):
            try:
                cs = max(1, int(str(ch.get("colspan", "1")).strip()))
            except Exception:
                cs = 1
            try:
                rs = max(1, int(str(ch.get("rowspan", "1")).strip()))
            except Exception:
                rs = 1
            txt = canon_text(" ".join(ch.stripped_strings), lang) if keep_text else ""
            cells.append({"tag": "td", "colspan": cs, "rowspan": rs, "text": txt, "children": []})
        if cells:
            rows.append({"tag": "tr", "colspan": 1, "rowspan": 1, "text": "", "children": cells})
    return {"tag": "table", "colspan": 1, "rowspan": 1, "text": "", "children": rows}


def _zhang_shasha(t1: dict[str, Any], t2: dict[str, Any], keep_text: bool) -> float:
    def postorder(root: dict[str, Any]):
        nodes, lml = [], []
        def vis(n):
            if not n["children"]:
                idx = len(nodes)
                nodes.append(n)
                lml.append(idx)
                return idx
            first = None
            for c in n["children"]:
                fl = vis(c)
                if first is None:
                    first = fl
            idx = len(nodes)
            nodes.append(n)
            lml.append(first if first is not None else idx)
            return first if first is not None else idx
        vis(root)
        # keyroots: highest index for each leftmost leaf
        kr_map: dict[int, int] = {}
        for idx, l in enumerate(lml):
            kr_map[l] = idx
        return nodes, lml, sorted(kr_map.values())

    def relabel_cost(a: dict[str, Any], b: dict[str, Any]) -> float:
        if a["tag"] != b["tag"]:
            return 1.0
        if a["tag"] != "td":
            return 0.0
        meta = 0.0 if (a["colspan"] == b["colspan"] and a["rowspan"] == b["rowspan"]) else 1.0
        if not keep_text:
            return meta
        if a["text"] == b["text"]:
            return 0.0 if meta == 0.0 else 0.5
        d = levenshtein(a["text"], b["text"]) / max(len(a["text"]), len(b["text"]), 1)
        return max(d, 0.5 if meta > 0 else 0.0)

    n1, l1, kr1 = postorder(t1)
    n2, l2, kr2 = postorder(t2)
    td = [[0.0] * (len(n2) + 1) for _ in range(len(n1) + 1)]
    for x in kr1:
        for y in kr2:
            m = x - l1[x] + 1
            n = y - l2[y] + 1
            fd = [[0.0] * (n + 1) for _ in range(m + 1)]
            for i in range(1, m + 1):
                fd[i][0] = fd[i - 1][0] + 1.0
            for j in range(1, n + 1):
                fd[0][j] = fd[0][j - 1] + 1.0
            for i in range(1, m + 1):
                ai = l1[x] + i - 1
                for j in range(1, n + 1):
                    bj = l2[y] + j - 1
                    if l1[ai] == l1[x] and l2[bj] == l2[y]:
                        c = relabel_cost(n1[ai], n2[bj])
                        val = min(fd[i - 1][j] + 1.0, fd[i][j - 1] + 1.0, fd[i - 1][j - 1] + c)
                        fd[i][j] = val
                        td[ai + 1][bj + 1] = val
                    else:
                        p_i = l1[ai] - l1[x]
                        p_j = l2[bj] - l2[y]
                        fd[i][j] = min(fd[i - 1][j] + 1.0, fd[i][j - 1] + 1.0, fd[p_i][p_j] + td[ai + 1][bj + 1])
    dist = td[len(n1)][len(n2)]
    return max(0.0, 1.0 - dist / max(len(n1), len(n2), 1))


def teds_py(gt_html: str, pred_html: str, lang: str, keep_text: bool = True) -> float:
    t1 = parse_table_tree(gt_html, lang, keep_text)
    t2 = parse_table_tree(pred_html, lang, keep_text)
    if not t1 or not t2:
        return 0.0
    # Bound giant tables so Zhang-Shasha stays fast.
    return _zhang_shasha(t1, t2, keep_text)


def expand_grid_and_spans(html_str: str, lang: str) -> tuple[dict[tuple[int, int], str], set[tuple[int, int, int, int]]]:
    tree = parse_table_tree(html_str, lang, True)
    if not tree:
        return {}, set()
    grid: dict[tuple[int, int], str] = {}
    spans: set[tuple[int, int, int, int]] = set()
    for ri, tr in enumerate(tree["children"]):
        ci = 0
        for cell in tr["children"]:
            while (ri, ci) in grid:
                ci += 1
            rs, cs = cell["rowspan"], cell["colspan"]
            if rs > 1 or cs > 1:
                spans.add((ri, ci, rs, cs))
            for dr in range(rs):
                for dc in range(cs):
                    grid[(ri + dr, ci + dc)] = cell["text"]
            ci += cs
    return grid, spans


def cell_and_span_f1(gt_html: str, pred_html: str, lang: str) -> tuple[float, float]:
    g1, s1 = expand_grid_and_spans(gt_html, lang)
    g2, s2 = expand_grid_and_spans(pred_html, lang)
    if not g1 and not g2:
        cf1 = 1.0
    elif not g1 or not g2:
        cf1 = 0.0
    else:
        tp = sum(1 for k, v in g1.items() if g2.get(k) == v)
        cf1 = 2.0 * tp / (len(g1) + len(g2))
    if not s1 and not s2:
        sf1 = 1.0
    elif not s1 or not s2:
        sf1 = 0.0
    else:
        stp = len(s1 & s2)
        sf1 = 2.0 * stp / (len(s1) + len(s2))
    return cf1, sf1


def hungarian_max(weights: list[list[float]]) -> list[tuple[int, int]]:
    rows = len(weights)
    if rows == 0:
        return []
    cols = max((len(r) for r in weights), default=0)
    if cols == 0:
        return []
    n = max(rows, cols)
    max_w = max((w for r in weights for w in r), default=0.0)
    cost = [[max_w] * n for _ in range(n)]
    for i, r in enumerate(weights):
        for j, w in enumerate(r):
            cost[i][j] = max_w - w
    u = [0.0] * (n + 1)
    v = [0.0] * (n + 1)
    p = [0] * (n + 1)
    way = [0] * (n + 1)
    for i in range(1, n + 1):
        p[0] = i
        j0 = 0
        minv = [float("inf")] * (n + 1)
        used = [False] * (n + 1)
        while True:
            used[j0] = True
            i0 = p[j0]
            delta = float("inf")
            j1 = 0
            for j in range(1, n + 1):
                if not used[j]:
                    cur = cost[i0 - 1][j - 1] - u[i0] - v[j]
                    if cur < minv[j]:
                        minv[j] = cur
                        way[j] = j0
                    if minv[j] < delta:
                        delta = minv[j]
                        j1 = j
            for j in range(n + 1):
                if used[j]:
                    u[p[j]] += delta
                    v[j] -= delta
                else:
                    minv[j] -= delta
            j0 = j1
            if p[j0] == 0:
                break
        while True:
            j1 = way[j0]
            p[j0] = p[j1]
            j0 = j1
            if j0 == 0:
                break
    pairs = []
    for j in range(1, n + 1):
        i = p[j]
        if 1 <= i <= rows and j <= cols:
            pairs.append((i - 1, j - 1))
    pairs.sort()
    return pairs


CRIT_RE = re.compile(
    r"(?:"
    r"\([₩$€£¥]?\d[\d,]*(?:\.\d+)?\)"
    r"|△[₩$€£¥]?\d[\d,]*(?:\.\d+)?"
    r"|[+\-−±≤≥]?\s?[₩$€£¥]\s?\d[\d,]*(?:\.\d+)?"
    r"|[+\-−±]\d[\d,]*(?:\.\d+)?\s?%"
    r"|\d[\d,]*(?:\.\d+)?\s?%"
    r"|\d{4}-\d{2}-\d{2}"
    r")"
)


def crit_tok_f1_inclusive(gt_tokens: list[str], gt_text: str, pred_text: str, lang: str) -> tuple[float, list[str]]:
    def extract(s: str) -> dict[str, int]:
        d: dict[str, int] = {}
        for m in CRIT_RE.finditer(s):
            k = m.group(0).replace(" ", "")
            d[k] = d.get(k, 0) + 1
        return d
    gm = extract(gt_text)
    pm = extract(pred_text)
    if not gm and not pm:
        auto = 1.0
    elif not gm or not pm:
        auto = 0.0
    else:
        tp = sum(min(v, pm.get(k, 0)) for k, v in gm.items())
        auto = 2.0 * tp / (sum(gm.values()) + sum(pm.values()))
    pred_c = canon_text(pred_text, lang)
    misses = [t for t in gt_tokens if canon_text(t, lang) not in pred_c]
    recall = (len(gt_tokens) - len(misses)) / max(len(gt_tokens), 1) if gt_tokens else 1.0
    score = 0.5 * auto + 0.5 * recall if gt_tokens else auto
    return score, misses


def kendall_tau_norm(seq: list[int]) -> float:
    n = len(seq)
    if n <= 1:
        return 1.0
    conc = 0
    total = n * (n - 1) // 2
    for i in range(n):
        for j in range(i + 1, n):
            if seq[i] < seq[j]:
                conc += 1
    return conc / total


def extract_epub_content(epub_path: Path) -> dict[str, Any]:
    blocks: list[str] = []
    tables: list[str] = []
    table_texts: list[str] = []
    footnotes: list[str] = []
    all_text_parts: list[str] = []
    noteref_count = 0
    fig_count = 0
    with zipfile.ZipFile(epub_path, "r") as zf:
        # Read OPF spine order
        opf_path = None
        if "META-INF/container.xml" in zf.namelist():
            cxml = ET.fromstring(zf.read("META-INF/container.xml"))
            for el in cxml.iter():
                if el.tag.endswith("rootfile") and "full-path" in el.attrib:
                    opf_path = el.attrib["full-path"]
                    break
        spine_files: list[str] = []
        if opf_path and opf_path in zf.namelist():
            opf_dir = os.path.dirname(opf_path)
            opf = ET.fromstring(zf.read(opf_path))
            manifest: dict[str, str] = {}
            for el in opf.iter():
                if el.tag.endswith("item") and "id" in el.attrib and "href" in el.attrib:
                    manifest[el.attrib["id"]] = os.path.normpath(os.path.join(opf_dir, el.attrib["href"]))
            for el in opf.iter():
                if el.tag.endswith("itemref") and "idref" in el.attrib:
                    hf = manifest.get(el.attrib["idref"])
                    if hf and hf in zf.namelist() and not hf.endswith("nav.xhtml"):
                        spine_files.append(hf)
        if not spine_files:
            spine_files = sorted(n for n in zf.namelist() if n.endswith(".xhtml") and "nav" not in os.path.basename(n).lower())

        for sf in spine_files:
            soup = BeautifulSoup(zf.read(sf).decode("utf-8", errors="replace"), "html.parser")
            body = soup.find("body") or soup
            for a in body.find_all("a"):
                if "noteref" in str(a.get("epub:type", "")):
                    noteref_count += 1
            for fg in body.find_all("figure"):
                fig_count += 1
            for tbl in body.find_all("table"):
                if tbl.find_parent("table") is None:
                    tables.append(str(tbl))
                    table_texts.append(" ".join(tbl.stripped_strings))
            for fn in body.find_all(["aside", "div", "li"]):
                et = str(fn.get("epub:type", ""))
                cls = " ".join(fn.get("class", [])) if isinstance(fn.get("class"), list) else str(fn.get("class", ""))
                if "footnote" in et or "footnote" in cls:
                    footnotes.append(" ".join(fn.stripped_strings))
            for el in body.find_all(["h1", "h2", "h3", "h4", "p", "li", "blockquote"]):
                if el.find_parent("table") is not None:
                    continue
                et = str(el.get("epub:type", ""))
                if "footnote" in et or el.find_parent(attrs={"epub:type": re.compile("footnote")}) is not None:
                    continue
                txt = " ".join(el.stripped_strings)
                if txt:
                    blocks.append(txt)
            all_text_parts.append(" ".join(body.stripped_strings))

    return {
        "blocks": blocks,
        "tables": tables,
        "table_text": "\n".join(table_texts),
        "body_text": "\n".join(blocks),
        "all_text": "\n".join(all_text_parts),
        "footnotes": footnotes,
        "noteref_count": noteref_count,
        "fig_count": fig_count,
    }


def run_epubcheck(epub_path: Path) -> dict[str, Any]:
    if not EPUBCHECK_JAR.exists():
        return {"available": False, "fatal": -1, "error": -1, "warning": -1, "ids": []}
    with tempfile.NamedTemporaryFile(suffix=".json", delete=False) as tf:
        jp = Path(tf.name)
    try:
        proc = subprocess.run(
            ["java", "-jar", str(EPUBCHECK_JAR), "--json", str(jp), str(epub_path)],
            capture_output=True, text=True, timeout=60,
        )
        data = json.loads(jp.read_text(encoding="utf-8")) if jp.exists() and jp.stat().st_size > 0 else {}
        ch = data.get("checker", {})
        msgs = data.get("messages", [])
        ids = sorted({m.get("ID", "") for m in msgs if m.get("severity") in ("ERROR", "FATAL")})
        return {
            "available": True,
            "fatal": int(ch.get("nFatal", 0)),
            "error": int(ch.get("nError", 0)),
            "warning": int(ch.get("nWarning", 0)),
            "ids": ids,
            "pass": int(ch.get("nFatal", 0)) == 0 and int(ch.get("nError", 0)) == 0,
        }
    except Exception as exc:
        return {"available": True, "fatal": -1, "error": -1, "warning": -1, "ids": [str(exc)], "pass": False}
    finally:
        jp.unlink(missing_ok=True)


def evaluate_mode(mode: str) -> dict[str, Any]:
    mode_dir = RAW_ROOT / mode
    if not mode_dir.exists():
        return {"mode": mode, "docs": []}
    dev_dir = DATA_ROOT / "dev"
    epubs = sorted(mode_dir.glob("*.epub"))
    rows = []
    for ep in epubs:
        did = ep.stem
        gt_path = dev_dir / f"{did}.ground_truth.json"
        if not gt_path.exists():
            continue
        gt = json.loads(gt_path.read_text(encoding="utf-8"))
        lang = gt["lang"]
        pred = extract_epub_content(ep)

        # Tables: Hungarian-matched TEDS, TEDS-S, Cell-Matrix F1, Span F1
        gt_tbls = gt.get("tables", [])
        pr_tbls = pred["tables"]
        if gt_tbls and pr_tbls:
            w = [[teds_py(g["html"], pt, lang, True) for pt in pr_tbls] for g in gt_tbls]
            pairs = hungarian_max(w)
            teds_sum = sum(w[gi][pi] for gi, pi in pairs)
            teds_f1 = 2.0 * teds_sum / (len(gt_tbls) + len(pr_tbls))
            teds_mean = teds_sum / max(len(pairs), 1)
            teds_s_mean = sum(teds_py(gt_tbls[gi]["html"], pr_tbls[pi], lang, False) for gi, pi in pairs) / max(len(pairs), 1)
            cf_list, sf_list = zip(*(cell_and_span_f1(gt_tbls[gi]["html"], pr_tbls[pi], lang) for gi, pi in pairs))
            cell_f1 = sum(cf_list) / max(len(cf_list), 1)
            span_f1 = sum(sf_list) / max(len(sf_list), 1)
        elif not gt_tbls and not pr_tbls:
            teds_f1 = teds_mean = teds_s_mean = cell_f1 = span_f1 = 1.0
        else:
            teds_f1 = teds_mean = teds_s_mean = cell_f1 = span_f1 = 0.0

        # CritTok F1: (a) body-only (like unspine-eval), (b) table-only, (c) inclusive (body+table)
        gt_body_text = "\n".join(b["text"] for b in gt.get("blocks", []) if b["kind"] != "footnote")
        gt_table_text = "\n".join(
            " ".join(BeautifulSoup(t["html"], "html.parser").stripped_strings) for t in gt_tbls
        )
        gt_full_text = gt_body_text + "\n" + gt_table_text
        ct_all_toks = gt.get("critical_tokens", [])
        ct_tbl_toks = [t for t in ct_all_toks if canon_text(t, lang) in canon_text(gt_table_text, lang)]

        ct_incl, misses_incl = crit_tok_f1_inclusive(ct_all_toks, gt_full_text, pred["all_text"], lang)
        ct_body, misses_body = crit_tok_f1_inclusive(
            [t for t in ct_all_toks if canon_text(t, lang) in canon_text(gt_body_text, lang)],
            gt_body_text, pred["body_text"], lang
        )
        ct_tbl, misses_tbl = crit_tok_f1_inclusive(ct_tbl_toks, gt_table_text, pred["table_text"] or pred["all_text"], lang)

        # NES on body text
        nes = nes_sym(canon_text(gt_body_text, lang), canon_text(pred["body_text"], lang))

        # Reading order Kendall tau on matched GT blocks
        gt_blks = [canon_text(b["text"], lang) for b in gt.get("blocks", [])]
        pr_blks = [canon_text(t, lang) for t in pred["blocks"]]
        if gt_blks and pr_blks:
            bw = [[nes_sym(gb, pb) for pb in pr_blks] for gb in gt_blks]
            bpairs = [(gi, pi) for gi, pi in hungarian_max(bw) if bw[gi][pi] >= 0.50]
            bpairs.sort(key=lambda x: x[1])
            recall = len(bpairs) / len(gt_blks)
            ro_kt = recall * kendall_tau_norm([gi for gi, _ in bpairs])
        else:
            ro_kt = 0.0

        # Watermark & HF leak checks
        wm_leak = False
        hf_leak = False
        for ni in gt.get("noise_items", []):
            kind = ni.get("kind", "")
            txt = ni.get("text")
            rx = ni.get("regex")
            hit = False
            if txt and txt in pred["all_text"]:
                hit = True
            elif rx and re.search(rx, pred["all_text"]):
                hit = True
            if hit:
                if kind == "watermark":
                    wm_leak = True
                else:
                    hf_leak = True

        # Footnote check
        gt_fns = gt.get("footnotes", [])
        fn_hit = sum(1 for f in gt_fns if canon_text(f["text"], lang)[:18] in canon_text(pred["all_text"], lang))
        fn_rate = fn_hit / len(gt_fns) if gt_fns else None

        # EPUBCheck
        ec = run_epubcheck(ep)

        # Load report metadata
        rep_path = mode_dir / f"{did}.report.json"
        rep_meta = {}
        if rep_path.exists():
            try:
                rep = json.loads(rep_path.read_text(encoding="utf-8"))
                rep_meta = {
                    "api_usd": float(rep.get("cost_by_tier_usd", {}).get("total_usd", 0.0) or 0.0),
                    "pages_vlm": int(rep.get("telemetry", {}).get("pages_vlm", 0) or 0),
                    "pages_total": int(rep.get("telemetry", {}).get("pages_total", 0) or 0),
                    "tier0_alerts": len(rep.get("tier0_alerts", []) or []),
                }
            except Exception:
                pass

        # Detect sign flips: e.g. GT has -0.05% or (1,234) or △¥1,200 missing while unsigned exists
        sign_flips = []
        for t in ct_all_toks:
            if t.startswith(("(", "-", "△")):
                bare = t.strip("()△+-")
                if t not in pred["all_text"] and bare and bare in pred["all_text"]:
                    sign_flips.append(t)

        rows.append({
            "doc_id": did,
            "track": TRACK,
            "category": gt["category"],
            "lang": lang,
            "compound": gt.get("compound", False),
            "faults": gt.get("faults", []),
            "pages": gt["pages"],
            "gt_tables": len(gt_tbls),
            "pred_tables": len(pr_tbls),
            "teds_f1": round(teds_f1, 4),
            "teds_mean": round(teds_mean, 4),
            "teds_s": round(teds_s_mean, 4),
            "cell_f1": round(cell_f1, 4),
            "span_f1": round(span_f1, 4),
            "crit_tok_incl": round(ct_incl, 4),
            "crit_tok_body": round(ct_body, 4),
            "crit_tok_tbl": round(ct_tbl, 4),
            "misses_incl": misses_incl,
            "misses_tbl": misses_tbl,
            "sign_flips": sign_flips,
            "nes": round(nes, 4),
            "ro_kendall": round(ro_kt, 4),
            "wm_leak": wm_leak,
            "hf_leak": hf_leak,
            "fn_rate": fn_rate,
            "noterefs": pred["noteref_count"],
            "figs_gt": len(gt.get("figures", [])),
            "figs_pred": pred["fig_count"],
            "epubcheck": ec,
            "report": rep_meta,
        })
    return {"mode": mode, "docs": rows}


def _avg(vals: list[float]) -> float:
    return sum(vals) / len(vals) if vals else 0.0


def cmd_evaluate() -> None:
    summary: dict[str, Any] = {}
    for mode in ("offline", "live"):
        res = evaluate_mode(mode)
        summary[mode] = res
        docs = res["docs"]
        if not docs:
            continue
        ec_pass = sum(1 for d in docs if d["epubcheck"].get("pass"))
        print(f"\n=== {mode.upper()} ({len(docs)} docs) ===")
        print(
            f"OVERALL | TEDS_F1={_avg([d['teds_f1'] for d in docs]):.3f} "
            f"TEDS_mean={_avg([d['teds_mean'] for d in docs]):.3f} "
            f"TEDS-S={_avg([d['teds_s'] for d in docs]):.3f} "
            f"CellF1={_avg([d['cell_f1'] for d in docs]):.3f} "
            f"SpanF1={_avg([d['span_f1'] for d in docs]):.3f} "
            f"CritTok_Incl={_avg([d['crit_tok_incl'] for d in docs]):.3f} "
            f"CritTok_Tbl={_avg([d['crit_tok_tbl'] for d in docs]):.3f} "
            f"CritTok_Body={_avg([d['crit_tok_body'] for d in docs]):.3f} "
            f"NES={_avg([d['nes'] for d in docs]):.3f} "
            f"RO={_avg([d['ro_kendall'] for d in docs]):.3f} "
            f"EPUBCheck={ec_pass}/{len(docs)}"
        )
        cats = sorted({d["category"] for d in docs})
        print("\n| Category | N | Pred/GT Tbl | TEDS_F1 | TEDS-S | CellF1 | SpanF1 | CritTok_Incl | CritTok_Tbl | NES | RO | EC |")
        print("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
        for c in cats:
            sub = [d for d in docs if d["category"] == c]
            pt = sum(d["pred_tables"] for d in sub)
            gt_ = sum(d["gt_tables"] for d in sub)
            ecp = sum(1 for d in sub if d["epubcheck"].get("pass"))
            print(
                f"| {c} | {len(sub)} | {pt}/{gt_} | "
                f"{_avg([d['teds_f1'] for d in sub]):.3f} | "
                f"{_avg([d['teds_s'] for d in sub]):.3f} | "
                f"{_avg([d['cell_f1'] for d in sub]):.3f} | "
                f"{_avg([d['span_f1'] for d in sub]):.3f} | "
                f"{_avg([d['crit_tok_incl'] for d in sub]):.3f} | "
                f"{_avg([d['crit_tok_tbl'] for d in sub]):.3f} | "
                f"{_avg([d['nes'] for d in sub]):.3f} | "
                f"{_avg([d['ro_kendall'] for d in sub]):.3f} | "
                f"{ecp}/{len(sub)} |"
            )
    RAW_ROOT.mkdir(parents=True, exist_ok=True)
    out = RAW_ROOT / "eval_summary.json"
    out.write_text(json.dumps(summary, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"\nSaved evaluation JSON -> {out}")


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("cmd", choices=["generate", "run-offline", "run-live", "evaluate", "all"])
    args = parser.parse_args()
    if args.cmd in ("generate", "all"):
        cmd_generate()
    if args.cmd in ("run-offline", "all"):
        run_conversion("offline")
    if args.cmd in ("run-live", "all"):
        run_conversion("live", LIVE_DEV_IDS)
    if args.cmd in ("evaluate", "all"):
        cmd_evaluate()


if __name__ == "__main__":
    main()
