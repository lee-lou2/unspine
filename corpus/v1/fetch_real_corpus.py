#!/usr/bin/env python3
"""Reproducibly download, slice, verify, and freeze 8 real-world copyright-clean test PDFs.

All 8 sources are explicitly licensed **CC BY 4.0** (verified on authoritative landing pages):
  - KO (digital): KDCA Public Health Weekly Report PHWR.2025.18.11suppl.5 (p.1)
  - KO (scan):    Zenodo 10.5281/zenodo.22795712 (p.1, rasterized 190 DPI + 1.2° skew)
  - EN (digital): arXiv:2603.04205v2 Real5-OmniDocBench (p.1)
  - EN (scan):    arXiv:2502.18443v3 olmOCR (p.1, rasterized 190 DPI + 1.1° skew)
  - JA (digital): J-STAGE jnlp/33/2/33_591 Ruri (p.1)
  - JA (scan):    J-STAGE jnlp/30/4/30_1128 NLP2024 essay (p.1, rasterized 190 DPI + 1.3° skew)
  - ZH-Hans (digital): Zenodo 10.5281/zenodo.23323276 遗忘的边界 (p.16)
  - ZH-Hant (scan):    Zenodo 10.5281/zenodo.23104146 重新概念化人工智慧治理 (p.1, 190 DPI + 1.0° skew)

Downloaded PDFs land in `corpus/v1/test-real/*.pdf` (intended to be gitignored — do NOT commit).
Ground-truth JSON files land in `corpus/v1/test-real/*.ground_truth.json`.
Freezes all 16 files into `corpus/v1/FROZEN_REAL.sha256`.
"""

from __future__ import annotations

import hashlib
import json
import os
import subprocess
import tempfile
from pathlib import Path
from typing import Any

import cv2
import numpy as np
import requests
from PIL import Image
from pypdf import PdfReader, PdfWriter

ROOT = Path(__file__).resolve().parent
OUT_DIR = ROOT / "test-real"
FROZEN_PATH = ROOT / "FROZEN_REAL.sha256"

HEADERS = {
    "User-Agent": "unspine-corpus-fetcher/0.1 (+https://github.com/lee-lou2/unspine)"
}


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def download_pdf(url: str, dst: Path, expected_sha256: str | None = None) -> str:
    r = requests.get(url, headers=HEADERS, timeout=60, allow_redirects=True)
    r.raise_for_status()
    if r.content[:5] != b"%PDF-":
        raise RuntimeError(f"Expected PDF bytes from {url}, got {r.headers.get('Content-Type')}")
    dst.write_bytes(r.content)
    actual = sha256_file(dst)
    if expected_sha256 and actual != expected_sha256:
        raise RuntimeError(f"SHA-256 mismatch for {url}: expected {expected_sha256}, got {actual}")
    return actual


def slice_pdf_pages(src: Path, dst: Path, pages_1idx: list[int]) -> None:
    reader = PdfReader(str(src))
    writer = PdfWriter()
    for p in pages_1idx:
        writer.add_page(reader.pages[p - 1])
    with open(dst, "wb") as f:
        writer.write(f)


def rasterize_scan(src: Path, dst: Path, dpi: int, skew_deg: float, seed: int) -> None:
    with tempfile.TemporaryDirectory() as tmp:
        prefix = os.path.join(tmp, "p")
        subprocess.check_call(["pdftoppm", "-png", "-r", str(dpi), str(src), prefix])
        pngs = sorted(Path(tmp).glob("p-*.png"))
        rng = np.random.default_rng(seed)
        pil_pages: list[Image.Image] = []
        for png in pngs:
            img = cv2.imread(str(png), cv2.IMREAD_COLOR)
            h, w = img.shape[:2]
            tint = np.array([242, 245, 247], dtype=np.float32)
            blended = np.clip(img.astype(np.float32) * 0.95 + tint * 0.05, 0, 255)
            noise = rng.normal(0.0, 2.0, size=blended.shape).astype(np.float32)
            noisy = np.clip(blended + noise, 0, 255).astype(np.uint8)
            mat = cv2.getRotationMatrix2D((w / 2.0, h / 2.0), skew_deg, 0.985)
            rotated = cv2.warpAffine(noisy, mat, (w, h), borderValue=(245, 244, 240))
            rgb = cv2.cvtColor(rotated, cv2.COLOR_BGR2RGB)
            pil_pages.append(Image.fromarray(rgb))
        pil_pages[0].save(
            dst,
            "PDF",
            resolution=float(dpi),
            save_all=True,
            append_images=pil_pages[1:],
        )


def pdf_info_and_text(pdf_path: Path) -> tuple[int, int]:
    info = subprocess.check_output(["pdfinfo", str(pdf_path)], text=True, stderr=subprocess.DEVNULL)
    pages = next(int(line.split(":", 1)[1].strip()) for line in info.splitlines() if line.startswith("Pages:"))
    txt = subprocess.check_output(["pdftotext", str(pdf_path), "-"], text=True, stderr=subprocess.DEVNULL)
    return pages, len(txt.strip())


