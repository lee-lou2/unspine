#!/usr/bin/env python3
"""Reproducibly download, prepare, verify, and freeze 8 real multi-page books (20-60p each).

All 8 sources are explicitly licensed **CC BY 4.0** (verified on authoritative landing pages):
  - KO digital (20p): KDCA PHWR.2025.18.45.3 (PCR-based pathogen identification)
  - KO scan    (20p): KDCA PHWR.2025.18.38.1 (Travel medicine clinic network; 180 DPI scan)
  - EN digital (23p): arXiv:2306.04607v8 (GeoDiffusion, ICLR 2024)
  - EN digital (33p): arXiv:2502.18443v3 (olmOCR, AllenAI 2025)
  - JA digital (39p): J-STAGE jnlp/33/2/33_591 (Ruri, 2026)
  - JA scan    (20p): J-STAGE jnlp/31/2/31_590 (MATCHA, 2024; 180 DPI scan)
  - ZH-Hant digital (32p): Zenodo 10.5281/zenodo.23104146 (WP002 重新概念化人工智慧治理)
  - ZH-Hans digital (60p): Zenodo 10.5281/zenodo.23611798 (00-capacityproxies, sliced p.1-60)

Total: 247 real pages (6 digital-native + 2 full 180-DPI skewed scanned 20-page books).
Downloaded PDFs land in `corpus/v1/test-book/*.pdf` (gitignored — do NOT commit).
Deterministic book truth JSON files land in `corpus/v1/test-book/*.book_truth.json`.
Freezes all 16 files into `corpus/v1/FROZEN_BOOK.sha256`.
"""

from __future__ import annotations

import hashlib
import json
import os
import re
import subprocess
import tempfile
from collections import Counter
from pathlib import Path
from typing import Any

import cv2
import numpy as np
import requests
from PIL import Image
from pypdf import PdfReader, PdfWriter

ROOT = Path(__file__).resolve().parent
OUT_DIR = ROOT / "test-book"
FROZEN_PATH = ROOT / "FROZEN_BOOK.sha256"

HEADERS = {
    "User-Agent": "unspine-corpus-fetcher/0.1 (+https://github.com/lee-lou2/unspine)"
}


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def download_pdf(url: str, dst: Path, expected_prefix: str | None = None) -> str:
    r = requests.get(url, headers=HEADERS, timeout=90, allow_redirects=True)
    r.raise_for_status()
    if r.content[:5] != b"%PDF-":
        raise RuntimeError(f"Expected PDF from {url}, got {r.headers.get('Content-Type')}")
    dst.write_bytes(r.content)
    actual = sha256_file(dst)
    if expected_prefix and not actual.startswith(expected_prefix):
        raise RuntimeError(f"SHA-256 drift for {url}: expected {expected_prefix}..., got {actual}")
    return actual


def slice_pdf_max_pages(src: Path, dst: Path, max_pages: int | None) -> None:
    reader = PdfReader(str(src))
    total = len(reader.pages)
    if max_pages is None or total <= max_pages:
        dst.write_bytes(src.read_bytes())
        return
    writer = PdfWriter()
    for i in range(max_pages):
        writer.add_page(reader.pages[i])
    with open(dst, "wb") as f:
        writer.write(f)


def rasterize_multipage_scan(src: Path, dst: Path, dpi: int, skew_deg: float, seed: int) -> None:
    with tempfile.TemporaryDirectory() as tmp:
        prefix = os.path.join(tmp, "p")
        subprocess.check_call(["pdftoppm", "-png", "-r", str(dpi), str(src), prefix])
        pngs = sorted(Path(tmp).glob("p-*.png"))
        rng = np.random.default_rng(seed)
        pil_pages: list[Image.Image] = []
        for idx, png in enumerate(pngs):
            img = cv2.imread(str(png), cv2.IMREAD_COLOR)
            h, w = img.shape[:2]
            tint = np.array([244, 246, 248], dtype=np.float32)
            blended = np.clip(img.astype(np.float32) * 0.96 + tint * 0.04, 0, 255)
            noise = rng.normal(0.0, 1.8, size=blended.shape).astype(np.float32)
            noisy = np.clip(blended + noise, 0, 255).astype(np.uint8)
            # Subtle per-page jitter around nominal skew angle simulates real ADF feeder variance.
            angle = skew_deg + float(rng.uniform(-0.3, 0.3))
            mat = cv2.getRotationMatrix2D((w / 2.0, h / 2.0), angle, 0.988)
            rotated = cv2.warpAffine(noisy, mat, (w, h), borderValue=(247, 246, 242))
            rgb = cv2.cvtColor(rotated, cv2.COLOR_BGR2RGB)
            pil_pages.append(Image.fromarray(rgb))
        pil_pages[0].save(
            dst,
            "PDF",
            resolution=float(dpi),
            quality=86,
            save_all=True,
            append_images=pil_pages[1:],
        )


