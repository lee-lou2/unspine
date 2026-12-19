#!/usr/bin/env python3
"""Layer D-3 Controlled Parametric Optical-Degradation Generator (unspine campaign W6).

Generates 60 parametric scanned & hybrid PDFs (40 dev / 20 test) across KO, EN, JA,
ZH-Hans, and ZH-Hant with exact `unspine-eval`-compatible `.ground_truth.json` files
and `manifest.json`. Every generated document is tagged `"track": "controlled_experiment"`.

Degradation axes covered (single-axis controls + >= 30 compound 3+ fault overlaps):
  - DPI & compression: 96 / 120 / 150 / 180 DPI, JPEG Q=25/Q=28 ringing, 1-bit fax speckle
  - Geometry: skew (+-2.5, +-4.0, +-5.0 deg), raster 90/180/270 deg rotation,
              PDF /Rotate 90/180/270 metadata (compensating pre-rotated raster),
              2-up LTR & RTL vertical-rl spreads with curved spine gutter shadows,
              perspective keystone warp, tight raster margin crop & PDF /CropBox clipping
  - Optical artifacts: mirrored reverse-page bleed-through, yellowed aged paper,
                       Gaussian + salt-and-pepper noise, uneven vignette lighting,
                       translucent red/blue official stamps & highlighter strokes,
                       coffee ring stains, horizontal/vertical fold creases
  - Hybrid & edge cases: poisoned invisible `3 Tr` legacy OCR overlay (wrong digits +
                         garbled CJK/Hangul), noisy aged blank page in multi-page scan,
                         mixed hybrid+scan 2-page document

Outputs (gitignored data dir):
  corpus/campaign/data/layer_d/d3_scans/dev/<doc_id>.pdf + .ground_truth.json
  corpus/campaign/data/layer_d/d3_scans/test/<doc_id>.pdf + .ground_truth.json
  corpus/campaign/data/layer_d/d3_scans/manifest.json
"""

from __future__ import annotations

import glob
import hashlib
import html as html_mod
import io
import json
import math
import os
import random
import subprocess
import tempfile
from dataclasses import asdict, dataclass, field
from pathlib import Path
from typing import Any

import cv2
import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont
from playwright.sync_api import sync_playwright
from pypdf import PdfReader, PdfWriter
from pypdf.generic import RectangleObject
from reportlab.lib.utils import ImageReader
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfbase.ttfonts import TTFont
from reportlab.pdfgen import canvas

ROOT = Path(__file__).resolve().parent
OUT_ROOT = ROOT / "data" / "layer_d" / "d3_scans"
DEV_DIR = OUT_ROOT / "dev"
TEST_DIR = OUT_ROOT / "test"

A4_PORTRAIT_PT = (595.28, 841.89)
A4_LANDSCAPE_PT = (841.89, 595.28)


# ---------------------------------------------------------------------------
# Font & Chromium Discovery
# ---------------------------------------------------------------------------

def find_chromium_executable() -> str | None:
    patterns = [
        str(Path.home() / "Library/Caches/ms-playwright/chromium_headless_shell-*/chrome-headless-shell-mac-arm64/chrome-headless-shell"),
        str(Path.home() / "Library/Caches/ms-playwright/chromium-*/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing"),
        str(Path.home() / "Library/Caches/ms-playwright/chromium-*/chrome-mac/Chromium.app/Contents/MacOS/Chromium"),
        str(Path.home() / ".cache/ms-playwright/chromium-*/chrome-linux/chrome"),
    ]
    matches: list[str] = []
    for pat in patterns:
        matches.extend(glob.glob(pat))
    matches.sort(reverse=True)
    return matches[0] if matches else None


def _first_existing(candidates: list[tuple[str, int | None]]) -> tuple[str, int | None]:
    for path, idx in candidates:
        if os.path.exists(path):
            return path, idx
    raise RuntimeError(f"No usable font found in candidates: {candidates}")


FONT_PATHS: dict[str, tuple[str, int | None]] = {}


def init_fonts() -> None:
    FONT_PATHS["ko"] = _first_existing([
        ("/System/Library/Fonts/Supplemental/AppleGothic.ttf", None),
        ("/System/Library/Fonts/Supplemental/AppleMyungjo.ttf", None),
        ("/System/Library/Fonts/Supplemental/Arial Unicode.ttf", None),
    ])
    FONT_PATHS["ja"] = _first_existing([
        ("/System/Library/Fonts/STHeiti Medium.ttc", 0),
        ("/System/Library/Fonts/Supplemental/Songti.ttc", 6),
        ("/System/Library/Fonts/Supplemental/Arial Unicode.ttf", None),
    ])
    FONT_PATHS["zh-Hans"] = _first_existing([
        ("/System/Library/Fonts/STHeiti Medium.ttc", 0),
        ("/System/Library/Fonts/Supplemental/Songti.ttc", 6),
        ("/System/Library/Fonts/Supplemental/Arial Unicode.ttf", None),
    ])
    FONT_PATHS["zh-Hant"] = _first_existing([
        ("/System/Library/Fonts/Supplemental/Songti.ttc", 6),
        ("/System/Library/Fonts/STHeiti Medium.ttc", 1),
        ("/System/Library/Fonts/Supplemental/Arial Unicode.ttf", None),
    ])
    FONT_PATHS["en"] = _first_existing([
        ("/System/Library/Fonts/Supplemental/Arial Bold.ttf", None),
        ("/System/Library/Fonts/Supplemental/Georgia Bold.ttf", None),
    ])
    # Register ReportLab TTF fonts for poisoned `3 Tr` OCR layer generation.
    for lang, (fpath, subidx) in FONT_PATHS.items():
        rname = f"RL_{lang.replace('-', '_')}"
        if rname not in pdfmetrics.getRegisteredFontNames():
            if subidx is None:
                pdfmetrics.registerFont(TTFont(rname, fpath))
            else:
                pdfmetrics.registerFont(TTFont(rname, fpath, subfontIndex=subidx))


def load_pil_font(lang: str, size: int) -> ImageFont.FreeTypeFont:
    fpath, subidx = FONT_PATHS[lang]
    if subidx is None:
        return ImageFont.truetype(fpath, size)
    return ImageFont.truetype(fpath, size, index=subidx)


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


# ---------------------------------------------------------------------------
# Spec Dataclass
# ---------------------------------------------------------------------------

@dataclass
class DocSpec:
    doc_id: str
    lang: str  # "ko" | "en" | "ja" | "zh-Hans" | "zh-Hant"
    split: str  # "dev" | "test"
    archetype: str  # essay_chart_fn | twocol_chart_fn | invoice_table | twoup_ltr | twoup_rtl_vert | blank_noisy | hybrid_mixed
    variant: int = 0
    vlm_stratified_16: bool = False

    # DPI & compression
    dpi: int = 150
    jpeg_q: int = 85
    binarize_fax: bool = False

    # Geometry
    skew_deg: float = 0.0
    raster_rotate_deg: int = 0  # 0/90/180/270 clockwise baked into pixels (/Rotate stays 0)
    pdf_rotate_deg: int = 0     # 0/90/180/270 PDF /Rotate metadata (pixels pre-rotated inversely)
    gutter_shadow: float = 0.0  # 0.0 none .. 0.72 dark curved spine shadow
    keystone: float = 0.0       # 0.0 none .. 0.06 perspective warp fraction
    margin_crop_pct: float = 0.0  # raster edge crop fraction (e.g. 0.035)
    cropbox_clip_pct: float = 0.0 # PDF /CropBox shrink on right/bottom (e.g. 0.10)

    # Optical artifacts
    bleed_through: float = 0.0   # 0.0 none .. 0.28 mirrored reverse-page text alpha
    yellowed: float = 0.0        # 0.0 none .. 0.55 aged warm paper strength
    gauss_sigma: float = 0.0     # Gaussian noise std dev (0..18)
    sp_ratio: float = 0.0        # salt-and-pepper pixel ratio (0..0.02)
    vignette: float = 0.0        # radial darkening strength (0..0.55)
    stamp: str | None = None     # "red" | "blue"
    highlighter: bool = False
    coffee_ring: bool = False
    fold_crease: str | None = None  # "h" | "v" | "hv"

    # Hybrid `3 Tr` OCR poisoning
    hybrid_tr3: bool = False
    notes: str = ""
    seed: int = 1000
    degradation_tags: list[str] = field(default_factory=list)


def compute_tags(s: DocSpec) -> list[str]:
    tags: list[str] = []
    if s.dpi <= 100:
        tags.append("dpi_96")
    elif s.dpi <= 125:
        tags.append("dpi_120")
    if s.jpeg_q <= 30 and not s.binarize_fax:
        tags.append(f"jpeg_q{s.jpeg_q}")
    if s.binarize_fax:
        tags.append("binarize_fax")
    if abs(s.skew_deg) >= 1.0:
        tags.append("skew")
    if s.raster_rotate_deg != 0:
        tags.append(f"raster_rot_{s.raster_rotate_deg}")
    if s.pdf_rotate_deg != 0:
        tags.append(f"pdf_rot_{s.pdf_rotate_deg}")
    if s.archetype in ("twoup_ltr", "twoup_rtl_vert"):
        tags.append("twoup_rtl" if s.archetype == "twoup_rtl_vert" else "twoup_ltr")
    if s.gutter_shadow >= 0.50:
        tags.append("gutter_dark")
    elif s.gutter_shadow > 0.0:
        tags.append("gutter_light")
    if s.keystone > 0.0:
        tags.append("keystone")
    if s.margin_crop_pct > 0.0:
        tags.append("margin_crop")
    if s.cropbox_clip_pct > 0.0:
        tags.append("cropbox_clip")
    if s.bleed_through > 0.0:
        tags.append("bleed_through")
    if s.yellowed > 0.0:
        tags.append("yellowed")
    if s.gauss_sigma >= 4.0:
        tags.append("gaussian_noise")
    if s.sp_ratio > 0.0:
        tags.append("salt_pepper")
    if s.vignette > 0.0:
        tags.append("vignette")
    if s.stamp is not None:
        tags.append(f"stamp_{s.stamp}")
    if s.highlighter:
        tags.append("highlighter")
    if s.coffee_ring:
        tags.append("coffee_ring")
    if s.fold_crease is not None:
        tags.append("fold_crease")
    if s.hybrid_tr3:
        tags.append("hybrid_tr3")
    if s.archetype == "blank_noisy":
        tags.append("blank_noisy_page")
    if s.archetype == "hybrid_mixed":
        tags.append("mixed_hybrid_scan")
    if s.archetype == "twocol_chart_fn":
        tags.append("two_col_chart")
    return tags


# ---------------------------------------------------------------------------
# SVG Charts & HTML Base Styles
# ---------------------------------------------------------------------------