def build_specs() -> list[dict[str, Any]]:
    return [
        {
            "doc_id": "real_ko_phwr_digital",
            "source_url": "https://www.phwr.org/journal/download_pdf.php?doi=10.56786/PHWR.2025.18.11suppl.5",
            "landing_url": "https://www.phwr.org/journal/view.html?doi=10.56786/PHWR.2025.18.11suppl.5",
            "license": "CC BY 4.0",
            "source_sha256": "463115aa458088e9",
            "pages_1idx": [1],
            "scan": None,
            "gt": {
                "doc_id": "real_ko_phwr_digital",
                "lang": "ko",
                "split": "test-real",
                "pages": 1,
                "has_tables": False,
                "has_figures": False,
                "noise_items": [
                    {"kind": "header", "text": "eISSN 2586-0860", "count": 1},
                    {"kind": "footer", "text": "Vol 18, No 11 Supplement, 2025", "count": 1},
                    {"kind": "pagenum", "regex": r"\bS55\b", "count": 1},
                ],
                "blocks": [
                    {"id": "b1", "kind": "heading", "level": 1, "text": "2023년 국제 결핵 발생 현황", "page": 1, "col": 0},
                    {"id": "b2", "kind": "paragraph", "text": "이혜원, 김진선, 김지은, 박영준 / 질병관리청 감염병정책국 결핵정책과", "page": 1, "col": 0},
                    {"id": "b3", "kind": "heading", "level": 2, "text": "초록", "page": 1, "col": 0},
                    {"id": "b4", "kind": "paragraph", "text": "목적: 결핵은 공기를 통해 결핵균이 전파되어 발병하며, 최소 6개월 이상의 장기 치료가 필요한 감염병이다. 전 세계 인구의 약 4분의 1이 결핵균에 감염된 것으로 추정되며, 2023년 기준 전 세계에서 1,080만 명의 결핵환자가 발생했다. 본 원고는 세계보건기구(World Health Organization, WHO)가 2024년 10월에 발간한 「국제 결핵 연례보고서 2024 (Global Tuberculosis Report 2024)」를 바탕으로, 2023년 기준 전 세계 경제협력개발기구(Organisation for Economic Co-operation and Development, OECD) 회원국, 그리고 우리나라의 결핵 현황을 기술하고자 한다.", "page": 1, "col": 0},
                    {"id": "b5", "kind": "paragraph", "text": "방법: 전 세계 결핵 현황은 「국제 결핵 연례보고서 2024」에서 발췌하였으며, WHO가 각국의 결핵 지표를 추정‧산출한 데이터를 WHO 웹사이트에서 내려받아 분석하였다.", "page": 1, "col": 0},
                    {"id": "b6", "kind": "paragraph", "text": "결과: 2023년 전 세계 결핵 발생자 수는 1,080만 명(인구 10만 명당 134명)으로 2022년(1,070만 명) 대비 0.9% 증가하였으며, 결핵 사망자 수는 125만 명으로 2022년(132만 명) 대비 5.3% 감소하였다. WHO가 추정한 2023년 우리나라의 결핵 발생률은 인구 10만 명당 38명, 결핵 사망률은 인구 10만 명당 3명으로, OECD 38개 회원국 중 결핵 발생률 2위, 결핵 사망률 5위로 나타났다.", "page": 1, "col": 0},
                    {"id": "b7", "kind": "paragraph", "text": "결론: 전 세계적으로 「WHO 결핵 퇴치 전략 (WHO End TB strategy)」의 중간 목표인 ‘2015년 대비 2025년까지 전 세계 결핵 발생률 50% 감소, 결핵 사망자 수 75% 감소’에 따라, 우리나라는 2023년 결핵 발생률이 2015년 대비 51.9% 감소하여 중간 목표를 달성하였다. 반면, 결핵 사망자 수는 같은 기간 44.4% 감소에 그쳤고, 초고령 사회로 진입한 상황에서 결핵환자 중 65세 이상 고령층 비중이 증가하고 있다. 이에 따라, 고령층에서 결핵을 조기 발견하고 적기에 치료‧관리하는 정책을 지속적으로 강화할 필요가 있다.", "page": 1, "col": 0},
                    {"id": "b8", "kind": "paragraph", "text": "주요 검색어: 결핵; 세계보건기구; 감시; 발생; 사망률", "page": 1, "col": 0},
                    {"id": "b9", "kind": "heading", "level": 2, "text": "서론", "page": 1, "col": 1},
                    {"id": "b10", "kind": "paragraph", "text": "결핵은 공기를 통해 결핵균(Mycobacterium tuberculosis)이 전파되어 발병하는 감염병으로, 평균적으로 6개월 이상 규칙적으로 항결핵약제를 복용하면 완치가 가능한 것으로 알려져 있다[1]. 전 세계 인구의 약 4분의 1이 결핵균에 감염된 것으로 추정되며, 이 중 약 5%는 감염 후 2년 이내, 추가로 5%는 평생에 걸쳐 결핵으로 발병할 가능성이 있다[1]. 결", "page": 1, "col": 1},
                ],
                "reading_order": ["b1", "b2", "b3", "b4", "b5", "b6", "b7", "b8", "b9", "b10"],
                "critical_tokens": ["1,080", "1,070", "0.9%", "5.3%", "51.9%", "44.4%", "65", "2023"],
                "tables": [],
                "figures": [],
                "footnotes": [
                    {"id": "fn1", "text": "Corresponding author: 박영준, Tel: +82-43-719-7310, E-mail: pahmun@korea.kr"},
                    {"id": "fn2", "text": "이 저자들은 본 연구에서 공동 제1저자로 기여하였음."},
                ],
                "ruby_pairs": [],
                "assertions": [{"kind": "present", "text": "결핵균(Mycobacterium tuberculosis)이 전파되어 발병하는 감염병으로"}],
            },
        },
        {
            "doc_id": "real_ko_rrf_scan",
            "source_url": "https://zenodo.org/records/22795713/files/03_KR_RRF.pdf",
            "landing_url": "https://doi.org/10.5281/zenodo.22795712",
            "license": "CC BY 4.0",
            "source_sha256": "ff3217a0b8b0eda7",
            "pages_1idx": [1],
            "scan": {"dpi": 190, "skew_deg": 1.2, "seed": 20261},
            "gt": {
                "doc_id": "real_ko_rrf_scan",
                "lang": "ko",
                "split": "test-real",
                "pages": 1,
                "has_tables": False,
                "has_figures": False,
                "noise_items": [
                    {"kind": "footer", "text": "RRF | v1.0 | 2026-09-16 | Technical preprint", "count": 1},
                ],
                "blocks": [
                    {"id": "b1", "kind": "heading", "level": 1, "text": "프로토콜에 결속된 관계반응지문과 보류 가능한 비교", "page": 1, "col": 0},
                    {"id": "b2", "kind": "paragraph", "text": "LEEHYEONSEUNG (이현승) | ORCID: 0009-0008-5337-8257", "page": 1, "col": 0},
                    {"id": "b3", "kind": "paragraph", "text": "기술 프리프린트 | 버전 1.0 | 2026-09-16", "page": 1, "col": 0},
                    {"id": "b4", "kind": "heading", "level": 2, "text": "초록", "page": 1, "col": 0},
                    {"id": "b5", "kind": "paragraph", "text": "본 보고서는 명시적인 계측 프로토콜 아래 다채널 반응을 기록하는 제한된 참조 구현을 제시한다. 개체 후보, 상태 후보, 반응 비교를 분리하고 관측되지 않은 복귀시간을 0으로 바꾸지 않는다. 저자 측 재실행에서 합성 구현 검사 25건이 통과했다. 별도 공개 배터리 자료의 탐색적 재계산에서는 27셀·9군의 기존 저장 수치를 재현했다. 어느 결과도 실제 개체 식별 정확도, 인과효과 또는 관계 특징의 추가 효용을 입증하지 않는다. 발표 검토에서 확인한 두 구현 한계도 공개한다. 보정은 후보별 반경이 아닌 공통 반경 하나를 사용하며, 별도 반응 비교 함수는 장치·교정 식별자 일치 검사를 수행하지 않는다. 본 연구는 검증된 산업 진단 제품이 아니라 재현 검토와 후속 독립 평가를 위한 자료이다.", "page": 1, "col": 0},
                    {"id": "b6", "kind": "heading", "level": 2, "text": "1. 연구 범위와 선행연구", "page": 1, "col": 0},
                    {"id": "b7", "kind": "paragraph", "text": "미등록 입력의 거부는 기존 연구 주제이며 OpenMax가 한 예이다[1]. 본 참조 구현은 OpenMax를 구현하거나 그 실험을 재현한 것이 아니며 동일한 보증을 주장하지 않는다. 현재 기여는 점검 가능한 프로토콜, 과제 구분, 제한된 동작과 한계의 재현 기록이다. 지문은 조건부 반응 기록을 뜻하며 모든 물체의 고유한 측정 서명을 증명한다는 뜻이 아니다.", "page": 1, "col": 0},
                    {"id": "b8", "kind": "paragraph", "text": "두 근거 흐름을 분리한다. A는 개체별 이득과 지연을 의도적으로 부여한 합성 신호를 사용한다. B는 Luh·Blank의 외부 배터리 자료 중 선택한 부분집합을 사용한다[2,3]. 배터리 계산은 직사각형 자극 개체 판정기를 실행한 것이 아니며 해당 판정기의 물리 검증이 아니다.", "page": 1, "col": 0},
                    {"id": "b9", "kind": "heading", "level": 2, "text": "2. 입력 계약", "page": 1, "col": 0},
                    {"id": "b10", "kind": "paragraph", "text": "참조 프로토콜은 동기화된 등간격 채널과 하나의 직사각형 자극을 사용한다. 시간은 -20~120초, 간격은 1초, 자극 시작은 0초, 종료는 40초, 명목 진폭은 1이다. 각 구간에 최소 5개 표본을 요구한다. 이는 예제 설정이지 보편적인 물리 조건이 아니다.", "page": 1, "col": 0},
                    {"id": "b11", "kind": "paragraph", "text": "프로토콜에는 채널명·단위·분해능·시간 규약·자극 허용편차·온도범위·비교 문턱을 기록한다. 세션 기록에는 세션·날짜·장치·교정·자료 유형 및 시간·채널·자극 수치 배열의 해시가 있다. 프로토콜 변경은 프로토콜 해시를 변경한다. 해시와 메타데이터는 센서 진품, 교정의 진실 또는 실험 독립성을 인증하지 않는다. 등록·보정·시험 분리 검사는 날짜·세션·원자료 해시를 사용한다.", "page": 1, "col": 0},
                ],
                "reading_order": ["b1", "b2", "b3", "b4", "b5", "b6", "b7", "b8", "b9", "b10", "b11"],
                "critical_tokens": ["2026-09-16", "25", "27", "9", "120", "40", "[1]", "[2,3]"],
                "tables": [],
                "figures": [],
                "footnotes": [],
                "ruby_pairs": [],
                "assertions": [],
            },
        },
        {
            "doc_id": "real_en_omnidocbench_digital",
            "source_url": "https://arxiv.org/pdf/2603.04205",
            "landing_url": "https://arxiv.org/abs/2603.04205",
            "license": "CC BY 4.0",
            "source_sha256": "ea3a656329d2e6ea",
            "pages_1idx": [1],
            "scan": None,
            "gt": {
                "doc_id": "real_en_omnidocbench_digital",
                "lang": "en",
                "split": "test-real",
                "pages": 1,
                "has_tables": False,
                "has_figures": False,
                "noise_items": [
                    {"kind": "watermark", "text": "arXiv:2603.04205v2", "count": 1},
                ],
                "blocks": [
                    {"id": "b1", "kind": "heading", "level": 1, "text": "Real5-OmniDocBench: A Full-Scale Physical Reconstruction Benchmark for Robust Document Parsing in the Wild", "page": 1, "col": 0},
                    {"id": "b2", "kind": "paragraph", "text": "Cheng Cui, Changda Zhou, Ziyue Gao, Xueqing Wang, Tingquan Gao, Jing Tang, Yi Liu / PaddlePaddle Team, Baidu Inc.; The Hong Kong University of Science and Technology (Guangzhou) / paddleocr@baidu.com", "page": 1, "col": 0},
                    {"id": "b3", "kind": "heading", "level": 2, "text": "Abstract", "page": 1, "col": 0},
                    {"id": "b4", "kind": "paragraph", "text": "While Vision-Language Models (VLMs) achieve near-perfect scores on digital document benchmarks like OmniDocBench, their performance in the unpredictable physical world remains largely unknown due to the lack of controlled yet realistic evaluations. We introduce Real5-OmniDocBench, the first benchmark that performs a full-scale, one-to-one physical reconstruction of the entire OmniDocBench v1.5 (1,355 images) across five critical real-world scenarios: Scanning, Warping, Screen-Photography, Illumination, and Skew. Unlike prior benchmark that either lack digital correspondence or employ partial sampling, our complete ground-truth mapping enables, for the first time, rigorous factor-wise attribution of performance degradation-allowing us to pinpoint whether failures stem from geometric distortions, optical artifacts, or model limitations. Our benchmark establishes a challenging new standard for the community, demonstrating that the “reality gap” in document parsing is far from closed, and provides a diagnostic tool to guide the development of truly resilient document intelligence.", "page": 1, "col": 0},
                    {"id": "b5", "kind": "heading", "level": 2, "text": "1. Introduction", "page": 1, "col": 0},
                    {"id": "b6", "kind": "paragraph", "text": "Document parsing, defined as the task of transforming unstructured document images into structured formats such as Markdown and LaTeX, has become a critical benchmark for evaluating the fine-grained visual reasoning capabilities of Vision-Language Models (VLMs). Recent progress has been largely driven by high-quality benchmarks like OmniDocBench [1], which provide precise annotations across diverse document types and enable standardized evaluation. However, these benchmarks predominantly rely on “born-digital” documents captured under ideal, distortion-free conditions. The uncomfortable truth is that a model scoring extremely high on OmniDocBench today might fail catastrophically when faced with real-world documents, such as a page curved by a book spine, a receipt photographed under a desk lamp, or a screenshot corrupted by moiré patterns.", "page": 1, "col": 0},
                ],
                "reading_order": ["b1", "b2", "b3", "b4", "b5", "b6"],
                "critical_tokens": ["1,355", "1.5", "[1]", "paddleocr@baidu.com"],
                "tables": [],
                "figures": [],
                "footnotes": [
                    {"id": "fn1", "text": "The dataset is publicly available at: https://huggingface.co/datasets/PaddlePaddle/Real5-OmniDocBench"},
                ],
                "ruby_pairs": [],
                "assertions": [{"kind": "absent", "text": "arXiv:2603.04205v2"}],
            },
        },
        {
            "doc_id": "real_en_olmocr_scan",
            "source_url": "https://arxiv.org/pdf/2502.18443",
            "landing_url": "https://arxiv.org/abs/2502.18443",
            "license": "CC BY 4.0",
            "source_sha256": "630a0fe6a3914d81",
            "pages_1idx": [1],
            "scan": {"dpi": 190, "skew_deg": 1.1, "seed": 20262},
            "gt": {
                "doc_id": "real_en_olmocr_scan",
                "lang": "en",
                "split": "test-real",
                "pages": 1,
                "has_tables": False,
                "has_figures": True,
                "noise_items": [
                    {"kind": "watermark", "text": "arXiv:2502.18443v3", "count": 1},
                ],
                "blocks": [
                    {"id": "b1", "kind": "heading", "level": 1, "text": "olmOCR: Unlocking Trillions of Tokens in PDFs with Vision Language Models", "page": 1, "col": 0},
                    {"id": "b2", "kind": "paragraph", "text": "Jake Poznanski, Aman Rangapur, Jon Borchardt, Jason Dunkelberger, Regan Huff, Daniel Lin, Christopher Wilhelm, Kyle Lo, Luca Soldaini / Allen Institute for AI, Seattle, USA", "page": 1, "col": 0},
                    {"id": "b3", "kind": "heading", "level": 2, "text": "Abstract", "page": 1, "col": 0},
                    {"id": "b4", "kind": "paragraph", "text": "PDF documents have the potential to provide trillions of novel, high-quality tokens for training language models. However, these documents come in a diversity of types with differing formats and visual layouts that pose a challenge when attempting to extract and faithfully represent the underlying content for language model use. Traditional open source tools often produce lower quality extractions compared to vision language models (VLMs), but reliance on the best VLMs can be prohibitively costly (e.g., over $6,240 USD per million PDF pages for GPT-4o) or infeasible if the PDFs cannot be sent to proprietary APIs. We present olmOCR, an open-source toolkit for processing PDFs into clean, linearized plain text in natural reading order while preserving structured content like sections, tables, lists, equations, and more. Our toolkit runs a fine-tuned 7B vision language model (VLM) trained on olmOCR-mix-0225, a sample of 260,000 pages from over 100,000 crawled PDFs with diverse properties, including graphics, handwritten text and poor quality scans. olmOCR is optimized for large-scale batch processing, able to scale flexibly to different hardware setups and can convert a million PDF pages for only $176 USD. To aid comparison with existing systems, we also introduce olmOCR-Bench, a curated set of 1,400 PDFs capturing many content types that remain challenging even for the best tools and VLMs, including formulas, tables, tiny fonts, old scans, and more. We find olmOCR outperforms even top VLMs including GPT-4o, Gemini Flash 2 and Qwen-2.5-VL. We openly release all components of olmOCR: our fine-tuned VLM model, training code and data, an efficient inference pipeline that supports vLLM and SGLang backends, and benchmark olmOCR-Bench.", "page": 1, "col": 0},
                ],
                "reading_order": ["b1", "b2", "b3", "b4"],
                "critical_tokens": ["$6,240", "$176", "260,000", "100,000", "1,400"],
                "tables": [],
                "figures": [
                    {"id": "f1", "source_kind": "mixed", "caption": "Prompt with document anchoring / Original PDF file / Generated Markdown file", "anchor_block": "b2"},
                ],
                "footnotes": [],
                "ruby_pairs": [],
                "assertions": [{"kind": "absent", "text": "arXiv:2502.18443v3"}],
            },
        },
        {
            "doc_id": "real_ja_ruri_digital",
            "source_url": "https://www.jstage.jst.go.jp/article/jnlp/33/2/33_591/_pdf",
            "landing_url": "https://www.jstage.jst.go.jp/article/jnlp/33/2/33_591/_article/-char/ja",
            "license": "CC BY 4.0",
            "source_sha256": "beda5fae76983c77",
            "pages_1idx": [1],
            "scan": None,
            "gt": {
                "doc_id": "real_ja_ruri_digital",
                "lang": "ja",
                "split": "test-real",
                "pages": 1,
                "has_tables": False,
                "has_figures": False,
                "noise_items": [
                    {"kind": "footer", "text": "Licensed under CC BY 4.0", "count": 1},
                ],
                "blocks": [
                    {"id": "b1", "kind": "heading", "level": 1, "text": "Ruri：日本語に特化した汎用テキスト埋め込みモデル", "page": 1, "col": 0},
                    {"id": "b2", "kind": "paragraph", "text": "塚越 駿・笹野 遼平", "page": 1, "col": 0},
                    {"id": "b3", "kind": "paragraph", "text": "近年，英語や多言語の汎用的なテキスト埋め込みモデルの開発が盛んに行われている．しかし，日本語を対象としたモデル開発の取り組みは限定的であり，その理由としてはデータセットの不足やモデル開発のための知見が少ないことが挙げられる．本稿では，日本語汎用テキスト埋め込みモデル Ruri を開発し，その過程について述べる．具体的には，訓練データの不足を補うための大規模言語モデルによる合成データセット構築，対照事前学習によるベースモデルの訓練，そして高品質データを用いた微調整について説明する．構築したテキスト埋め込みモデル Ruri は，日本語テキスト埋め込みのベンチマークにおいて既存のモデルを上回る性能を達成した．", "page": 1, "col": 0},
                    {"id": "b4", "kind": "paragraph", "text": "キーワード：テキスト埋め込み，文埋め込み，文ベクトル", "page": 1, "col": 0},
                    {"id": "b5", "kind": "heading", "level": 2, "text": "Ruri: Japanese General Text Embeddings", "page": 1, "col": 0},
                    {"id": "b6", "kind": "paragraph", "text": "Hayato Tsukagoshi and Ryohei Sasano", "page": 1, "col": 0},
                    {"id": "b7", "kind": "paragraph", "text": "In recent years, there has been active development of general-purpose text embedding models for English and multilingual settings. However, efforts to develop such models for Japanese remain limited, primarily due to the lack of suitable datasets and limited practical know-how for model development. In this paper, we present the development of Ruri, a general-purpose Japanese text embedding model, and describe the process behind it. Specifically, we explain how we construct synthetic datasets using large language models to compensate for the scarcity of training data, train a base model via contrastive pre-training, and subsequently fine-tune it on high-quality data. The resulting text embedding model, Ruri, achieves performance that surpasses existing models on benchmarks for Japanese text embeddings.", "page": 1, "col": 0},
                    {"id": "b8", "kind": "paragraph", "text": "Key Words: Text Embedding, Sentence Embedding, Sentence Vector", "page": 1, "col": 0},
                    {"id": "b9", "kind": "heading", "level": 2, "text": "1 はじめに", "page": 1, "col": 0},
                    {"id": "b10", "kind": "paragraph", "text": "テキスト埋め込みは，検索拡張生成や類似文書検索などのタスクで広く利用されており，特に近年は多様なデータセットで学習した汎用的なテキスト埋め込みモデルの開発が盛んに行われている (Wang et al. 2022, 2024b; Li et al. 2023; Xiao et al. 2024; Günther et al. 2024; Nussbaum", "page": 1, "col": 0},
                ],
                "reading_order": ["b1", "b2", "b3", "b4", "b5", "b6", "b7", "b8", "b9", "b10"],
                "critical_tokens": ["2022", "2023", "2024"],
                "tables": [],
                "figures": [],
                "footnotes": [
                    {"id": "fn1", "text": "名古屋大学, Nagoya University"},
                    {"id": "fn2", "text": "本論文の一部は，arXiv で公開済みの論文 (Tsukagoshi and Sasano 2024) および言語処理学会 第 31 回年次大会にて発表済みの論文 (塚越，笹野 2025) に基づくものである．"},
                ],
                "ruby_pairs": [],
                "assertions": [{"kind": "present", "text": "efforts"}, {"kind": "present", "text": "fine-tune"}],
            },
        },
        {
            "doc_id": "real_ja_nlp2024_scan",
            "source_url": "https://www.jstage.jst.go.jp/article/jnlp/30/4/30_1128/_pdf",
            "landing_url": "https://www.jstage.jst.go.jp/article/jnlp/30/4/30_1128/_article/-char/ja",
            "license": "CC BY 4.0",
            "source_sha256": "89471088ab7428e2",
            "pages_1idx": [1],
            "scan": {"dpi": 190, "skew_deg": 1.3, "seed": 20263},
            "gt": {
                "doc_id": "real_ja_nlp2024_scan",
                "lang": "ja",
                "split": "test-real",
                "pages": 1,
                "has_tables": False,
                "has_figures": False,
                "noise_items": [
                    {"kind": "header", "text": "Vol. 30 No. 4", "count": 1},
                    {"kind": "header", "text": "December 2023", "count": 1},
                    {"kind": "pagenum", "regex": r"\b1128\b", "count": 1},
                ],
                "blocks": [
                    {"id": "b1", "kind": "heading", "level": 1, "text": "言語処理学会第30回年次大会 (NLP2024) にむけて", "page": 1, "col": 0},
                    {"id": "b2", "kind": "paragraph", "text": "小学生の息子が宇宙に興味を持ち始めたので，私が最も綺麗だと思っている日本科学未来館のプラネタリウムに連れて行きました．日本科学未来館のプラネタリウムには毎回テーマが設定されており，私が訪れた際のテーマは小惑星探査機「はやぶさ2」でした．「はやぶさ2」の成功は，人工クレーターの生成，サンプルの摂取，地球帰還時のサンプル回収などにおいて，最先端の技術と職人の技が結集した結果である，というストーリーでした．", "page": 1, "col": 0},
                    {"id": "b3", "kind": "paragraph", "text": "プラネタリウムのリクライニングシートでこの話をリラックスして聞いていると，最近の自然言語処理，特に，大規模言語モデルの開発も似た感じがしました．大規模コーパス・学習データの整備，アルゴリズムの開発，モデルの学習・評価などの多岐にわたるステップでは，最先端の技術だけでなく枯れた技術も必要になります．さらには，大規模並列分散学習やネットワーク通信，推論など，これまでの自然言語処理ではあまり焦点の当たらなかった技術も求められてきています．「はやぶさ2」の帰還までの気が遠くなるような時間とは比べものになりませんが，数ヶ月にわたる事前学習とも何かしらの共通点があります．一つの研究室や企業で進められる範囲をはるかに越えており，今年になって国内で様々な協力体制が形成されつつありますが，学会としてもこのような議論ができる場を提供できればと思います．", "page": 1, "col": 0},
                    {"id": "b4", "kind": "paragraph", "text": "さて，次回の言語処理学会年次大会は来年3月に神戸で開催されます．会期：2024年3月11日（月）〜15日（金）会場：神戸国際会議場（兵庫県神戸市）", "page": 1, "col": 0},
                    {"id": "b5", "kind": "paragraph", "text": "言語処理学会第30回年次大会 (NLP2024) は言語処理学会30周年を記念した大会となり，私は大会委員長を務めさせていただきます．大会のスローガンを「30年のプロンプトから未来を創造する」と定めました．大規模言語モデルの登場に伴い，言語処理学会の創立以来，一番の激動の時代を迎えていると言えます．この節目の大会で，これまでの30年の蓄積を振り返り，この30年を「プロンプト」として，未来の自然言語処理を創造する場としたいと考えています．", "page": 1, "col": 0},
                    {"id": "b6", "kind": "paragraph", "text": "また，NLP2023で発表件数・参加者数ともに過去最高となったことは非常に喜ばしいことですが，年次大会の運営としてはいろいろ考え直さないといけない時期にあると考えています．大会委員長として，持続可能な年次大会運営を模索しています．大きくは以下の2点です．", "page": 1, "col": 0},
                    {"id": "b7", "kind": "paragraph", "text": "一点目はハイブリッド開催です．前回のNLP2023では言語処理学会として初のハイブリッド開催を実施し，大きな問題がなかったどころか，大成功となりました．4年ぶりの現地開催となり，対面での交流の重要性を再認識された方も多いかと思います．しかしながら，新型コロナウイルスの影響や働き方の変革を考慮し，オンライン開催も継続する必要があります．ただ，やはりオンラインが絡むと運営が複雑になってきてしまう側面もありますので，現地とオンラ", "page": 1, "col": 0},
                ],
                "reading_order": ["b1", "b2", "b3", "b4", "b5", "b6", "b7"],
                "critical_tokens": ["2024", "11", "15", "30"],
                "tables": [],
                "figures": [],
                "footnotes": [],
                "ruby_pairs": [],
                "assertions": [],
            },
        },
        {
            "doc_id": "real_zh_hans_book_digital",
            "source_url": "https://zenodo.org/records/24227371/files/capacity-cascade-ereader.pdf",
            "landing_url": "https://doi.org/10.5281/zenodo.23323276",
            "license": "CC BY 4.0",
            "source_sha256": "e26059a5e6abd449",
            "pages_1idx": [16],
            "scan": None,
            "gt": {
                "doc_id": "real_zh_hans_book_digital",
                "lang": "zh_hans",
                "split": "test-real",
                "pages": 1,
                "has_tables": False,
                "has_figures": False,
                "noise_items": [],
                "blocks": [
                    {"id": "b1", "kind": "heading", "level": 1, "text": "总纲 现实中不存在无限", "page": 1, "col": 0},
                    {"id": "b2", "kind": "paragraph", "text": "这套书有一个共同的地基，它比任何一个公式都更靠下：现实中的每一个承载者都是有限的。有限的时间、有限的容量、有限的分辨率、有限的通道。无限只作为极限出现在模型里，从不出现在系统的实际状态里。", "page": 1, "col": 0},
                    {"id": "b3", "kind": "callout", "text": "第零号命题\n任何现实中的承载者（系统、主体、媒介或制度）都不具备无限容量、无限精度或无限时间；因此，任何以“资源无限、精度无限、时间无限”为前提的解决方案，都不是对现实系统的解，而是对理想化模型的解。\n这不是一个悲观的判断。恰恰相反：结构、记忆、选择与意义，都是有限性的产物。一个什么都不用丢的系统，不需要结构；一个什么都能装下的系统，不需要选择；一个永远不会结束的系统，不需要讲述。\n等级：作为可操作前提，B／乙；它不是对宇宙的测量，而是对任何自称“无限”的方案提出的举证要求。", "page": 1, "col": 0},
                    {"id": "b4", "kind": "heading", "level": 2, "text": "总纲.1 把“无限”放回它该在的位置", "page": 1, "col": 0},
                    {"id": "b5", "kind": "paragraph", "text": "先做一个区分，整套书都依赖它：无限可以作为极限，不能作为属性。", "page": 1, "col": 0},
                    {"id": "b6", "kind": "paragraph", "text": "数学里的无限集合、连续统、渐近展开，是合法的、必要的工具。当一本书写“连续极限”“无限细分”“n→∞”时，它说的是模型里的取极限操作——让某个参数越来越大，然后问极限行为是什么。它没有说，现实里有哪个系统真的达到了那个极限。", "page": 1, "col": 0},
                    {"id": "b7", "kind": "paragraph", "text": "现实中的承载者是有上界的：一块硬盘的位数、一条通道的比特率、一位医生的问诊时间、一个学科能同时维护的范式数。你可以把上界推得很高，但每推高一次，都要付出面积、能量、时间、噪声或制度成本。“理论上可以无限提高”是一句关于模型的话，不是一句关于系统的话。", "page": 1, "col": 0},
                    {"id": "b8", "kind": "heading", "level": 2, "text": "总纲.2 有限性怎样变成一张账单", "page": 1, "col": 0},
                    {"id": "b9", "kind": "paragraph", "text": "有限性本身只说明“有上界”。它要变成书里反复诊断的那些取舍，还需要三个条件同时成立：", "page": 1, "col": 0},
                ],
                "reading_order": ["b1", "b2", "b3", "b4", "b5", "b6", "b7", "b8", "b9"],
                "critical_tokens": [],
                "tables": [],
                "figures": [],
                "footnotes": [],
                "ruby_pairs": [],
                "assertions": [{"kind": "present", "text": "n→∞"}],
            },
        },
        {
            "doc_id": "real_zh_hant_gov_scan",
            "source_url": "https://zenodo.org/records/23104147/files/WP002_zh.pdf",
            "landing_url": "https://doi.org/10.5281/zenodo.23104146",
            "license": "CC BY 4.0",
            "source_sha256": "610fcfd140e88965",
            "pages_1idx": [1],
            "scan": {"dpi": 190, "skew_deg": 1.0, "seed": 20264},
            "gt": {
                "doc_id": "real_zh_hant_gov_scan",
                "lang": "zh_hant",
                "split": "test-real",
                "pages": 1,
                "has_tables": False,
                "has_figures": False,
                "noise_items": [],
                "blocks": [
                    {"id": "b1", "kind": "heading", "level": 1, "text": "重新概念化人工智慧治理：公共行政理論視角下的二十五治理座標、三種行政權力功能性移轉、三項結構效應、四條治理鏈與七項治理審計", "page": 1, "col": 0},
                    {"id": "b2", "kind": "paragraph", "text": "Reconceptualizing AI Governance: Twenty-Five Governance Coordinates, Three Functional Transfers of Administrative Power, Three Structural Effects, Four Governance Chains, and Seven Governance Audits", "page": 1, "col": 0},
                    {"id": "b3", "kind": "paragraph", "text": "版本：V1｜性質：理論架構工作論文｜日期：2026-10-01｜相關論文：WP 001、WP 014 / 作者｜盧建旭 Lancelot Lu", "page": 1, "col": 0},
                    {"id": "b4", "kind": "heading", "level": 2, "text": "摘要", "page": 1, "col": 0},
                    {"id": "b5", "kind": "paragraph", "text": "人工智慧，特別是生成式人工智慧，進入政府的服務交付、政策形成與內部行政後，既有公共行政研究已分別討論人工裁量、演算法問責、偏見、透明性與政策框定，但仍缺少一套能同時定位 AI 介入位置、追蹤治理正當性並辨識制度斷裂的共同分析程序。本文採概念建構與問題化文獻回顧取徑，提出以二十五治理座標、三種行政權力功能性移轉、三項結構效應、四條治理鏈及七項治理審計組成的 AI 鑲嵌式壓力測試（以下簡稱「25-3-3-4-7」）。", "page": 1, "col": 0},
                    {"id": "b6", "kind": "paragraph", "text": "分析程序依序包含八步：以五分析層次×五分析單位定位案例；辨識 P1 情境建構與事實認定、P2 行政裁量與價值判斷及 P3 公權力決定之實質影響力三種功能性移轉；辨識跨座標移動、邊界消解與權威重構三項結構效應；沿情境建構、權威、理由與責任四條治理鏈追蹤正當性；以資料代表性、理由說明、責任歸屬、隱私與資安、裁量邊界、組織能力及民主課責七項治理審計查核證據；進行異質案例壓力測試；辨識重複出現且無法被既有理論吸收的斷裂模式；最後進行後設異例判斷，評估典範重構是否獲得支持。本文以 AFST、SyRI 與 Robodebt 三個政府自動化決策案例，以及我國行政院生成式 AI 使用指引，進行文件型示範壓力測試。", "page": 1, "col": 0},
                    {"id": "b7", "kind": "paragraph", "text": "本文的主要理論增補是將政策框定研究所處理的問題定義與資料選擇，轉化為問責程序最前端的「情境建構鏈」，再與其餘的權威、理由及責任三鏈串接。示範分析顯示，AI 系統可能使問題界定先於正式決定而被技術性框定，並造成權威、理由與責任位置分離。", "page": 1, "col": 0},
                    {"id": "b8", "kind": "paragraph", "text": "本文的貢獻是提出一套可供比較案例使用的概念程序，而非宣稱已完成實證驗證。其外部效度、審計判準與典範重構主張，仍須由後續實證研究檢驗。", "page": 1, "col": 0},
                    {"id": "b9", "kind": "paragraph", "text": "關鍵詞：人工智慧治理；公共行政理論；二十五治理座標；行政權力功能性移轉；結構效應；治理鏈；治理審計", "page": 1, "col": 0},
                    {"id": "b10", "kind": "heading", "level": 2, "text": "壹、緒論（Introduction）", "page": 1, "col": 0},
                    {"id": "b11", "kind": "heading", "level": 3, "text": "一、研究背景：生成式 AI 帶來的數位政府新浪潮", "page": 1, "col": 0},
                    {"id": "b12", "kind": "paragraph", "text": "近年來，生成式 AI（Generative AI）憑藉其處理非結構化文本、進行語意推論與自動生成內容的能力，正快速改寫數位政府（Digital Government）的技術基礎。相較於過往著重結構化資料風險預測的傳統 AI 應用，生成式 AI 進一步深入公文書、法規文本", "page": 1, "col": 0},
                ],
                "reading_order": ["b1", "b2", "b3", "b4", "b5", "b6", "b7", "b8", "b9", "b10", "b11", "b12"],
                "critical_tokens": ["2026-10-01", "25-3-3-4-7", "001", "014"],
                "tables": [],
                "figures": [],
                "footnotes": [],
                "ruby_pairs": [],
                "assertions": [],
            },
        },
    ]


