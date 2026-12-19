#!/usr/bin/env python3
"""Layer D-4 Controlled Parametric Generator: Academic Multi-Column, Math/LaTeX,
Code Blocks, Footnotes & Endnotes, and Compound Multi-Fault Overlaps.

Generates 60 original synthetic PDFs (40 dev / 20 test) with exact
`.ground_truth.json` files compatible with `unspine-eval` (`GroundTruthDoc`).
Every generated document and table is tagged `"track": "controlled_experiment"`.

Outputs:
  corpus/campaign/data/layer_d/d4_acad/
    manifest.json
    dev/<doc_id>.pdf
    dev/<doc_id>.ground_truth.json
    test/<doc_id>.pdf
    test/<doc_id>.ground_truth.json
"""

from __future__ import annotations

import glob
import html as html_lib
import json
import os
import shutil
import subprocess
import sys
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

from playwright.sync_api import sync_playwright

REPO_ROOT = Path(__file__).resolve().parents[2]
OUT_ROOT = REPO_ROOT / "corpus" / "campaign" / "data" / "layer_d" / "d4_acad"
DEV_DIR = OUT_ROOT / "dev"
TEST_DIR = OUT_ROOT / "test"
TRACK = "controlled_experiment"
SEED = 20261219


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


def esc(s: str) -> str:
    return html_lib.escape(s, quote=True)


# ─────────────────────────────────────────────────────────────────────────────
# Typography & Shared CSS
# ─────────────────────────────────────────────────────────────────────────────

FONT_MAP = {
    "en": '"STIX Two Text", "Georgia", "Times New Roman", serif',
    "ko": '"AppleMyungjo", "AppleSDGothicNeo", "STIX Two Text", serif',
    "ja": '"Hiragino Sans GB", "AppleMyungjo", "STIX Two Text", sans-serif',
    "zh-Hans": '"STHeiti Light", "Hiragino Sans GB", "STIX Two Text", sans-serif',
    "zh-Hant": '"STHeiti Light", "Hiragino Sans GB", "STIX Two Text", sans-serif',
    "mixed": '"STIX Two Text", "AppleSDGothicNeo", "Hiragino Sans GB", "STHeiti Light", sans-serif',
}

BASE_CSS = """
  * { box-sizing: border-box; }
  body {
    margin: 0;
    color: #111827;
    font-size: 9.4pt;
    line-height: 1.48;
  }
  math {
    font-family: "STIX Two Math", "STIXGeneral", math;
    font-size: 1.02em;
  }
  math[display="block"] {
    display: inline-block;
    margin: 0.2em auto;
    text-align: center;
  }
  .three-col-grid {
    display: grid;
    grid-template-columns: 1fr 1fr 1fr;
    gap: 11pt;
    align-items: start;
    font-size: 8.1pt;
    line-height: 1.4;
  }
  .three-col-grid > div {
    border-right: 0.4pt solid #e2e8f0;
    padding-right: 7pt;
  }
  .three-col-grid > div:last-child {
    border-right: none;
    padding-right: 0;
  }
  h1, h2, h3 {
    break-after: avoid;
    margin: 0.65em 0 0.28em;
    line-height: 1.24;
    color: #0f172a;
  }
  h1 { font-size: 14.5pt; margin-top: 0.1em; }
  h2 { font-size: 10.8pt; border-bottom: 0.8pt solid #cbd5e1; padding-bottom: 1.5pt; }
  h3 { font-size: 9.6pt; color: #1e293b; }
  p { margin: 0 0 0.48em; text-align: justify; hyphens: auto; }
  .abstract {
    background: #f8fafc;
    border-top: 1pt solid #334155;
    border-bottom: 1pt solid #334155;
    padding: 6pt 9pt;
    margin: 0.45em 0 0.7em;
    font-size: 8.6pt;
  }
  .meta-line {
    font-size: 8.3pt;
    color: #475569;
    margin-bottom: 0.55em;
  }
  .two-col-css {
    column-count: 2;
    column-gap: 16pt;
    column-rule: 0.4pt solid #e2e8f0;
  }
  .three-col-css {
    column-count: 3;
    column-gap: 11pt;
    column-rule: 0.4pt solid #e2e8f0;
    font-size: 8.1pt;
    line-height: 1.4;
  }
  .span-all { column-span: all; }
  .col-grid-2 {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 16pt;
    align-items: stretch;
  }
  .col-pane {
    display: flex;
    flex-direction: column;
    justify-content: space-between;
  }
  .sidebar-left {
    display: grid;
    grid-template-columns: 27% 1fr;
    gap: 14pt;
    align-items: start;
  }
  .sidebar-right {
    display: grid;
    grid-template-columns: 1fr 27%;
    gap: 14pt;
    align-items: start;
  }
  .margin-box {
    background: #eef2ff;
    border-left: 2.5pt solid #4f46e5;
    padding: 5pt 7pt;
    font-size: 7.7pt;
    line-height: 1.38;
    color: #1e1b4b;
    margin-bottom: 8pt;
    break-inside: avoid;
  }
  .margin-box .m-title {
    font-weight: 700;
    font-size: 7.6pt;
    margin-bottom: 2pt;
    color: #3730a3;
  }
  .callout {
    border-left: 3pt solid #0284c7;
    background: #f0f9ff;
    padding: 5.5pt 8pt;
    margin: 0.5em 0;
    font-size: 8.5pt;
    break-inside: avoid;
  }
  .callout.warning {
    border-left-color: #d97706;
    background: #fffbeb;
  }
  .callout.tip {
    border-left-color: #059669;
    background: #ecfdf5;
  }
  .callout-title {
    font-weight: 700;
    margin-bottom: 2pt;
    font-size: 8.5pt;
  }
  .eq-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8pt;
    margin: 0.45em 0;
    padding: 4pt 6pt;
    background: #fcfcfd;
    border: 0.5pt solid #e2e8f0;
    border-radius: 2pt;
    break-inside: avoid;
  }
  .eq-body {
    flex: 1;
    text-align: center;
    overflow: hidden;
  }
  .eq-num {
    font-size: 8.4pt;
    color: #334155;
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }
  .menclose-box {
    display: inline-block;
    border: 0.9pt solid #0f172a;
    padding: 1.5pt 4pt;
    margin: 0 2pt;
    background: #fefce8;
  }
  .menclose-strike {
    text-decoration: line-through;
    padding: 0 2pt;
  }
  table {
    border-collapse: collapse;
    width: 100%;
    margin: 0.55em 0;
    font-size: 7.9pt;
    line-height: 1.32;
  }
  thead { display: table-header-group; }
  tr { break-inside: avoid; }
  th, td {
    border: 0.6pt solid #94a3b8;
    padding: 3pt 4.5pt;
    text-align: left;
    vertical-align: top;
  }
  th { background: #f1f5f9; font-weight: 700; }
  caption, .tbl-cap {
    font-size: 8pt;
    color: #334155;
    font-weight: 600;
    margin-bottom: 2.5pt;
    text-align: left;
  }
  figure {
    margin: 0.55em 0;
    text-align: center;
    break-inside: avoid;
  }
  figure svg { max-width: 100%; height: auto; display: block; margin: 0 auto; }
  figcaption {
    font-size: 7.9pt;
    color: #334155;
    margin-top: 3pt;
    text-align: center;
  }
  .subfig-row {
    display: grid;
    gap: 8pt;
    align-items: end;
  }
  .subfig-row.cols-2 { grid-template-columns: 1fr 1fr; }
  .subfig-row.cols-3 { grid-template-columns: 1fr 1fr 1fr; }
  .subfig-label {
    font-size: 7.6pt;
    color: #475569;
    margin-top: 2pt;
  }
  .code-wrap {
    margin: 0.5em 0;
    border: 0.7pt solid #cbd5e1;
    border-radius: 3pt;
    background: #f8fafc;
    break-inside: avoid;
    overflow: hidden;
  }
  .code-header {
    background: #e2e8f0;
    color: #1e293b;
    font-family: "Menlo", monospace;
    font-size: 7.2pt;
    padding: 2pt 6pt;
    border-bottom: 0.5pt solid #cbd5e1;
  }
  .code-grid {
    display: grid;
    grid-template-columns: 20pt 1fr;
    font-family: "Menlo", "Courier New", monospace;
    font-size: 7.2pt;
    line-height: 1.42;
  }
  .code-gutter {
    background: #f1f5f9;
    border-right: 0.5pt solid #cbd5e1;
    color: #64748b;
    text-align: right;
    padding: 4pt 3pt 4pt 2pt;
    white-space: pre;
    user-select: none;
  }
  pre.code-plain, pre.code-body {
    margin: 0;
    padding: 4pt 6pt;
    font-family: "Menlo", "Courier New", monospace;
    font-size: 7.2pt;
    line-height: 1.42;
    white-space: pre;
    background: #f8fafc;
    overflow: hidden;
  }
  pre.code-plain {
    border: 0.7pt solid #cbd5e1;
    border-radius: 3pt;
    margin: 0.5em 0;
    break-inside: avoid;
  }
  code.inline {
    font-family: "Menlo", "Courier New", monospace;
    font-size: 0.88em;
    background: #f1f5f9;
    padding: 0 2pt;
    border-radius: 2pt;
  }
  .kw { color: #1d4ed8; font-weight: 600; }
  .str { color: #047857; }
  .cm { color: #64748b; font-style: italic; }
  sup.fnref { font-size: 0.68em; vertical-align: super; line-height: 0; color: #1e40af; }
  .footnotes {
    border-top: 0.6pt solid #64748b;
    margin-top: 8pt;
    padding-top: 3.5pt;
    font-size: 7.3pt;
    line-height: 1.35;
    color: #334155;
  }
  .footnotes p { margin: 0 0 2pt; text-align: left; }
  .bib-list p {
    padding-left: 16pt;
    text-indent: -16pt;
    font-size: 7.9pt;
    line-height: 1.38;
    margin-bottom: 3pt;
    text-align: left;
  }
  ol.num-list, ul.bul-list {
    margin: 0.35em 0 0.5em 1.2em;
    padding: 0;
  }
  ol.num-list li, ul.bul-list li {
    margin-bottom: 2.5pt;
    font-size: 8.8pt;
  }
  .page-break { break-before: page; page-break-before: always; }
"""


# ─────────────────────────────────────────────────────────────────────────────
# SVG Vector Diagrams & Sub-figures
# ─────────────────────────────────────────────────────────────────────────────

def svg_bar_chart(title: str, labels: list[str], vals: list[float], color: str = "#2563eb", w: int = 380, h: int = 135) -> str:
    pl, pb, pt, pr = 36, 26, 22, 12
    cw, ch = w - pl - pr, h - pb - pt
    vmax = max(vals) * 1.18 if vals else 1.0
    step = cw / max(len(labels), 1)
    bw = step * 0.56
    parts = [
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">',
        f'<rect width="{w}" height="{h}" fill="#f8fafc" stroke="#cbd5e1" rx="3"/>',
        f'<text x="{w/2:.1f}" y="14" text-anchor="middle" font-size="8.6" font-weight="700" fill="#0f172a">{esc(title)}</text>',
        f'<line x1="{pl}" y1="{pt}" x2="{pl}" y2="{pt+ch}" stroke="#64748b" stroke-width="0.8"/>',
        f'<line x1="{pl}" y1="{pt+ch}" x2="{w-pr}" y2="{pt+ch}" stroke="#64748b" stroke-width="0.8"/>',
    ]
    for i, (lb, v) in enumerate(zip(labels, vals)):
        bh = (v / vmax) * ch
        x = pl + i * step + (step - bw) / 2
        y = pt + ch - bh
        parts.append(f'<rect x="{x:.1f}" y="{y:.1f}" width="{bw:.1f}" height="{bh:.1f}" fill="{color}" rx="1.5"/>')
        parts.append(f'<text x="{x+bw/2:.1f}" y="{y-3:.1f}" text-anchor="middle" font-size="7.2" fill="#0f172a">{v:g}</text>')
        parts.append(f'<text x="{x+bw/2:.1f}" y="{h-10:.1f}" text-anchor="middle" font-size="7.2" fill="#334155">{esc(lb)}</text>')
    parts.append("</svg>")
    return "".join(parts)


