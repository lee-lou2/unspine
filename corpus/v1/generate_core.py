#!/usr/bin/env python3
"""Generate 11 copyright-clean multilingual core PDFs + exact ground_truth.json files.

Outputs ONLY core fixtures (does NOT touch `adv_*` files owned by arch-cjk-edge or FROZEN.sha256):
  - corpus/v1/dev/:  ko_novel_essay, ko_tech_2col, en_arxiv_2col, en_tech_manual,
                     ja_ruby_article, zh_hans_finance
  - corpus/v1/test/: ko_headers_footnotes_test, en_magazine_mixed_test,
                     ja_tategaki_novel_test, zh_hant_book_test, en_scanned_multi_col_test

All text, charts, and layouts are 100% original synthetic content authored for benchmarking.
Uses Playwright Chromium (auto-discovering cached headless/Chrome binary) + Poppler + OpenCV/PIL.
"""

from __future__ import annotations

import glob
import io
import json
import os
import subprocess
import tempfile
from pathlib import Path
from typing import Any

import cv2
import numpy as np
from PIL import Image
from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parent
DEV_DIR = ROOT / "dev"
TEST_DIR = ROOT / "test"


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


BASE_CSS = """
  * { box-sizing: border-box; }
  body { margin: 0; color: #111827; font-size: 10.5pt; line-height: 1.55; }
  h1, h2, h3 { break-after: avoid; margin: 0.9em 0 0.35em; line-height: 1.25; }
  h1 { font-size: 17pt; }
  h2 { font-size: 13pt; border-bottom: 1px solid #d1d5db; padding-bottom: 2px; }
  h3 { font-size: 11pt; }
  p { margin: 0 0 0.65em; text-align: justify; }
  table { border-collapse: collapse; width: 100%; margin: 0.7em 0; font-size: 9pt; break-inside: avoid; }
  th, td { border: 1px solid #9ca3af; padding: 4px 6px; text-align: left; }
  th { background: #f3f4f6; font-weight: 700; }
  figure { margin: 0.8em 0; text-align: center; break-inside: avoid; }
  figure svg { max-width: 100%; height: auto; display: block; margin: 0 auto; }
  figcaption { font-size: 8.8pt; color: #374151; margin-top: 4px; text-align: center; }
  pre { background: #f3f4f6; border: 1px solid #e5e7eb; padding: 8px 10px; font-size: 8.5pt; line-height: 1.4; overflow-x: auto; border-radius: 4px; }
  code { font-family: "D2Coding", "Menlo", "Monaco", monospace; }
  blockquote { border-left: 3px solid #6b7280; margin: 0.7em 0; padding: 4px 12px; color: #374151; background: #f9fafb; }
  .two-col { column-count: 2; column-gap: 18pt; }
  .three-col { column-count: 3; column-gap: 14pt; }
  .span-all { column-span: all; }
  .sidebar { background: #eef2ff; border: 1px solid #c7d2fe; padding: 8px 10px; border-radius: 4px; font-size: 9pt; margin: 0.6em 0; break-inside: avoid; }
  .callout { background: #fef3c7; border-left: 4px solid #d97706; padding: 8px 10px; margin: 0.7em 0; font-size: 9.5pt; break-inside: avoid; }
  .footnotes { border-top: 1px solid #6b7280; margin-top: 1.2em; padding-top: 0.5em; font-size: 8.5pt; color: #374151; }
  .page-break { break-before: page; }
"""


def svg_bar_chart(title: str, labels: list[str], values: list[float], color: str = "#2563eb") -> str:
    w, h = 420, 175
    pad_l, pad_b, pad_t = 42, 34, 24
    chart_w = w - pad_l - 16
    chart_h = h - pad_b - pad_t
    vmax = max(values) * 1.15
    bar_w = chart_w / max(len(labels), 1) * 0.58
    step = chart_w / max(len(labels), 1)
    bars = []
    for i, (lbl, val) in enumerate(zip(labels, values)):
        bh = (val / vmax) * chart_h
        x = pad_l + i * step + (step - bar_w) / 2
        y = pad_t + chart_h - bh
        bars.append(f'<rect x="{x:.1f}" y="{y:.1f}" width="{bar_w:.1f}" height="{bh:.1f}" fill="{color}" rx="2"/>')
        bars.append(f'<text x="{x + bar_w/2:.1f}" y="{y - 4:.1f}" text-anchor="middle" font-size="8.5" fill="#111827">{val}</text>')
        bars.append(f'<text x="{x + bar_w/2:.1f}" y="{h - 16:.1f}" text-anchor="middle" font-size="8.5" fill="#374151">{lbl}</text>')
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">'
        f'<rect width="{w}" height="{h}" fill="#f9fafb" stroke="#d1d5db" rx="4"/>'
        f'<text x="{w/2}" y="15" text-anchor="middle" font-size="10" font-weight="700" fill="#111827">{title}</text>'
        f'<line x1="{pad_l}" y1="{pad_t}" x2="{pad_l}" y2="{pad_t + chart_h}" stroke="#6b7280"/>'
        f'<line x1="{pad_l}" y1="{pad_t + chart_h}" x2="{w - 16}" y2="{pad_t + chart_h}" stroke="#6b7280"/>'
        + "".join(bars)
        + "</svg>"
    )


def svg_line_chart(title: str, xs: list[str], ys: list[float], color: str = "#059669") -> str:
    w, h = 420, 165
    pad_l, pad_b, pad_t = 40, 32, 24
    cw, ch = w - pad_l - 18, h - pad_b - pad_t
    ymin, ymax = min(ys) * 0.85, max(ys) * 1.12
    pts = []
    dots = []
    for i, (xl, yv) in enumerate(zip(xs, ys)):
        x = pad_l + (i / max(len(xs) - 1, 1)) * cw
        y = pad_t + ch - ((yv - ymin) / max(ymax - ymin, 1e-6)) * ch
        pts.append(f"{x:.1f},{y:.1f}")
        dots.append(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="3.2" fill="{color}"/>')
        dots.append(f'<text x="{x:.1f}" y="{y - 6:.1f}" text-anchor="middle" font-size="8" fill="#111827">{yv}</text>')
        dots.append(f'<text x="{x:.1f}" y="{h - 14:.1f}" text-anchor="middle" font-size="8.5" fill="#374151">{xl}</text>')
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">'
        f'<rect width="{w}" height="{h}" fill="#f9fafb" stroke="#d1d5db" rx="4"/>'
        f'<text x="{w/2}" y="15" text-anchor="middle" font-size="10" font-weight="700" fill="#111827">{title}</text>'
        f'<line x1="{pad_l}" y1="{pad_t}" x2="{pad_l}" y2="{pad_t + ch}" stroke="#6b7280"/>'
        f'<line x1="{pad_l}" y1="{pad_t + ch}" x2="{w - 18}" y2="{pad_t + ch}" stroke="#6b7280"/>'
        f'<polyline points="{" ".join(pts)}" fill="none" stroke="{color}" stroke-width="2"/>'
        + "".join(dots)
        + "</svg>"
    )