def svg_bar_chart(title: str, labels: list[str], values: list[float], color: str = "#1d4ed8") -> str:
    w, h = 420, 165
    pl, pb, pt = 44, 32, 26
    cw, ch = w - pl - 16, h - pb - pt
    vmax = max(values) * 1.18
    step = cw / max(len(labels), 1)
    bw = step * 0.56
    parts = [
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">',
        f'<rect width="{w}" height="{h}" fill="#f8fafc" stroke="#94a3b8" stroke-width="1" rx="3"/>',
        f'<text x="{w/2}" y="17" text-anchor="middle" font-size="10.5" font-weight="700" fill="#0f172a">{html_mod.escape(title)}</text>',
        f'<line x1="{pl}" y1="{pt}" x2="{pl}" y2="{pt + ch}" stroke="#475569" stroke-width="1"/>',
        f'<line x1="{pl}" y1="{pt + ch}" x2="{w - 16}" y2="{pt + ch}" stroke="#475569" stroke-width="1"/>',
    ]
    for i, (lbl, val) in enumerate(zip(labels, values)):
        bh = (val / vmax) * ch
        x = pl + i * step + (step - bw) / 2
        y = pt + ch - bh
        parts.append(f'<rect x="{x:.1f}" y="{y:.1f}" width="{bw:.1f}" height="{bh:.1f}" fill="{color}" rx="1.5"/>')
        parts.append(f'<text x="{x + bw/2:.1f}" y="{y - 4:.1f}" text-anchor="middle" font-size="8.5" fill="#0f172a">{val}</text>')
        parts.append(f'<text x="{x + bw/2:.1f}" y="{h - 14:.1f}" text-anchor="middle" font-size="8.5" fill="#334155">{html_mod.escape(lbl)}</text>')
    parts.append("</svg>")
    return "".join(parts)


FONT_CSS = {
    "ko": "'Apple SD Gothic Neo', 'AppleMyungjo', sans-serif",
    "en": "'Georgia', 'Times New Roman', serif",
    "ja": "'Hiragino Sans', 'STHeiti', 'Songti SC', sans-serif",
    "zh-Hans": "'STHeiti', 'Songti SC', sans-serif",
    "zh-Hant": "'Songti TC', 'STHeiti', serif",
}

STAMP_LABELS = {
    "ko": "대외비",
    "en": "CONFIDENTIAL",
    "ja": "確認済",
    "zh-Hans": "内部资料",
    "zh-Hant": "機密",
}

BASE_CSS = """
  * { box-sizing: border-box; }
  body { margin: 0; color: #111827; background: #ffffff; font-size: 10.5pt; line-height: 1.58; }
  h1 { font-size: 16.5pt; margin: 0 0 0.45em; line-height: 1.25; }
  h2 { font-size: 12.2pt; margin: 0.8em 0 0.35em; border-bottom: 1px solid #cbd5e1; padding-bottom: 2px; }
  p { margin: 0 0 0.65em; text-align: justify; }
  table { border-collapse: collapse; width: 100%; margin: 0.7em 0; font-size: 9.2pt; break-inside: avoid; }
  th, td { border: 1px solid #64748b; padding: 5px 7px; text-align: left; }
  th { background: #e2e8f0; font-weight: 700; }
  td.num { text-align: right; font-variant-numeric: tabular-nums; }
  figure { margin: 0.75em 0; text-align: center; break-inside: avoid; }
  figure svg { max-width: 96%; height: auto; display: block; margin: 0 auto; }
  figcaption { font-size: 8.7pt; color: #334155; margin-top: 4px; }
  .two-col { column-count: 2; column-gap: 20pt; }
  .span-all { column-span: all; }
  .footnotes { border-top: 1px solid #475569; margin-top: 1.0em; padding-top: 0.45em; font-size: 8.4pt; color: #334155; }
  .spread { display: flex; width: 100%; height: 100%; gap: 0; }
  .half { width: 50%; height: 100%; padding: 14mm 12mm; position: relative; }
  .half-left { border-right: 1px solid #e2e8f0; }
  .folio { position: absolute; bottom: 8mm; left: 0; right: 0; text-align: center; font-size: 9pt; color: #475569; }
  .vert-page { writing-mode: vertical-rl; text-orientation: mixed; line-height: 2.05; font-size: 11.5pt; height: 148mm; padding: 4mm 6mm; }
  .vert-page h1 { font-size: 14.5pt; margin: 0 0 0 12pt; border: none; }
  .vert-page p { margin: 0 0 0 8pt; text-align: start; }
  ruby rt { font-size: 0.56em; color: #1f2937; }
"""


# ---------------------------------------------------------------------------
# Multilingual Synthetic Content Factory (100% original, distinct per lang)
# ---------------------------------------------------------------------------