def extract_page_texts(pdf_path: Path) -> list[str]:
    raw = subprocess.check_output(["pdftotext", str(pdf_path), "-"], text=True, stderr=subprocess.DEVNULL)
    pages = raw.split("\x0c")
    # pdftotext emits a trailing empty slice after final form-feed.
    if pages and pages[-1] == "":
        pages.pop()
    return pages


def extract_outline_chapters(pdf_path: Path) -> list[str]:
    try:
        reader = PdfReader(str(pdf_path))
        outlines = reader.outline
    except Exception:
        return []

    titles: list[str] = []

    def walk(items: Any, depth: int = 0) -> None:
        if depth > 1:
            return
        for item in items:
            if isinstance(item, list):
                walk(item, depth + 1)
            else:
                t = getattr(item, "title", None)
                if t:
                    cleaned = " ".join(str(t).split())
                    if cleaned and cleaned not in titles:
                        titles.append(cleaned)

    walk(outlines)
    return titles[:24]


HEADING_PATTERNS = [
    re.compile(r"^(?:\d{1,2}\.?\s+)(?:Introduction|Abstract|Related Work|Background|Method|Methodology|Experiments?|Results|Discussion|Conclusion|References|Appendix|はじめに|関連研究|提案手法|実験|考察|おわりに|まとめ|参考文献|서론|연구\s*방법|결과|고찰|결론|참고문헌|摘要|引言|结论|参考文献)\b.*$", re.I),
    re.compile(r"^(?:[壹貳參肆伍陸柒捌玖拾一二三四五六七八九十]+、.{2,35})$"),
    re.compile(r"^(?:第[0-9一二三四五六七八九十]+[章節节]\s*.{1,35})$"),
    re.compile(r"^(?:[IVX]+\.\s+[A-Z][A-Za-z\s-]{2,40})$"),
]


def fallback_chapters(page_texts: list[str]) -> list[str]:
    found: list[str] = []
    for txt in page_texts:
        for line in txt.splitlines():
            s = line.strip()
            if not s or len(s) > 65:
                continue
            if any(p.match(s) for p in HEADING_PATTERNS):
                norm = " ".join(s.split())
                if norm not in found:
                    found.append(norm)
            if len(found) >= 16:
                return found
    return found


def detect_running_hf_patterns(page_texts: list[str], extra: list[str]) -> list[str]:
    top_bot_counts: Counter[str] = Counter()
    n = max(len(page_texts), 1)
    for txt in page_texts:
        lines = [ln.strip() for ln in txt.splitlines() if ln.strip()]
        seen_on_page = set()
        for ln in lines[:2] + lines[-2:]:
            if len(ln) < 3 or len(ln) > 90:
                continue
            key = re.sub(r"\d+", r"\\d+", re.escape(ln))
            # Un-escape literal \\d+ we just injected via placeholder.
            norm_pat = re.escape(re.sub(r"\d+", "<NUM>", ln)).replace("<NUM>", r"\d+")
            seen_on_page.add(norm_pat)
        for p in seen_on_page:
            top_bot_counts[p] += 1
    patterns = list(extra)
    for pat, cnt in top_bot_counts.most_common(6):
        if cnt >= max(3, int(n * 0.30)) and pat not in patterns:
            patterns.append(pat)
    return patterns[:8]


FIG_RE = re.compile(r"(?:Figure|Fig\.)\s*(\d+)|(?:그림)\s*(\d+)|(?:図)\s*(\d+)|(?:图|圖)\s*(\d+)", re.I)
TBL_RE = re.compile(r"(?:Table)\s*(\d+)|(?:표)\s*(\d+)|(?:表)\s*(\d+)", re.I)
FN_RE = re.compile(r"(?:^|\n)\s*(?:\*|†|‡|§|※|\[\d+\]|\d+\))\s+\S")