def render_pdf(browser: Any, html: str, out_pdf: Path, header_text: str = "", footer_text: str = "", landscape: bool = False) -> int:
    page = browser.new_page()
    page.set_content(html, wait_until="load")
    pdf_opts: dict[str, Any] = {
        "path": str(out_pdf),
        "format": "A4",
        "landscape": landscape,
        "print_background": True,
        "margin": {"top": "20mm", "bottom": "20mm", "left": "16mm", "right": "16mm"},
    }
    if header_text or footer_text:
        pdf_opts["display_header_footer"] = True
        pdf_opts["header_template"] = (
            f'<div style="font-size:7.5pt;color:#6b7280;width:100%;text-align:center;font-family:sans-serif;">{header_text}</div>'
        )
        pdf_opts["footer_template"] = (
            f'<div style="font-size:7.5pt;color:#6b7280;width:100%;text-align:center;font-family:sans-serif;">'
            f'{footer_text} <span class="pageNumber"></span> / <span class="totalPages"></span></div>'
        )
    page.pdf(**pdf_opts)
    page.close()
    # Read actual PDF page count via Poppler pdfinfo.
    info = subprocess.check_output(["pdfinfo", str(out_pdf)], text=True)
    for line in info.splitlines():
        if line.startswith("Pages:"):
            return int(line.split(":", 1)[1].strip())
    return 1


def rasterize_and_skew_pdf(src_pdf: Path, dst_pdf: Path, dpi: int = 180, skew_deg: float = 1.6) -> int:
    with tempfile.TemporaryDirectory() as tmp:
        prefix = os.path.join(tmp, "page")
        subprocess.check_call(["pdftoppm", "-png", "-r", str(dpi), str(src_pdf), prefix])
        pngs = sorted(glob.glob(f"{prefix}-*.png"))
        rng = np.random.default_rng(20261219)
        pil_pages: list[Image.Image] = []
        for png in pngs:
            img = cv2.imread(png, cv2.IMREAD_COLOR)
            h, w = img.shape[:2]
            # Slight warm paper tint + subtle scan noise + deterministic skew rotation.
            tint = np.array([242, 246, 248], dtype=np.float32)
            blended = np.clip(img.astype(np.float32) * 0.94 + tint * 0.06, 0, 255)
            noise = rng.normal(0.0, 2.5, size=blended.shape).astype(np.float32)
            noisy = np.clip(blended + noise, 0, 255).astype(np.uint8)
            mat = cv2.getRotationMatrix2D((w / 2.0, h / 2.0), skew_deg, 0.98)
            rotated = cv2.warpAffine(noisy, mat, (w, h), borderValue=(245, 244, 240))
            rgb = cv2.cvtColor(rotated, cv2.COLOR_BGR2RGB)
            pil_pages.append(Image.fromarray(rgb))
        pil_pages[0].save(
            dst_pdf,
            "PDF",
            resolution=float(dpi),
            save_all=True,
            append_images=pil_pages[1:],
        )
        return len(pil_pages)