def _content_bundle(lang: str, variant: int) -> dict[str, Any]:
    """Return structured, original multilingual content for all archetypes."""
    year = 2024 + (variant % 3)
    delta_pct = round(11.4 + (variant % 5) * 1.7, 1)
    q1 = 1240 + (variant % 4) * 115
    q2 = 1385 + (variant % 4) * 90
    q3 = 1520 + (variant % 4) * 130
    q4 = 1690 + (variant % 4) * 145
    total = q1 + q2 + q3 + q4

    if lang == "ko":
        return {
            "h1": f"{year}년 지역 도서관 디지털 보존 보고서",
            "h2": "1. 분기별 스캔 처리 현황",
            "p1": f"본 보고서는 {year}년 상반기부터 전국 공공도서관 {18 + variant % 7}곳에서 수행한 고문헌 광학 스캔 품질을 요약한다. 전체 평균 판독 정확도는 {88.2 + (variant % 5) * 0.9:.1f}%를 기록했으며 전년 대비 {delta_pct}% 개선되었다.",
            "p2": f"특히 습기 피해와 뒤비침이 심한 1970년대 단행본은 다단 편집과 각주가 얽혀 있어 단순 문자인식만으로는 숫자 오류율이 {4.6 + (variant % 3) * 0.4:.1f}%까지 상승했다. 총 처리 예산은 ₩{total * 10000:,}으로 확정되었다.",
            "p3": f"하반기에는 기울기 보정과 양면 분할 검수를 우선 적용하여 기준일 {year}-09-30 이전까지 핵심 자료 3,420권의 전자책 변환을 완료할 계획이다.",
            "fig_title": f"{year}년 분기별 변환 권수",
            "fig_labels": ["1분기", "2분기", "3분기", "4분기"],
            "fig_vals": [q1, q2, q3, q4],
            "fig_cap": f"그림 1. {year}년 분기별 광학 스캔 및 전자책 변환 실적(단위: 권).",
            "fn_mark": "1",
            "fn_text": f"각주 1: 표본 추출 기준은 해상도 120 DPI 이상, 한글 자소 보존율 99.0% 이상을 충족한 {year}년 검수 배치이다.",
            "inv_h1": f"청구서 요약 (#KR-{year}-{104 + variant})",
            "inv_intro": f"발행일 {year}-08-15 기준 학술 자료 디지털화 용역 청구 내역입니다. 부가가치세 10.0%가 별도로 합산되며 최종 납기일은 {year}-09-05입니다.",
            "inv_headers": ["품목", "수량", "단가(원)", "금액(원)"],
            "inv_rows": [
                ["고해상도 비파괴 스캔", f"{120 + variant * 5}", "3,500", f"{(120 + variant * 5) * 3500:,}"],
                ["각주 및 표 구조 검수", f"{42 + variant}", "18,000", f"{(42 + variant) * 18000:,}"],
                ["도판 컬러 보정", f"{15 + variant % 6}", "24,500", f"{(15 + variant % 6) * 24500:,}"],
                ["EPUB 3.3 유효성 검증", "1", "350,000", "350,000"],
            ],
            "inv_total_val": f"₩{(120 + variant * 5) * 3500 + (42 + variant) * 18000 + (15 + variant % 6) * 24500 + 350000:,}",
            "inv_note": f"합계 금액(세전)은 ₩{(120 + variant * 5) * 3500 + (42 + variant) * 18000 + (15 + variant % 6) * 24500 + 350000:,}이며, 계좌 이체 수수료는 면제된다.",
            "spread_p1_h": "제1장 새벽 항구의 기록",
            "spread_p1_b": f"찬 바람이 부는 {year}년 겨울 새벽, 방파제 끝 등대 불빛이 젖은 돌계단 위로 길게 드리워졌다. 오래된 항해 일지에는 조석 간만의 차가 {3.4 + (variant % 4) * 0.2:.1f}m로 또렷하게 남아 있었다.",
            "spread_p2_h": "제2장 잃어버린 지도",
            "spread_p2_b": "창고 둘째 칸에서 꺼낸 두루마리 지도는 종이 끝이 누렇게 바랜 채 반으로 접혀 있었다. 붉은 도장이 찍힌 항로 옆에는 1964년 측량 좌표가 꼼꼼히 적혀 있었다.",
            "rev_bleed": "반대면 메모 987654 역방향 인쇄 테스트 2019-12-31 오류 숫자 77.7% 가상 문장입니다.",
            "ruby_pairs": [],
        }

    if lang == "en":
        r1, r2, r3, r4 = (120 + variant * 5), (42 + variant), (18 + variant % 5), 1
        sum_usd = r1 * 4.5 + r2 * 28.0 + r3 * 19.5 + 420.0
        return {
            "h1": f"{year} Regional Archive Digitization Brief",
            "h2": "1. Quarterly Throughput and Error Rate",
            "p1": f"Across {14 + variant % 6} municipal archives surveyed in {year}, optical capture throughput rose by {delta_pct}% while numeric character accuracy averaged {91.3 + (variant % 5) * 0.6:.1f}%. Low-resolution faxes remained the hardest tier.",
            "p2": f"Dense two-column layouts with ink bleed-through caused naive extractors to flip decimal points in {3.8 + (variant % 3) * 0.5:.1f}% of financial cells. The approved remediation budget stands at ${sum_usd:,.2f} through Q4.",
            "p3": f"Milestone audit date {year}-11-15 targets zero unresolved footnotes and strict figure retention across 2,840 legacy volumes before public release.",
            "fig_title": f"{year} Pages Processed per Quarter",
            "fig_labels": ["Q1", "Q2", "Q3", "Q4"],
            "fig_vals": [q1, q2, q3, q4],
            "fig_cap": f"Figure 1. Quarterly archive scan volume completed in {year} (pages).",
            "fn_mark": "1",
            "fn_text": f"Footnote 1: Sample cohort includes scans captured between 96 DPI and 180 DPI during {year} intake inspection.",
            "inv_h1": f"Commercial Invoice #EN-{year}-{308 + variant}",
            "inv_intro": f"Issued on {year}-07-22 for archival scanning and quality verification services. Payment terms are Net 30 due {year}-08-21 with 8.5% regional tax excluded.",
            "inv_headers": ["Service Item", "Qty", "Unit Price", "Line Total"],
            "inv_rows": [
                ["Oversize Flatbed Scan", str(r1), "$4.50", f"${r1 * 4.5:,.2f}"],
                ["Table Structure Audit", str(r2), "$28.00", f"${r2 * 28.0:,.2f}"],
                ["Color Plate Restoration", str(r3), "$19.50", f"${r3 * 19.5:,.2f}"],
                ["EPUBCheck Validation", "1", "$420.00", "$420.00"],
            ],
            "inv_total_val": f"${sum_usd:,.2f}",
            "inv_note": f"Total subtotal due before tax equals ${sum_usd:,.2f}. Reference ID INV-{year}-0991.",
            "spread_p1_h": "Chapter 1. The Harbor Fog",
            "spread_p1_b": f"By six in the morning during October {year}, salt mist covered the stone pier and visibility dropped below 140 meters. The duty log recorded tide height at 2.84 meters.",
            "spread_p2_h": "Chapter 2. Cedar Ledger",
            "spread_p2_b": "Inside the second drawer rested a yellowed ledger stamped in faded blue ink. Column seven listed shipping weights totaling 4,820.5 kg bound for northern depots.",
            "rev_bleed": "REVERSE PAGE ARTIFACT 999888 DO NOT TRANSCRIBE $87,654.32 FAKE 1998-01-01 BLEED",
            "ruby_pairs": [],
        }

    if lang == "ja":
        s_yen = (120 + variant * 5) * 450 + (42 + variant) * 1800 + (15 + variant % 5) * 2600 + 38000
        return {
            "h1": f"{year}年 地方資料館デジタル化報告書",
            "h2": "1. 四半期ごとの読取精度",
            "p1": f"{year}年度に調査した公立図書館{12 + variant % 5}館では、劣化資料の電子化処理件数が前年比{delta_pct}%増加し、平均文字精度は{89.5 + (variant % 4) * 0.8:.1f}%に達した。",
            "p2": f"裏写りや折り目を含む冊子では数値の誤認識率が{4.1 + (variant % 3) * 0.5:.1f}%まで上昇した。年間保守予算は¥{s_yen:,}として計上され、基準日{year}-10-01に最終監査を行う。",
            "p3": f"ルビ注記と脚注リンクの保持を確認しながら、重点資料2,150冊の<ruby>電子書籍<rp>(</rp><rt>でんししょせき</rt><rp>)</rp></ruby>変換を段階的に進める。",
            "fig_title": f"{year}年 四半期変換実績",
            "fig_labels": ["1Q", "2Q", "3Q", "4Q"],
            "fig_vals": [q1, q2, q3, q4],
            "fig_cap": f"図1. {year}年における四半期ごとのスキャン変換件数（冊）。",
            "fn_mark": "1",
            "fn_text": f"注1: 本集計は解像度96〜180 DPIの劣化原稿を含む{year}年監査データに基づく。",
            "inv_h1": f"請求書概要 (#JP-{year}-{502 + variant})",
            "inv_intro": f"発行日{year}-06-18の古書デジタル化業務請求書です。消費税10.0%別、支払期限は{year}-07-31となります。",
            "inv_headers": ["項目", "数量", "単価(円)", "金額(円)"],
            "inv_rows": [
                ["非破壊スキャン", f"{120 + variant * 5}", "450", f"{(120 + variant * 5) * 450:,}"],
                ["表構造・脚注校正", f"{42 + variant}", "1,800", f"{(42 + variant) * 1800:,}"],
                ["図版色調補正", f"{15 + variant % 5}", "2,600", f"{(15 + variant % 5) * 2600:,}"],
                ["EPUB検証作業", "1", "38,000", "38,000"],
            ],
            "inv_total_val": f"¥{s_yen:,}",
            "inv_note": f"税抜合計金額は¥{s_yen:,}です。検収番号JP-{year}-044をご確認ください。",
            "spread_p1_h": "第一章　朝霧の文庫",
            "spread_p1_b": f"朝の光が<ruby>図書館<rp>(</rp><rt>としょかん</rt><rp>)</rp></ruby>の窓辺に広がった。{year}年の記録には気温14.5度、湿度62.0%と記されていた。",
            "spread_p2_h": "第二章　古い時計台",
            "spread_p2_b": "重い<ruby>木扉<rp>(</rp><rt>きとびら</rt><rp>)</rp></ruby>を開けると紙の香りがした。石段の下には1892年製の時計盤が静かに残っていた。",
            "rev_bleed": "裏面メモ 998877 偽数値 88.8% 2018-04-01 裏写り文字",
            "ruby_pairs": [{"base": "図書館", "rt": "としょかん"}, {"base": "木扉", "rt": "きとびら"}],
        }

    if lang == "zh-Hans":
        s_rmb = (120 + variant * 5) * 12 + (42 + variant) * 65 + (15 + variant % 5) * 80 + 1800
        return {
            "h1": f"{year}年古籍与档案数字化质量报告",
            "h2": "1. 季度处理量与识别误差",
            "p1": f"本报告统计了{year}年在{11 + variant % 6}所馆藏机构完成的低分辨率扫描测试结果。整体处理量同比增长{delta_pct}%，关键数字平均准确率达到{90.1 + (variant % 4) * 0.7:.1f}%。",
            "p2": f"当纸张发黄且存在背面透印时，双栏表格中的小数点错误率上升至{3.9 + (variant % 3) * 0.6:.1f}%。本期整改预算为¥{s_rmb:,}，核验截止日为{year}-10-20。",
            "p3": f"下一阶段将优先验证倾斜矫正与印章遮挡恢复，确保4,180页历史报表实现完整结构化转换。",
            "fig_title": f"{year}年季度扫描页数",
            "fig_labels": ["一季", "二季", "三季", "四季"],
            "fig_vals": [q1, q2, q3, q4],
            "fig_cap": f"图1. {year}年各季度扫描与校对完成数量（页）。",
            "fn_mark": "1",
            "fn_text": f"注1：测试样本包含96至180 DPI扫描件及{year}年人工核验基准数据。",
            "inv_h1": f"服务结算单 (#CN-{year}-{701 + variant})",
            "inv_intro": f"开票日期{year}-05-12，项目为馆藏票据扫描与结构化校验。税率6.0%另计，结算截止日期{year}-06-12。",
            "inv_headers": ["项目名称", "数量", "单价(元)", "金额(元)"],
            "inv_rows": [
                ["大幅面扫描", f"{120 + variant * 5}", "12", f"{(120 + variant * 5) * 12:,}"],
                ["表格与脚注核验", f"{42 + variant}", "65", f"{(42 + variant) * 65:,}"],
                ["图版色彩修复", f"{15 + variant % 5}", "80", f"{(15 + variant % 5) * 80:,}"],
                ["电子书标准验证", "1", "1,800", "1,800"],
            ],
            "inv_total_val": f"¥{s_rmb:,}",
            "inv_note": f"未税合计金额为¥{s_rmb:,}，对应单号CN-{year}-077。",
            "spread_p1_h": "第一章 河畔书库",
            "spread_p1_b": f"清晨雾气弥漫在石桥两侧，{year}年水文记录显示水位为4.25米，比去年同期上升12.3%。",
            "spread_p2_h": "第二章 泛黄账册",
            "spread_p2_b": "旧木柜第二层保存着盖有蓝色印章的账本，总计收录1978年货单2,640笔。",
            "rev_bleed": "背面透印 997766 错误金额 88888 2017-01-01 干扰文本",
            "ruby_pairs": [],
        }

    # zh-Hant
    s_twd = (120 + variant * 5) * 55 + (42 + variant) * 280 + (15 + variant % 5) * 320 + 6800
    return {
        "h1": f"{year}年圖書館文獻數位化檢核報告",
        "h2": "1. 季度掃描與辨識品質",
        "p1": f"本報告彙整{year}年於{10 + variant % 5}座圖書館執行的掃描測試結果。總處理量較去年成長{delta_pct}%，繁體漢字平均辨識準確率達{89.8 + (variant % 4) * 0.7:.1f}%。",
        "p2": f"在紙張泛黃與背面透印干擾下，雙欄版面與表格數字誤差上升至{4.3 + (variant % 3) * 0.5:.1f}%。本年度核定預算為NT${s_twd:,}，複核基準日為{year}-11-08。",
        "p3": f"後續將持續驗證直排跨頁分割與紅色印鑑覆蓋情境，目標完成3,120頁歷史期刊之標準化轉檔。",
        "fig_title": f"{year}年季度轉檔頁數",
        "fig_labels": ["第一季", "第二季", "第三季", "第四季"],
        "fig_vals": [q1, q2, q3, q4],
        "fig_cap": f"圖1. {year}年各季度文獻掃描及校對完成頁數。",
        "fn_mark": "1",
        "fn_text": f"註1：樣本涵蓋96至180 DPI低解析度掃描件與{year}年人工複核紀錄。",
        "inv_h1": f"請款明細單 (#TW-{year}-{804 + variant})",
        "inv_intro": f"開立日期{year}-04-16，項目為館藏資料掃描與品質驗證。營業稅5.0%另計，付款期限為{year}-05-31。",
        "inv_headers": ["項目名稱", "數量", "單價(元)", "金額(元)"],
        "inv_rows": [
            ["古籍非破壞掃描", f"{120 + variant * 5}", "55", f"{(120 + variant * 5) * 55:,}"],
            ["表格與註腳校對", f"{42 + variant}", "280", f"{(42 + variant) * 280:,}"],
            ["圖版色彩修復", f"{15 + variant % 5}", "320", f"{(15 + variant % 5) * 320:,}"],
            ["電子書標準檢核", "1", "6,800", "6,800"],
        ],
        "inv_total_val": f"NT${s_twd:,}",
        "inv_note": f"未稅總計金額為NT${s_twd:,}，請核對單號TW-{year}-052。",
        "spread_p1_h": "第一章　山城檔案",
        "spread_p1_b": f"晨光穿過木窗落在舊書案上，{year}年氣象紀錄寫著降雨量142.5毫米，濕度68.0%。",
        "spread_p2_h": "第二章　墨色印記",
        "spread_p2_b": "櫃中第二疊手抄簿蓋有紅色機密章，記載著1968年館藏圖冊共2,380卷。",
        "rev_bleed": "背面透印 996655 錯誤數值 77777 2016-02-02 干擾文字",
        "ruby_pairs": [],
    }


def _strip_ruby_tags(text: str) -> str:
    import re
    t = re.sub(r"<rp>.*?</rp>", "", text)
    t = re.sub(r"<rt>.*?</rt>", "", t)
    t = re.sub(r"</?ruby>", "", t)
    return t