def count_unique_labels(page_texts: list[str], rx: re.Pattern[str]) -> int:
    ids = set()
    for txt in page_texts:
        for m in rx.finditer(txt):
            num = next((g for g in m.groups() if g), None)
            if num:
                ids.add(num)
    return len(ids)


def extract_cross_page_seams(page_texts: list[str], limit: int = 5) -> list[dict[str, Any]]:
    seams: list[dict[str, Any]] = []
    terminal = (".", "!", "?", "。", "！", "？", "”", "」", "』", ")")
    for idx in range(len(page_texts) - 1):
        p_from = [ln.strip() for ln in page_texts[idx].splitlines() if len(ln.strip()) >= 12]
        p_to = [ln.strip() for ln in page_texts[idx + 1].splitlines() if len(ln.strip()) >= 12]
        if len(p_from) < 3 or len(p_to) < 3:
            continue
        # Skip likely footer/page-number line and header line heuristically.
        tail = p_from[-2] if re.fullmatch(r"[\d\s/·—-]+", p_from[-1]) else p_from[-1]
        head = p_to[1] if len(p_to[0]) < 45 else p_to[0]
        if not tail.endswith(terminal) and len(tail) >= 20 and len(head) >= 20:
            seams.append(
                {
                    "page_from": idx + 1,
                    "page_to": idx + 2,
                    "tail": tail[-100:],
                    "head": head[:100],
                }
            )
        if len(seams) >= limit:
            break
    return seams