def svg_line_plot(title: str, xs: list[str], ys: list[float], ys2: list[float] | None = None,
                  c1: str = "#0284c7", c2: str = "#dc2626", w: int = 380, h: int = 135) -> str:
    pl, pb, pt, pr = 36, 26, 22, 14
    cw, ch = w - pl - pr, h - pb - pt
    all_y = list(ys) + (list(ys2) if ys2 else [])
    ymin, ymax = min(all_y) * 0.88, max(all_y) * 1.1
    span = max(ymax - ymin, 1e-6)
    parts = [
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">',
        f'<rect width="{w}" height="{h}" fill="#f8fafc" stroke="#cbd5e1" rx="3"/>',
        f'<text x="{w/2:.1f}" y="14" text-anchor="middle" font-size="8.6" font-weight="700" fill="#0f172a">{esc(title)}</text>',
        f'<line x1="{pl}" y1="{pt}" x2="{pl}" y2="{pt+ch}" stroke="#64748b" stroke-width="0.8"/>',
        f'<line x1="{pl}" y1="{pt+ch}" x2="{w-pr}" y2="{pt+ch}" stroke="#64748b" stroke-width="0.8"/>',
    ]
    for series, col, dash in [(ys, c1, ""), (ys2, c2, ' stroke-dasharray="4 2"')]:
        if not series:
            continue
        pts = []
        for i, v in enumerate(series):
            x = pl + (i / max(len(series) - 1, 1)) * cw
            y = pt + ch - ((v - ymin) / span) * ch
            pts.append(f"{x:.1f},{y:.1f}")
            parts.append(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="2.6" fill="{col}"/>')
        parts.append(f'<polyline points="{" ".join(pts)}" fill="none" stroke="{col}" stroke-width="1.6"{dash}/>')
    for i, xl in enumerate(xs):
        x = pl + (i / max(len(xs) - 1, 1)) * cw
        parts.append(f'<text x="{x:.1f}" y="{h-10:.1f}" text-anchor="middle" font-size="7.1" fill="#334155">{esc(xl)}</text>')
    parts.append("</svg>")
    return "".join(parts)


def svg_arch_diagram(title: str, stages: list[str], w: int = 480, h: int = 100) -> str:
    n = len(stages)
    gap = 18
    bw = (w - 32 - gap * (n - 1)) / max(n, 1)
    by, bh = 32, 42
    parts = [
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">',
        f'<rect width="{w}" height="{h}" fill="#f8fafc" stroke="#cbd5e1" rx="3"/>',
        f'<text x="{w/2:.1f}" y="16" text-anchor="middle" font-size="8.6" font-weight="700" fill="#0f172a">{esc(title)}</text>',
    ]
    fills = ["#dbeafe", "#dcfce7", "#fef3c7", "#ede9fe", "#fee2e2"]
    for i, st in enumerate(stages):
        x = 16 + i * (bw + gap)
        parts.append(f'<rect x="{x:.1f}" y="{by}" width="{bw:.1f}" height="{bh}" fill="{fills[i % len(fills)]}" stroke="#334155" stroke-width="0.9" rx="4"/>')
        parts.append(f'<text x="{x+bw/2:.1f}" y="{by+bh/2+3:.1f}" text-anchor="middle" font-size="7.8" font-weight="600" fill="#0f172a">{esc(st)}</text>')
        if i < n - 1:
            ax1 = x + bw + 2
            ax2 = x + bw + gap - 2
            ay = by + bh / 2
            parts.append(f'<line x1="{ax1:.1f}" y1="{ay:.1f}" x2="{ax2-4:.1f}" y2="{ay:.1f}" stroke="#334155" stroke-width="1.2"/>')
            parts.append(f'<polygon points="{ax2:.1f},{ay:.1f} {ax2-5:.1f},{ay-3:.1f} {ax2-5:.1f},{ay+3:.1f}" fill="#334155"/>')
    parts.append(f'<text x="{w/2:.1f}" y="{h-8}" text-anchor="middle" font-size="6.8" fill="#64748b">Deterministic pipeline stage flow (synthetic)</text>')
    parts.append("</svg>")
    return "".join(parts)


def svg_scatter_plot(title: str, pts: list[tuple[float, float, str]], w: int = 240, h: int = 125) -> str:
    pl, pb, pt, pr = 28, 22, 20, 10
    cw, ch = w - pl - pr, h - pb - pt
    parts = [
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">',
        f'<rect width="{w}" height="{h}" fill="#f8fafc" stroke="#cbd5e1" rx="3"/>',
        f'<text x="{w/2:.1f}" y="13" text-anchor="middle" font-size="8" font-weight="700" fill="#0f172a">{esc(title)}</text>',
        f'<line x1="{pl}" y1="{pt}" x2="{pl}" y2="{pt+ch}" stroke="#64748b" stroke-width="0.8"/>',
        f'<line x1="{pl}" y1="{pt+ch}" x2="{w-pr}" y2="{pt+ch}" stroke="#64748b" stroke-width="0.8"/>',
    ]
    for xv, yv, col in pts:
        x = pl + xv * cw
        y = pt + ch - yv * ch
        parts.append(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="3.2" fill="{col}" fill-opacity="0.82"/>')
    parts.append(f'<text x="{pl+cw/2:.1f}" y="{h-6}" text-anchor="middle" font-size="6.8" fill="#475569">Latency (norm.)</text>')
    parts.append("</svg>")
    return "".join(parts)


# ─────────────────────────────────────────────────────────────────────────────
# MathML Library (Real MathML + Kindle-unsafe <menclose> variants)
# ─────────────────────────────────────────────────────────────────────────────

MATH_LIBRARY: dict[str, dict[str, Any]] = {
    "inline_alpha_beta": {
        "mathml": '<math><msub><mi>α</mi><mi>i</mi></msub><mo>+</mo><msup><mi>β</mi><mn>2</mn></msup><mo>=</mo><msqrt><mi>x</mi></msqrt></math>',
        "text": "αᵢ + β² = √x",
        "latex": r"\alpha_i + \beta^2 = \sqrt{x}",
        "tags": ["msub", "msup", "msqrt"],
        "kindle_unsafe": [],
    },
    "eq_mean_sum": {
        "mathml": (
            '<math display="block"><mover><mi>μ</mi><mo>^</mo></mover><mo>=</mo>'
            '<mfrac><mn>1</mn><mi>N</mi></mfrac>'
            '<munderover><mo>∑</mo><mrow><mi>i</mi><mo>=</mo><mn>1</mn></mrow><mi>N</mi></munderover>'
            '<msub><mi>w</mi><mi>i</mi></msub><msub><mi>x</mi><mi>i</mi></msub></math>'
        ),
        "text": "μ̂ = (1/N) ∑_{i=1}^{N} w_i x_i",
        "latex": r"\hat{\mu} = \frac{1}{N} \sum_{i=1}^{N} w_i x_i",
        "tags": ["mover", "mfrac", "munderover", "msub"],
        "kindle_unsafe": [],
    },
    "eq_integral": {
        "mathml": (
            '<math display="block"><mi>J</mi><mo>(</mo><mi>θ</mi><mo>)</mo><mo>=</mo>'
            '<msubsup><mo>∫</mo><mn>0</mn><mi>∞</mi></msubsup>'
            '<msup><mi>e</mi><mrow><mo>−</mo><mi>λ</mi><mi>t</mi></mrow></msup>'
            '<mi>f</mi><mo>(</mo><mi>t</mi><mo>;</mo><mi>θ</mi><mo>)</mo><mspace width="0.2em"/><mi>d</mi><mi>t</mi></math>'
        ),
        "text": "J(θ) = ∫_{0}^{∞} e^{-λt} f(t; θ) dt",
        "latex": r"J(\theta) = \int_0^\infty e^{-\lambda t} f(t;\theta)\,dt",
        "tags": ["msubsup", "msup"],
        "kindle_unsafe": [],
    },
    "eq_matrix": {
        "mathml": (
            '<math display="block"><mi>A</mi><mo>=</mo><mo>[</mo>'
            '<mtable>'
            '<mtr><mtd><msub><mi>a</mi><mn>11</mn></msub></mtd><mtd><mo>−</mo><msub><mi>λ</mi><mn>1</mn></msub></mtd><mtd><mn>0</mn></mtd></mtr>'
            '<mtr><mtd><msub><mi>a</mi><mn>21</mn></msub></mtd><mtd><msub><mi>a</mi><mn>22</mn></msub></mtd><mtd><msub><mi>β</mi><mn>2</mn></msub></mtd></mtr>'
            '<mtr><mtd><mn>0</mn></mtd><mtd><msub><mi>γ</mi><mn>3</mn></msub></mtd><mtd><mn>1</mn></mtd></mtr>'
            '</mtable><mo>]</mo></math>'
        ),
        "text": "A = [[a_11, -λ_1, 0], [a_21, a_22, β_2], [0, γ_3, 1]]",
        "latex": r"A = \begin{bmatrix} a_{11} & -\lambda_1 & 0 \\ a_{21} & a_{22} & \beta_2 \\ 0 & \gamma_3 & 1 \end{bmatrix}",
        "tags": ["mtable", "mtr", "mtd", "msub"],
        "kindle_unsafe": [],
    },
    "eq_menclose_box": {
        "mathml": (
            '<math display="block"><mi>L</mi><mo>(</mo><mi>θ</mi><mo>)</mo><mo>=</mo>'
            '<menclose notation="box"><mfrac><mrow><mi>Δ</mi><mi>E</mi></mrow><mrow><mi>σ</mi><msqrt><mi>n</mi></msqrt></mrow></mfrac></menclose>'
            '<mo>≥</mo><msub><mi>τ</mi><mn>0</mn></msub></math>'
        ),
        "html_visual": (
            '<math><mi>L</mi><mo>(</mo><mi>θ</mi><mo>)</mo><mo>=</mo></math>'
            '<span class="menclose-box"><math><mfrac><mrow><mi>Δ</mi><mi>E</mi></mrow><mrow><mi>σ</mi><msqrt><mi>n</mi></msqrt></mrow></mfrac></math></span>'
            '<math><mo>≥</mo><msub><mi>τ</mi><mn>0</mn></msub></math>'
        ),
        "text": "L(θ) = [ΔE / (σ√n)] ≥ τ_0",
        "latex": r"L(\theta) = \boxed{\frac{\Delta E}{\sigma \sqrt{n}}} \ge \tau_0",
        "tags": ["mfrac", "msqrt", "menclose", "msub"],
        "kindle_unsafe": ["menclose"],
    },
    "eq_menclose_strike": {
        "mathml": (
            '<math display="block"><mfrac><mrow><menclose notation="updiagonalstrike"><mi>k</mi></menclose><mo>·</mo><mo>(</mo><mi>n</mi><mo>+</mo><mn>1</mn><mo>)</mo></mrow>'
            '<mrow><menclose notation="updiagonalstrike"><mi>k</mi></menclose><mo>·</mo><msup><mn>2</mn><mi>r</mi></msup></mrow></mfrac>'
            '<mo>=</mo><mfrac><mrow><mi>n</mi><mo>+</mo><mn>1</mn></mrow><msup><mn>2</mn><mi>r</mi></msup></mfrac></math>'
        ),
        "html_visual": (
            '<math><mfrac><mrow><mi>n</mi><mo>+</mo><mn>1</mn></mrow><msup><mn>2</mn><mi>r</mi></msup></mfrac></math>'
            ' <span style="font-size:8pt;color:#475569;">(cancelled <span class="menclose-strike">k</span>)</span>'
        ),
        "text": "(k·(n+1)) / (k·2^r) = (n+1) / 2^r",
        "latex": r"\frac{\cancel{k}(n+1)}{\cancel{k} 2^r} = \frac{n+1}{2^r}",
        "tags": ["mfrac", "msup", "menclose"],
        "kindle_unsafe": ["menclose"],
    },
    "eq_softmax": {
        "mathml": (
            '<math display="block"><mi>P</mi><mo>(</mo><msub><mi>y</mi><mi>k</mi></msub><mo>|</mo><mi>x</mi><mo>)</mo><mo>=</mo>'
            '<mfrac><msup><mi>e</mi><msub><mi>z</mi><mi>k</mi></msub></msup>'
            '<mrow><msubsup><mo>∑</mo><mrow><mi>j</mi><mo>=</mo><mn>1</mn></mrow><mi>K</mi></msubsup><msup><mi>e</mi><msub><mi>z</mi><mi>j</mi></msub></msup></mrow></mfrac></math>'
        ),
        "text": "P(y_k|x) = exp(z_k) / ∑_{j=1}^{K} exp(z_j)",
        "latex": r"P(y_k \mid x) = \frac{e^{z_k}}{\sum_{j=1}^{K} e^{z_j}}",
        "tags": ["mfrac", "msubsup", "msup", "msub"],
        "kindle_unsafe": [],
    },
    "eq_kl_div": {
        "mathml": (
            '<math display="block"><msub><mi>D</mi><mi>KL</mi></msub><mo>(</mo><mi>P</mi><mo>‖</mo><mi>Q</mi><mo>)</mo><mo>=</mo>'
            '<munder><mo>∑</mo><mi>x</mi></munder><mi>P</mi><mo>(</mo><mi>x</mi><mo>)</mo>'
            '<mi>log</mi><mfrac><mrow><mi>P</mi><mo>(</mo><mi>x</mi><mo>)</mo></mrow><mrow><mi>Q</mi><mo>(</mo><mi>x</mi><mo>)</mo></mrow></mfrac></math>'
        ),
        "text": "D_KL(P || Q) = ∑_x P(x) log(P(x) / Q(x))",
        "latex": r"D_{\mathrm{KL}}(P \parallel Q) = \sum_x P(x) \log \frac{P(x)}{Q(x)}",
        "tags": ["msub", "munder", "mfrac"],
        "kindle_unsafe": [],
    },
    "eq_piecewise": {
        "mathml": (
            '<math display="block"><mi>h</mi><mo>(</mo><mi>u</mi><mo>)</mo><mo>=</mo><mo>{</mo>'
            '<mtable><mtr><mtd><msup><mi>u</mi><mn>2</mn></msup></mtd><mtd><mtext>if </mtext><mi>u</mi><mo>&gt;</mo><mn>0</mn></mtd></mtr>'
            '<mtr><mtd><mi>α</mi><mi>u</mi></mtd><mtd><mtext>if </mtext><mi>u</mi><mo>≤</mo><mn>0</mn></mtd></mtr></mtable></math>'
        ),
        "text": "h(u) = { u² if u > 0; αu if u ≤ 0 }",
        "latex": r"h(u) = \begin{cases} u^2 & u > 0 \\ \alpha u & u \le 0 \end{cases}",
        "tags": ["mtable", "mtr", "mtd", "msup"],
        "kindle_unsafe": [],
    },
    "eq_quad": {
        "mathml": (
            '<math display="block"><mi>x</mi><mo>=</mo>'
            '<mfrac><mrow><mo>−</mo><mi>b</mi><mo>±</mo><msqrt><msup><mi>b</mi><mn>2</mn></msup><mo>−</mo><mn>4</mn><mi>a</mi><mi>c</mi></msqrt></mrow>'
            '<mrow><mn>2</mn><mi>a</mi></mrow></mfrac></math>'
        ),
        "text": "x = (-b ± √(b² - 4ac)) / (2a)",
        "latex": r"x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}",
        "tags": ["mfrac", "msqrt", "msup"],
        "kindle_unsafe": [],
    },
    "eq_norm_ineq": {
        "mathml": (
            '<math display="block"><msub><mrow><mo>‖</mo><mi>W</mi><mi>x</mi><mo>‖</mo></mrow><mn>2</mn></msub>'
            '<mo>≤</mo><mroot><mrow><mn>1</mn><mo>+</mo><msup><mi>ε</mi><mn>2</mn></msup></mrow><mn>3</mn></mroot>'
            '<msub><mrow><mo>‖</mo><mi>x</mi><mo>‖</mo></mrow><mn>2</mn></msub></math>'
        ),
        "text": "||Wx||_2 ≤ ∛(1 + ε²) ||x||_2",
        "latex": r"\|Wx\|_2 \le \sqrt[3]{1+\varepsilon^2}\,\|x\|_2",
        "tags": ["msub", "mroot", "msup"],
        "kindle_unsafe": [],
    },
}


def render_eq_html(key: str, num_label: str, use_visual_menclose: bool = True) -> str:
    item = MATH_LIBRARY[key]
    inner = item.get("html_visual", item["mathml"]) if use_visual_menclose else item["mathml"]
    # Chromium stretches bare <math display="block"> children when styled as block;
    # keep display="block" replaced with inline <math displaystyle="true"> for crisp LaTeX-like layout.
    inner = inner.replace('<math display="block">', '<math displaystyle="true">')
    return (
        f'<div class="eq-row">'
        f'<div class="eq-body">{inner}</div>'
        f'<div class="eq-num">{esc(num_label)}</div>'
        f'</div>'
    )


# ─────────────────────────────────────────────────────────────────────────────
# Code Snippet Library (indentation + angle brackets + comments + SQL/JSON/HTML)
# ─────────────────────────────────────────────────────────────────────────────

CODE_SNIPPETS: dict[str, dict[str, Any]] = {
    "python_nested": {
        "lang": "python",
        "title": "Listing 1 — Indentation-sensitive Python scheduler",
        "code": (
            "@dataclass\n"
            "class RetryPolicy:\n"
            "    max_attempts: int = 3\n"
            "    backoff_sec: float = 0.25\n"
            "\n"
            "def run_batch(items: list[dict[str, float]], limit: int = 4) -> list[str]:\n"
            "    accepted: list[str] = []\n"
            "    for idx, row in enumerate(items):\n"
            "        if row['score'] >= 0.85 and idx < limit:\n"
            "            if 'tag' in row:\n"
            "                accepted.append(f\"{idx}:{row['tag']}\")\n"
            "        else:\n"
            "            continue\n"
            "    return accepted"
        ),
        "must_present": ["def run_batch", "if row['score'] >= 0.85 and idx < limit:", "accepted.append"],
    },
    "rust_generics": {
        "lang": "rust",
        "title": "Listing 2 — Rust generics, lifetimes & angle brackets",
        "code": (
            "pub fn filter_valid<'a, T: Ord>(xs: &'a [Option<T>], lo: &T, hi: &T) -> Vec<Option<&'a T>> {\n"
            "    let mut out: Vec<Option<&'a T>> = Vec::new();\n"
            "    for item in xs.iter() {\n"
            "        match item {\n"
            "            Some(v) if v > lo && v < hi => {\n"
            "                out.push(Some(v));\n"
            "            }\n"
            "            _ => out.push(None),\n"
            "        }\n"
            "    }\n"
            "    out\n"
            "}"
        ),
        "must_present": ["Vec<Option<&'a T>>", "if v > lo && v < hi"],
    },
    "html_script_comment": {
        "lang": "html",
        "title": "Listing 3 — HTML/XML escaping & comment hazard",
        "code": (
            "<!-- safety comment: do not strip or parse -->\n"
            "<section data-mode=\"strict\">\n"
            "  <p>Check: a &lt; b &amp;&amp; c &gt; d</p>\n"
            "  <script type=\"text/javascript\">\n"
            "    if (a < b && c > d) {\n"
            "      const msg = \"<span>ok</span>\";\n"
            "      console.log(msg);\n"
            "    }\n"
            "  </script>\n"
            "</section>"
        ),
        "must_present": ["<!-- safety comment: do not strip or parse -->", "<script type=\"text/javascript\">", "if (a < b && c > d)"],
    },
    "sql_window": {
        "lang": "sql",
        "title": "Listing 4 — SQL CTE, inequality operators & comment",
        "code": (
            "-- Exclude null or degenerate rows\n"
            "WITH ranked AS (\n"
            "    SELECT doc_id, score, p_value,\n"
            "           ROW_NUMBER() OVER (PARTITION BY lang ORDER BY score DESC) AS rn\n"
            "    FROM eval_runs\n"
            "    WHERE p_value < 0.001 AND status <> 'aborted'\n"
            ")\n"
            "SELECT doc_id, score\n"
            "FROM ranked\n"
            "WHERE rn <= 5 AND score >= 0.80;"
        ),
        "must_present": ["WHERE p_value < 0.001 AND status <> 'aborted'", "WHERE rn <= 5 AND score >= 0.80;"],
    },
    "json_escaped": {
        "lang": "json",
        "title": "Listing 5 — Nested JSON with escapes & CJK strings",
        "code": (
            "{\n"
            "  \"track\": \"controlled_experiment\",\n"
            "  \"filter\": \"x < 10 && y > 0\",\n"
            "  \"note\": \"한글 & 日本語 & 中文\",\n"
            "  \"nested\": {\n"
            "    \"items\": [\"<tag>\", \"a\\\"b\", \"p < 0.001\"],\n"
            "    \"enabled\": true\n"
            "  }\n"
            "}"
        ),
        "must_present": ["\"filter\": \"x < 10 && y > 0\"", "\"items\": [\"<tag>\""],
    },
    "rust_turbofish": {
        "lang": "rust",
        "title": "Listing 6 — Rust turbofish & nested Result/Option",
        "code": (
            "use std::collections::HashMap;\n"
            "\n"
            "fn index_rows(raw: &[(&str, &str)]) -> Result<HashMap<String, Vec<Option<i32>>>, String> {\n"
            "    let mut map = HashMap::<String, Vec<Option<i32>>>::new();\n"
            "    for (k, v) in raw {\n"
            "        let parsed = if *v == \"-\" { None } else { Some(v.parse::<i32>().map_err(|e| e.to_string())?) };\n"
            "        map.entry((*k).to_string()).or_default().push(parsed);\n"
            "    }\n"
            "    Ok(map)\n"
            "}"
        ),
        "must_present": ["Result<HashMap<String, Vec<Option<i32>>>, String>", "::<String, Vec<Option<i32>>>::new()"],
    },
    "python_dict_comp": {
        "lang": "python",
        "title": "Listing 7 — Python nested comprehension & typing",
        "code": (
            "from typing import Optional\n"
            "\n"
            "def normalize(matrix: list[list[Optional[float]]]) -> dict[int, list[float]]:\n"
            "    return {\n"
            "        r_idx: [\n"
            "            0.0 if val is None else round(val, 4)\n"
            "            for val in row\n"
            "            if val is None or val >= 0.0\n"
            "        ]\n"
            "        for r_idx, row in enumerate(matrix)\n"
            "    }"
        ),
        "must_present": ["dict[int, list[float]]", "0.0 if val is None else round(val, 4)"],
    },
}


def render_code_html(key: str, with_gutter: bool = False, title_override: str | None = None) -> str:
    snip = CODE_SNIPPETS[key]
    raw = snip["code"]
    lines = raw.split("\n")
    title = title_override or snip["title"]
    body = esc(raw)
    if with_gutter:
        gutter = "\n".join(str(i + 1) for i in range(len(lines)))
        return (
            f'<div class="code-wrap">'
            f'<div class="code-header">{esc(title)}</div>'
            f'<div class="code-grid">'
            f'<div class="code-gutter">{gutter}</div>'
            f'<pre class="code-body"><code>{body}</code></pre>'
            f'</div></div>'
        )
    return (
        f'<div class="code-wrap">'
        f'<div class="code-header">{esc(title)}</div>'
        f'<pre class="code-body"><code>{body}</code></pre>'
        f'</div>'
    )


# ─────────────────────────────────────────────────────────────────────────────
# Table Library (every table tagged `"track": "controlled_experiment"`)
# ─────────────────────────────────────────────────────────────────────────────

def make_table(tid: str, caption: str, headers: list[list[tuple[str, int, int]]],
               rows: list[list[tuple[str, int, int]]], cross_page: bool = False) -> tuple[str, dict[str, Any]]:
    parts = [f'<table><caption>{esc(caption)}</caption>']
    if headers:
        parts.append("<thead>")
        for r in headers:
            parts.append("<tr>")
            for txt, cs, rs in r:
                attrs = ""
                if cs > 1:
                    attrs += f' colspan="{cs}"'
                if rs > 1:
                    attrs += f' rowspan="{rs}"'
                parts.append(f"<th{attrs}>{esc(txt)}</th>")
            parts.append("</tr>")
        parts.append("</thead>")
    parts.append("<tbody>")
    for r in rows:
        parts.append("<tr>")
        for txt, cs, rs in r:
            attrs = ""
            if cs > 1:
                attrs += f' colspan="{cs}"'
            if rs > 1:
                attrs += f' rowspan="{rs}"'
            parts.append(f"<td{attrs}>{esc(txt)}</td>")
        parts.append("</tr>")
    parts.append("</tbody></table>")
    html = "".join(parts)
    gt_tbl = {
        "id": tid,
        "track": TRACK,
        "html": html,
        "cross_page": cross_page,
    }
    return html, gt_tbl


# ─────────────────────────────────────────────────────────────────────────────
# Document Builder Helper
# ─────────────────────────────────────────────────────────────────────────────

@dataclass
class DocBuilder:
    doc_id: str
    split: str
    lang: str
    category: str
    substyle: str
    faults: list[str]
    header_text: str
    footer_text: str
    profile_focus: str = "universal"
    blocks: list[dict[str, Any]] = field(default_factory=list)
    reading_order: list[str] = field(default_factory=list)
    critical_tokens: list[str] = field(default_factory=list)
    tables: list[dict[str, Any]] = field(default_factory=list)
    figures: list[dict[str, Any]] = field(default_factory=list)
    footnotes: list[dict[str, Any]] = field(default_factory=list)
    ruby_pairs: list[dict[str, str]] = field(default_factory=list)
    assertions: list[dict[str, Any]] = field(default_factory=list)
    has_menclose: bool = False
    has_code_angle_brackets: bool = False
    has_gutter_line_numbers: bool = False
    footnote_mode: str = "none"
    _seq: int = 0

    def next_id(self, prefix: str = "b") -> str:
        self._seq += 1
        return f"{prefix}{self._seq}"

    def add_block(self, kind: str, text: str, page: int, col: int = 0,
                  level: int | None = None, bid: str | None = None,
                  extra: dict[str, Any] | None = None, track_order: bool = True) -> str:
        real_id = bid or self.next_id()
        blk: dict[str, Any] = {
            "id": real_id,
            "kind": kind,
            "text": text,
            "page": page,
            "col": col,
        }
        if level is not None:
            blk["level"] = level
        if extra:
            blk.update(extra)
        self.blocks.append(blk)
        if track_order and kind != "footnote":
            self.reading_order.append(real_id)
        return real_id

    def add_footnote(self, fid: str, text: str) -> None:
        self.footnotes.append({"id": fid, "text": text})

    def add_figure(self, fid: str, caption: str, anchor_block: str | None = None,
                   page: int = 1, col: int = 0, source_kind: str = "vector") -> None:
        self.figures.append({
            "id": fid,
            "source_kind": source_kind,
            "caption": caption,
            "anchor_block": anchor_block,
        })
        self.add_block("caption", caption, page=page, col=col, bid=f"{fid}_cap")

    def add_table(self, tid: str, caption: str, headers: list[list[tuple[str, int, int]]],
                  rows: list[list[tuple[str, int, int]]], cross_page: bool = False) -> str:
        t_html, gt_tbl = make_table(tid, caption, headers, rows, cross_page=cross_page)
        self.tables.append(gt_tbl)
        return t_html

    def add_assertion(self, kind: str, **kwargs: Any) -> None:
        a = {"kind": kind}
        a.update(kwargs)
        self.assertions.append(a)

    def wrap_html(self, body_html: str) -> str:
        ff = FONT_MAP.get(self.lang, FONT_MAP["en"])
        return (
            f'<!doctype html><html lang="{esc(self.lang)}"><head><meta charset="utf-8">'
            f'<style>{BASE_CSS} body {{ font-family: {ff}; }}</style>'
            f'</head><body>{body_html}</body></html>'
        )

    def noise_items(self, pages: int) -> list[dict[str, Any]]:
        items = []
        if self.header_text:
            items.append({"kind": "header", "text": self.header_text, "count": pages})
        if self.footer_text:
            items.append({
                "kind": "pagenum",
                "regex": esc_regex_prefix(self.footer_text) + r"\s*\d+\s*/\s*\d+",
                "count": pages,
            })
        return items

    def to_gt(self, pages: int) -> dict[str, Any]:
        return {
            "track": TRACK,
            "doc_id": self.doc_id,
            "category": self.category,
            "substyle": self.substyle,
            "lang": self.lang,
            "split": self.split,
            "pages": pages,
            "seed": SEED,
            "faults": self.faults,
            "fault_count": len(self.faults),
            "profile_focus": self.profile_focus,
            "has_tables": len(self.tables) > 0,
            "has_figures": len(self.figures) > 0,
            "has_menclose": self.has_menclose,
            "has_code_angle_brackets": self.has_code_angle_brackets,
            "has_gutter_line_numbers": self.has_gutter_line_numbers,
            "footnote_mode": self.footnote_mode,
            "noise_items": self.noise_items(pages),
            "blocks": self.blocks,
            "reading_order": self.reading_order,
            "critical_tokens": sorted(set(self.critical_tokens)),
            "tables": self.tables,
            "figures": self.figures,
            "footnotes": self.footnotes,
            "ruby_pairs": self.ruby_pairs,
            "assertions": self.assertions,
        }


def esc_regex_prefix(s: str) -> str:
    import re
    return re.escape(s.strip())


def render_pdf(browser: Any, html: str, out_pdf: Path, header_text: str, footer_text: str) -> int:
    page = browser.new_page()
    page.set_content(html, wait_until="load")
    pdf_opts: dict[str, Any] = {
        "path": str(out_pdf),
        "format": "A4",
        "print_background": True,
        "margin": {"top": "18mm", "bottom": "18mm", "left": "13mm", "right": "13mm"},
    }
    if header_text or footer_text:
        pdf_opts["display_header_footer"] = True
        pdf_opts["header_template"] = (
            f'<div style="font-size:6.8pt;color:#64748b;width:100%;text-align:center;'
            f'font-family:sans-serif;border-bottom:0.4pt solid #e2e8f0;padding-bottom:2pt;">'
            f'{esc(header_text)}</div>'
        )
        pdf_opts["footer_template"] = (
            f'<div style="font-size:6.8pt;color:#64748b;width:100%;text-align:center;'
            f'font-family:sans-serif;">{esc(footer_text)} '
            f'<span class="pageNumber"></span> / <span class="totalPages"></span></div>'
        )
    page.pdf(**pdf_opts)
    page.close()
    info = subprocess.check_output(["pdfinfo", str(out_pdf)], text=True)
    for line in info.splitlines():
        if line.startswith("Pages:"):
            return int(line.split(":", 1)[1].strip())
    return 1


# ─────────────────────────────────────────────────────────────────────────────
# Reusable Multilingual Prose Helpers
# ─────────────────────────────────────────────────────────────────────────────

PROSE_BANK: dict[str, list[str]] = {
    "en": [
        "Document layout parsers frequently misorder multi-column scientific prose when spanning banners interrupt vertical gutters. Our controlled study measures column fidelity with normalized Kendall tau and block LCS across deterministic layouts.",
        "When inline mathematics mixes subscripted Greek symbols with running English clauses, naive PDF text extractors flatten vertical baselines and scramble limits across page boundaries. Preserving semantic sequence improves downstream e-reader accessibility.",
        "Empirical evaluation across 40 development fixtures reveals that footnote markers resetting per page create identifier collisions inside single-chapter XHTML packages unless scoped by source folio and verified for strict bijection.",
        "Technical manuals combine indented source listings, escaped angle brackets, and diagnostic tables showing p < 0.001 significance levels. Reflow pipelines must maintain whitespace indentation inside preformatted code regions while stripping running headers.",
        "Sub-figure panels labeled (a) and (b) require accurate bounding-box snapping so that panel captions remain adjacent to their visual assets rather than leaking into adjacent column prose or bibliography entries.",
        "In asymmetric textbook designs, narrow margin sidebars annotate definitions and cross-references beside primary paragraphs. Interleaving a sidebar sentence mid-paragraph destroys narrative coherence on narrow mobile screens.",
    ],
    "ko": [
        "학술 논문의 다단 조판에서는 제목과 초록이 페이지 전체 폭을 차지한 뒤 본문이 두 개의 단으로 나뉘며, 각 단 하단에 서로 다른 각주가 배치된다. 추출기가 좌우 단을 가로질러 읽으면 문맥이 완전히 붕괴된다.",
        "한국어 본문 사이에 영어 수학 변수와 아래첨자 기호가 섞여 있을 때, 수식 베이스라인과 분수 막대가 깨지면 전자책 뷰어에서 읽을 수 없는 문자열이 생성된다. 본 실험은 정량적 오류 패턴을 재현한다.",
        "코드 블록 내부의 들여쓰기 공백과 꺾쇠괄호 연산자는 프로그램 의미를 결정하는 핵심 구문이다. 일반 산문으로 재흐름(reflow)되거나 XML 이스케이프가 누락되면 EPUB 검증 단계에서 치명적 오류가 발생한다.",
        "장 끝 미주와 페이지마다 번호가 초기화되는 각주는 서로 다른 링크 규칙을 요구한다. 특히 본문과 각주가 페이지 경계를 넘어 분리될 때 참조 링크가 깨지지 않도록 고유 식별자를 부여해야 한다.",
    ],
    "ja": [
        "学術論文の二段組および三段組レイアウトでは、見出しや図表が段をまたいで配置されるため、読み順の推定が困難になる。本検証スイートでは左右カラムの境界と脚注の紐付けを厳密に評価する。",
        "日本語の本文中に数式変数や積分範囲が混在する場合、PDF内部の文字配置順と視覚的な読み順が大きく乖離する。特に上下限記号が別行に分離すると、電子書籍リーダーでの可読性が低下する。",
        "技術文書に含まれるコード例では、インデントや不等号記号が欠落すると意味が変化する。行番号ガターがコード本文に混入しないことも重要な品質指標である。",
    ],
    "zh-Hans": [
        "学术论文的双栏与三栏排版常在跨栏摘要之后插入通栏图表与脚注。若解析器按水平坐标逐行拼接文本，则会严重破坏段落阅读顺序并导致参考文献错位。",
        "中文叙述与英文数学变量混排时，分式、矩阵与求和上下限容易在纯文本抽取阶段丢失层级结构。受控实验通过固定参数定量比较离线提取与视觉模型表现。",
        "代码清单中的缩进空格、尖括号泛型以及注释标记必须原样保留，否则不仅破坏语法可读性，还会触发 EPUB XML 解析错误或遗漏关键技术符号。",
    ],
    "mixed": [
        "본 연구는 bilingual KO/EN 학술 문서에서 2-column 본문, inline math, spanning table(p < 0.001)이 동시에 겹칠 때 발생하는 복합 오류를 측정한다. Baseline pipelines drop 14.2% of cross-column symbols.",
        "실험 환경에서는 deterministic layout seed를 고정하고 running header/footer 제거율과 footnote bijection을 동시에 추적한다. All measurements follow the controlled_experiment track with zero external data.",
        "멀티모달 VLM 경로는 수식 이미지와 SVG 도표를 보존하지만, per-page resetting footnote IDs와 angle-bracket code listings가 겹칠 때 추가 검증이 필요하다. Latency rose from 42ms to 1,280ms.",
    ],
}


def prose(lang: str, idx: int) -> str:
    bank = PROSE_BANK.get(lang, PROSE_BANK["en"])
    return bank[idx % len(bank)]


# ─────────────────────────────────────────────────────────────────────────────
# Category 1: Multi-Column Layouts (8 dev / 4 test = 12)
# ─────────────────────────────────────────────────────────────────────────────

def build_multicolumn_doc(doc_id: str, split: str, idx: int) -> tuple[DocBuilder, str]:
    configs = [
        # (substyle, lang, cols, has_span_fig, has_span_tbl, has_col_fn, has_sidebar)
        ("2col_paper_span_fig_fn", "en", 2, True, False, True, False),
        ("2col_paper_span_tbl_fn", "ko", 2, False, True, True, False),
        ("3col_newsletter_ref", "en", 3, False, True, False, False),
        ("asymmetric_sidebar_left", "en", 1, False, False, False, True),
        ("2col_ja_paper_span_both", "ja", 2, True, True, True, False),
        ("3col_zh_cheatsheet", "zh-Hans", 3, False, True, False, False),
        ("asymmetric_sidebar_right", "ko", 1, True, False, False, True),
        ("2col_mixed_col_footnotes", "mixed", 2, True, True, True, False),
        # test (4)
        ("2col_paper_span_both_test", "en", 2, True, True, True, False),
        ("3col_ko_reference_test", "ko", 3, False, True, False, False),
        ("asymmetric_sidebar_left_test", "ja", 1, True, False, False, True),
        ("2col_zh_paper_fn_test", "zh-Hans", 2, True, False, True, False),
    ]
    substyle, lang, cols, span_fig, span_tbl, col_fn, sidebar = configs[idx]
    faults = ["running_header_footer"]
    if cols == 2:
        faults.append("two_col")
        faults.append("spanning_abstract")
    elif cols == 3:
        faults.append("three_col")
    if sidebar:
        faults.append("sidebar_margin")
    if span_fig:
        faults.append("spanning_figure")
    if span_tbl:
        faults.append("spanning_table")
    if col_fn:
        faults.append("fn_column_bottom")

    hdr = f"Journal of Layout Benchmarks · {doc_id}"
    ftr = f"D4-MC · {doc_id} ·"
    db = DocBuilder(
        doc_id=doc_id, split=split, lang=lang, category="multicolumn",
        substyle=substyle, faults=faults, header_text=hdr, footer_text=ftr,
        footnote_mode="per_column" if col_fn else "none",
    )
    parts: list[str] = []

    title = {
        "en": f"Deterministic Multi-Column Study #{idx + 1}",
        "ko": f"다단 학술 조판 복원 실험 #{idx + 1}",
        "ja": f"多段組レイアウト復元評価 #{idx + 1}",
        "zh-Hans": f"多栏学术版式恢复评估 #{idx + 1}",
        "mixed": f"KO/EN 2단 복합 레이아웃 분석 #{idx + 1}",
    }[lang]
    t_id = db.add_block("heading", title, page=1, col=0, level=1)
    parts.append(f"<h1>{esc(title)}</h1>")
    meta = f"A. Kim, B. Park · Track: {TRACK} · 2026-12-19"
    parts.append(f'<div class="meta-line">{esc(meta)}</div>')
    db.critical_tokens.extend(["2026-12-19", "94.2%", "12ms"])

    if cols == 2:
        abs_txt = f"Abstract: {prose(lang, 0)} Measured retention reached 94.2% at 12ms latency."
        db.add_block("paragraph", abs_txt, page=1, col=0)
        parts.append(f'<div class="abstract">{esc(abs_txt)}</div>')

        h_l = "1. Left Column Analysis" if lang != "ko" else "1. 좌측 단 분석"
        h_r = "2. Right Column Results" if lang != "ko" else "2. 우측 단 결과"
        l1 = prose(lang, 1)
        l2 = prose(lang, 2)
        r1 = prose(lang, 3)
        r2 = prose(lang, 4)

        left_id = db.add_block("heading", h_l, page=1, col=0, level=2)
        db.add_block("paragraph", l1, page=1, col=0)
        db.add_block("paragraph", l2, page=1, col=0)
        right_id = db.add_block("heading", h_r, page=1, col=1, level=2)
        db.add_block("paragraph", r1, page=1, col=1)
        db.add_block("paragraph", r2, page=1, col=1)
        db.add_assertion("col_before", a=left_id, b=right_id)

        fn_left_html = ""
        fn_right_html = ""
        if col_fn:
            fn1_txt = f"Left-column note for {doc_id}: baseline τ = 0.72 (seed {SEED})."
            fn2_txt = f"Right-column note for {doc_id}: verified 2-column order."
            db.add_footnote("fn_c1", fn1_txt)
            db.add_footnote("fn_c2", fn2_txt)
            fn_left_html = f'<div class="footnotes"><p><sup>1</sup> {esc(fn1_txt)}</p></div>'
            fn_right_html = f'<div class="footnotes"><p><sup>2</sup> {esc(fn2_txt)}</p></div>'
            db.critical_tokens.append("0.72")
            sup1 = '<sup class="fnref">1</sup>'
            sup2 = '<sup class="fnref">2</sup>'
        else:
            sup1 = sup2 = ""

        parts.append(
            f'<div class="col-grid-2">'
            f'<div class="col-pane"><div><h2>{esc(h_l)}</h2><p>{esc(l1)}{sup1}</p><p>{esc(l2)}</p></div>{fn_left_html}</div>'
            f'<div class="col-pane"><div><h2>{esc(h_r)}</h2><p>{esc(r1)}{sup2}</p><p>{esc(r2)}</p></div>{fn_right_html}</div>'
            f'</div>'
        )

        if span_fig:
            cap = f"Figure 1. Spanning throughput comparison for {doc_id}."
            svg = svg_bar_chart("Column Order Preservation (%)", ["Single", "2-Col", "3-Col", "Span"], [99.1, 88.4, 74.2, 81.6])
            parts.append(f'<figure class="span-all">{svg}<figcaption>{esc(cap)}</figcaption></figure>')
            db.add_figure("fig1", cap, anchor_block=right_id, page=1, col=0)
            db.critical_tokens.extend(["99.1", "88.4", "74.2"])

        if span_tbl:
            t_cap = f"Table 1. Spanning layout benchmark metrics ({doc_id})."
            t_html = db.add_table(
                "tbl1", t_cap,
                [[("Layout", 1, 1), ("τ (Offline)", 1, 1), ("τ (VLM)", 1, 1), ("p-value", 1, 1)]],
                [
                    [("2-col prose", 1, 1), ("0.68", 1, 1), ("0.97", 1, 1), ("p < 0.001", 1, 1)],
                    [("2-col + fig", 1, 1), ("0.54", 1, 1), ("0.95", 1, 1), ("p < 0.001", 1, 1)],
                ],
            )
            parts.append(t_html)
            db.add_assertion("present", text="p < 0.001")

        # Second page continuing 2-column body
        parts.append('<div class="page-break"></div>')
        p2_h = "3. Continuation & Discussion"
        p2_l = prose(lang, 5)
        p2_r = prose(lang, 0)
        p2_lid = db.add_block("heading", p2_h, page=2, col=0, level=2)
        db.add_block("paragraph", p2_l, page=2, col=0)
        p2_rid = db.add_block("paragraph", p2_r, page=2, col=1)
        db.add_assertion("col_before", a=p2_lid, b=p2_rid)
        parts.append(
            f'<div class="col-grid-2">'
            f'<div><h2>{esc(p2_h)}</h2><p>{esc(p2_l)}</p></div>'
            f'<div><p>{esc(p2_r)}</p></div>'
            f'</div>'
        )
    elif cols == 3:
        h_cols = ["Col A: Overview", "Col B: Metrics", "Col C: Notes"]
        col_htmls = []
        col_ids = []
        for ci, hc in enumerate(h_cols):
            cid = db.add_block("heading", hc, page=1, col=ci, level=2)
            col_ids.append(cid)
            p_a = prose(lang, ci)
            p_b = prose(lang, ci + 2)
            db.add_block("paragraph", p_a, page=1, col=ci)
            db.add_block("paragraph", p_b, page=1, col=ci)
            col_htmls.append(f'<h3>{esc(hc)}</h3><p>{esc(p_a)}</p><p>{esc(p_b)}</p>')
        db.add_assertion("col_before", a=col_ids[0], b=col_ids[1])
        db.add_assertion("col_before", a=col_ids[1], b=col_ids[2])
        parts.append(f'<div class="three-col-css">{"".join(col_htmls)}</div>')
        if span_tbl:
            t_cap = f"Table 1. Compact 3-column summary ({doc_id})."
            t_html = db.add_table(
                "tbl1", t_cap,
                [[("Split", 1, 1), ("Docs", 1, 1), ("Err %", 1, 1)]],
                [[("dev", 1, 1), ("40", 1, 1), ("3.2%", 1, 1)], [("test", 1, 1), ("20", 1, 1), ("2.9%", 1, 1)]],
            )
            parts.append(f'<div class="span-all">{t_html}</div>')
            db.critical_tokens.extend(["3.2%", "2.9%"])
    else:
        # Asymmetric sidebar + main column (textbook margin notes)
        side_class = "sidebar-left" if "left" in substyle else "sidebar-right"
        m1_title = "Margin Note 1.1"
        m1_body = "Sidebar definition: τ = (C - D) / (C + D). Keep outside main paragraph."
        m2_title = "Margin Note 1.2"
        m2_body = "Key term: bidirectional footnote bijection (n_ref = n_def)."
        h_main = "1. Textbook Chapter Body"
        b1 = prose(lang, 0)
        b2 = prose(lang, 5)
        b3 = prose(lang, 2)

        main_html = f'<h2>{esc(h_main)}</h2><p>{esc(b1)}</p><p>{esc(b2)}</p><p>{esc(b3)}</p>'
        if span_fig:
            cap = f"Figure 1. Architecture sketch in main column ({doc_id})."
            main_html += f'<figure>{svg_arch_diagram("Textbook Flow", ["PDF", "Plan", "IR", "EPUB"])}<figcaption>{esc(cap)}</figcaption></figure>'
        side_html = (
            f'<div class="margin-box"><div class="m-title">{esc(m1_title)}</div>{esc(m1_body)}</div>'
            f'<div class="margin-box"><div class="m-title">{esc(m2_title)}</div>{esc(m2_body)}</div>'
        )
        mid = db.add_block("heading", h_main, page=1, col=0, level=2)
        db.add_block("paragraph", b1, page=1, col=0)
        db.add_block("paragraph", b2, page=1, col=0)
        db.add_block("paragraph", b3, page=1, col=0)
        if span_fig:
            db.add_figure("fig1", f"Figure 1. Architecture sketch in main column ({doc_id}).", anchor_block=mid, page=1, col=0)
        sb1 = db.add_block("callout", f"{m1_title}: {m1_body}", page=1, col=1)
        db.add_block("callout", f"{m2_title}: {m2_body}", page=1, col=1)
        db.add_assertion("col_before", a=mid, b=sb1)

        if side_class == "sidebar-left":
            parts.append(f'<div class="{side_class}"><div>{side_html}</div><div>{main_html}</div></div>')
        else:
            parts.append(f'<div class="{side_class}"><div>{main_html}</div><div>{side_html}</div></div>')

    db.add_assertion("absent", text=hdr)
    return db, db.wrap_html("".join(parts))


# ─────────────────────────────────────────────────────────────────────────────
# Category 2: Mathematics / LaTeX / Kindle Safety (8 dev / 4 test = 12)
# ─────────────────────────────────────────────────────────────────────────────

def build_math_doc(doc_id: str, split: str, idx: int) -> tuple[DocBuilder, str]:
    configs = [
        # (substyle, lang, eq_keys, has_menclose, two_col, has_inline)
        ("inline_display_basic_en", "en", ["eq_mean_sum", "eq_quad", "eq_integral"], False, False, True),
        ("matrix_piecewise_en", "en", ["eq_matrix", "eq_piecewise", "eq_norm_ineq"], False, False, True),
        ("kindle_menclose_box", "en", ["eq_menclose_box", "eq_mean_sum", "eq_softmax"], True, False, True),
        ("kindle_menclose_strike", "mixed", ["eq_menclose_strike", "eq_kl_div", "eq_integral"], True, False, True),
        ("ko_prose_en_math", "ko", ["eq_mean_sum", "eq_softmax", "eq_kl_div"], False, False, True),
        ("ja_prose_en_math", "ja", ["eq_integral", "eq_matrix", "eq_quad"], False, False, True),
        ("zh_prose_en_math_menclose", "zh-Hans", ["eq_menclose_box", "eq_matrix", "eq_norm_ineq"], True, False, True),
        ("2col_eq_1_to_5", "en", ["eq_mean_sum", "eq_integral", "eq_matrix", "eq_softmax", "eq_menclose_box"], True, True, True),
        # test (4)
        ("math_eq_1_to_5_ko_test", "ko", ["eq_mean_sum", "eq_integral", "eq_matrix", "eq_piecewise", "eq_kl_div"], False, False, True),
        ("math_menclose_both_test", "en", ["eq_menclose_box", "eq_menclose_strike", "eq_norm_ineq"], True, False, True),
        ("math_ja_2col_test", "ja", ["eq_softmax", "eq_quad", "eq_integral"], False, True, True),
        ("math_zh_matrix_test", "zh-Hans", ["eq_matrix", "eq_menclose_box", "eq_kl_div"], True, False, True),
    ]
    substyle, lang, eq_keys, has_menclose, two_col, has_inline = configs[idx]
    faults = ["mathml_display", "running_header_footer"]
    if has_inline:
        faults.append("mathml_inline")
    if has_menclose:
        faults.append("mathml_menclose_kindle")
    if lang in ("ko", "ja", "zh-Hans", "mixed"):
        faults.append("cjk_math_mixed")
    if "eq_matrix" in eq_keys:
        faults.append("mathml_matrix")
    if "eq_integral" in eq_keys or "eq_mean_sum" in eq_keys:
        faults.append("mathml_integral_sum")
    if two_col:
        faults.append("two_col")

    hdr = f"Mathematical Typesetting Validation · {doc_id}"
    ftr = f"D4-MATH · {doc_id} ·"
    db = DocBuilder(
        doc_id=doc_id, split=split, lang=lang, category="math_latex",
        substyle=substyle, faults=faults, header_text=hdr, footer_text=ftr,
        profile_focus="kindle_friendly" if has_menclose else "universal",
    )
    db.has_menclose = has_menclose

    title = {
        "en": f"Equation & MathML Safety Fixture #{idx + 1}",
        "ko": f"수학 수식 및 한영 혼용 검증 문서 #{idx + 1}",
        "ja": f"数式・MathML混在文書評価 #{idx + 1}",
        "zh-Hans": f"数学公式与中英混排验证 #{idx + 1}",
        "mixed": f"Bilingual 수식/Kindle MathML 검증 #{idx + 1}",
    }[lang]
    parts = [f"<h1>{esc(title)}</h1>"]
    db.add_block("heading", title, page=1, col=0, level=1)

    intro_txt = f"{prose(lang, 1)} Consider the inline relation αᵢ + β² = √x with significance p < 0.001."
    inline_html = (
        f'<p>{esc(prose(lang, 1))} Consider the inline relation '
        f'{MATH_LIBRARY["inline_alpha_beta"]["mathml"]} with significance p &lt; 0.001.</p>'
    )
    db.add_block("paragraph", intro_txt, page=1, col=0)
    db.critical_tokens.extend(["0.001"])

    body_chunks = [inline_html]
    for ei, ek in enumerate(eq_keys, start=1):
        eq_item = MATH_LIBRARY[ek]
        label = f"({ei})"
        lead = f"Equation {label} defines the estimator used in step {ei} of our derivation."
        db.add_block("paragraph", lead, page=1, col=0 if not two_col else (0 if ei <= 3 else 1))
        db.add_block(
            "math",
            f"Eq. {label}: {eq_item['text']}",
            page=1,
            col=0 if not two_col else (0 if ei <= 3 else 1),
            extra={
                "latex": eq_item["latex"],
                "mathml_tags": eq_item["tags"],
                "kindle_unsafe_tags": eq_item["kindle_unsafe"],
            },
        )
        body_chunks.append(f'<p>{esc(lead)}</p>')
        body_chunks.append(render_eq_html(ek, label, use_visual_menclose=True))
        db.add_assertion("present", text=label)

    if two_col:
        parts.append(f'<div class="two-col-css">{"".join(body_chunks)}</div>')
    else:
        parts.extend(body_chunks)

    concl = prose(lang, 0) + " All numbered equations (1)..(" + str(len(eq_keys)) + ") must retain limits and symbols."
    db.add_block("paragraph", concl, page=1, col=0)
    parts.append(f'<p>{esc(concl)}</p>')
    db.add_assertion("present", text="p < 0.001")
    db.add_assertion("absent", text=hdr)
    return db, db.wrap_html("".join(parts))


# ─────────────────────────────────────────────────────────────────────────────
# Category 3: Code Blocks & Technical Syntax (6 dev / 3 test = 9)
# ─────────────────────────────────────────────────────────────────────────────

def build_code_doc(doc_id: str, split: str, idx: int) -> tuple[DocBuilder, str]:
    configs = [
        # (substyle, lang, snippets, with_gutter, has_callout)
        ("python_indent_no_gutter", "en", ["python_nested", "python_dict_comp"], False, False),
        ("rust_generics_gutter", "en", ["rust_generics", "rust_turbofish"], True, True),
        ("html_script_comment_escape", "en", ["html_script_comment"], True, False),
        ("sql_json_mixed_ko", "ko", ["sql_window", "json_escaped"], True, True),
        ("rust_html_compound_ja", "ja", ["rust_generics", "html_script_comment"], False, True),
        ("python_sql_gutter_zh", "zh-Hans", ["python_nested", "sql_window"], True, False),
        # test (3)
        ("rust_turbofish_test", "en", ["rust_turbofish", "html_script_comment"], True, False),
        ("python_json_ko_test", "ko", ["python_dict_comp", "json_escaped"], True, True),
        ("sql_rust_mixed_test", "mixed", ["sql_window", "rust_generics"], False, True),
    ]
    substyle, lang, snips, gutter, callout = configs[idx]
    faults = ["code_indent_sensitive", "code_angle_brackets", "running_header_footer"]
    if gutter:
        faults.append("code_line_gutter")
    if "html_script_comment" in snips:
        faults.append("code_html_comment")
    if callout:
        faults.append("callout_box")

    hdr = f"Systems Engineering Reference · {doc_id}"
    ftr = f"D4-CODE · {doc_id} ·"
    db = DocBuilder(
        doc_id=doc_id, split=split, lang=lang, category="code_syntax",
        substyle=substyle, faults=faults, header_text=hdr, footer_text=ftr,
        profile_focus="kindle_friendly" if "html_script_comment" in snips else "universal",
    )
    db.has_code_angle_brackets = True
    db.has_gutter_line_numbers = gutter

    title = f"Technical Syntax & Indentation Listing #{idx + 1}"
    db.add_block("heading", title, page=1, col=0, level=1)
    parts = [f"<h1>{esc(title)}</h1>"]

    intro = f"{prose(lang, 3)} Inline syntax check: Vec<Option<T>> and if a < b && c > d."
    db.add_block("paragraph", intro, page=1, col=0)
    parts.append(
        f'<p>{esc(prose(lang, 3))} Inline syntax check: '
        f'<code class="inline">Vec&lt;Option&lt;T&gt;&gt;</code> and '
        f'<code class="inline">if a &lt; b &amp;&amp; c &gt; d</code>.</p>'
    )
    db.add_assertion("present", text="Vec<Option<T>>")

    for sk in snips:
        sp = CODE_SNIPPETS[sk]
        db.add_block("heading", sp["title"], page=1, col=0, level=2)
        db.add_block("code_block", sp["code"], page=1, col=0, extra={"code_lang": sp["lang"], "gutter": gutter})
        parts.append(f'<h2>{esc(sp["title"])}</h2>')
        parts.append(render_code_html(sk, with_gutter=gutter, title_override=sp["lang"].upper()))
        for tok in sp["must_present"]:
            db.add_assertion("present", text=tok)

    if callout:
        c_title = "Implementation Warning"
        c_body = "Never strip leading spaces or unescape HTML comments inside preformatted listings."
        db.add_block("callout", f"{c_title}: {c_body}", page=1, col=0)
        parts.append(f'<div class="callout warning"><div class="callout-title">{esc(c_title)}</div>{esc(c_body)}</div>')

    parts.append(f'<p>{esc(prose(lang, 0))}</p>')
    db.add_block("paragraph", prose(lang, 0), page=1, col=0)
    db.add_assertion("absent", text=hdr)
    return db, db.wrap_html("".join(parts))


# ─────────────────────────────────────────────────────────────────────────────
# Category 4: Footnotes, Endnotes & Cross-References (6 dev / 3 test = 9)
# ─────────────────────────────────────────────────────────────────────────────

def build_footnotes_doc(doc_id: str, split: str, idx: int) -> tuple[DocBuilder, str]:
    configs = [
        # (substyle, lang, mode, markers)
        ("per_page_reset_numeric", "en", "per_page_reset", ["1", "2"]),
        ("per_page_reset_ko_paren", "ko", "per_page_reset", ["1)", "2)"]),
        ("symbol_markers_dagger", "en", "symbols", ["†", "‡", "§"]),
        ("cross_page_split_footnote", "en", "cross_page_split", ["1", "2"]),
        ("endnotes_chapter_4p", "en", "endnotes_4p", ["1", "2", "3", "4"]),
        ("endnotes_ko_4p_symbols", "ko", "endnotes_4p", ["1)", "2)", "†", "‡"]),
        # test (3)
        ("per_page_reset_ja_test", "ja", "per_page_reset", ["1", "2"]),
        ("cross_page_split_ko_test", "ko", "cross_page_split", ["1)", "2)"]),
        ("endnotes_zh_4p_test", "zh-Hans", "endnotes_4p", ["[1]", "[2]", "[3]", "[4]"]),
    ]
    substyle, lang, mode, markers = configs[idx]
    faults = ["running_header_footer"]
    if mode == "per_page_reset":
        faults.extend(["fn_per_page_reset", "cross_page_para"])
    elif mode == "symbols":
        faults.append("fn_symbol_markers")
    elif mode == "cross_page_split":
        faults.extend(["fn_cross_page_split", "cross_page_para"])
    elif mode == "endnotes_4p":
        faults.extend(["endnotes_chapter", "cross_page_para"])

    hdr = f"Scholarly Annotation Suite · {doc_id}"
    ftr = f"D4-FN · {doc_id} ·"
    db = DocBuilder(
        doc_id=doc_id, split=split, lang=lang, category="footnotes_endnotes",
        substyle=substyle, faults=faults, header_text=hdr, footer_text=ftr,
        footnote_mode=mode,
    )
    parts: list[str] = []
    title = f"Footnote & Endnote Integrity Fixture #{idx + 1}"
    db.add_block("heading", title, page=1, col=0, level=1)
    parts.append(f"<h1>{esc(title)}</h1>")

    if mode == "per_page_reset":
        for pno in range(1, 4):
            if pno > 1:
                parts.append('<div class="page-break"></div>')
            h = f"Section {pno}. Resetting Footnotes on Page {pno}"
            db.add_block("heading", h, page=pno, col=0, level=2)
            p_a = f"{prose(lang, pno)} Primary claim on page {pno} cites note {markers[0]}."
            p_b = f"{prose(lang, pno + 1)} Secondary observation on page {pno} cites note {markers[1]}."
            db.add_block("paragraph", p_a, page=pno, col=0)
            db.add_block("paragraph", p_b, page=pno, col=0)
            fn_a = f"Page {pno} note {markers[0]}: duplicate marker resetting per page (val {pno}01)."
            fn_b = f"Page {pno} note {markers[1]}: see https://example.edu/note/{pno}/2 for proof."
            db.add_footnote(f"p{pno}_fn1", fn_a)
            db.add_footnote(f"p{pno}_fn2", fn_b)
            db.critical_tokens.extend([f"{pno}01"])
            parts.append(
                f'<h2>{esc(h)}</h2>'
                f'<p>{esc(p_a)}<sup class="fnref">{esc(markers[0])}</sup></p>'
                f'<p>{esc(p_b)}<sup class="fnref">{esc(markers[1])}</sup></p>'
                f'<div class="footnotes">'
                f'<p><sup>{esc(markers[0])}</sup> {esc(fn_a)}</p>'
                f'<p><sup>{esc(markers[1])}</sup> {esc(fn_b)}</p>'
                f'</div>'
            )
    elif mode == "symbols":
        h = "1. Symbolic Footnote Markers"
        db.add_block("heading", h, page=1, col=0, level=2)
        parts.append(f'<h2>{esc(h)}</h2>')
        for mi, mk in enumerate(markers):
            pt = f"{prose(lang, mi)} Symbolic marker {mk} appears directly after clause {mi + 1}."
            db.add_block("paragraph", pt, page=1, col=0)
            ft = f"Symbolic note {mk}: statistical test yielded p < 0.001 with df = {12 + mi}."
            db.add_footnote(f"fn_sym_{mi + 1}", ft)
            parts.append(f'<p>{esc(pt)}<sup class="fnref">{esc(mk)}</sup></p>')
        parts.append('<div class="footnotes">')
        for mi, mk in enumerate(markers):
            ft = db.footnotes[mi]["text"]
            parts.append(f'<p><sup>{esc(mk)}</sup> {esc(ft)}</p>')
        parts.append('</div>')
        db.critical_tokens.extend(["0.001"])
    elif mode == "cross_page_split":
        h1 = "1. Footnote Crossing Page Boundary"
        p1 = f"{prose(lang, 2)} This sentence introduces a long annotation that splits across page 1 and page 2."
        p2 = f"{prose(lang, 0)} A second marker references a short archival citation."
        db.add_block("heading", h1, page=1, col=0, level=2)
        db.add_block("paragraph", p1, page=1, col=0)
        db.add_block("paragraph", p2, page=1, col=0)
        fn1_p1 = "Long note 1 (part A on page 1): Archival ledger 1998-B records baseline throughput,"
        fn1_p2 = "continued on page 2: achieving 96.4% agreement across 3 independent annotators."
        fn2_txt = "Note 2: Reference dataset checksum 2026-12-19."
        db.add_footnote("fn_split_1", f"{fn1_p1} {fn1_p2}")
        db.add_footnote("fn_split_2", fn2_txt)
        db.critical_tokens.extend(["96.4%", "2026-12-19"])
        parts.append(
            f'<h2>{esc(h1)}</h2>'
            f'<p>{esc(p1)}<sup class="fnref">{esc(markers[0])}</sup></p>'
            f'<p>{esc(p2)}<sup class="fnref">{esc(markers[1])}</sup></p>'
            f'<div class="footnotes">'
            f'<p><sup>{esc(markers[0])}</sup> {esc(fn1_p1)}</p>'
            f'</div>'
            f'<div class="page-break"></div>'
            f'<p>{esc(prose(lang, 3))}</p>'
            f'<div class="footnotes">'
            f'<p>{esc(fn1_p2)}</p>'
            f'<p><sup>{esc(markers[1])}</sup> {esc(fn2_txt)}</p>'
            f'</div>'
        )
        db.add_block("paragraph", prose(lang, 3), page=2, col=0)
    else:
        # 4-page doc with Endnotes chapter on page 4
        for pno in range(1, 4):
            if pno > 1:
                parts.append('<div class="page-break"></div>')
            h = f"Chapter {pno}. Main Discussion"
            pt = f"{prose(lang, pno)} Endnote reference {markers[pno - 1]} points to page 4."
            db.add_block("heading", h, page=pno, col=0, level=2)
            db.add_block("paragraph", pt, page=pno, col=0)
            parts.append(f'<h2>{esc(h)}</h2><p>{esc(pt)}<sup class="fnref">{esc(markers[pno - 1])}</sup></p>')
            if pno == 3:
                pt2 = f"{prose(lang, 0)} Final body reference {markers[3]} also resolves in the endnotes chapter."
                db.add_block("paragraph", pt2, page=pno, col=0)
                parts.append(f'<p>{esc(pt2)}<sup class="fnref">{esc(markers[3])}</sup></p>')
        parts.append('<div class="page-break"></div>')
        en_h = "Endnotes" if lang == "en" else ("미주" if lang == "ko" else "尾注")
        db.add_block("heading", en_h, page=4, col=0, level=2)
        parts.append(f'<h2>{esc(en_h)}</h2><div class="footnotes">')
        for ei, mk in enumerate(markers):
            et = f"Endnote {mk}: corresponds to chapter {min(ei + 1, 3)} citation (code E-{ei + 1}04)."
            db.add_footnote(f"en_{ei + 1}", et)
            parts.append(f'<p><strong>{esc(mk)}</strong> {esc(et)}</p>')
            db.critical_tokens.append(f"E-{ei + 1}04")
        parts.append('</div>')

    db.add_assertion("absent", text=hdr)
    return db, db.wrap_html("".join(parts))


# ─────────────────────────────────────────────────────────────────────────────
# Category 5: Compound Multi-Fault Overlaps (12 dev / 6 test = 18)
# Every doc has 4–7 simultaneous overlapping academic/technical hazards!
# ─────────────────────────────────────────────────────────────────────────────

def build_compound_doc(doc_id: str, split: str, idx: int) -> tuple[DocBuilder, str]:
    specs = [
        # (substyle, lang, variant)
        ("2col_subfig_eq_reset_fn", "en", "paper_full"),
        ("textbook_sidebar_rust_html_xpage", "en", "textbook"),
        ("ko_en_ml_paper_bib_svg", "mixed", "ml_bib"),
        ("ja_3col_math_code_ruby_fn", "ja", "ja_ref"),
        ("zh_2col_sql_matrix_endnotes", "zh-Hans", "zh_sys"),
        ("ko_2col_menclose_subfig_bib", "ko", "paper_full"),
        ("textbook_python_split_fn_table", "en", "textbook"),
        ("ml_paper_triple_subfig_eq5", "en", "ml_bib"),
        ("mixed_2col_html_script_tbl_xpage", "mixed", "zh_sys"),
        ("ja_textbook_sidebar_code_eq", "ja", "textbook"),
        ("zh_ml_paper_p_lt_0001_bib", "zh-Hans", "ml_bib"),
        ("en_2col_menclose_gutter_reset_fn", "en", "paper_full"),
        # test (6)
        ("test_2col_subfig_eq_reset_fn", "en", "paper_full"),
        ("test_textbook_sidebar_rust_html", "ko", "textbook"),
        ("test_ko_en_ml_paper_bib", "mixed", "ml_bib"),
        ("test_ja_3col_math_code_fn", "ja", "ja_ref"),
        ("test_zh_2col_sql_menclose_bib", "zh-Hans", "zh_sys"),
        ("test_en_triple_subfig_split_fn", "en", "ml_bib"),
    ]
    substyle, lang, variant = specs[idx]
    hdr = f"Compound Academic Suite · {doc_id}"
    ftr = f"D4-COMP · {doc_id} ·"

    if variant == "paper_full":
        faults = ["two_col", "spanning_abstract", "subfigure_ab", "mathml_inline", "mathml_display",
                  "fn_per_page_reset", "running_header_footer"]
        if "menclose" in substyle:
            faults.append("mathml_menclose_kindle")
        if "gutter" in substyle:
            faults.extend(["code_line_gutter", "code_angle_brackets"])
        db = DocBuilder(
            doc_id=doc_id, split=split, lang=lang, category="compound_overlap",
            substyle=substyle, faults=faults, header_text=hdr, footer_text=ftr,
            profile_focus="kindle_friendly" if "menclose" in substyle else "universal",
            footnote_mode="per_page_reset",
        )
        db.has_menclose = "menclose" in substyle
        db.has_code_angle_brackets = "gutter" in substyle
        db.has_gutter_line_numbers = "gutter" in substyle

        title = f"Compound 2-Column Paper with Sub-Figures & Resetting Footnotes #{idx + 1}"
        db.add_block("heading", title, page=1, col=0, level=1)
        abs_t = f"Abstract: {prose(lang, 0)} Inline αᵢ + β² = √x and p < 0.001."
        db.add_block("paragraph", abs_t, page=1, col=0)

        h1 = "1. Problem Formulation"
        h2 = "2. Empirical Evaluation"
        c0 = prose(lang, 1)
        c1 = prose(lang, 2)
        h1_id = db.add_block("heading", h1, page=1, col=0, level=2)
        db.add_block("paragraph", c0, page=1, col=0)
        eq_key = "eq_menclose_box" if db.has_menclose else "eq_mean_sum"
        eq_item = MATH_LIBRARY[eq_key]
        db.add_block("math", f"Eq. (1): {eq_item['text']}", page=1, col=0,
                     extra={"latex": eq_item["latex"], "kindle_unsafe_tags": eq_item["kindle_unsafe"]})
        h2_id = db.add_block("heading", h2, page=1, col=1, level=2)
        db.add_block("paragraph", c1, page=1, col=1)
        db.add_assertion("col_before", a=h1_id, b=h2_id)

        fn1 = f"Page 1 Note 1 ({doc_id}): resetting ID collision test."
        fn2 = f"Page 1 Note 2 ({doc_id}): estimator convergence rate O(1/√N)."
        db.add_footnote("p1_fn1", fn1)
        db.add_footnote("p1_fn2", fn2)

        sub_cap = f"Figure 1. Spanning sub-figures (a) throughput bars and (b) convergence curve ({doc_id})."
        svg_a = svg_bar_chart("Throughput", ["Base", "V1", "V2"], [42, 68, 91], "#2563eb", w=235, h=110)
        svg_b = svg_line_plot("Loss Curve", ["E1", "E2", "E3", "E4"], [0.84, 0.52, 0.31, 0.19], w=235, h=110)
        db.add_figure("fig1_ab", sub_cap, anchor_block=h2_id, page=1, col=0)

        code_html = ""
        if "gutter" in substyle:
            sp = CODE_SNIPPETS["rust_generics"]
            db.add_block("code_block", sp["code"], page=1, col=1, extra={"code_lang": "rust", "gutter": True})
            code_html = render_code_html("rust_generics", with_gutter=True)
            db.add_assertion("present", text="Vec<Option<&'a T>>")

        p1_html = (
            f'<h1>{esc(title)}</h1>'
            f'<div class="abstract">{esc(prose(lang, 0))} Inline {MATH_LIBRARY["inline_alpha_beta"]["mathml"]} and p &lt; 0.001.</div>'
            f'<div class="col-grid-2">'
            f'<div class="col-pane"><div><h2>{esc(h1)}</h2><p>{esc(c0)}<sup class="fnref">1</sup></p>{render_eq_html(eq_key, "(1)")}</div>'
            f'<div class="footnotes"><p><sup>1</sup> {esc(fn1)}</p></div></div>'
            f'<div class="col-pane"><div><h2>{esc(h2)}</h2><p>{esc(c1)}<sup class="fnref">2</sup></p>{code_html}</div>'
            f'<div class="footnotes"><p><sup>2</sup> {esc(fn2)}</p></div></div>'
            f'</div>'
            f'<figure class="span-all"><div class="subfig-row cols-2">'
            f'<div>{svg_a}<div class="subfig-label">(a) Throughput</div></div>'
            f'<div>{svg_b}<div class="subfig-label">(b) Convergence</div></div>'
            f'</div><figcaption>{esc(sub_cap)}</figcaption></figure>'
        )

        # Page 2 resets footnote numbering to 1 & 2 again!
        fn_p2_1 = f"Page 2 Note 1 ({doc_id}): duplicate marker 1 after page reset."
        fn_p2_2 = f"Page 2 Note 2 ({doc_id}): second reset footnote with p < 0.001."
        db.add_footnote("p2_fn1", fn_p2_1)
        db.add_footnote("p2_fn2", fn_p2_2)
        h3 = "3. Ablation & Limitations"
        p2_l = prose(lang, 3)
        p2_r = prose(lang, 4)
        db.add_block("heading", h3, page=2, col=0, level=2)
        db.add_block("paragraph", p2_l, page=2, col=0)
        eq2 = MATH_LIBRARY["eq_integral"]
        db.add_block("math", f"Eq. (2): {eq2['text']}", page=2, col=1, extra={"latex": eq2["latex"]})
        db.add_block("paragraph", p2_r, page=2, col=1)
        p2_html = (
            f'<div class="page-break"></div>'
            f'<div class="col-grid-2">'
            f'<div class="col-pane"><div><h2>{esc(h3)}</h2><p>{esc(p2_l)}<sup class="fnref">1</sup></p></div>'
            f'<div class="footnotes"><p><sup>1</sup> {esc(fn_p2_1)}</p></div></div>'
            f'<div class="col-pane"><div>{render_eq_html("eq_integral", "(2)")}<p>{esc(p2_r)}<sup class="fnref">2</sup></p></div>'
            f'<div class="footnotes"><p><sup>2</sup> {esc(fn_p2_2)}</p></div></div>'
            f'</div>'
        )
        db.critical_tokens.extend(["0.001", "91", "0.19"])
        db.add_assertion("present", text="p < 0.001")
        db.add_assertion("absent", text=hdr)
        return db, db.wrap_html(p1_html + p2_html)

    if variant == "textbook":
        faults = ["sidebar_margin", "callout_box", "code_indent_sensitive", "code_angle_brackets",
                  "code_html_comment", "cross_page_para", "running_header_footer"]
        db = DocBuilder(
            doc_id=doc_id, split=split, lang=lang, category="compound_overlap",
            substyle=substyle, faults=faults, header_text=hdr, footer_text=ftr,
            profile_focus="kindle_friendly", footnote_mode="none",
        )
        db.has_code_angle_brackets = True
        db.has_gutter_line_numbers = True

        title = f"Textbook Chapter: Safe Parsers & Generics #{idx + 1}"
        db.add_block("heading", title, page=1, col=0, level=1)
        lead_h = "1. Margin Callout & Code Example"
        lead_id = db.add_block("heading", lead_h, page=1, col=0, level=2)
        p_split_1 = "This paragraph intentionally starts near the bottom of page 1 and continues cleanly onto page 2 without terminal punctuation,"
        p_split_2 = "so the stitching stage must join both halves seamlessly without injecting the margin sidebar or running header"
        db.add_block("paragraph", f"{p_split_1} {p_split_2}.", page=1, col=0)

        code_key = "python_nested" if "python" in substyle else "rust_generics"
        sp1 = CODE_SNIPPETS[code_key]
        sp2 = CODE_SNIPPETS["html_script_comment"]
        db.add_block("code_block", sp1["code"], page=1, col=0, extra={"code_lang": sp1["lang"], "gutter": True})
        db.add_block("code_block", sp2["code"], page=1, col=0, extra={"code_lang": sp2["lang"], "gutter": False})
        for t in sp1["must_present"] + sp2["must_present"]:
            db.add_assertion("present", text=t)

        li_items = [
            "Validate generic angle brackets <T> as escaped XML text.",
            "Preserve 4-space and 8-space indentation in nested loops.",
            "Isolate margin callouts from linear prose flow.",
        ]
        for li in li_items:
            db.add_block("list_item", li, page=1, col=0)

        sb_title = "Sidebar Tip"
        sb_text = "Never let HTML comments like <!-- note --> disappear silently during XML emission."
        sb_id = db.add_block("callout", f"{sb_title}: {sb_text}", page=1, col=1)
        db.add_assertion("col_before", a=lead_id, b=sb_id)

        t_html = ""
        if "table" in substyle:
            t_html = db.add_table(
                "tbl1", f"Table 1. Escaping audit ({doc_id}).",
                [[("Pattern", 1, 1), ("Input", 1, 1), ("Expected", 1, 1)]],
                [[("Generic", 1, 1), ("Vec<Option<T>>", 1, 1), ("Escaped", 1, 1)],
                 [("Comment", 1, 1), ("<!-- x -->", 1, 1), ("Preserved", 1, 1)]],
            )

        body = (
            f'<h1>{esc(title)}</h1>'
            f'<div class="sidebar-right">'
            f'<div><h2>{esc(lead_h)}</h2>'
            f'{render_code_html(code_key, with_gutter=True)}'
            f'{render_code_html("html_script_comment", with_gutter=False)}'
            f'<ol class="num-list">{"".join(f"<li>{esc(li)}</li>" for li in li_items)}</ol>'
            f'{t_html}'
            f'<p>{esc(p_split_1)}</p></div>'
            f'<div><div class="margin-box"><div class="m-title">{esc(sb_title)}</div>{esc(sb_text)}</div>'
            f'<div class="callout tip"><div class="callout-title">Check</div>Test with EPUBCheck 5.4.0</div></div>'
            f'</div>'
            f'<div class="page-break"></div>'
            f'<p>{esc(p_split_2)}.</p>'
            f'<p>{esc(prose(lang, 5))}</p>'
        )
        db.add_block("paragraph", prose(lang, 5), page=2, col=0)
        db.add_assertion("absent", text=hdr)
        return db, db.wrap_html(body)

    if variant == "ml_bib":
        faults = ["two_col", "mathml_display", "mathml_matrix", "spanning_table",
                  "stat_p_lt_0001", "bibliography_multipage", "spanning_figure", "running_header_footer"]
        if "triple" in substyle:
            faults.append("subfigure_abc")
        db = DocBuilder(
            doc_id=doc_id, split=split, lang=lang, category="compound_overlap",
            substyle=substyle, faults=faults, header_text=hdr, footer_text=ftr,
            profile_focus="universal", footnote_mode="none",
        )
        title = f"Multilingual ML Paper: Robust Layout Extraction #{idx + 1}"
        db.add_block("heading", title, page=1, col=0, level=1)
        abs_t = f"Abstract: {prose(lang, 0)} Significant gain at p < 0.001 (Δ = +12.4%)."
        db.add_block("paragraph", abs_t, page=1, col=0)

        h1 = "1. Model & Loss"
        h2 = "2. Results"
        h1_id = db.add_block("heading", h1, page=1, col=0, level=2)
        db.add_block("paragraph", prose(lang, 1), page=1, col=0)
        eq_list = ["eq_softmax", "eq_kl_div", "eq_matrix", "eq_mean_sum", "eq_norm_ineq"] if "eq5" in substyle else ["eq_softmax", "eq_kl_div"]
        eq_htmls = []
        for ei, ek in enumerate(eq_list, 1):
            it = MATH_LIBRARY[ek]
            db.add_block("math", f"Eq. ({ei}): {it['text']}", page=1, col=0 if ei <= 2 else 1, extra={"latex": it["latex"]})
            eq_htmls.append(render_eq_html(ek, f"({ei})"))

        h2_id = db.add_block("heading", h2, page=1, col=1, level=2)
        db.add_block("paragraph", prose(lang, 2), page=1, col=1)
        db.add_assertion("col_before", a=h1_id, b=h2_id)

        t_html = db.add_table(
            "tbl_ml", f"Table 1. Statistical significance across splits ({doc_id}).",
            [[("Model", 1, 2), ("Dev Score", 2, 1), ("Sig.", 1, 2)],
             [("NES", 1, 1), ("τ", 1, 1)]],
            [[("Baseline", 1, 1), ("81.2%", 1, 1), ("0.71", 1, 1), ("ref", 1, 1)],
             [("Proposed", 1, 1), ("93.6%", 1, 1), ("0.95", 1, 1), ("p < 0.001", 1, 1)]],
        )

        if "triple" in substyle:
            cap = f"Figure 1. Triple sub-figures (a) bar, (b) curve, (c) scatter ({doc_id})."
            fig_html = (
                f'<figure class="span-all"><div class="subfig-row cols-3">'
                f'<div>{svg_bar_chart("(a) NES", ["B", "P"], [81, 94], w=175, h=100)}</div>'
                f'<div>{svg_line_plot("(b) Loss", ["1", "2", "3"], [0.9, 0.4, 0.2], w=175, h=100)}</div>'
                f'<div>{svg_scatter_plot("(c) Pareto", [(0.2, 0.7, "#2563eb"), (0.5, 0.85, "#059669"), (0.8, 0.92, "#dc2626")], w=175, h=100)}</div>'
                f'</div><figcaption>{esc(cap)}</figcaption></figure>'
            )
        else:
            cap = f"Figure 1. Pipeline architecture diagram ({doc_id})."
            fig_html = f'<figure class="span-all">{svg_arch_diagram("Hybrid Extraction Pipeline", ["PDF", "Detect", "Math/Code", "IR", "EPUB"])}<figcaption>{esc(cap)}</figcaption></figure>'
        db.add_figure("fig_ml", cap, anchor_block=h2_id, page=1, col=0)

        # Multi-page bibliography spanning end of page 1 onto page 2
        bibs = [
            f"[{i}] Author {chr(64 + i)}, Study on Deterministic Layout #{i}, J. Doc Eng. 202{i % 6}, https://doi.org/10.5555/d4.{idx}.{i}"
            for i in range(1, 13)
        ]
        bib_h = "References"
        db.add_block("heading", bib_h, page=2, col=0, level=2)
        for bi in bibs:
            db.add_block("paragraph", bi, page=2, col=0)
        db.critical_tokens.extend(["81.2%", "93.6%", "12.4%", "0.001"])
        db.add_assertion("present", text="p < 0.001")
        db.add_assertion("present", text="[12]")
        db.add_assertion("absent", text=hdr)

        html_body = (
            f'<h1>{esc(title)}</h1>'
            f'<div class="abstract">{esc(abs_t)}</div>'
            f'<div class="col-grid-2">'
            f'<div><h2>{esc(h1)}</h2><p>{esc(prose(lang, 1))}</p>{"".join(eq_htmls[:2])}</div>'
            f'<div><h2>{esc(h2)}</h2><p>{esc(prose(lang, 2))}</p>{"".join(eq_htmls[2:])}</div>'
            f'</div>'
            f'{fig_html}'
            f'{t_html}'
            f'<div class="page-break"></div>'
            f'<h2>{esc(bib_h)}</h2>'
            f'<div class="bib-list">{"".join(f"<p>{esc(b)}</p>" for b in bibs)}</div>'
        )
        return db, db.wrap_html(html_body)

    if variant == "ja_ref":
        faults = ["three_col", "mathml_inline", "code_line_gutter", "code_angle_brackets",
                  "ruby_mixed", "callout_box", "fn_symbol_markers", "running_header_footer"]
        db = DocBuilder(
            doc_id=doc_id, split=split, lang=lang, category="compound_overlap",
            substyle=substyle, faults=faults, header_text=hdr, footer_text=ftr,
            footnote_mode="symbols",
        )
        db.has_code_angle_brackets = True
        db.has_gutter_line_numbers = True

        title = f"技術リファレンス三段組 #{idx + 1}"
        db.add_block("heading", title, page=1, col=0, level=1)
        db.ruby_pairs.extend([{"base": "漢字", "rt": "かんじ"}, {"base": "数式", "rt": "すうしき"}])
        p_a = "漢字と数式を含む三段組文書において、αᵢ + β² = √x のような変数を保持する。"
        p_b = prose("ja", 1)
        p_c = prose("ja", 2)
        h_a = db.add_block("heading", "1. 概要", page=1, col=0, level=2)
        db.add_block("paragraph", p_a, page=1, col=0)
        h_b = db.add_block("heading", "2. 数式", page=1, col=1, level=2)
        db.add_block("paragraph", p_b, page=1, col=1)
        h_c = db.add_block("heading", "3. 脚注", page=1, col=2, level=2)
        db.add_block("paragraph", p_c, page=1, col=2)
        db.add_assertion("col_before", a=h_a, b=h_b)
        db.add_assertion("col_before", a=h_b, b=h_c)
        sp = CODE_SNIPPETS["python_nested"]
        db.add_block("code_block", sp["code"], page=1, col=0, extra={"code_lang": "python", "gutter": True})
        fn1 = "記号脚注 †: 行番号は本文から分離すること。"
        fn2 = "記号脚注 ‡: ルビ情報は <ruby><rt> を維持する。"
        db.add_footnote("fn_j1", fn1)
        db.add_footnote("fn_j2", fn2)
        body = (
            f'<h1>{esc(title)}</h1>'
            f'<div class="three-col-grid">'
            f'<div><h3>1. 概要</h3><p><ruby>漢字<rp>(</rp><rt>かんじ</rt><rp>)</rp></ruby>と'
            f'<ruby>数式<rp>(</rp><rt>すうしき</rt><rp>)</rp></ruby>を含む三段組文書において、'
            f'{MATH_LIBRARY["inline_alpha_beta"]["mathml"]} のような変数を保持する。<sup class="fnref">†</sup></p></div>'
            f'<div><h3>2. 数式</h3><p>{esc(p_b)}</p>{render_eq_html("eq_quad", "(1)")}</div>'
            f'<div><h3>3. 脚注</h3><p>{esc(p_c)}<sup class="fnref">‡</sup></p>'
            f'<div class="callout tip"><div class="callout-title">注意</div>三段境界を維持</div></div>'
            f'</div>'
            f'{render_code_html("python_nested", with_gutter=True)}'
            f'<div class="footnotes"><p><sup>†</sup> {esc(fn1)}</p><p><sup>‡</sup> {esc(fn2)}</p></div>'
        )
        db.add_assertion("absent", text=hdr)
        return db, db.wrap_html(body)

    # variant == "zh_sys"
    faults = ["two_col", "code_angle_brackets", "code_html_comment", "mathml_matrix",
              "mathml_menclose_kindle", "spanning_table", "endnotes_chapter", "running_header_footer"]
    db = DocBuilder(
        doc_id=doc_id, split=split, lang=lang, category="compound_overlap",
        substyle=substyle, faults=faults, header_text=hdr, footer_text=ftr,
        profile_focus="kindle_friendly", footnote_mode="endnotes_2p",
    )
    db.has_menclose = True
    db.has_code_angle_brackets = True
    db.has_gutter_line_numbers = True

    title = f"Systems Paper: SQL, Matrix & Endnotes #{idx + 1}"
    db.add_block("heading", title, page=1, col=0, level=1)
    h1_id = db.add_block("heading", "1. Query Engine", page=1, col=0, level=2)
    db.add_block("paragraph", prose(lang, 0), page=1, col=0)
    sp_sql = CODE_SNIPPETS["sql_window"]
    sp_json = CODE_SNIPPETS["json_escaped"]
    db.add_block("code_block", sp_sql["code"], page=1, col=0, extra={"code_lang": "sql", "gutter": True})
    db.add_block("code_block", sp_json["code"], page=1, col=1, extra={"code_lang": "json", "gutter": False})
    for t in sp_sql["must_present"] + sp_json["must_present"]:
        db.add_assertion("present", text=t)
    h2_id = db.add_block("heading", "2. Cost Matrix", page=1, col=1, level=2)
    db.add_block("math", f"Eq. (1): {MATH_LIBRARY['eq_matrix']['text']}", page=1, col=1)
    db.add_block("math", f"Eq. (2): {MATH_LIBRARY['eq_menclose_box']['text']}", page=1, col=1,
                 extra={"kindle_unsafe_tags": ["menclose"]})
    db.add_assertion("col_before", a=h1_id, b=h2_id)
    t_html = db.add_table(
        "tbl_sys", f"Table 1. Operator metrics ({doc_id}).",
        [[("Operator", 1, 1), ("Rows", 1, 1), ("p-value", 1, 1)]],
        [[("Filter", 1, 1), ("12,400", 1, 1), ("p < 0.001", 1, 1)],
         [("Window", 1, 1), ("8,120", 1, 1), ("p < 0.005", 1, 1)]],
        cross_page=False,
    )
    en1 = f"Endnote [1] ({doc_id}): SQL inequality <> must never be stripped."
    en2 = f"Endnote [2] ({doc_id}): Kindle profile forbids <menclose> MathML."
    db.add_footnote("en_z1", en1)
    db.add_footnote("en_z2", en2)
    db.critical_tokens.extend(["12,400", "8,120", "0.001"])
    db.add_assertion("present", text="p < 0.001")
    db.add_assertion("absent", text=hdr)

    body = (
        f'<h1>{esc(title)}</h1>'
        f'<div class="col-grid-2">'
        f'<div><h2>1. Query Engine</h2><p>{esc(prose(lang, 0))}<sup class="fnref">[1]</sup></p>'
        f'{render_code_html("sql_window", with_gutter=True)}</div>'
        f'<div><h2>2. Cost Matrix</h2>{render_eq_html("eq_matrix", "(1)")}'
        f'{render_eq_html("eq_menclose_box", "(2)")}<p>{esc(prose(lang, 1))}<sup class="fnref">[2]</sup></p>'
        f'{render_code_html("json_escaped", with_gutter=False)}</div>'
        f'</div>'
        f'{t_html}'
        f'<div class="page-break"></div>'
        f'<h2>Endnotes</h2><div class="footnotes">'
        f'<p><strong>[1]</strong> {esc(en1)}</p><p><strong>[2]</strong> {esc(en2)}</p></div>'
    )
    return db, db.wrap_html(body)


# ─────────────────────────────────────────────────────────────────────────────
# Main Generation Pipeline
# ─────────────────────────────────────────────────────────────────────────────

def build_all_specs() -> list[tuple[str, str, int, str]]:
    """Return list of (doc_id, split, idx_within_category, category)."""
    specs: list[tuple[str, str, int, str]] = []
    # Category 1: multicolumn (8 dev / 4 test)
    for i in range(8):
        specs.append((f"d4_mc_dev_{i + 1:02d}", "dev", i, "multicolumn"))
    for i in range(4):
        specs.append((f"d4_mc_test_{i + 1:02d}", "test", 8 + i, "multicolumn"))
    # Category 2: math_latex (8 dev / 4 test)
    for i in range(8):
        specs.append((f"d4_math_dev_{i + 1:02d}", "dev", i, "math_latex"))
    for i in range(4):
        specs.append((f"d4_math_test_{i + 1:02d}", "test", 8 + i, "math_latex"))
    # Category 3: code_syntax (6 dev / 3 test)
    for i in range(6):
        specs.append((f"d4_code_dev_{i + 1:02d}", "dev", i, "code_syntax"))
    for i in range(3):
        specs.append((f"d4_code_test_{i + 1:02d}", "test", 6 + i, "code_syntax"))
    # Category 4: footnotes_endnotes (6 dev / 3 test)
    for i in range(6):
        specs.append((f"d4_fn_dev_{i + 1:02d}", "dev", i, "footnotes_endnotes"))
    for i in range(3):
        specs.append((f"d4_fn_test_{i + 1:02d}", "test", 6 + i, "footnotes_endnotes"))
    # Category 5: compound_overlap (12 dev / 6 test)
    for i in range(12):
        specs.append((f"d4_comp_dev_{i + 1:02d}", "dev", i, "compound_overlap"))
    for i in range(6):
        specs.append((f"d4_comp_test_{i + 1:02d}", "test", 12 + i, "compound_overlap"))
    return specs


BUILDERS = {
    "multicolumn": build_multicolumn_doc,
    "math_latex": build_math_doc,
    "code_syntax": build_code_doc,
    "footnotes_endnotes": build_footnotes_doc,
    "compound_overlap": build_compound_doc,
}


def main() -> int:
    exe = find_chromium_executable()
    if not exe:
        print("ERROR: Chromium executable not found for Playwright", file=sys.stderr)
        return 1

    if OUT_ROOT.exists():
        shutil.rmtree(OUT_ROOT)
    DEV_DIR.mkdir(parents=True, exist_ok=True)
    TEST_DIR.mkdir(parents=True, exist_ok=True)

    specs = build_all_specs()
    manifest_docs: list[dict[str, Any]] = []

    with sync_playwright() as p:
        browser = p.chromium.launch(executable_path=exe)
        for doc_id, split, idx, cat in specs:
            db, html = BUILDERS[cat](doc_id, split, idx)
            out_dir = DEV_DIR if split == "dev" else TEST_DIR
            pdf_path = out_dir / f"{doc_id}.pdf"
            gt_path = out_dir / f"{doc_id}.ground_truth.json"
            pages = render_pdf(browser, html, pdf_path, db.header_text, db.footer_text)
            gt = db.to_gt(pages)
            gt_path.write_text(json.dumps(gt, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
            manifest_docs.append({
                "track": TRACK,
                "doc_id": doc_id,
                "split": split,
                "category": cat,
                "substyle": db.substyle,
                "lang": db.lang,
                "pages": pages,
                "faults": db.faults,
                "fault_count": len(db.faults),
                "profile_focus": db.profile_focus,
                "has_menclose": db.has_menclose,
                "has_code_angle_brackets": db.has_code_angle_brackets,
                "has_gutter_line_numbers": db.has_gutter_line_numbers,
                "footnote_mode": db.footnote_mode,
                "table_count": len(db.tables),
                "figure_count": len(db.figures),
                "footnote_count": len(db.footnotes),
            })
        browser.close()

    dev_count = sum(1 for d in manifest_docs if d["split"] == "dev")
    test_count = sum(1 for d in manifest_docs if d["split"] == "test")
    compound3 = sum(1 for d in manifest_docs if d["fault_count"] >= 3)
    manifest = {
        "track": TRACK,
        "suite": "layer_d_d4_acad_math",
        "seed": SEED,
        "total_docs": len(manifest_docs),
        "dev_docs": dev_count,
        "test_docs": test_count,
        "docs_with_3plus_faults": compound3,
        "docs": manifest_docs,
    }
    (OUT_ROOT / "manifest.json").write_text(
        json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    print(
        f"Generated {len(manifest_docs)} PDFs "
        f"(dev={dev_count}, test={test_count}, 3+_faults={compound3}) "
        f"under {OUT_ROOT}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