def build_html_and_gt(spec: DocSpec) -> tuple[str, dict[str, Any], bool, list[str]]:
    """Build (html_str, gt_dict, is_landscape, bleed_lines) for a DocSpec."""
    b = _content_bundle(spec.lang, spec.variant)
    ff = FONT_CSS[spec.lang]
    is_landscape = spec.archetype in ("twoup_ltr", "twoup_rtl_vert")
    tags = compute_tags(spec)
    spec.degradation_tags = tags

    blocks: list[dict[str, Any]] = []
    tables: list[dict[str, Any]] = []
    figures: list[dict[str, Any]] = []
    footnotes: list[dict[str, Any]] = []
    ruby_pairs: list[dict[str, str]] = []
    assertions: list[dict[str, Any]] = []
    critical_tokens: list[str] = []
    body_html = ""
    pages = 1
    expected_blank_pages: list[int] = []
    has_tables = False
    has_figures = False

    def add_year_pct_tokens(txt: str) -> None:
        import re
        for m in re.findall(r"(?:\d{4}-\d{2}-\d{2}|(?:NT\$|\$|¥|₩)\d[\d,]*(?:\.\d+)?|\d[\d,]*\.\d+%|\d+%|\d{1,3}(?:,\d{3})+)", txt):
            if m not in critical_tokens:
                critical_tokens.append(m)

    if spec.archetype == "essay_chart_fn":
        fig_svg = svg_bar_chart(b["fig_title"], b["fig_labels"], b["fig_vals"])
        p3_plain = _strip_ruby_tags(b["p3"])
        body_html = (
            f"<h1>{html_mod.escape(b['h1'])}</h1>"
            f"<p>{html_mod.escape(b['p1'])}</p>"
            f"<h2>{html_mod.escape(b['h2'])}</h2>"
            f"<p>{html_mod.escape(b['p2'])}</p>"
            f"<figure>{fig_svg}<figcaption>{html_mod.escape(b['fig_cap'])}</figcaption></figure>"
            f"<p>{b['p3']}<sup>{b['fn_mark']}</sup></p>"
            f"<div class='footnotes'><p>{html_mod.escape(b['fn_text'])}</p></div>"
        )
        blocks = [
            {"id": "b1", "type": "h1", "level": 1, "text": b["h1"], "page": 1, "col": 0},
            {"id": "b2", "type": "p", "text": b["p1"], "page": 1, "col": 0},
            {"id": "b3", "type": "h2", "level": 2, "text": b["h2"], "page": 1, "col": 0},
            {"id": "b4", "type": "p", "text": b["p2"], "page": 1, "col": 0},
            {"id": "b5", "type": "p", "text": p3_plain, "page": 1, "col": 0},
        ]
        figures = [{"id": "f1", "source_kind": "vector_svg", "caption": b["fig_cap"], "anchor_block": "b4"}]
        footnotes = [{"id": "fn1", "text": b["fn_text"]}]
        has_figures = True
        if spec.lang == "ja" and "<ruby>" in b["p3"]:
            ruby_pairs = [{"base": "電子書籍", "rt": "でんししょせき"}]
        for blk in blocks:
            add_year_pct_tokens(blk["text"])

    elif spec.archetype == "twocol_chart_fn":
        fig_svg = svg_bar_chart(b["fig_title"], b["fig_labels"], b["fig_vals"], color="#0f766e")
        p3_plain = _strip_ruby_tags(b["p3"])
        body_html = (
            f"<h1 class='span-all'>{html_mod.escape(b['h1'])}</h1>"
            f"<div class='two-col'>"
            f"<p>{html_mod.escape(b['p1'])}</p>"
            f"<h2>{html_mod.escape(b['h2'])}</h2>"
            f"<p>{html_mod.escape(b['p2'])}</p>"
            f"<figure>{fig_svg}<figcaption>{html_mod.escape(b['fig_cap'])}</figcaption></figure>"
            f"<p>{b['p3']}<sup>{b['fn_mark']}</sup></p>"
            f"</div>"
            f"<div class='footnotes'><p>{html_mod.escape(b['fn_text'])}</p></div>"
        )
        blocks = [
            {"id": "b1", "type": "h1", "level": 1, "text": b["h1"], "page": 1, "col": 0},
            {"id": "b2", "type": "p", "text": b["p1"], "page": 1, "col": 0},
            {"id": "b3", "type": "h2", "level": 2, "text": b["h2"], "page": 1, "col": 0},
            {"id": "b4", "type": "p", "text": b["p2"], "page": 1, "col": 1},
            {"id": "b5", "type": "p", "text": p3_plain, "page": 1, "col": 1},
        ]
        figures = [{"id": "f1", "source_kind": "vector_svg", "caption": b["fig_cap"], "anchor_block": "b4"}]
        footnotes = [{"id": "fn1", "text": b["fn_text"]}]
        has_figures = True
        if spec.lang == "ja" and "<ruby>" in b["p3"]:
            ruby_pairs = [{"base": "電子書籍", "rt": "でんししょせき"}]
        for blk in blocks:
            add_year_pct_tokens(blk["text"])

    elif spec.archetype == "invoice_table":
        th = "".join(f"<th>{html_mod.escape(c)}</th>" for c in b["inv_headers"])
        rows_html = []
        for r in b["inv_rows"]:
            tds = "".join(
                f"<td class='{'num' if i >= 1 else ''}'>{html_mod.escape(c)}</td>"
                for i, c in enumerate(r)
            )
            rows_html.append(f"<tr>{tds}</tr>")
        t_html = f"<table><thead><tr>{th}</tr></thead><tbody>{''.join(rows_html)}</tbody></table>"
        body_html = (
            f"<h1>{html_mod.escape(b['inv_h1'])}</h1>"
            f"<p>{html_mod.escape(b['inv_intro'])}</p>"
            f"{t_html}"
            f"<p>{html_mod.escape(b['inv_note'])}</p>"
        )
        blocks = [
            {"id": "b1", "type": "h1", "level": 1, "text": b["inv_h1"], "page": 1, "col": 0},
            {"id": "b2", "type": "p", "text": b["inv_intro"], "page": 1, "col": 0},
            {"id": "b3", "type": "p", "text": b["inv_note"], "page": 1, "col": 0},
        ]
        tables = [{"id": "t1", "html": t_html, "cross_page": False}]
        has_tables = True
        for blk in blocks:
            add_year_pct_tokens(blk["text"])
        for r in b["inv_rows"]:
            add_year_pct_tokens(" ".join(r))

    elif spec.archetype == "twoup_ltr":
        body_html = (
            f"<div class='spread'>"
            f"<div class='half half-left'><h1>{html_mod.escape(b['spread_p1_h'])}</h1><p>{html_mod.escape(b['spread_p1_b'])}</p><div class='folio'>1</div></div>"
            f"<div class='half'><h1>{html_mod.escape(b['spread_p2_h'])}</h1><p>{html_mod.escape(b['spread_p2_b'])}</p><div class='folio'>2</div></div>"
            f"</div>"
        )
        blocks = [
            {"id": "b1", "type": "h1", "level": 1, "text": b["spread_p1_h"], "logical_page": 1, "spread_half": "left"},
            {"id": "b2", "type": "p", "text": b["spread_p1_b"], "logical_page": 1, "spread_half": "left"},
            {"id": "b3", "type": "h1", "level": 1, "text": b["spread_p2_h"], "logical_page": 2, "spread_half": "right"},
            {"id": "b4", "type": "p", "text": b["spread_p2_b"], "logical_page": 2, "spread_half": "right"},
        ]
        assertions = [{"kind": "col_before", "a": "b1", "b": "b3"}]
        for blk in blocks:
            add_year_pct_tokens(blk["text"])

    elif spec.archetype == "twoup_rtl_vert":
        # RIGHT HALF = logical page 1 (RTL book spread order!)
        # LEFT HALF = logical page 2
        p1_plain = _strip_ruby_tags(b["spread_p1_b"])
        p2_plain = _strip_ruby_tags(b["spread_p2_b"])
        body_html = (
            f"<div class='spread'>"
            f"<div class='half half-left'><div class='vert-page'><h1>{html_mod.escape(b['spread_p2_h'])}</h1><p>{b['spread_p2_b']}</p></div><div class='folio'>2</div></div>"
            f"<div class='half'><div class='vert-page'><h1>{html_mod.escape(b['spread_p1_h'])}</h1><p>{b['spread_p1_b']}</p></div><div class='folio'>1</div></div>"
            f"</div>"
        )
        blocks = [
            {"id": "b1", "type": "h1", "level": 1, "text": b["spread_p1_h"], "logical_page": 1, "spread_half": "right"},
            {"id": "b2", "type": "p", "text": p1_plain, "logical_page": 1, "spread_half": "right"},
            {"id": "b3", "type": "h1", "level": 1, "text": b["spread_p2_h"], "logical_page": 2, "spread_half": "left"},
            {"id": "b4", "type": "p", "text": p2_plain, "logical_page": 2, "spread_half": "left"},
        ]
        ruby_pairs = list(b["ruby_pairs"])
        assertions = [{"kind": "col_before", "a": "b1", "b": "b3"}]
        for blk in blocks:
            add_year_pct_tokens(blk["text"])

    elif spec.archetype == "blank_noisy":
        pages = 2
        expected_blank_pages = [2]
        body_html = (
            f"<div style='min-height:240mm;'>"
            f"<h1>{html_mod.escape(b['h1'])}</h1>"
            f"<p>{html_mod.escape(b['p1'])}</p>"
            f"<p>{html_mod.escape(b['p2'])}</p>"
            f"</div>"
            f"<div style='break-before:page; min-height:240mm;'></div>"
        )
        blocks = [
            {"id": "b1", "type": "h1", "level": 1, "text": b["h1"], "page": 1, "col": 0},
            {"id": "b2", "type": "p", "text": b["p1"], "page": 1, "col": 0},
            {"id": "b3", "type": "p", "text": b["p2"], "page": 1, "col": 0},
        ]
        for blk in blocks:
            add_year_pct_tokens(blk["text"])

    elif spec.archetype == "hybrid_mixed":
        pages = 2
        p3_plain = _strip_ruby_tags(b["p3"])
        body_html = (
            f"<div style='min-height:240mm;'>"
            f"<h1>{html_mod.escape(b['h1'])}</h1>"
            f"<p>{html_mod.escape(b['p1'])}</p>"
            f"</div>"
            f"<div style='break-before:page; min-height:240mm;'>"
            f"<h2>{html_mod.escape(b['h2'])}</h2>"
            f"<p>{html_mod.escape(b['p2'])}</p>"
            f"<p>{b['p3']}</p>"
            f"</div>"
        )
        blocks = [
            {"id": "b1", "type": "h1", "level": 1, "text": b["h1"], "page": 1, "col": 0},
            {"id": "b2", "type": "p", "text": b["p1"], "page": 1, "col": 0},
            {"id": "b3", "type": "h2", "level": 2, "text": b["h2"], "page": 2, "col": 0},
            {"id": "b4", "type": "p", "text": b["p2"], "page": 2, "col": 0},
            {"id": "b5", "type": "p", "text": p3_plain, "page": 2, "col": 0},
        ]
        for blk in blocks:
            add_year_pct_tokens(blk["text"])
    else:
        raise ValueError(f"Unknown archetype: {spec.archetype}")

    html = (
        f"<!doctype html><html lang='{spec.lang}'><head><meta charset='utf-8'/>"
        f"<style>{BASE_CSS} body {{ font-family: {ff}; }}</style></head>"
        f"<body>{body_html}</body></html>"
    )

    gt: dict[str, Any] = {
        "doc_id": spec.doc_id,
        "track": "controlled_experiment",
        "lang": spec.lang,
        "split": spec.split,
        "pages": pages,
        "has_tables": has_tables,
        "has_figures": has_figures,
        "archetype": spec.archetype,
        "is_hybrid_tr3": spec.hybrid_tr3,
        "is_compound": len(tags) >= 3,
        "degradation_tags": tags,
        "expected_blank_pages": expected_blank_pages,
        "expected_two_up": spec.archetype in ("twoup_ltr", "twoup_rtl_vert"),
        "expected_pdf_rotate_deg": spec.pdf_rotate_deg,
        "expected_raster_rotate_deg": spec.raster_rotate_deg,
        "vlm_stratified_16": spec.vlm_stratified_16,
        "noise_items": [],
        "blocks": blocks,
        "reading_order": [blk["id"] for blk in blocks],
        "critical_tokens": critical_tokens,
        "tables": tables,
        "figures": figures,
        "footnotes": footnotes,
        "ruby_pairs": ruby_pairs,
        "assertions": assertions,
    }
    if spec.archetype in ("twoup_ltr", "twoup_rtl_vert"):
        gt["logical_book_pages"] = 2
        gt["spread_order"] = "rtl" if spec.archetype == "twoup_rtl_vert" else "ltr"
    if spec.archetype == "twoup_rtl_vert":
        gt["writing_direction"] = "vertical-rl"

    bleed_lines = [b["rev_bleed"], b["p2"][:36], "1999-09-09  44.4%  9,876"]
    return html, gt, is_landscape, bleed_lines


# ---------------------------------------------------------------------------
# Optical Degradation Pipeline
# ---------------------------------------------------------------------------

def render_html_to_pdf(browser: Any, html: str, out_pdf: Path, landscape: bool) -> None:
    page = browser.new_page()
    page.set_content(html, wait_until="load")
    margin = (
        {"top": "0mm", "bottom": "0mm", "left": "0mm", "right": "0mm"}
        if landscape
        else {"top": "18mm", "bottom": "18mm", "left": "16mm", "right": "16mm"}
    )
    page.pdf(
        path=str(out_pdf),
        format="A4",
        landscape=landscape,
        print_background=True,
        margin=margin,
    )
    page.close()


def rasterize_all_pages(pdf_path: Path, dpi: int) -> list[Image.Image]:
    with tempfile.TemporaryDirectory() as tmp:
        prefix = os.path.join(tmp, "p")
        subprocess.check_call(["pdftoppm", "-png", "-r", str(dpi), str(pdf_path), prefix])
        pngs = sorted(glob.glob(f"{prefix}-*.png"))
        return [Image.open(p).convert("RGB") for p in pngs]