def write_gt(path: Path, gt: dict[str, Any]) -> None:
    path.write_text(json.dumps(gt, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def build_ko_novel_essay(browser: Any) -> None:
    doc_id = "ko_novel_essay"
    b1 = "골목 끝 책방의 오후"
    b2 = "장마가 그치고 난 다음 날, 낡은 목조 문틈으로 젖은 흙냄새가 천천히 스며들었다. 서가의 가장 아랫단에는 해마다 여름이면 다시 꺼내 읽는 얇은 수필집 세 권이 나란히 꽂혀 있었다."
    b3 = "“이 책은 아직도 안 팔렸네요?” 내가 묻자 주인은 안경을 고쳐 쓰며 짧게 웃었다. “팔리지 않아서 다행인 책도 있답니다. 손님이 올 때마다 내가 먼저 다시 읽게 되거든요.”"
    b4 = "1. 기억과 종이의 질감"
    b5 = "디지털 화면에서 문장을 읽을 때는 손가락이 유리를 스칠 뿐이지만, 종이책은 모서리의 닳음과 연필로 그은 희미한 밑줄로 시간을 기억한다. 2024년 겨울에 처음 기록한 짧은 메모가 2026년 여름의 문장 옆에서 다시 말을 걸어온다. 오래된 잉크 냄새가 사라지는 속도와 우리가 문장을 잊는 속도는 묘하게 닮아 있었다."
    b6 = "창밖에서는 버스가 정류장을 빠져나가며 낮은 진동을 남겼다. 주인은 작은 주전자에 물을 올려두고, 1988년에 찍힌 문고판 한 권을 꺼내 탁자 위에 조용히 내려놓았다. 페이지의 색이 누렇게 변했지만, 활자의 간격만큼은 어제 인쇄한 것처럼 단정했다."
    b7 = "2. 느린 문장이 남기는 것"
    b8 = "빠르게 요약된 정보는 곧바로 머릿속에서 흩어진다. 반면 한 문장을 두 번쯤 되새겨 읽게 만드는 글은 다음 날 아침에도 귓가에 남아 하루의 속도를 조금 늦추어 준다. 나는 계산을 마치고 얇은 수필집 한 권을 가방에 넣었다."

    html = f"""<!doctype html><html lang="ko"><head><meta charset="utf-8"><style>
      {BASE_CSS}
      body {{ font-family: "AppleMyungjo", "Noto Sans CJK KR", serif; font-size: 11.5pt; line-height: 1.8; }}
      h1 {{ text-align: center; margin-bottom: 1.2em; }}
    </style></head><body>
      <h1>{b1}</h1>
      <p>{b2}</p>
      <p>{b3}</p>
      <h2>{b4}</h2>
      <p>{b5}</p>
      <div class="page-break"></div>
      <p>{b6}</p>
      <h2>{b7}</h2>
      <p>{b8}</p>
    </body></html>"""
    pages = render_pdf(browser, html, DEV_DIR / f"{doc_id}.pdf", header_text="골목 끝 책방의 오후", footer_text="수필 선집 · ")
    write_gt(DEV_DIR / f"{doc_id}.ground_truth.json", {
        "doc_id": doc_id, "lang": "ko", "split": "dev", "pages": pages,
        "has_tables": False, "has_figures": False,
        "noise_items": [
            {"kind": "header", "text": "골목 끝 책방의 오후", "count": pages},
            {"kind": "pagenum", "regex": r"수필 선집 ·\s*\d+\s*/\s*\d+", "count": pages},
        ],
        "blocks": [
            {"id": "b1", "kind": "heading", "level": 1, "text": b1, "page": 1, "col": 0},
            {"id": "b2", "kind": "paragraph", "text": b2, "page": 1, "col": 0},
            {"id": "b3", "kind": "paragraph", "text": b3, "page": 1, "col": 0},
            {"id": "b4", "kind": "heading", "level": 2, "text": b4, "page": 1, "col": 0},
            {"id": "b5", "kind": "paragraph", "text": b5, "page": 1, "col": 0},
            {"id": "b6", "kind": "paragraph", "text": b6, "page": 2, "col": 0},
            {"id": "b7", "kind": "heading", "level": 2, "text": b7, "page": 2, "col": 0},
            {"id": "b8", "kind": "paragraph", "text": b8, "page": 2, "col": 0},
        ],
        "reading_order": ["b1", "b2", "b3", "b4", "b5", "b6", "b7", "b8"],
        "critical_tokens": ["2024", "2026", "1988"],
        "tables": [], "figures": [], "footnotes": [], "ruby_pairs": [], "assertions": [],
    })


def build_ko_tech_2col(browser: Any) -> None:
    doc_id = "ko_tech_2col"
    t1_html = (
        '<table><thead><tr><th rowspan="2">구성 요소</th><th colspan="2">처리 성능</th><th rowspan="2">메모리</th></tr>'
        '<tr><th>정확도</th><th>지연 시간</th></tr></thead>'
        '<tbody><tr><td>네이티브 추출</td><td>91.4%</td><td>42ms</td><td>18MB</td></tr>'
        '<tr><td>하이브리드 파이프라인</td><td>94.2%</td><td>1,280ms</td><td>64MB</td></tr>'
        '<tr><td>수동 검수 기준</td><td>99.1%</td><td>-</td><td>-</td></tr></tbody></table>'
    )
    t2_html = (
        '<table><thead><tr><th>언어</th><th>문서 수</th><th>NFC 오류</th></tr></thead>'
        '<tbody><tr><td>한국어</td><td>12</td><td>0</td></tr>'
        '<tr><td>일본어</td><td>8</td><td>0</td></tr>'
        '<tr><td>중국어</td><td>10</td><td>0</td></tr></tbody></table>'
    )
    fig1 = svg_bar_chart("파이프라인별 정확도 (%)", ["규칙 기반", "OCR 단독", "하이브리드"], [74.5, 86.2, 94.2], "#2563eb")
    fig2 = svg_line_chart("동시성별 처리량 (쪽/분)", ["c=1", "c=4", "c=8", "c=16"], [12.0, 38.5, 64.0, 82.4], "#059669")

    b1 = "분산 문서 변환 아키텍처 기술 보고서"
    b2 = "초록: 본 보고서는 2026-11-01 기준 다국어 PDF 문서를 의미 기반 EPUB3 구조로 변환하는 하이브리드 파이프라인의 정확도 94.2% 및 평균 지연 1,280ms 성능을 측정한다."
    b3 = "1. 배경 및 설계 목표"
    b4 = "기존 규칙 기반 변환기는 2단 논문과 복합 표에서 읽기 순서를 빈번하게 뒤섞는다. 본 시스템은 네이티브 텍스트 건강도를 먼저 진단하고, 손상된 영역에만 비전 모델을 선택적으로 호출해 비용을 절감한다."
    b5 = "2. 읽기 순서 복원"
    b6 = "좌측 단의 마지막 문장이 우측 단의 첫 문장보다 항상 먼저 직렬화되어야 한다. 제목과 초록처럼 두 단을 가로지르는 블록은 수평 대역 분리 기준으로 먼저 처리한다."
    b7 = "3. 실험 결과 요약"
    b8 = "복합 병합 헤더 표와 벡터 기반 막대 그래프에서도 하이브리드 파이프라인은 기존 방식 대비 높은 재현율을 보였다. 메모리 사용량은 최대 64MB 수준으로 제한된다."
    b9 = "4. 결론"
    b10 = "향후 다중 페이지 연속 표와 스캔본 품질 검증을 확장하여 v2.4 릴리스에서 한국어·일본어·중국어 일관성을 더욱 강화할 예정이다."
    cap1 = "그림 1. 파이프라인별 정확도 비교"
    cap2 = "그림 2. 동시 작업 수에 따른 처리량"

    html = f"""<!doctype html><html lang="ko"><head><meta charset="utf-8"><style>
      {BASE_CSS}
      body {{ font-family: "Noto Sans CJK KR", sans-serif; font-size: 9.5pt; line-height: 1.5; }}
    </style></head><body>
      <div class="two-col">
        <div class="span-all">
          <h1>{b1}</h1>
          <p><strong>{b2}</strong></p>
        </div>
        <h2>{b3}</h2>
        <p>{b4}</p>
        <figure>{fig1}<figcaption>{cap1}</figcaption></figure>
        <h2>{b5}</h2>
        <p>{b6}</p>
        <h2>{b7}</h2>
        <p>{b8}</p>
        {t1_html}
        <figure>{fig2}<figcaption>{cap2}</figcaption></figure>
        {t2_html}
        <h2>{b9}</h2>
        <p>{b10}</p>
      </div>
    </body></html>"""
    pages = render_pdf(browser, html, DEV_DIR / f"{doc_id}.pdf", header_text="2026 기술 보고서", footer_text="Tech Report v2.4 · ")
    write_gt(DEV_DIR / f"{doc_id}.ground_truth.json", {
        "doc_id": doc_id, "lang": "ko", "split": "dev", "pages": pages,
        "has_tables": True, "has_figures": True,
        "noise_items": [
            {"kind": "header", "text": "2026 기술 보고서", "count": pages},
            {"kind": "footer", "regex": r"Tech Report v2\.4 ·\s*\d+\s*/\s*\d+", "count": pages},
        ],
        "blocks": [
            {"id": "b1", "kind": "heading", "level": 1, "text": b1, "page": 1, "col": 0},
            {"id": "b2", "kind": "paragraph", "text": b2, "page": 1, "col": 0},
            {"id": "b3", "kind": "heading", "level": 2, "text": b3, "page": 1, "col": 1},
            {"id": "b4", "kind": "paragraph", "text": b4, "page": 1, "col": 1},
            {"id": "b5", "kind": "heading", "level": 2, "text": b5, "page": 1, "col": 1},
            {"id": "b6", "kind": "paragraph", "text": b6, "page": 1, "col": 2},
            {"id": "b7", "kind": "heading", "level": 2, "text": b7, "page": 1, "col": 2},
            {"id": "b8", "kind": "paragraph", "text": b8, "page": 1, "col": 2},
            {"id": "b9", "kind": "heading", "level": 2, "text": b9, "page": pages, "col": 2},
            {"id": "b10", "kind": "paragraph", "text": b10, "page": pages, "col": 2},
        ],
        "reading_order": ["b1", "b2", "b3", "b4", "b5", "b6", "b7", "b8", "b9", "b10"],
        "critical_tokens": ["94.2%", "1,280ms", "2026-11-01", "64MB", "91.4%"],
        "tables": [
            {"id": "t1", "html": t1_html, "cross_page": False},
            {"id": "t2", "html": t2_html, "cross_page": False},
        ],
        "figures": [
            {"id": "f1", "source_kind": "vector_path", "caption": cap1, "anchor_block": "b4"},
            {"id": "f2", "source_kind": "vector_path", "caption": cap2, "anchor_block": "b8"},
        ],
        "footnotes": [], "ruby_pairs": [],
        "assertions": [
            {"kind": "col_before", "a": "b4", "b": "b6"},
            {"kind": "col_before", "a": "b6", "b": "b10"},
        ],
    })


def build_en_arxiv_2col(browser: Any) -> None:
    doc_id = "en_arxiv_2col"
    t1_html = (
        '<table><thead><tr><th>Method</th><th>CER</th><th>TEDS</th><th>Cost/100p</th></tr></thead>'
        '<tbody><tr><td>Baseline-A</td><td>0.142</td><td>0.610</td><td>$0.00</td></tr>'
        '<tr><td>Hybrid-B</td><td>0.031</td><td>0.928</td><td>$0.14</td></tr>'
        '<tr><td>Oracle-C</td><td>0.012</td><td>0.965</td><td>$1.85</td></tr></tbody></table>'
    )
    fig1 = svg_line_chart("Validation Loss vs Epoch", ["E1", "E2", "E3", "E4", "E5"], [1.42, 0.91, 0.63, 0.48, 0.41], "#7c3aed")
    fig2 = svg_bar_chart("Latency Breakdown (ms/page)", ["Extract", "Plan", "Verify"], [18.0, 210.0, 145.0], "#0284c7")

    b1 = "Adaptive Layout Segmentation for Reflowable Electronic Books"
    b2 = "Abstract: We present a deterministic-first hybrid pipeline that routes clean born-digital pages away from heavy vision models, cutting median conversion cost by 78.5% while preserving table structure and reading order [1]."
    b3 = "1. Introduction"
    b4 = "Academic PDFs encode glyph positions rather than semantic trees. Naive linear extractors interleave columns, corrupt equations such as E = mc² + α_i, and detach figure captions from nearby references [2]. Our system scores per-font encoding health before deciding whether visual transcription is required."
    b5 = "2. Formulation"
    b6 = "Given a page divided into k blocks, the composite quality objective balances normalized edit similarity, recall-weighted Kendall tau, and tree-edit-distance table similarity. All evaluations use paired bootstrap resampling with 10,000 iterations."
    b7 = "3. Empirical Evaluation"
    b8 = "Table 1 summarizes core accuracy across multi-column documents. Hybrid-B achieves a CER of 0.031 and TEDS of 0.928 at $0.14 per 100 pages, reducing error relative to Baseline-A by over fourfold."
    b9 = "4. References"
    b10 = "[1] A. Patel and M. Kim. Deterministic Guards in Document Pipelines. 2025."
    b11 = "[2] H. Sato. Vertical Typography Extraction Benchmarks. 2026."
    cap1 = "Figure 1: Validation loss converging across five training epochs."
    cap2 = "Figure 2: Median latency contribution of each pipeline stage."

    html = f"""<!doctype html><html lang="en"><head><meta charset="utf-8"><style>
      {BASE_CSS}
      body {{ font-family: "Times New Roman", "Georgia", serif; font-size: 9.5pt; line-height: 1.45; }}
      table {{ border-left: none; border-right: none; }}
      th, td {{ border-left: none; border-right: none; border-top: 1px solid #111827; border-bottom: 1px solid #d1d5db; }}
      th {{ background: transparent; border-bottom: 1.5px solid #111827; }}
      .eq {{ text-align: center; font-style: italic; margin: 0.6em 0; }}
    </style></head><body>
      <div class="two-col">
        <div class="span-all">
          <h1>{b1}</h1>
          <p><em>{b2}</em></p>
        </div>
        <h2>{b3}</h2>
        <p>{b4}</p>
        <figure>{fig1}<figcaption>{cap1}</figcaption></figure>
        <h2>{b5}</h2>
        <p>{b6}</p>
        <div class="eq">L(x, y) = 0.28·M₁ + 0.18·M₂ + 0.18·M₃ + 0.14·M₄ &nbsp;&nbsp;(1)</div>
        <h2>{b7}</h2>
        <p>{b8}</p>
        {t1_html}
        <figure>{fig2}<figcaption>{cap2}</figcaption></figure>
        <h2>{b9}</h2>
        <p>{b10}</p>
        <p>{b11}</p>
      </div>
    </body></html>"""
    pages = render_pdf(browser, html, DEV_DIR / f"{doc_id}.pdf", header_text="Preprint · arXiv-style Synthetic", footer_text="Page ")
    write_gt(DEV_DIR / f"{doc_id}.ground_truth.json", {
        "doc_id": doc_id, "lang": "en", "split": "dev", "pages": pages,
        "has_tables": True, "has_figures": True,
        "noise_items": [
            {"kind": "header", "text": "Preprint · arXiv-style Synthetic", "count": pages},
            {"kind": "pagenum", "regex": r"Page\s+\d+\s*/\s*\d+", "count": pages},
        ],
        "blocks": [
            {"id": "b1", "kind": "heading", "level": 1, "text": b1, "page": 1, "col": 0},
            {"id": "b2", "kind": "paragraph", "text": b2, "page": 1, "col": 0},
            {"id": "b3", "kind": "heading", "level": 2, "text": b3, "page": 1, "col": 1},
            {"id": "b4", "kind": "paragraph", "text": b4, "page": 1, "col": 1},
            {"id": "b5", "kind": "heading", "level": 2, "text": b5, "page": 1, "col": 1},
            {"id": "b6", "kind": "paragraph", "text": b6, "page": 1, "col": 2},
            {"id": "b7", "kind": "heading", "level": 2, "text": b7, "page": 1, "col": 2},
            {"id": "b8", "kind": "paragraph", "text": b8, "page": 1, "col": 2},
            {"id": "b9", "kind": "heading", "level": 2, "text": b9, "page": pages, "col": 2},
            {"id": "b10", "kind": "paragraph", "text": b10, "page": pages, "col": 2},
            {"id": "b11", "kind": "paragraph", "text": b11, "page": pages, "col": 2},
        ],
        "reading_order": ["b1", "b2", "b3", "b4", "b5", "b6", "b7", "b8", "b9", "b10", "b11"],
        "critical_tokens": ["78.5%", "0.031", "0.928", "$0.14", "10,000", "[1]", "[2]"],
        "tables": [{"id": "t1", "html": t1_html, "cross_page": False}],
        "figures": [
            {"id": "f1", "source_kind": "vector_path", "caption": cap1, "anchor_block": "b4"},
            {"id": "f2", "source_kind": "vector_path", "caption": cap2, "anchor_block": "b8"},
        ],
        "footnotes": [], "ruby_pairs": [],
        "assertions": [
            {"kind": "col_before", "a": "b4", "b": "b6"},
            {"kind": "col_before", "a": "b8", "b": "b10"},
        ],
    })


def build_en_tech_manual(browser: Any) -> None:
    doc_id = "en_tech_manual"
    code_rust = (
        "fn normalize_page(raw: &str) -> String {\n"
        "    if raw.is_empty() {\n"
        "        return String::new();\n"
        "    }\n"
        "    raw.trim().to_string()\n"
        "}"
    )
    t1_html = (
        '<table><thead><tr><th>Flag</th><th>Default</th><th>Description</th></tr></thead>'
        '<tbody><tr><td>--preset</td><td>balanced</td><td>Select quality/cost preset</td></tr>'
        '<tr><td>--max-cost</td><td>5.00</td><td>Abort cleanly above USD cap</td></tr>'
        '<tr><td>--dry-run</td><td>false</td><td>Inspect PDF with zero API calls</td></tr></tbody></table>'
    )
    b1 = "CLI Reference Manual"
    b2 = "This manual documents the architectural design and configuration contract for the converter CLI. Official docs live at https://example.org/docs/cli and support requests go to help@example.org."
    b3 = "1. Quickstart Example"
    b4 = "Run the pipeline with --dry-run first to inspect font encoding health, column counts, and estimated spend before sending any pages to an external endpoint."
    b5 = "Warning: Never commit API keys or internal proxy endpoints inside public configuration files. Use environment variables for secrets."
    b6 = "2. Configuration Flags"
    b7 = "The table below lists the primary runtime switches accepted by the convert subcommand."

    html = f"""<!doctype html><html lang="en"><head><meta charset="utf-8"><style>
      {BASE_CSS}
      body {{ font-family: "Helvetica Neue", Arial, sans-serif; font-size: 10pt; }}
    </style></head><body>
      <h1>{b1}</h1>
      <p>{b2}</p>
      <h2>{b3}</h2>
      <p>{b4}</p>
      <pre><code>{code_rust}</code></pre>
      <div class="callout">{b5}</div>
      <h2>{b6}</h2>
      <p>{b7}</p>
      {t1_html}
    </body></html>"""
    pages = render_pdf(browser, html, DEV_DIR / f"{doc_id}.pdf", header_text="Converter CLI Manual", footer_text="Rev 2026-12 · ")
    write_gt(DEV_DIR / f"{doc_id}.ground_truth.json", {
        "doc_id": doc_id, "lang": "en", "split": "dev", "pages": pages,
        "has_tables": True, "has_figures": False,
        "noise_items": [
            {"kind": "header", "text": "Converter CLI Manual", "count": pages},
            {"kind": "footer", "regex": r"Rev 2026-12 ·\s*\d+\s*/\s*\d+", "count": pages},
        ],
        "blocks": [
            {"id": "b1", "kind": "heading", "level": 1, "text": b1, "page": 1, "col": 0},
            {"id": "b2", "kind": "paragraph", "text": b2, "page": 1, "col": 0},
            {"id": "b3", "kind": "heading", "level": 2, "text": b3, "page": 1, "col": 0},
            {"id": "b4", "kind": "paragraph", "text": b4, "page": 1, "col": 0},
            {"id": "c1", "kind": "code_block", "text": code_rust, "page": 1, "col": 0},
            {"id": "b5", "kind": "callout", "text": b5, "page": 1, "col": 0},
            {"id": "b6", "kind": "heading", "level": 2, "text": b6, "page": 1, "col": 0},
            {"id": "b7", "kind": "paragraph", "text": b7, "page": 1, "col": 0},
        ],
        "reading_order": ["b1", "b2", "b3", "b4", "c1", "b5", "b6", "b7"],
        "critical_tokens": ["https://example.org/docs/cli", "help@example.org", "5.00"],
        "tables": [{"id": "t1", "html": t1_html, "cross_page": False}],
        "figures": [], "footnotes": [], "ruby_pairs": [], "assertions": [],
    })


def build_ja_ruby_article(browser: Any) -> None:
    doc_id = "ja_ruby_article"
    b1 = "電子書籍の組版と文字認識"
    p1_html = (
        '<ruby>東京<rp>(</rp><rt>とうきょう</rt><rp>)</rp></ruby>の研究室では、'
        '<ruby>日本語<rp>(</rp><rt>にほんご</rt><rp>)</rp></ruby>の'
        '<ruby>文書<rp>(</rp><rt>ぶんしょ</rt><rp>)</rp></ruby>を美しく電子化する試みが続いている。'
        '特に<ruby>振仮名<rp>(</rp><rt>ふりがな</rt><rp>)</rp></ruby>と本文を正確に分離することが重要である。'
    )
    b2 = "東京の研究室では、日本語の文書を美しく電子化する試みが続いている。特に振仮名と本文を正確に分離することが重要である。"
    b3 = "1. 改行と空白の処理"
    b4 = "英語とは異なり、漢字やかなの間には折り返しによる空白を挿入してはならない。句読点の前後に余分な空白が混入すると、可読性が著しく低下する。"
    b5 = "2. 混在文字の評価"
    p3_html = (
        '2026年の検証では、UTF-8および<ruby>正規化<rp>(</rp><rt>せいきか</rt><rp>)</rp></ruby>の適用により、'
        '文字誤り率を3.2%以下へ抑えることを目標としている。'
    )
    b6 = "2026年の検証では、UTF-8および正規化の適用により、文字誤り率を3.2%以下へ抑えることを目標としている。"

    html = f"""<!doctype html><html lang="ja"><head><meta charset="utf-8"><style>
      {BASE_CSS}
      body {{ font-family: "Noto Sans CJK JP", "Hiragino Mincho ProN", sans-serif; font-size: 11pt; line-height: 1.9; }}
      rt {{ font-size: 0.52em; color: #374151; }}
    </style></head><body>
      <h1>{b1}</h1>
      <p>{p1_html}</p>
      <h2>{b3}</h2>
      <p>{b4}</p>
      <h2>{b5}</h2>
      <p>{p3_html}</p>
    </body></html>"""
    pages = render_pdf(browser, html, DEV_DIR / f"{doc_id}.pdf", header_text="電子組版研究ノート", footer_text="第1号 · ")
    write_gt(DEV_DIR / f"{doc_id}.ground_truth.json", {
        "doc_id": doc_id, "lang": "ja", "split": "dev", "pages": pages,
        "has_tables": False, "has_figures": False,
        "noise_items": [
            {"kind": "header", "text": "電子組版研究ノート", "count": pages},
            {"kind": "footer", "regex": r"第1号 ·\s*\d+\s*/\s*\d+", "count": pages},
        ],
        "blocks": [
            {"id": "b1", "kind": "heading", "level": 1, "text": b1, "page": 1, "col": 0},
            {"id": "b2", "kind": "paragraph", "text": b2, "page": 1, "col": 0},
            {"id": "b3", "kind": "heading", "level": 2, "text": b3, "page": 1, "col": 0},
            {"id": "b4", "kind": "paragraph", "text": b4, "page": 1, "col": 0},
            {"id": "b5", "kind": "heading", "level": 2, "text": b5, "page": 1, "col": 0},
            {"id": "b6", "kind": "paragraph", "text": b6, "page": 1, "col": 0},
        ],
        "reading_order": ["b1", "b2", "b3", "b4", "b5", "b6"],
        "critical_tokens": ["2026", "3.2%"],
        "tables": [], "figures": [], "footnotes": [],
        "ruby_pairs": [
            {"base": "東京", "rt": "とうきょう"},
            {"base": "日本語", "rt": "にほんご"},
            {"base": "文書", "rt": "ぶんしょ"},
            {"base": "振仮名", "rt": "ふりがな"},
            {"base": "正規化", "rt": "せいきか"},
        ],
        "assertions": [],
    })


def build_zh_hans_finance(browser: Any) -> None:
    doc_id = "zh_hans_finance"
    t1_html = (
        '<table><thead><tr><th rowspan="2">业务分部</th><th colspan="2">营收 (百万元)</th><th rowspan="2">同比变化</th></tr>'
        '<tr><th>2025年</th><th>2026年</th></tr></thead>'
        '<tbody><tr><td>云端服务</td><td>¥980.2</td><td>¥1,240.5</td><td>+26.6%</td></tr>'
        '<tr><td>智能终端</td><td>¥640.0</td><td>¥758.0</td><td>+18.4%</td></tr>'
        '<tr><td>其他调整</td><td>(120.4)</td><td>(312.8)</td><td>-</td></tr>'
        '<tr><td>合计</td><td>¥1,499.8</td><td>¥1,685.7</td><td>+12.4%</td></tr></tbody></table>'
    )
    fig1 = svg_bar_chart("各分部2026年营收 (百万元)", ["云端服务", "智能终端", "合计"], [1240.5, 758.0, 1685.7], "#dc2626")
    b1 = "2026年第三季度财务简报"
    b2 = "本报告为合成测试文档，用于验证简体中文财务报表中的数字保真度、合并单元格还原以及跨行无空格连接规则。报告期总营收达到¥1,685.7百万元，同比增长12.4%。"
    b3 = "1. 分部业绩概览"
    b4 = "云端服务持续保持高速增长，营收由¥980.2百万元提升至¥1,240.5百万元。其他调整项录得负数(312.8)百万元，须在表格解析中保留括号负号语义。"
    cap1 = "图1. 2026年第三季度分部营收对比"
    b5 = "2. 风险提示"
    b6 = "所有数据均为虚构示例数据，不构成任何投资建议。财务数字在OCR或视觉模型转录时严禁发生小数点偏移或位数丢失。"

    html = f"""<!doctype html><html lang="zh-Hans"><head><meta charset="utf-8"><style>
      {BASE_CSS}
      body {{ font-family: "Noto Sans CJK SC", "Heiti SC", sans-serif; font-size: 10pt; line-height: 1.6; }}
      th, td {{ border-left: none; border-right: none; }}
    </style></head><body>
      <h1>{b1}</h1>
      <p>{b2}</p>
      <h2>{b3}</h2>
      <p>{b4}</p>
      {t1_html}
      <figure>{fig1}<figcaption>{cap1}</figcaption></figure>
      <h2>{b5}</h2>
      <p>{b6}</p>
    </body></html>"""
    pages = render_pdf(browser, html, DEV_DIR / f"{doc_id}.pdf", header_text="合成季度财务简报", footer_text="仅供参考 · ")
    write_gt(DEV_DIR / f"{doc_id}.ground_truth.json", {
        "doc_id": doc_id, "lang": "zh_hans", "split": "dev", "pages": pages,
        "has_tables": True, "has_figures": True,
        "noise_items": [
            {"kind": "header", "text": "合成季度财务简报", "count": pages},
            {"kind": "footer", "regex": r"仅供参考 ·\s*\d+\s*/\s*\d+", "count": pages},
        ],
        "blocks": [
            {"id": "b1", "kind": "heading", "level": 1, "text": b1, "page": 1, "col": 0},
            {"id": "b2", "kind": "paragraph", "text": b2, "page": 1, "col": 0},
            {"id": "b3", "kind": "heading", "level": 2, "text": b3, "page": 1, "col": 0},
            {"id": "b4", "kind": "paragraph", "text": b4, "page": 1, "col": 0},
            {"id": "b5", "kind": "heading", "level": 2, "text": b5, "page": 1, "col": 0},
            {"id": "b6", "kind": "paragraph", "text": b6, "page": 1, "col": 0},
        ],
        "reading_order": ["b1", "b2", "b3", "b4", "b5", "b6"],
        "critical_tokens": ["¥1,685.7", "¥1,240.5", "¥980.2", "12.4%", "18.4%", "312.8"],
        "tables": [{"id": "t1", "html": t1_html, "cross_page": False}],
        "figures": [{"id": "f1", "source_kind": "vector_path", "caption": cap1, "anchor_block": "b4"}],
        "footnotes": [], "ruby_pairs": [], "assertions": [],
    })


# ---------------- FROZEN TEST SPLIT ----------------


def build_ko_headers_footnotes_test(browser: Any) -> None:
    doc_id = "ko_headers_footnotes_test"
    fig1 = svg_line_chart("연도별 전자책 이용률 (%)", ["2022", "2023", "2024", "2025", "2026"], [34.2, 39.8, 46.5, 52.1, 58.7], "#0f766e")
    b1 = "디지털 출판 접근성 정책 연구"
    b2 = "공공 문서와 학술 자료의 전자책 전환은 시각장애인 및 모바일 독자의 접근성을 크게 높인다. 특히 각주와 머리말이 본문 문장을 가로지르지 않도록 분리해야 한다."
    b3 = "1. 각주 및 페이지 경계"
    b4 = "독립적인 각주 연결은 전자책 단말기에서 팝업 주석으로 동작해야 하며, 본문 검색 품질을 해치지 않아야 한다. 2026년 기준 조사 대상의 58.7%가 모바일 리더로 문서를 읽는다."
    b5 = "2. 그림과 캡션 결합"
    b6 = "아래 그림은 지난 5년간 이용률 상승 추세를 요약한다. 변환기가 캡션을 그림과 떨어뜨려 장 끝에 몰아두면 독자는 맥락을 놓치게 된다."
    cap1 = "그림 1. 연도별 전자책 이용률 추이"
    fn1 = "1) 표본은 가상으로 구성된 테스트 데이터이며 실제 통계가 아니다."
    fn2 = "2) 각주는 반드시 본문 문단 외부의 별도 주석 영역으로 배치한다."

    html = f"""<!doctype html><html lang="ko"><head><meta charset="utf-8"><style>
      {BASE_CSS}
      body {{ font-family: "Noto Sans CJK KR", sans-serif; font-size: 10.2pt; line-height: 1.65; }}
      sup {{ font-size: 0.7em; }}
    </style></head><body>
      <h1>{b1}</h1>
      <p>공공 문서와 학술 자료의 전자책 전환은 시각장애인 및 모바일 독자의 접근성을 크게 높인다.<sup>1)</sup> 특히 각주와 머리말이 본문 문장을 가로지르지 않도록 분리해야 한다.</p>
      <h2>{b3}</h2>
      <p>독립적인 각주 연결은 전자책 단말기에서 팝업 주석으로 동작해야 하며, 본문 검색 품질을 해치지 않아야 한다.<sup>2)</sup> 2026년 기준 조사 대상의 58.7%가 모바일 리더로 문서를 읽는다.</p>
      <div class="footnotes"><p>{fn1}</p><p>{fn2}</p></div>
      <div class="page-break"></div>
      <h2>{b5}</h2>
      <p>{b6}</p>
      <figure>{fig1}<figcaption>{cap1}</figcaption></figure>
    </body></html>"""
    pages = render_pdf(browser, html, TEST_DIR / f"{doc_id}.pdf", header_text="디지털 접근성 연구 시리즈", footer_text="정책 보고서 제4권 · ")
    write_gt(TEST_DIR / f"{doc_id}.ground_truth.json", {
        "doc_id": doc_id, "lang": "ko", "split": "test", "pages": pages,
        "has_tables": False, "has_figures": True,
        "noise_items": [
            {"kind": "header", "text": "디지털 접근성 연구 시리즈", "count": pages},
            {"kind": "footer", "regex": r"정책 보고서 제4권 ·\s*\d+\s*/\s*\d+", "count": pages},
        ],
        "blocks": [
            {"id": "b1", "kind": "heading", "level": 1, "text": b1, "page": 1, "col": 0},
            {"id": "b2", "kind": "paragraph", "text": b2, "page": 1, "col": 0},
            {"id": "b3", "kind": "heading", "level": 2, "text": b3, "page": 1, "col": 0},
            {"id": "b4", "kind": "paragraph", "text": b4, "page": 1, "col": 0},
            {"id": "b5", "kind": "heading", "level": 2, "text": b5, "page": 2, "col": 0},
            {"id": "b6", "kind": "paragraph", "text": b6, "page": 2, "col": 0},
        ],
        "reading_order": ["b1", "b2", "b3", "b4", "b5", "b6"],
        "critical_tokens": ["2026", "58.7%"],
        "tables": [],
        "figures": [{"id": "f1", "source_kind": "vector_path", "caption": cap1, "anchor_block": "b6"}],
        "footnotes": [
            {"id": "fn1", "text": fn1},
            {"id": "fn2", "text": fn2},
        ],
        "ruby_pairs": [], "assertions": [],
    })


def build_en_magazine_mixed_test(browser: Any) -> None:
    doc_id = "en_magazine_mixed_test"
    fig1 = svg_bar_chart("Reader Survey Preferences (%)", ["EPUB3", "PDF", "Print"], [61.5, 22.0, 16.5], "#db2777")
    b1 = "Designing Calm Reading Environments"
    b2 = "Long-form reading thrives when typography adapts gracefully to screen width instead of shrinking rigid print margins onto pocket devices. Over 61.5% of surveyed readers preferred reflowable EPUB3 for commute reading."
    b3 = "Sidebar: Three Golden Rules — Keep line lengths near 60 characters, preserve high contrast in dark mode, and never break a sentence across a floating sidebar."
    b4 = "Modern magazines mix hero headlines, pull quotes, two-column narratives, and three-column digests. Extracting them cleanly requires knowing when a shaded box is tangential commentary versus core prose."
    b5 = "Field tests conducted in 2026 show that isolating sidebars boosts reading-order accuracy by 28.4 points compared to naive left-to-right scanning."
    cap1 = "Figure 1: Commuter format preference from our synthetic survey."

    html = f"""<!doctype html><html lang="en"><head><meta charset="utf-8"><style>
      {BASE_CSS}
      body {{ font-family: Georgia, serif; font-size: 9.8pt; }}
      .dropcap::first-letter {{ font-size: 28pt; float: left; line-height: 0.9; padding-right: 5px; font-weight: 700; }}
    </style></head><body>
      <h1>{b1}</h1>
      <div class="two-col">
        <p class="dropcap">{b2}</p>
        <div class="sidebar"><strong>{b3}</strong></div>
        <p>{b4}</p>
        <p>{b5}</p>
      </div>
      <figure>{fig1}<figcaption>{cap1}</figcaption></figure>
    </body></html>"""
    pages = render_pdf(browser, html, TEST_DIR / f"{doc_id}.pdf", header_text="Field Journal Magazine", footer_text="Issue 19 · ")
    write_gt(TEST_DIR / f"{doc_id}.ground_truth.json", {
        "doc_id": doc_id, "lang": "en", "split": "test", "pages": pages,
        "has_tables": False, "has_figures": True,
        "noise_items": [
            {"kind": "header", "text": "Field Journal Magazine", "count": pages},
            {"kind": "footer", "regex": r"Issue 19 ·\s*\d+\s*/\s*\d+", "count": pages},
        ],
        "blocks": [
            {"id": "b1", "kind": "heading", "level": 1, "text": b1, "page": 1, "col": 0},
            {"id": "b2", "kind": "paragraph", "text": b2, "page": 1, "col": 1},
            {"id": "b3", "kind": "callout", "text": b3, "page": 1, "col": 1},
            {"id": "b4", "kind": "paragraph", "text": b4, "page": 1, "col": 2},
            {"id": "b5", "kind": "paragraph", "text": b5, "page": 1, "col": 2},
        ],
        "reading_order": ["b1", "b2", "b3", "b4", "b5"],
        "critical_tokens": ["61.5%", "2026", "28.4"],
        "tables": [],
        "figures": [{"id": "f1", "source_kind": "vector_path", "caption": cap1, "anchor_block": "b5"}],
        "footnotes": [], "ruby_pairs": [], "assertions": [],
    })


def build_ja_tategaki_novel_test(browser: Any) -> None:
    doc_id = "ja_tategaki_novel_test"
    b1 = "冬の港町"
    p1_html = (
        '<ruby>朝霧<rp>(</rp><rt>あさぎり</rt><rp>)</rp></ruby>が晴れると、'
        '石畳の坂道から潮の香りが漂ってきた。'
        '時計は午前<span class="tcy">12</span>時を指していた。'
    )
    b2 = "朝霧が晴れると、石畳の坂道から潮の香りが漂ってきた。時計は午前12時を指していた。"
    p2_html = (
        '「本当に船は出るのか？」と彼は呟いた。'
        '波止場の<ruby>灯台<rp>(</rp><rt>とうだい</rt><rp>)</rp></ruby>は静かに光り、'
        '遠い沖合には白い帆が一つだけ揺れていた<span class="tcy">!!</span>'
    )
    b3 = "「本当に船は出るのか？」と彼は呟いた。波止場の灯台は静かに光り、遠い沖合には白い帆が一つだけ揺れていた!!"
    b4 = "長い冬のあいだ、町の人々は手紙の束を大切にしまい込んで春を待った。海風がページをめくるたび、古い記憶が少しずつよみがえる。"

    html = f"""<!doctype html><html lang="ja"><head><meta charset="utf-8"><style>
      {BASE_CSS}
      html, body {{ margin: 0; padding: 12pt; height: 100%; }}
      .tategaki {{
        writing-mode: vertical-rl;
        -webkit-writing-mode: vertical-rl;
        font-family: "Hiragino Mincho ProN", "Noto Sans CJK JP", serif;
        font-size: 13pt;
        line-height: 2.0;
        height: 520pt;
        width: 100%;
      }}
      .tategaki h1 {{ font-size: 18pt; margin-left: 20pt; border: none; }}
      .tcy {{ text-combine-upright: all; }}
      rt {{ font-size: 0.48em; }}
    </style></head><body>
      <div class="tategaki">
        <h1>{b1}</h1>
        <p>{p1_html}</p>
        <p>{p2_html}</p>
        <p>{b4}</p>
      </div>
    </body></html>"""
    pages = render_pdf(browser, html, TEST_DIR / f"{doc_id}.pdf", footer_text="縦書き試験 · ")
    write_gt(TEST_DIR / f"{doc_id}.ground_truth.json", {
        "doc_id": doc_id, "lang": "ja", "split": "test", "pages": pages,
        "has_tables": False, "has_figures": False,
        "noise_items": [{"kind": "footer", "regex": r"縦書き試験 ·\s*\d+\s*/\s*\d+", "count": pages}],
        "blocks": [
            {"id": "b1", "kind": "heading", "level": 1, "text": b1, "page": 1, "col": 0},
            {"id": "b2", "kind": "paragraph", "text": b2, "page": 1, "col": 0},
            {"id": "b3", "kind": "paragraph", "text": b3, "page": 1, "col": 0},
            {"id": "b4", "kind": "paragraph", "text": b4, "page": 1, "col": 0},
        ],
        "reading_order": ["b1", "b2", "b3", "b4"],
        "critical_tokens": ["12"],
        "tables": [], "figures": [], "footnotes": [],
        "ruby_pairs": [
            {"base": "朝霧", "rt": "あさぎり"},
            {"base": "灯台", "rt": "とうだい"},
        ],
        "assertions": [{"kind": "col_before", "a": "b1", "b": "b4"}],
    })


def build_zh_hant_book_test(browser: Any) -> None:
    doc_id = "zh_hant_book_test"
    b1 = "繁體中文書籍排版與轉換"
    b2 = "在學習與研究領域中，繁體中文文獻的字體與語意保存極為關鍵。任何自動轉換工具都不應擅自將「體書學國語點會對經過這為說發開關問機實業無與從裡來後見長門簡」改寫為簡體字形。"
    b3 = "「好的排版，能讓讀者在長時間閱讀後依然感到從容。」"
    b4 = "1. 全形標點與註腳"
    b5 = "全形逗號、句號與引號應當維持原始位置，不應在漢字之間插入多餘的半形空白。2026年的測試基準專門記錄繁簡漂移數量。"
    fn1 = "1. 此章節為合成測試文本，不含任何受版權保護之內容。"

    html = f"""<!doctype html><html lang="zh-Hant"><head><meta charset="utf-8"><style>
      {BASE_CSS}
      body {{ font-family: "Noto Sans CJK TC", "Heiti TC", sans-serif; font-size: 11pt; line-height: 1.75; }}
    </style></head><body>
      <h1>{b1}</h1>
      <p>{b2}</p>
      <blockquote>{b3}</blockquote>
      <h2>{b4}</h2>
      <p>{b5}<sup>1</sup></p>
      <div class="footnotes"><p>{fn1}</p></div>
    </body></html>"""
    pages = render_pdf(browser, html, TEST_DIR / f"{doc_id}.pdf", header_text="繁體排版基準測試", footer_text="第一章 · ")
    write_gt(TEST_DIR / f"{doc_id}.ground_truth.json", {
        "doc_id": doc_id, "lang": "zh_hant", "split": "test", "pages": pages,
        "has_tables": False, "has_figures": False,
        "noise_items": [
            {"kind": "header", "text": "繁體排版基準測試", "count": pages},
            {"kind": "footer", "regex": r"第一章 ·\s*\d+\s*/\s*\d+", "count": pages},
        ],
        "blocks": [
            {"id": "b1", "kind": "heading", "level": 1, "text": b1, "page": 1, "col": 0},
            {"id": "b2", "kind": "paragraph", "text": b2, "page": 1, "col": 0},
            {"id": "b3", "kind": "blockquote", "text": b3, "page": 1, "col": 0},
            {"id": "b4", "kind": "heading", "level": 2, "text": b4, "page": 1, "col": 0},
            {"id": "b5", "kind": "paragraph", "text": b5, "page": 1, "col": 0},
        ],
        "reading_order": ["b1", "b2", "b3", "b4", "b5"],
        "critical_tokens": ["2026"],
        "tables": [], "figures": [],
        "footnotes": [{"id": "fn1", "text": fn1}],
        "ruby_pairs": [], "assertions": [],
    })


def build_en_scanned_multi_col_test(browser: Any) -> None:
    doc_id = "en_scanned_multi_col_test"
    b1 = "Archival Scan Recovery Study"
    b2 = "This document is intentionally rasterized at 180 DPI and rotated by 1.6 degrees to verify zero-native-text OCR and multi-column reading order recovery."
    b3 = "1. Left Column Findings"
    b4 = "Legacy archives frequently contain tilted scans with subtle paper tint and background grain. Extractors relying solely on embedded PDF text streams emit zero characters on this fixture."
    b5 = "2. Right Column Summary"
    b6 = "Recovered precision reached 93.8% across 240 sampled blocks in the 2026 evaluation cycle. Preserving reading order between Column 1 and Column 2 remains the primary challenge."

    html = f"""<!doctype html><html lang="en"><head><meta charset="utf-8"><style>
      {BASE_CSS}
      body {{ font-family: "Times New Roman", Georgia, serif; font-size: 11pt; line-height: 1.55; }}
    </style></head><body>
      <div class="two-col">
        <div class="span-all">
          <h1>{b1}</h1>
          <p>{b2}</p>
        </div>
        <h2>{b3}</h2>
        <p>{b4}</p>
        <h2>{b5}</h2>
        <p>{b6}</p>
      </div>
    </body></html>"""
    with tempfile.TemporaryDirectory() as tmp:
        raw_pdf = Path(tmp) / "raw.pdf"
        render_pdf(browser, html, raw_pdf, header_text="Scanned Archive Benchmark")
        pages = rasterize_and_skew_pdf(raw_pdf, TEST_DIR / f"{doc_id}.pdf", dpi=180, skew_deg=1.6)

    write_gt(TEST_DIR / f"{doc_id}.ground_truth.json", {
        "doc_id": doc_id, "lang": "en", "split": "test", "pages": pages,
        "has_tables": False, "has_figures": False,
        "noise_items": [{"kind": "header", "text": "Scanned Archive Benchmark", "count": pages}],
        "blocks": [
            {"id": "b1", "kind": "heading", "level": 1, "text": b1, "page": 1, "col": 0},
            {"id": "b2", "kind": "paragraph", "text": b2, "page": 1, "col": 0},
            {"id": "b3", "kind": "heading", "level": 2, "text": b3, "page": 1, "col": 1},
            {"id": "b4", "kind": "paragraph", "text": b4, "page": 1, "col": 1},
            {"id": "b5", "kind": "heading", "level": 2, "text": b5, "page": 1, "col": 2},
            {"id": "b6", "kind": "paragraph", "text": b6, "page": 1, "col": 2},
        ],
        "reading_order": ["b1", "b2", "b3", "b4", "b5", "b6"],
        "critical_tokens": ["180", "93.8%", "240", "2026"],
        "tables": [], "figures": [], "footnotes": [], "ruby_pairs": [],
        "assertions": [{"kind": "col_before", "a": "b4", "b": "b6"}],
    })


def verify_generated() -> None:
    scanned = TEST_DIR / "en_scanned_multi_col_test.pdf"
    txt = subprocess.check_output(["pdftotext", str(scanned), "-"], text=True).strip()
    assert len(txt) == 0, f"expected 0 native chars on scanned PDF, got {len(txt)}"
    print("OK: en_scanned_multi_col_test.pdf has 0 native text chars (pure rasterized scan)")


def main() -> None:
    DEV_DIR.mkdir(parents=True, exist_ok=True)
    TEST_DIR.mkdir(parents=True, exist_ok=True)
    exe = find_chromium_executable()
    launch_kwargs = {"executable_path": exe} if exe else {}
    with sync_playwright() as p:
        browser = p.chromium.launch(**launch_kwargs)
        print(f"Using Chromium {browser.version} ({exe or 'default'})")
        # dev/ (6)
        build_ko_novel_essay(browser)
        build_ko_tech_2col(browser)
        build_en_arxiv_2col(browser)
        build_en_tech_manual(browser)
        build_ja_ruby_article(browser)
        build_zh_hans_finance(browser)
        # test/ (5)
        build_ko_headers_footnotes_test(browser)
        build_en_magazine_mixed_test(browser)
        build_ja_tategaki_novel_test(browser)
        build_zh_hant_book_test(browser)
        build_en_scanned_multi_col_test(browser)
        browser.close()
    verify_generated()
    print("Generated 11 core fixtures (6 dev, 5 test).")


if __name__ == "__main__":
    main()