def main() -> None:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    specs = build_specs()
    report_rows: list[dict[str, Any]] = []

    with tempfile.TemporaryDirectory() as tmp:
        tmp_dir = Path(tmp)
        for sp in specs:
            doc_id = sp["doc_id"]
            raw_pdf = tmp_dir / f"{doc_id}_raw.pdf"
            sliced_pdf = tmp_dir / f"{doc_id}_sliced.pdf"
            out_pdf = OUT_DIR / f"{doc_id}.pdf"
            out_gt = OUT_DIR / f"{doc_id}.ground_truth.json"

            print(f"Fetching {doc_id} ...")
            src_sha = download_pdf(sp["source_url"], raw_pdf)
            if sp.get("source_sha256") and not src_sha.startswith(sp["source_sha256"]):
                raise RuntimeError(
                    f"Source drift for {doc_id}: expected prefix {sp['source_sha256']}, got {src_sha}"
                )

            slice_pdf_pages(raw_pdf, sliced_pdf, sp["pages_1idx"])
            scan = sp.get("scan")
            if scan:
                rasterize_scan(sliced_pdf, out_pdf, scan["dpi"], scan["skew_deg"], scan["seed"])
            else:
                out_pdf.write_bytes(sliced_pdf.read_bytes())

            pages, text_chars = pdf_info_and_text(out_pdf)
            if scan and text_chars != 0:
                raise RuntimeError(f"Scan {doc_id} unexpectedly contains {text_chars} native text chars!")
            if not scan and text_chars < 150:
                raise RuntimeError(f"Digital PDF {doc_id} unexpectedly yielded only {text_chars} chars!")
            assert pages == sp["gt"]["pages"], f"{doc_id}: page count mismatch {pages} != {sp['gt']['pages']}"

            out_gt.write_text(json.dumps(sp["gt"], ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
            pdf_sha = sha256_file(out_pdf)
            gt_sha = sha256_file(out_gt)
            report_rows.append(
                {
                    "doc_id": doc_id,
                    "lang": sp["gt"]["lang"],
                    "mode": f"scan ({scan['dpi']} DPI, {scan['skew_deg']}° skew)" if scan else "digital-native",
                    "pages": pages,
                    "native_chars": text_chars,
                    "source_sha256": src_sha,
                    "sliced_pdf_sha256": pdf_sha,
                    "gt_sha256": gt_sha,
                    "license": sp["license"],
                    "source_url": sp["source_url"],
                    "landing_url": sp["landing_url"],
                }
            )
            print(f"  OK {doc_id}: pages={pages}, native_chars={text_chars}, sha={pdf_sha[:12]}...")

    # Freeze corpus/v1/FROZEN_REAL.sha256 over ALL files inside test-real/
    frozen_lines = []
    for path in sorted(OUT_DIR.iterdir()):
        if path.is_file() and not path.name.startswith("."):
            frozen_lines.append(f"{sha256_file(path)}  test-real/{path.name}")
    FROZEN_PATH.write_text("\n".join(frozen_lines) + "\n", encoding="utf-8")
    print(f"Wrote {FROZEN_PATH} ({len(frozen_lines)} entries)")
    print(json.dumps(report_rows, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