def _apply_bleed_through(arr: np.ndarray, alpha: float, lang: str, lines: list[str], rng: np.random.Generator) -> np.ndarray:
    h, w = arr.shape[:2]
    layer = Image.new("RGB", (w, h), (255, 255, 255))
    draw = ImageDraw.Draw(layer)
    font = load_pil_font(lang, max(16, int(min(w, h) * 0.028)))
    for i in range(10):
        txt = lines[i % len(lines)]
        y = int(h * (0.08 + i * 0.085))
        x = int(w * rng.uniform(0.05, 0.22))
        draw.text((x, y), txt, fill=(115, 108, 96), font=font)
    # Horizontally mirror to mimic ink bleeding from reverse side of the sheet.
    layer = layer.transpose(Image.Transpose.FLIP_LEFT_RIGHT).filter(ImageFilter.GaussianBlur(radius=max(0.6, w / 900.0)))
    rev = np.asarray(layer, dtype=np.float32) / 255.0
    fg = arr.astype(np.float32) / 255.0
    # Multiply blend with strength alpha.
    blended = fg * (1.0 - alpha + alpha * rev)
    return np.clip(blended * 255.0, 0, 255).astype(np.uint8)


def _apply_yellowed_paper(arr: np.ndarray, strength: float, rng: np.random.Generator) -> np.ndarray:
    h, w = arr.shape[:2]
    # Low-frequency paper mottling.
    small_h, small_w = max(8, h // 48), max(8, w // 48)
    mottle = rng.normal(0.0, 1.0, (small_h, small_w)).astype(np.float32)
    mottle = cv2.resize(mottle, (w, h), interpolation=cv2.INTER_CUBIC)
    mottle = np.clip(mottle * 7.0, -14.0, 14.0)[..., None]

    # Warm parchment RGB
    parchment = np.array([239.0, 221.0, 182.0], dtype=np.float32)
    fg = arr.astype(np.float32)
    tinted = fg * (1.0 - strength) + (fg * (parchment / 255.0)) * strength + mottle * strength
    return np.clip(tinted, 0, 255).astype(np.uint8)


def _apply_gutter_shadow(arr: np.ndarray, strength: float) -> np.ndarray:
    h, w = arr.shape[:2]
    mid = w / 2.0
    span = max(30.0, w * 0.068)
    xs = np.arange(w, dtype=np.float32)[None, :]
    ys = np.arange(h, dtype=np.float32)[:, None]
    # Slight organic spine curve.
    curve = np.sin((ys / max(h, 1)) * math.pi) * (w * 0.006)
    dist = np.abs(xs - (mid + curve))
    mask = np.clip(1.0 - dist / span, 0.0, 1.0) ** 2.1
    factor = 1.0 - strength * mask
    out = arr.astype(np.float32) * factor[..., None]
    # Dark center crease line.
    cx = int(round(mid))
    out[:, max(0, cx - 1):min(w, cx + 2)] *= (1.0 - min(0.55, strength * 0.7))
    return np.clip(out, 0, 255).astype(np.uint8)


def _apply_vignette(arr: np.ndarray, strength: float) -> np.ndarray:
    h, w = arr.shape[:2]
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
    nx = (xx - w / 2.0) / (w / 2.0)
    ny = (yy - h / 2.0) / (h / 2.0)
    r2 = np.clip((nx * nx + ny * ny) / 2.0, 0.0, 1.0)
    diag = np.clip((nx * 0.4 + ny * 0.6 + 1.0) / 2.0, 0.0, 1.0)
    gain = 1.0 - strength * (0.72 * r2 + 0.28 * diag)
    return np.clip(arr.astype(np.float32) * gain[..., None], 0, 255).astype(np.uint8)


def _apply_coffee_ring(arr: np.ndarray, rng: np.random.Generator) -> np.ndarray:
    h, w = arr.shape[:2]
    overlay = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    draw = ImageDraw.Draw(overlay)
    cx = int(w * rng.uniform(0.58, 0.80))
    cy = int(h * rng.uniform(0.18, 0.42))
    rad = int(min(w, h) * rng.uniform(0.11, 0.16))
    # Faint interior wash + irregular amber rim.
    draw.ellipse((cx - rad, cy - rad, cx + rad, cy + rad), fill=(158, 112, 62, 24))
    for k in range(3):
        dr = int(rad * (0.94 + k * 0.035))
        draw.ellipse((cx - dr, cy - dr, cx + dr, cy + dr), outline=(128, 78, 34, 92 - k * 18), width=max(2, rad // 18))
    overlay = overlay.filter(ImageFilter.GaussianBlur(radius=1.5))
    base = Image.fromarray(arr).convert("RGBA")
    comp = Image.alpha_composite(base, overlay).convert("RGB")
    return np.asarray(comp)


def _apply_fold_crease(arr: np.ndarray, mode: str, rng: np.random.Generator) -> np.ndarray:
    out = arr.astype(np.float32)
    h, w = out.shape[:2]
    thickness = max(2, int(min(w, h) * 0.004))

    if "h" in mode:
        y0 = int(h * rng.uniform(0.46, 0.54))
        for dx in range(w):
            jy = y0 + int(round(math.sin(dx / max(w, 1) * math.pi * 2.0) * 1.5))
            if 2 <= jy < h - thickness - 2:
                out[jy - 1:jy + thickness, dx] *= 0.62
                out[jy + thickness:jy + thickness + 2, dx] = np.clip(out[jy + thickness:jy + thickness + 2, dx] * 1.07 + 8, 0, 255)
    if "v" in mode:
        x0 = int(w * rng.uniform(0.46, 0.54))
        for dy in range(h):
            jx = x0 + int(round(math.cos(dy / max(h, 1) * math.pi * 2.0) * 1.5))
            if 2 <= jx < w - thickness - 2:
                out[dy, jx - 1:jx + thickness] *= 0.64
                out[dy, jx + thickness:jx + thickness + 2] = np.clip(out[dy, jx + thickness:jx + thickness + 2] * 1.07 + 8, 0, 255)
    return np.clip(out, 0, 255).astype(np.uint8)


def _apply_highlighter(arr: np.ndarray, rng: np.random.Generator) -> np.ndarray:
    h, w = arr.shape[:2]
    overlay = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    draw = ImageDraw.Draw(overlay)
    color = rng.choice([(255, 238, 60, 125), (255, 142, 188, 105), (110, 235, 130, 105)])
    stroke_h = max(14, int(h * 0.022))
    for frac in (0.19, 0.28):
        y = int(h * (frac + rng.uniform(-0.015, 0.015)))
        x0 = int(w * rng.uniform(0.10, 0.22))
        x1 = int(w * rng.uniform(0.55, 0.84))
        draw.rounded_rectangle((x0, y, x1, y + stroke_h), radius=stroke_h // 3, fill=color)
    base = np.asarray(arr, dtype=np.float32) / 255.0
    ov = np.asarray(overlay, dtype=np.float32) / 255.0
    alpha = ov[..., 3:4]
    rgb_ov = ov[..., :3]
    # Multiply blending so foreground ink stays readable under translucent highlighter.
    mult = base * rgb_ov
    comp = base * (1.0 - alpha) + mult * alpha
    return np.clip(comp * 255.0, 0, 255).astype(np.uint8)


def _apply_stamp(arr: np.ndarray, color_name: str, lang: str, rng: np.random.Generator) -> np.ndarray:
    h, w = arr.shape[:2]
    label = STAMP_LABELS[lang]
    rgb = (188, 28, 34) if color_name == "red" else (24, 58, 168)
    sw, sh = max(220, int(w * 0.30)), max(96, int(h * 0.11))
    stamp = Image.new("RGBA", (sw, sh), (0, 0, 0, 0))
    draw = ImageDraw.Draw(stamp)
    border_w = max(3, sh // 20)
    if color_name == "red":
        draw.rectangle((4, 4, sw - 4, sh - 4), outline=rgb + (155,), width=border_w)
        draw.rectangle((10, 10, sw - 10, sh - 10), outline=rgb + (125,), width=max(1, border_w // 2))
    else:
        draw.ellipse((4, 4, sw - 4, sh - 4), outline=rgb + (155,), width=border_w)
        draw.ellipse((11, 11, sw - 11, sh - 11), outline=rgb + (120,), width=max(1, border_w // 2))
    fsize = max(14, int(sh * (0.28 if lang == "en" else 0.40)))
    font = load_pil_font(lang, fsize)
    bbox = draw.textbbox((0, 0), label, font=font)
    while (bbox[2] - bbox[0]) > int(sw * 0.84) and fsize > 10:
        fsize -= 2
        font = load_pil_font(lang, fsize)
        bbox = draw.textbbox((0, 0), label, font=font)
    tw, th = bbox[2] - bbox[0], bbox[3] - bbox[1]
    draw.text(((sw - tw) // 2, (sh - th) // 2 - bbox[1] // 2), label, fill=rgb + (158,), font=font)

    # Slight ink distress speckles on stamp.
    sarr = np.asarray(stamp).copy()
    np_distress = np.random.default_rng(rng.randrange(1_000_000))
    mask = np_distress.random(sarr.shape[:2]) < 0.10
    sarr[mask, 3] = (sarr[mask, 3] * 0.35).astype(np.uint8)
    stamp = Image.fromarray(sarr).rotate(float(rng.uniform(-14.0, 12.0)), expand=True, resample=Image.Resampling.BICUBIC)

    # Place overlapping table/body numbers so stamp occlusion is genuinely tested.
    px = int(w * rng.uniform(0.42, 0.62))
    py = int(h * rng.uniform(0.14, 0.25))
    px = max(4, min(px, w - stamp.width - 4))
    py = max(4, min(py, h - stamp.height - 4))
    base = Image.fromarray(arr).convert("RGBA")
    base.alpha_composite(stamp, dest=(px, py))
    return np.asarray(base.convert("RGB"))


def _apply_keystone(arr: np.ndarray, strength: float, rng: np.random.Generator) -> np.ndarray:
    h, w = arr.shape[:2]
    src = np.float32([[0, 0], [w, 0], [w, h], [0, h]])
    dx = w * strength
    dy = h * strength * 0.65
    if rng.random() < 0.5:
        dst = np.float32([[dx, dy * 0.3], [w - dx * 0.9, 0], [w - dx * 0.1, h], [0, h - dy * 0.25]])
    else:
        dst = np.float32([[0, 0], [w - dx * 0.4, dy * 0.4], [w - dx, h - dy * 0.2], [dx * 0.5, h]])
    mat = cv2.getPerspectiveTransform(src, dst)
    bg = (224, 214, 196)
    return cv2.warpPerspective(arr, mat, (w, h), borderValue=bg)


def _apply_skew(arr: np.ndarray, skew_deg: float) -> np.ndarray:
    h, w = arr.shape[:2]
    bg = tuple(int(v) for v in np.median(arr[:12, :12].reshape(-1, 3), axis=0))
    mat = cv2.getRotationMatrix2D((w / 2.0, h / 2.0), skew_deg, 0.95)
    return cv2.warpAffine(arr, mat, (w, h), flags=cv2.INTER_CUBIC, borderValue=bg)


def _apply_noise(arr: np.ndarray, gauss_sigma: float, sp_ratio: float, rng: np.random.Generator) -> np.ndarray:
    out = arr.astype(np.float32)
    if gauss_sigma > 0.0:
        out += rng.normal(0.0, gauss_sigma, out.shape).astype(np.float32)
    out = np.clip(out, 0, 255).astype(np.uint8)
    if sp_ratio > 0.0:
        h, w = out.shape[:2]
        n = int(h * w * sp_ratio)
        ys = rng.integers(0, h, size=n)
        xs = rng.integers(0, w, size=n)
        half = n // 2
        out[ys[:half], xs[:half]] = 18
        out[ys[half:], xs[half:]] = 246
    return out


def _apply_binarize_fax(arr: np.ndarray, rng: np.random.Generator) -> np.ndarray:
    gray = cv2.cvtColor(arr, cv2.COLOR_RGB2GRAY)
    # Adaptive uneven fax threshold + speckle.
    bw = cv2.adaptiveThreshold(gray, 255, cv2.ADAPTIVE_THRESH_GAUSSIAN_C, cv2.THRESH_BINARY, 31, 14)
    h, w = bw.shape
    speckle = rng.integers(0, h * w, size=max(50, int(h * w * 0.0025)))
    bw.flat[speckle] = 0
    return cv2.cvtColor(bw, cv2.COLOR_GRAY2RGB)


def _rotate_clockwise(arr: np.ndarray, deg: int) -> np.ndarray:
    deg = deg % 360
    if deg == 90:
        return cv2.rotate(arr, cv2.ROTATE_90_CLOCKWISE)
    if deg == 180:
        return cv2.rotate(arr, cv2.ROTATE_180)
    if deg == 270:
        return cv2.rotate(arr, cv2.ROTATE_90_COUNTERCLOCKWISE)
    return arr


def degrade_page_image(img: Image.Image, spec: DocSpec, page_idx: int, bleed_lines: list[str], is_blank_page: bool = False) -> Image.Image:
    rng = np.random.default_rng(spec.seed + page_idx * 97)
    py_rng = random.Random(spec.seed + page_idx * 97)
    arr = np.asarray(img.convert("RGB"))

    if is_blank_page:
        # Pure noisy/aged/creased blank page (0 foreground ink) for blank_page detection test.
        arr = np.full_like(arr, 248)
        arr = _apply_yellowed_paper(arr, 0.35, rng)
        arr = _apply_fold_crease(arr, "h", py_rng)
        arr = _apply_noise(arr, 6.5, 0.003, rng)
        return Image.fromarray(arr)

    if spec.bleed_through > 0.0:
        arr = _apply_bleed_through(arr, spec.bleed_through, spec.lang, bleed_lines, py_rng)
    if spec.yellowed > 0.0:
        arr = _apply_yellowed_paper(arr, spec.yellowed, rng)
    if spec.highlighter:
        arr = _apply_highlighter(arr, py_rng)
    if spec.stamp is not None and not (spec.archetype == "hybrid_mixed" and page_idx == 1):
        arr = _apply_stamp(arr, spec.stamp, spec.lang, py_rng)
    if spec.coffee_ring:
        arr = _apply_coffee_ring(arr, py_rng)
    if spec.fold_crease is not None:
        arr = _apply_fold_crease(arr, spec.fold_crease, py_rng)
    if spec.gutter_shadow > 0.0:
        arr = _apply_gutter_shadow(arr, spec.gutter_shadow)
    if spec.vignette > 0.0:
        arr = _apply_vignette(arr, spec.vignette)
    if spec.keystone > 0.0:
        arr = _apply_keystone(arr, spec.keystone, py_rng)
    if abs(spec.skew_deg) > 0.0:
        arr = _apply_skew(arr, spec.skew_deg)
    if spec.margin_crop_pct > 0.0:
        h, w = arr.shape[:2]
        cx = int(w * spec.margin_crop_pct)
        cy = int(h * spec.margin_crop_pct)
        arr = arr[cy:h - cy, cx:w - cx]
    if spec.gauss_sigma > 0.0 or spec.sp_ratio > 0.0:
        arr = _apply_noise(arr, spec.gauss_sigma, spec.sp_ratio, rng)
    if spec.binarize_fax:
        arr = _apply_binarize_fax(arr, rng)

    # Apply raster rotation (/Rotate stays 0) OR compensating inverse rotation for PDF /Rotate metadata.
    if spec.raster_rotate_deg != 0:
        arr = _rotate_clockwise(arr, spec.raster_rotate_deg)
    elif spec.pdf_rotate_deg != 0:
        # Store pre-rotated pixels so applying PDF /Rotate displays upright.
        arr = _rotate_clockwise(arr, (360 - spec.pdf_rotate_deg) % 360)

    return Image.fromarray(arr)


# ---------------------------------------------------------------------------
# Poisoned `3 Tr` Legacy OCR Overlay Builder
# ---------------------------------------------------------------------------

def _poison_text(text: str, lang: str, seed: int) -> str:
    rng = random.Random(seed)
    # Deliberately corrupt digits and inject visually garbled chars so trusting `3 Tr` destroys CritTok_F1 & NES.
    digit_map = str.maketrans("0123456789", "8351904726")
    out = []
    for ch in text:
        if ch.isdigit():
            out.append(ch.translate(digit_map) if rng.random() < 0.72 else ch)
        elif lang == "ko" and 0xAC00 <= ord(ch) <= 0xD7A3 and rng.random() < 0.30:
            # Garble Hangul syllables via fixed shift within syllable block.
            out.append(chr(0xAC00 + ((ord(ch) - 0xAC00 + 371) % 11172)))
        elif lang in ("ja", "zh-Hans", "zh-Hant") and 0x4E00 <= ord(ch) <= 0x9FFF and rng.random() < 0.28:
            out.append(rng.choice(["口", "日", "目", "田", "丁", "乙", "干", "未"]))
        elif lang == "en" and ch.isalpha() and rng.random() < 0.14:
            out.append("l" if ch == "i" else ("0" if ch == "o" else "rn" if ch == "m" else ch))
        else:
            out.append(ch)
    return "".join(out)


def build_tr3_overlay_pdf(page_size: tuple[float, float], lang: str, texts: list[str], seed: int) -> bytes:
    buf = io.BytesIO()
    pw, ph = page_size
    c = canvas.Canvas(buf, pagesize=page_size)
    rname = f"RL_{lang.replace('-', '_')}"
    y = ph - 72
    for idx, raw in enumerate(texts):
        poisoned = _poison_text(raw, lang, seed + idx * 17)
        t = c.beginText()
        t.setTextRenderMode(3)  # PDF `3 Tr` invisible OCR text operator!
        t.setFont(rname, 10.5)
        t.setTextOrigin(50, max(40, y))
        line = ""
        for ch in poisoned:
            cand = line + ch
            if c.stringWidth(cand, rname, 10.5) > (pw - 100) and line:
                t.textLine(line)
                y -= 15
                line = ch
            else:
                line = cand
        if line:
            t.textLine(line)
            y -= 20
        c.drawText(t)
    c.showPage()
    c.save()
    return buf.getvalue()


def assemble_pdf(
    images: list[Image.Image],
    out_pdf: Path,
    base_size: tuple[float, float],
    spec: DocSpec,
    gt: dict[str, Any],
) -> None:
    """Embed degraded images into PDF, applying JPEG Q / 1-bit PNG, /Rotate, /CropBox, and optional `3 Tr` layer."""
    raw_buf = io.BytesIO()
    # Determine raw PDF MediaBox size matching pixel orientation.
    bw, bh = base_size
    page_sizes: list[tuple[float, float]] = []
    c = canvas.Canvas(raw_buf, pagesize=base_size)
    for idx, img in enumerate(images):
        iw, ih = img.size
        # If pixels were rotated 90/270 deg, swap canvas page box to match pixel aspect.
        if iw > ih and bh > bw:
            ps = (bh, bw)
        elif ih > iw and bw > bh:
            ps = (bh, bw)
        else:
            ps = (bw, bh)
        page_sizes.append(ps)
        c.setPageSize(ps)
        img_buf = io.BytesIO()
        if spec.binarize_fax:
            img.convert("1").save(img_buf, format="PNG")
        else:
            img.convert("RGB").save(img_buf, format="JPEG", quality=spec.jpeg_q, subsampling=2 if spec.jpeg_q <= 35 else 0)
        img_buf.seek(0)
        c.drawImage(ImageReader(img_buf), 0, 0, width=ps[0], height=ps[1])
        c.showPage()
    c.save()

    reader = PdfReader(io.BytesIO(raw_buf.getvalue()))
    writer = PdfWriter()
    for idx, page in enumerate(reader.pages):
        ps = page_sizes[idx]
        # Hybrid poisoned `3 Tr` overlay (page 1 for hybrid_mixed, all pages otherwise).
        if spec.hybrid_tr3 and (spec.archetype != "hybrid_mixed" or idx == 0):
            page_texts = [blk["text"] for blk in gt["blocks"] if blk.get("page", 1) == idx + 1]
            for tbl in gt.get("tables", []):
                page_texts.append(tbl["html"])
            if not page_texts:
                page_texts = [blk["text"] for blk in gt["blocks"]]
            overlay_bytes = build_tr3_overlay_pdf(ps, spec.lang, page_texts, spec.seed + idx * 31)
            ov_page = PdfReader(io.BytesIO(overlay_bytes)).pages[0]
            page.merge_page(ov_page)

        if spec.pdf_rotate_deg != 0:
            page.rotate(spec.pdf_rotate_deg)

        if spec.cropbox_clip_pct > 0.0:
            mb = page.mediabox
            x0, y0, x1, y1 = float(mb.left), float(mb.bottom), float(mb.right), float(mb.top)
            dx = (x1 - x0) * min(0.24, spec.cropbox_clip_pct * 2.1)
            dy = (y1 - y0) * spec.cropbox_clip_pct
            page.cropbox = RectangleObject([x0, y0 + dy * 0.6, x1 - dx, y1])

        writer.add_page(page)

    out_pdf.parent.mkdir(parents=True, exist_ok=True)
    with out_pdf.open("wb") as f:
        writer.write(f)


# ---------------------------------------------------------------------------
# Parametric 60-Doc Suite Definition (40 dev / 20 test)
# ---------------------------------------------------------------------------

def build_suite_specs() -> list[DocSpec]:
    specs: list[DocSpec] = [
        # ==================== DEV: KO (8) ====================
        DocSpec("d3_ko_ctrl_180", "ko", "dev", "essay_chart_fn", variant=0, dpi=180, jpeg_q=85, seed=101,
                notes="Single-axis KO clean scan control (180 DPI)"),
        DocSpec("d3_ko_dpi96_q25", "ko", "dev", "twocol_chart_fn", variant=1, dpi=96, jpeg_q=25, seed=102,
                notes="Ultra-low 96 DPI + JPEG Q=25 ringing"),
        DocSpec("d3_ko_skew_neg25", "ko", "dev", "essay_chart_fn", variant=2, dpi=150, skew_deg=-2.5, yellowed=0.12, seed=103,
                notes="Skew -2.5 deg mild yellowing"),
        DocSpec("d3_ko_cmp_skew4_120_bleed_2col", "ko", "dev", "twocol_chart_fn", variant=3, vlm_stratified_16=True,
                dpi=120, jpeg_q=55, skew_deg=4.0, bleed_through=0.22, yellowed=0.18, seed=104,
                notes="COMPOUND: +4 deg skew + 120 DPI + bleed-through + KO 2-col + chart + footnote"),
        DocSpec("d3_ko_cmp_twoup_ltr_dark_aged", "ko", "dev", "twoup_ltr", variant=4, vlm_stratified_16=True,
                dpi=150, jpeg_q=60, skew_deg=2.5, gutter_shadow=0.66, yellowed=0.32, seed=105,
                notes="COMPOUND: KO 2-up LTR + dark curved gutter shadow + aged paper + skew"),
        DocSpec("d3_ko_cmp_fax_crease_table", "ko", "dev", "invoice_table", variant=5,
                dpi=120, binarize_fax=True, sp_ratio=0.008, fold_crease="h", seed=106,
                notes="COMPOUND: 1-bit fax + speckle + horizontal fold crease + invoice table"),
        DocSpec("d3_ko_cmp_hybrid_tr3_poison", "ko", "dev", "invoice_table", variant=6, vlm_stratified_16=True,
                dpi=180, jpeg_q=80, gauss_sigma=5.0, yellowed=0.10, hybrid_tr3=True, seed=107,
                notes="COMPOUND HYBRID: 180 DPI + poisoned 3 Tr OCR (wrong digits + garbled Hangul) + noise"),
        DocSpec("d3_ko_cmp_rot180_pdfmeta_stamp", "ko", "dev", "essay_chart_fn", variant=7,
                dpi=150, jpeg_q=65, pdf_rotate_deg=180, yellowed=0.22, stamp="red", seed=108,
                notes="COMPOUND: PDF /Rotate 180 metadata + yellowed paper + red stamp"),

        # ==================== DEV: EN (8) ====================
        DocSpec("d3_en_ctrl_150", "en", "dev", "invoice_table", variant=0, dpi=150, jpeg_q=85, seed=201,
                notes="Single-axis EN clean scan control (150 DPI)"),
        DocSpec("d3_en_jpeg25_low", "en", "dev", "essay_chart_fn", variant=1, dpi=120, jpeg_q=25, seed=202,
                notes="Heavy JPEG Q=25 ringing at 120 DPI"),
        DocSpec("d3_en_cmp_rot90_raster_stamp_q28", "en", "dev", "invoice_table", variant=2, vlm_stratified_16=True,
                dpi=150, jpeg_q=28, raster_rotate_deg=90, stamp="red", gauss_sigma=4.5, seed=203,
                notes="COMPOUND: Raster 90 deg rotated invoice + red CONFIDENTIAL stamp over numbers + JPEG Q=28"),
        DocSpec("d3_en_cmp_pdf_rot90_skew_aged", "en", "dev", "twocol_chart_fn", variant=3, vlm_stratified_16=True,
                dpi=150, jpeg_q=65, pdf_rotate_deg=90, yellowed=0.30, vignette=0.32, seed=204,
                notes="COMPOUND: PDF /Rotate 90 metadata + yellowed paper + vignette lighting"),
        DocSpec("d3_en_cmp_cropbox_fig_stamp", "en", "dev", "essay_chart_fn", variant=4, vlm_stratified_16=True,
                dpi=150, jpeg_q=65, cropbox_clip_pct=0.10, coffee_ring=True, highlighter=True, stamp="blue", seed=205,
                notes="COMPOUND: Tight PDF /CropBox clipping 10% right/bottom + coffee ring + highlighter + stamp"),
        DocSpec("d3_en_cmp_fax_speckle_fold", "en", "dev", "invoice_table", variant=5, vlm_stratified_16=True,
                dpi=120, binarize_fax=True, sp_ratio=0.012, fold_crease="hv", seed=206,
                notes="COMPOUND: 1-bit fax + heavy salt-pepper speckle + h+v fold creases + 120 DPI"),
        DocSpec("d3_en_cmp_hybrid_tr3_bleed", "en", "dev", "invoice_table", variant=6,
                dpi=180, jpeg_q=78, bleed_through=0.20, hybrid_tr3=True, yellowed=0.12, seed=207,
                notes="COMPOUND HYBRID: 180 DPI + poisoned 3 Tr OCR + bleed-through"),
        DocSpec("d3_en_cmp_multipage_blank_noisy", "en", "dev", "blank_noisy", variant=7, vlm_stratified_16=True,
                dpi=150, jpeg_q=62, skew_deg=2.5, coffee_ring=True, highlighter=True, seed=208,
                notes="COMPOUND 2p: p1 skewed + coffee + highlighter; p2 aged noisy creased blank scan"),

        # ==================== DEV: JA (8) ====================
        DocSpec("d3_ja_ctrl_180_ruby", "ja", "dev", "essay_chart_fn", variant=0, dpi=180, jpeg_q=85, seed=301,
                notes="Single-axis JA clean scan control with ruby (180 DPI)"),
        DocSpec("d3_ja_bleed_only", "ja", "dev", "essay_chart_fn", variant=1, dpi=150, bleed_through=0.24, seed=302,
                notes="Single-axis JA mirrored reverse-page bleed-through"),
        DocSpec("d3_ja_cmp_twoup_rtl_gutter_ruby", "ja", "dev", "twoup_rtl_vert", variant=2, vlm_stratified_16=True,
                dpi=150, jpeg_q=60, skew_deg=2.5, gutter_shadow=0.68, yellowed=0.35, seed=303,
                notes="COMPOUND: JA RTL 2-up vertical-rl + dark center gutter shadow + yellowed + skew + ruby"),
        DocSpec("d3_ja_cmp_rot180_raster_bleed", "ja", "dev", "essay_chart_fn", variant=3, vlm_stratified_16=True,
                dpi=150, jpeg_q=55, raster_rotate_deg=180, bleed_through=0.22, yellowed=0.28, gauss_sigma=7.0, seed=304,
                notes="COMPOUND: Raster 180 deg upside-down + bleed-through + yellowed + Gaussian noise"),
        DocSpec("d3_ja_cmp_skew5_highlighter_stamp", "ja", "dev", "twocol_chart_fn", variant=4,
                dpi=150, jpeg_q=60, skew_deg=-5.0, highlighter=True, stamp="red", vignette=0.28, seed=305,
                notes="COMPOUND: -5 deg skew + highlighter + red seal + vignette"),
        DocSpec("d3_ja_cmp_dpi96_q25_table", "ja", "dev", "invoice_table", variant=5,
                dpi=96, jpeg_q=25, skew_deg=2.5, yellowed=0.20, seed=306,
                notes="COMPOUND: 96 DPI + JPEG Q=25 + skew + yellowed table"),
        DocSpec("d3_ja_cmp_hybrid_tr3_skew", "ja", "dev", "essay_chart_fn", variant=6,
                dpi=180, jpeg_q=76, skew_deg=2.5, yellowed=0.14, hybrid_tr3=True, seed=307,
                notes="COMPOUND HYBRID: 180 DPI + poisoned 3 Tr OCR + skew + yellowing"),
        DocSpec("d3_ja_cmp_crop_tight_seal", "ja", "dev", "invoice_table", variant=7,
                dpi=150, jpeg_q=65, margin_crop_pct=0.04, stamp="blue", sp_ratio=0.005, seed=308,
                notes="COMPOUND: Tight raster margin crop 4% + blue seal + salt-pepper noise"),

        # ==================== DEV: ZH-Hans (8) ====================
        DocSpec("d3_zh_hans_ctrl_150", "zh-Hans", "dev", "invoice_table", variant=0, dpi=150, jpeg_q=85, seed=401,
                notes="Single-axis ZH-Hans clean table control (150 DPI)"),
        DocSpec("d3_zh_hans_vignette_coffee", "zh-Hans", "dev", "essay_chart_fn", variant=1, dpi=150, vignette=0.40, coffee_ring=True, seed=402,
                notes="Dual-axis vignette lighting + coffee ring stain"),
        DocSpec("d3_zh_hans_cmp_keystone_vignette_hl", "zh-Hans", "dev", "essay_chart_fn", variant=2, vlm_stratified_16=True,
                dpi=150, jpeg_q=62, keystone=0.055, vignette=0.38, coffee_ring=True, highlighter=True, seed=403,
                notes="COMPOUND: Perspective keystone warp + vignette + coffee ring + highlighter"),
        DocSpec("d3_zh_hans_cmp_rot270_table_seal", "zh-Hans", "dev", "invoice_table", variant=3, vlm_stratified_16=True,
                dpi=150, jpeg_q=28, raster_rotate_deg=270, stamp="blue", gauss_sigma=5.0, seed=404,
                notes="COMPOUND: Raster 270 deg sideways table + blue oval seal + JPEG Q=28 + noise"),
        DocSpec("d3_zh_hans_cmp_hybrid_tr3_stamp", "zh-Hans", "dev", "invoice_table", variant=4, vlm_stratified_16=True,
                dpi=180, jpeg_q=76, yellowed=0.20, stamp="red", hybrid_tr3=True, seed=405,
                notes="COMPOUND HYBRID: 180 DPI + poisoned 3 Tr OCR + yellowed + red stamp"),
        DocSpec("d3_zh_hans_cmp_dpi96_q25_2col", "zh-Hans", "dev", "twocol_chart_fn", variant=5, vlm_stratified_16=True,
                dpi=96, jpeg_q=25, gauss_sigma=8.0, seed=406,
                notes="COMPOUND: Ultra-low 96 DPI + JPEG Q=25 + Gaussian noise + 2-col chart & footnote"),
        DocSpec("d3_zh_hans_cmp_twoup_ltr_crease", "zh-Hans", "dev", "twoup_ltr", variant=6,
                dpi=150, jpeg_q=60, gutter_shadow=0.45, fold_crease="h", bleed_through=0.18, seed=407,
                notes="COMPOUND: 2-up LTR + moderate gutter shadow + fold crease + bleed-through"),
        DocSpec("d3_zh_hans_cmp_fax_skew5", "zh-Hans", "dev", "essay_chart_fn", variant=7,
                dpi=120, binarize_fax=True, skew_deg=-5.0, sp_ratio=0.010, margin_crop_pct=0.03, seed=408,
                notes="COMPOUND: 1-bit fax + -5 deg skew + salt-pepper + margin crop"),

        # ==================== DEV: ZH-Hant (8) ====================
        DocSpec("d3_zh_hant_ctrl_180", "zh-Hant", "dev", "essay_chart_fn", variant=0, dpi=180, jpeg_q=85, seed=501,
                notes="Single-axis ZH-Hant clean control (180 DPI)"),
        DocSpec("d3_zh_hant_skew_pos5", "zh-Hant", "dev", "twocol_chart_fn", variant=1, dpi=150, skew_deg=5.0, seed=502,
                notes="Single-axis +5.0 deg skew"),
        DocSpec("d3_zh_hant_cmp_twoup_rtl_bleed_stamp", "zh-Hant", "dev", "twoup_rtl_vert", variant=2, vlm_stratified_16=True,
                dpi=150, jpeg_q=62, gutter_shadow=0.35, bleed_through=0.20, stamp="red", yellowed=0.25, seed=503,
                notes="COMPOUND: ZH-Hant RTL 2-up vertical-rl + gutter shadow + bleed-through + red stamp + yellowed"),
        DocSpec("d3_zh_hant_cmp_skew5_vignette_coffee_hl", "zh-Hant", "dev", "twocol_chart_fn", variant=3, vlm_stratified_16=True,
                dpi=120, jpeg_q=56, skew_deg=-5.0, vignette=0.36, coffee_ring=True, highlighter=True, seed=504,
                notes="COMPOUND: -5 deg skew + 120 DPI + vignette + coffee ring + highlighter"),
        DocSpec("d3_zh_hant_cmp_pdf_rot270_bleed", "zh-Hant", "dev", "invoice_table", variant=4,
                dpi=150, jpeg_q=64, pdf_rotate_deg=270, bleed_through=0.22, gauss_sigma=6.5, seed=505,
                notes="COMPOUND: PDF /Rotate 270 metadata + bleed-through + Gaussian noise"),
        DocSpec("d3_zh_hant_cmp_keystone_fax_crease", "zh-Hant", "dev", "essay_chart_fn", variant=5,
                dpi=120, binarize_fax=True, keystone=0.045, fold_crease="v", seed=506,
                notes="COMPOUND: Perspective keystone + 1-bit fax + vertical fold crease"),
        DocSpec("d3_zh_hant_cmp_hybrid_mixed_2p", "zh-Hant", "dev", "hybrid_mixed", variant=6,
                dpi=150, jpeg_q=62, skew_deg=2.5, yellowed=0.22, hybrid_tr3=True, seed=507,
                notes="COMPOUND 2p HYBRID: p1 poisoned 3 Tr OCR; p2 pure skewed yellowed scan"),
        DocSpec("d3_zh_hant_cmp_rot180_q25_crop", "zh-Hant", "dev", "invoice_table", variant=7,
                dpi=150, jpeg_q=25, raster_rotate_deg=180, margin_crop_pct=0.035, stamp="blue", seed=508,
                notes="COMPOUND: Raster 180 deg + JPEG Q=25 + margin crop + blue seal"),

        # ==================== TEST: KO (4) ====================
        DocSpec("d3_ko_test_ctrl_150", "ko", "test", "essay_chart_fn", variant=10, dpi=150, jpeg_q=85, seed=601),
        DocSpec("d3_ko_test_cmp_skew4_bleed_hl", "ko", "test", "twocol_chart_fn", variant=11, dpi=120, jpeg_q=50, skew_deg=-4.0, bleed_through=0.24, highlighter=True, yellowed=0.22, seed=602),
        DocSpec("d3_ko_test_cmp_twoup_ltr_dark", "ko", "test", "twoup_ltr", variant=12, dpi=150, jpeg_q=58, gutter_shadow=0.68, skew_deg=-2.5, yellowed=0.28, seed=603),
        DocSpec("d3_ko_test_cmp_hybrid_tr3_rot90", "ko", "test", "invoice_table", variant=13, dpi=180, jpeg_q=72, pdf_rotate_deg=90, hybrid_tr3=True, stamp="red", seed=604),

        # ==================== TEST: EN (4) ====================
        DocSpec("d3_en_test_ctrl_180", "en", "test", "essay_chart_fn", variant=10, dpi=180, jpeg_q=85, seed=701),
        DocSpec("d3_en_test_cmp_rot180_q25_stamp", "en", "test", "invoice_table", variant=11, dpi=150, jpeg_q=25, raster_rotate_deg=180, stamp="red", gauss_sigma=5.5, seed=702),
        DocSpec("d3_en_test_cmp_keystone_coffee_2col", "en", "test", "twocol_chart_fn", variant=12, dpi=120, jpeg_q=54, keystone=0.055, coffee_ring=True, vignette=0.35, seed=703),
        DocSpec("d3_en_test_cmp_fax_cropbox_table", "en", "test", "invoice_table", variant=13, dpi=120, binarize_fax=True, cropbox_clip_pct=0.09, sp_ratio=0.010, fold_crease="h", seed=704),

        # ==================== TEST: JA (4) ====================
        DocSpec("d3_ja_test_ctrl_150_ruby", "ja", "test", "essay_chart_fn", variant=10, dpi=150, jpeg_q=85, seed=801),
        DocSpec("d3_ja_test_cmp_twoup_rtl_dark_ruby", "ja", "test", "twoup_rtl_vert", variant=11, dpi=150, jpeg_q=55, gutter_shadow=0.65, skew_deg=-2.5, yellowed=0.32, seed=802),
        DocSpec("d3_ja_test_cmp_rot270_bleed_seal", "ja", "test", "invoice_table", variant=12, dpi=150, jpeg_q=28, raster_rotate_deg=270, bleed_through=0.22, stamp="blue", seed=803),
        DocSpec("d3_ja_test_cmp_hybrid_tr3_q28", "ja", "test", "essay_chart_fn", variant=13, dpi=180, jpeg_q=28, hybrid_tr3=True, yellowed=0.20, vignette=0.28, seed=804),

        # ==================== TEST: ZH-Hans (4) ====================
        DocSpec("d3_zh_hans_test_ctrl_180", "zh-Hans", "test", "invoice_table", variant=10, dpi=180, jpeg_q=85, seed=901),
        DocSpec("d3_zh_hans_test_cmp_dpi96_q25_crease", "zh-Hans", "test", "twocol_chart_fn", variant=11, dpi=96, jpeg_q=25, fold_crease="hv", gauss_sigma=7.0, seed=902),
        DocSpec("d3_zh_hans_test_cmp_skew5_vignette_stamp", "zh-Hans", "test", "essay_chart_fn", variant=12, dpi=120, jpeg_q=52, skew_deg=5.0, vignette=0.40, stamp="red", coffee_ring=True, seed=903),
        DocSpec("d3_zh_hans_test_cmp_multipage_blank", "zh-Hans", "test", "blank_noisy", variant=13, dpi=150, jpeg_q=58, bleed_through=0.18, yellowed=0.24, skew_deg=-2.5, seed=904),

        # ==================== TEST: ZH-Hant (4) ====================
        DocSpec("d3_zh_hant_test_ctrl_150", "zh-Hant", "test", "essay_chart_fn", variant=10, dpi=150, jpeg_q=85, seed=1001),
        DocSpec("d3_zh_hant_test_cmp_twoup_rtl_skew_bleed", "zh-Hant", "test", "twoup_rtl_vert", variant=11, dpi=150, jpeg_q=56, gutter_shadow=0.42, skew_deg=2.5, bleed_through=0.22, yellowed=0.28, seed=1002),
        DocSpec("d3_zh_hant_test_cmp_pdf_rot180_hl", "zh-Hant", "test", "twocol_chart_fn", variant=12, dpi=150, jpeg_q=60, pdf_rotate_deg=180, highlighter=True, vignette=0.30, seed=1003),
        DocSpec("d3_zh_hant_test_cmp_hybrid_tr3_fax", "zh-Hant", "test", "invoice_table", variant=13, dpi=120, binarize_fax=True, hybrid_tr3=True, sp_ratio=0.008, seed=1004),
    ]
    return specs


def verify_pdftotext_chars(pdf_path: Path) -> int:
    out = subprocess.check_output(["pdftotext", str(pdf_path), "-"], text=True, errors="replace")
    return len("".join(out.split()))


def main() -> None:
    init_fonts()
    DEV_DIR.mkdir(parents=True, exist_ok=True)
    TEST_DIR.mkdir(parents=True, exist_ok=True)

    specs = build_suite_specs()
    chromium_bin = find_chromium_executable()
    print(f"Generating {len(specs)} parametric optical-degradation PDFs using Chromium={chromium_bin}")

    manifest_entries: list[dict[str, Any]] = []
    pure_zero_ok = 0
    pure_total = 0
    hybrid_nonzero_ok = 0
    hybrid_total = 0
    compound_count = 0

    with sync_playwright() as pw:
        launch_kwargs: dict[str, Any] = {}
        if chromium_bin:
            launch_kwargs["executable_path"] = chromium_bin
        browser = pw.chromium.launch(**launch_kwargs)
        try:
            with tempfile.TemporaryDirectory() as tmp:
                tmp_dir = Path(tmp)
                for i, spec in enumerate(specs, start=1):
                    out_dir = DEV_DIR if spec.split == "dev" else TEST_DIR
                    out_pdf = out_dir / f"{spec.doc_id}.pdf"
                    gt_path = out_dir / f"{spec.doc_id}.ground_truth.json"

                    html, gt, is_landscape, bleed_lines = build_html_and_gt(spec)
                    base_size = A4_LANDSCAPE_PT if is_landscape else A4_PORTRAIT_PT

                    clean_pdf = tmp_dir / f"{spec.doc_id}_clean.pdf"
                    render_html_to_pdf(browser, html, clean_pdf, landscape=is_landscape)
                    raw_imgs = rasterize_all_pages(clean_pdf, dpi=spec.dpi)

                    # Guard against accidental trailing blank page from CSS min-height.
                    expected_pages = gt["pages"]
                    if len(raw_imgs) > expected_pages:
                        raw_imgs = raw_imgs[:expected_pages]
                    elif len(raw_imgs) < expected_pages and spec.archetype == "blank_noisy":
                        raw_imgs.append(Image.new("RGB", raw_imgs[0].size, (255, 255, 255)))

                    degraded_imgs: list[Image.Image] = []
                    for pidx, rimg in enumerate(raw_imgs):
                        is_blank_p = (pidx + 1) in gt["expected_blank_pages"]
                        degraded_imgs.append(degrade_page_image(rimg, spec, pidx, bleed_lines, is_blank_page=is_blank_p))

                    assemble_pdf(degraded_imgs, out_pdf, base_size, spec, gt)

                    # Verify text layer integrity.
                    native_chars = verify_pdftotext_chars(out_pdf)
                    if spec.hybrid_tr3:
                        hybrid_total += 1
                        if native_chars > 20:
                            hybrid_nonzero_ok += 1
                        else:
                            raise RuntimeError(f"Hybrid 3 Tr doc {spec.doc_id} missing text layer (chars={native_chars})")
                    else:
                        pure_total += 1
                        if native_chars == 0:
                            pure_zero_ok += 1
                        else:
                            raise RuntimeError(f"Pure scan doc {spec.doc_id} leaked native text (chars={native_chars})")

                    if gt["is_compound"]:
                        compound_count += 1

                    gt_path.write_text(json.dumps(gt, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")

                    entry = asdict(spec)
                    entry.update({
                        "track": "controlled_experiment",
                        "pdf_rel": str(out_pdf.relative_to(OUT_ROOT)),
                        "gt_rel": str(gt_path.relative_to(OUT_ROOT)),
                        "sha256": sha256_file(out_pdf),
                        "size_bytes": out_pdf.stat().st_size,
                        "pages": len(degraded_imgs),
                        "pdftotext_nonws_chars": native_chars,
                        "is_compound": gt["is_compound"],
                        "expected_blank_pages": gt["expected_blank_pages"],
                    })
                    manifest_entries.append(entry)
                    if i % 10 == 0 or i == len(specs):
                        print(f"  [{i:2d}/{len(specs)}] {spec.doc_id} ({spec.split}, {spec.lang}, chars={native_chars}, tags={len(spec.degradation_tags)})")
        finally:
            browser.close()

    manifest = {
        "suite": "layer_d3_scans_noise",
        "track": "controlled_experiment",
        "total_docs": len(manifest_entries),
        "dev_docs": sum(1 for e in manifest_entries if e["split"] == "dev"),
        "test_docs": sum(1 for e in manifest_entries if e["split"] == "test"),
        "pure_scan_docs": pure_total,
        "pure_scan_zero_char_verified": pure_zero_ok,
        "hybrid_tr3_docs": hybrid_total,
        "hybrid_tr3_nonzero_char_verified": hybrid_nonzero_ok,
        "compound_3plus_docs": compound_count,
        "vlm_stratified_16_ids": [e["doc_id"] for e in manifest_entries if e["vlm_stratified_16"]],
        "docs": manifest_entries,
    }
    (OUT_ROOT / "manifest.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(
        f"DONE: {manifest['total_docs']} docs ({manifest['dev_docs']} dev / {manifest['test_docs']} test), "
        f"pure_zero={pure_zero_ok}/{pure_total}, hybrid_tr3={hybrid_nonzero_ok}/{hybrid_total}, "
        f"compound_3plus={compound_count}, vlm_16={len(manifest['vlm_stratified_16_ids'])}"
    )


if __name__ == "__main__":
    main()