def build_reference_pages(page_texts: list[str], max_samples: int = 4) -> list[dict[str, Any]]:
    n = len(page_texts)
    if n == 0:
        return []
    picks = sorted({1, max(2, n // 4), max(2, n // 2), max(2, (3 * n) // 4)})
    out = []
    for p in picks[:max_samples]:
        text = page_texts[p - 1].strip()
        if text:
            out.append({"page": p, "text": text[:4000]})
    return out


def build_book_specs() -> list[dict[str, Any]]:
    return [
        {
            "book_id": "book_ko_phwr_pcr",
            "lang": "ko",
            "title": "신종 감염병 원인병원체 규명을 위한 PCR 기반 검사법 소개",
            "publisher": "KDCA 질병관리청 (Public Health Weekly Report, 2025)",
            "source_url": "https://www.phwr.org/journal/download_pdf.php?doi=10.56786/PHWR.2025.18.45.3",
            "landing_url": "https://www.phwr.org/journal/view.html?doi=10.56786/PHWR.2025.18.45.3",
            "license": "CC BY 4.0",
            "source_sha256": "7e8cc1da198c00f9",
            "max_pages": None,
            "scan": None,
            "extra_hf": [r"www\.phwr\.org", r"Vol\s+18,\s+No\s+45,\s+2025"],
        },
        {
            "book_id": "book_ko_phwr_travel_scan",
            "lang": "ko",
            "title": "해외 유입 감염병의 예방과 조기 발견을 위한 여행의학 클리닉 네트워크",
            "publisher": "KDCA 질병관리청 (Public Health Weekly Report, 2025)",
            "source_url": "https://www.phwr.org/journal/download_pdf.php?doi=10.56786/PHWR.2025.18.38.1",
            "landing_url": "https://www.phwr.org/journal/view.html?doi=10.56786/PHWR.2025.18.38.1",
            "license": "CC BY 4.0",
            "source_sha256": "8f7ac31a8b742fbc",
            "max_pages": None,
            "scan": {"dpi": 180, "skew_deg": 0.9, "seed": 30201},
            "extra_hf": [r"www\.phwr\.org", r"Vol\s+18,\s+No\s+38,\s+2025"],
            "curated_chapters": ["초록", "ABSTRACT", "1. 일반 정보", "2. 최근 여행 정보", "3. 여행 전 정보 획득 및 예방접종", "4. 임상 정보"],
        },
        {
            "book_id": "book_en_geodiffusion",
            "lang": "en",
            "title": "GeoDiffusion: Text-Prompted Geometric Control for Object Detection Data Generation",
            "publisher": "ICLR 2024 / arXiv:2306.04607v8",
            "source_url": "https://arxiv.org/pdf/2306.04607",
            "landing_url": "https://arxiv.org/abs/2306.04607",
            "license": "CC BY 4.0",
            "source_sha256": "e8e6d1d302ffb00f",
            "max_pages": None,
            "scan": None,
            "extra_hf": [r"Published as a conference paper at ICLR 2024", r"arXiv:2306\.04607v8"],
            "curated_chapters": ["Abstract", "1 Introduction", "2 Related Work", "3 Method", "4 Experiments", "5 Conclusion"],
        },
        {
            "book_id": "book_en_olmocr",
            "lang": "en",
            "title": "olmOCR: Unlocking Trillions of Tokens in PDFs with Vision Language Models",
            "publisher": "AllenAI / arXiv:2502.18443v3",
            "source_url": "https://arxiv.org/pdf/2502.18443",
            "landing_url": "https://arxiv.org/abs/2502.18443",
            "license": "CC BY 4.0",
            "source_sha256": "630a0fe6a3914d81",
            "max_pages": None,
            "scan": None,
            "extra_hf": [r"arXiv:2502\.18443v3"],
        },
        {
            "book_id": "book_ja_ruri",
            "lang": "ja",
            "title": "Ruri：日本語に特化した汎用テキスト埋め込みモデル",
            "publisher": "自然言語処理 Vol.33 No.2 / J-STAGE (2026)",
            "source_url": "https://www.jstage.jst.go.jp/article/jnlp/33/2/33_591/_pdf",
            "landing_url": "https://www.jstage.jst.go.jp/article/jnlp/33/2/33_591/_article/-char/ja",
            "license": "CC BY 4.0",
            "source_sha256": "beda5fae76983c77",
            "max_pages": None,
            "scan": None,
            "extra_hf": [r"自然言語処理\s+Vol\.\s*33"],
            "curated_chapters": ["1 はじめに", "4 まとめ", "参考文献"],
        },
        {
            "book_id": "book_ja_matcha_scan",
            "lang": "ja",
            "title": "MATCHA：専門家が平易化した記事を用いたやさしい日本語パラレルコーパス",
            "publisher": "自然言語処理 Vol.31 No.2 / J-STAGE (2024)",
            "source_url": "https://www.jstage.jst.go.jp/article/jnlp/31/2/31_590/_pdf",
            "landing_url": "https://www.jstage.jst.go.jp/article/jnlp/31/2/31_590/_article/-char/ja",
            "license": "CC BY 4.0",
            "source_sha256": "a37634e2ce650502",
            "max_pages": None,
            "scan": {"dpi": 180, "skew_deg": 0.9, "seed": 30202},
            "extra_hf": [r"自然言語処理\s+Vol\.\s*31"],
            "curated_chapters": ["3 MATCHA コーパスの構築", "4 MATCHA コーパスの分析", "5 評価実験", "6 おわりに", "参考文献"],
        },
        {
            "book_id": "book_zh_hant_wp002",
            "lang": "zh_hant",
            "title": "重新概念化人工智慧治理 (Working Paper 002)",
            "publisher": "盧建旭 Lancelot Lu / Zenodo (2026)",
            "source_url": "https://zenodo.org/records/23104147/files/WP002_zh.pdf",
            "landing_url": "https://doi.org/10.5281/zenodo.23104146",
            "license": "CC BY 4.0",
            "source_sha256": "610fcfd140e88965",
            "max_pages": None,
            "scan": None,
            "extra_hf": [r"WP002|AI 治理研究系列"],
        },
        {
            "book_id": "book_zh_hans_capproxies",
            "lang": "zh_hans",
            "title": "容量的三个代理：分期槽位、编码槽位与标签槽位 (p.1–60)",
            "publisher": "李毅芃 / Zenodo (2026)",
            "source_url": "https://zenodo.org/records/24242126/files/00-capacityproxies.pdf",
            "landing_url": "https://doi.org/10.5281/zenodo.23611798",
            "license": "CC BY 4.0",
            "source_sha256": "c43a13795e2a9659",
            "max_pages": 60,
            "scan": None,
            "extra_hf": [r"\b\d+\s*/\s*62\b"],
            "curated_chapters": ["摘要", "1 引言", "2 框架：容量、压缩、遗忘的可数版本", "3 数据与方法", "4 结果一：分期槽位", "6 结果三：标签槽位", "13 讨论：三个代理合观与边界", "结论", "参考文献"],
        },
    ]


def main() -> None:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    specs = build_book_specs()
    rows: list[dict[str, Any]] = []
    total_pages = 0

    with tempfile.TemporaryDirectory() as tmp:
        tmp_dir = Path(tmp)
        for sp in specs:
            bid = sp["book_id"]
            raw_pdf = tmp_dir / f"{bid}_raw.pdf"
            digital_pdf = tmp_dir / f"{bid}_digital.pdf"
            out_pdf = OUT_DIR / f"{bid}.pdf"
            out_gt = OUT_DIR / f"{bid}.book_truth.json"

            print(f"Fetching {bid} ...")
            src_sha = download_pdf(sp["source_url"], raw_pdf, sp.get("source_sha256"))
            slice_pdf_max_pages(raw_pdf, digital_pdf, sp.get("max_pages"))

            # Extract authoritative deterministic book truth from the digital PDF before any rasterization.
            page_texts = extract_page_texts(digital_pdf)
            pages_count = len(page_texts)
            if not (20 <= pages_count <= 60):
                raise RuntimeError(f"{bid}: expected 20..60 pages, got {pages_count}")

            chapters = (
                extract_outline_chapters(digital_pdf)
                or sp.get("curated_chapters")
                or fallback_chapters(page_texts)
            )
            hf_patterns = detect_running_hf_patterns(page_texts, sp["extra_hf"])
            min_figs = count_unique_labels(page_texts, FIG_RE)
            min_tbls = count_unique_labels(page_texts, TBL_RE)
            fn_est = sum(len(FN_RE.findall(t)) for t in page_texts)
            seams = extract_cross_page_seams(page_texts, limit=5)
            ref_pages = build_reference_pages(page_texts, max_samples=4)

            scan = sp.get("scan")
            if scan:
                print(f"  Rasterizing {bid} ({pages_count}p @ {scan['dpi']} DPI, {scan['skew_deg']}° skew) ...")
                rasterize_multipage_scan(digital_pdf, out_pdf, scan["dpi"], scan["skew_deg"], scan["seed"])
                check_txt = subprocess.check_output(["pdftotext", str(out_pdf), "-"], text=True, stderr=subprocess.DEVNULL).strip()
                if len(check_txt) != 0:
                    raise RuntimeError(f"Scanned book {bid} leaked {len(check_txt)} native chars!")
            else:
                out_pdf.write_bytes(digital_pdf.read_bytes())

            info = subprocess.check_output(["pdfinfo", str(out_pdf)], text=True, stderr=subprocess.DEVNULL)
            pdf_pages = next(int(l.split(":", 1)[1].strip()) for l in info.splitlines() if l.startswith("Pages:"))
            if pdf_pages != pages_count:
                raise RuntimeError(f"{bid}: pdfinfo pages {pdf_pages} != extracted {pages_count}")

            truth = {
                "book_id": bid,
                "lang": sp["lang"],
                "pages": pdf_pages,
                "is_scanned": scan is not None,
                "expected_chapters": chapters,
                "running_hf_patterns": hf_patterns,
                "min_expected_figures": min_figs,
                "min_expected_tables": min_tbls,
                "expected_footnotes": fn_est,
                "sample_cross_page_seams": seams,
                "reference_text_pages": ref_pages,
            }
            out_gt.write_text(json.dumps(truth, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")

            total_pages += pdf_pages
            pdf_sha = sha256_file(out_pdf)
            gt_sha = sha256_file(out_gt)
            rows.append(
                {
                    "book_id": bid,
                    "lang": sp["lang"],
                    "pages": pdf_pages,
                    "size_mb": round(out_pdf.stat().st_size / (1024 * 1024), 2),
                    "is_scanned": scan is not None,
                    "chapters": len(chapters),
                    "min_figs": min_figs,
                    "min_tbls": min_tbls,
                    "fn_est": fn_est,
                    "seams": len(seams),
                    "source_sha256": src_sha,
                    "pdf_sha256": pdf_sha,
                    "truth_sha256": gt_sha,
                    "license": sp["license"],
                    "landing_url": sp["landing_url"],
                    "source_url": sp["source_url"],
                }
            )
            print(f"  OK {bid}: {pdf_pages}p, {rows[-1]['size_mb']} MB, ch={len(chapters)}, figs>={min_figs}, tbls>={min_tbls}, fn~{fn_est}")

    frozen_lines = [
        f"{sha256_file(p)}  test-book/{p.name}"
        for p in sorted(OUT_DIR.iterdir())
        if p.is_file() and not p.name.startswith(".")
    ]
    FROZEN_PATH.write_text("\n".join(frozen_lines) + "\n", encoding="utf-8")
    print(f"Wrote {FROZEN_PATH} ({len(frozen_lines)} entries, total_pages={total_pages})")
    print(json.dumps(rows, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
