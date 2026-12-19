#!/usr/bin/env python3
"""Reproducibly build, verify, and freeze Layer C (38 real full books, 20-287p each).

Balanced across 5 languages (KO, EN, JA, ZH-Hans, ZH-Hant), strictly separated
into `dev` (19 books) and frozen `test` (19 books) with zero overlap against
`corpus/v1/test-book/` (8 books) or `corpus/v1/dev-book/` (3 PDFs).

All sources carry explicitly verified open licenses (CC BY 4.0, CC BY-SA 4.0,
or pre-1929 US Public Domain). Authoritative PDFs land in gitignored
`corpus/campaign/data/layer_c/{dev,test}/`.

Outputs:
  - corpus/campaign/data/layer_c/dev/<book_id>.{pdf,book_truth.json}
  - corpus/campaign/data/layer_c/test/<book_id>.{pdf,book_truth.json}
  - corpus/campaign/layer_c_manifest.json          (committed metadata)
  - corpus/campaign/FROZEN_CAMPAIGN_C.sha256       (locks all files in test/)
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import tempfile
import time
from collections import Counter
from pathlib import Path
from typing import Any

import cv2
import numpy as np
import requests
from PIL import Image
from pypdf import PdfReader, PdfWriter

CAMPAIGN_DIR = Path(__file__).resolve().parent
DATA_DIR = CAMPAIGN_DIR / "data" / "layer_c"
DEV_DIR = DATA_DIR / "dev"
TEST_DIR = DATA_DIR / "test"
MANIFEST_PATH = CAMPAIGN_DIR / "layer_c_manifest.json"
FROZEN_PATH = CAMPAIGN_DIR / "FROZEN_CAMPAIGN_C.sha256"

HEADERS = {
    "User-Agent": "unspine-layer-c-fetcher/0.1 (+https://github.com/lee-lou2/unspine)"
}

# Exact IDs already used in corpus/v1/test-book/ and must never appear here.
V1_EXCLUDED_TOKENS = (
    "PHWR.2025.18.45.3",
    "PHWR.2025.18.38.1",
    "2306.04607",
    "2502.18443",
    "33_591",
    "31_590",
    "23104146",
    "23104147",
    "23611798",
    "24242126",
)


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def resolve_zenodo_pdf_url(record_id: int, prefer_key: str | None) -> str:
    r = requests.get(
        f"https://zenodo.org/api/records/{record_id}", headers=HEADERS, timeout=30
    )
    r.raise_for_status()
    data = r.json()
    pdfs = [
        f
        for f in data.get("files", [])
        if f.get("key", "").lower().endswith(".pdf")
    ]
    if not pdfs:
        raise RuntimeError(f"Zenodo record {record_id} has no PDF files")
    if prefer_key:
        for f in pdfs:
            if f["key"] == prefer_key:
                return f["links"]["self"]
    return pdfs[0]["links"]["self"]


def download_or_cache_pdf(
    spec: dict[str, Any], dst: Path, local_cache: Path | None
) -> str:
    source_url = spec["source_url"]
    for tok in V1_EXCLUDED_TOKENS:
        if tok in source_url or tok in spec["landing_url"]:
            raise RuntimeError(f"Excluded v1 overlap token {tok} in {spec['book_id']}")

    cache_name = spec.get("cache_file")
    if local_cache and cache_name:
        cached = local_cache / cache_name
        if cached.is_file() and cached.stat().st_size > 1024:
            shutil.copy2(cached, dst)
            if dst.read_bytes()[:5] != b"%PDF-":
                raise RuntimeError(f"Cached file {cached} is not a valid PDF")
            return sha256_file(dst)

    if spec.get("zenodo_id"):
        time.sleep(0.5)
        source_url = resolve_zenodo_pdf_url(
            spec["zenodo_id"], spec.get("zenodo_prefer_key")
        )

    for attempt in range(3):
        try:
            with requests.get(
                source_url,
                headers=HEADERS,
                timeout=180,
                stream=True,
                allow_redirects=True,
            ) as r:
                r.raise_for_status()
                with dst.open("wb") as out:
                    for chunk in r.iter_content(65536):
                        if chunk:
                            out.write(chunk)
            if dst.read_bytes()[:5] != b"%PDF-":
                raise RuntimeError(f"Non-PDF response from {source_url}")
            return sha256_file(dst)
        except Exception as exc:
            if attempt == 2:
                raise
            print(f"    retry {attempt + 1} for {spec['book_id']}: {exc}")
            time.sleep(2.0 * (attempt + 1))
    raise RuntimeError(f"Unreachable download failure for {spec['book_id']}")


def slice_pdf_max_pages(src: Path, dst: Path, max_pages: int | None) -> int:
    reader = PdfReader(str(src))
    total = len(reader.pages)
    if max_pages is None or total <= max_pages:
        shutil.copy2(src, dst)
        return total
    writer = PdfWriter()
    for i in range(max_pages):
        writer.add_page(reader.pages[i])
    with dst.open("wb") as f:
        writer.write(f)
    return max_pages


def rasterize_multipage_scan(
    src: Path, dst: Path, dpi: int, skew_deg: float, seed: int
) -> None:
    """Create a skewed, lightly noisy image-only PDF scan (0 native chars)."""
    with tempfile.TemporaryDirectory() as tmp:
        prefix = os.path.join(tmp, "p")
        subprocess.check_call(
            ["pdftoppm", "-png", "-r", str(dpi), str(src), prefix],
            stderr=subprocess.DEVNULL,
        )
        pngs = sorted(Path(tmp).glob("p-*.png"))
        rng = np.random.default_rng(seed)
        pil_pages: list[Image.Image] = []
        for png in pngs:
            img = cv2.imread(str(png), cv2.IMREAD_COLOR)
            h, w = img.shape[:2]
            tint = np.array([244, 246, 248], dtype=np.float32)
            blended = np.clip(img.astype(np.float32) * 0.96 + tint * 0.04, 0, 255)
            noise = rng.normal(0.0, 1.8, size=blended.shape).astype(np.float32)
            noisy = np.clip(blended + noise, 0, 255).astype(np.uint8)
            angle = skew_deg + float(rng.uniform(-0.3, 0.3))
            mat = cv2.getRotationMatrix2D((w / 2.0, h / 2.0), angle, 0.988)
            rotated = cv2.warpAffine(noisy, mat, (w, h), borderValue=(247, 246, 242))
            rgb = cv2.cvtColor(rotated, cv2.COLOR_BGR2RGB)
            pil_pages.append(Image.fromarray(rgb))
        pil_pages[0].save(
            dst,
            "PDF",
            resolution=float(dpi),
            quality=84,
            save_all=True,
            append_images=pil_pages[1:],
        )


def extract_page_texts(pdf_path: Path) -> list[str]:
    raw = subprocess.check_output(
        ["pdftotext", str(pdf_path), "-"],
        text=True,
        errors="replace",
        stderr=subprocess.DEVNULL,
    )
    pages = raw.split("\x0c")
    if pages and pages[-1] == "":
        pages.pop()
    return pages


def pdf_page_count(pdf_path: Path) -> int:
    info = subprocess.check_output(
        ["pdfinfo", str(pdf_path)], text=True, stderr=subprocess.DEVNULL
    )
    m = re.search(r"^Pages:\s*(\d+)", info, re.M)
    if not m:
        raise RuntimeError(f"Could not read page count for {pdf_path}")
    return int(m.group(1))


# Boilerplate sub-items inside textbook outlines that inflate or skew TOC F1.
OUTLINE_NOISE_RE = re.compile(
    r"^(?:本章閱讀指南|學習目標|本章論點地圖|探討問題|教案設計|關鍵詞|參考書目|Cover|封面|版權|版權頁|目錄|目次|Contents|List of Figures|List of Tables|Table of Contents|Page \d+|Slide \d+|p\.\s*\d+)$",
    re.I,
)


def extract_outline_chapters(
    raw_pdf: Path, max_pages: int | None, limit: int = 28
) -> list[str]:
    try:
        reader = PdfReader(str(raw_pdf))
        outlines = reader.outline
    except Exception:
        return []
    if not outlines:
        return []

    top_items: list[tuple[int, str]] = []
    sub_items: list[tuple[int, str]] = []

    def dest_page(item: Any) -> int:
        try:
            idx = reader.get_destination_page_number(item)
            return int(idx) + 1 if idx is not None else 1
        except Exception:
            return 1

    def walk(items: Any, depth: int = 0) -> None:
        if depth > 1:
            return
        for item in items:
            if isinstance(item, list):
                walk(item, depth + 1)
            else:
                title = getattr(item, "title", None)
                if not title:
                    continue
                cleaned = " ".join(str(title).split()).strip()
                if not cleaned or len(cleaned) > 90:
                    continue
                if OUTLINE_NOISE_RE.match(cleaned) or OUTLINE_NOISE_RE.search(
                    cleaned
                ) and any(
                    k in cleaned
                    for k in ("教案設計", "參考書目", "探討問題", "閱讀指南", "論點地圖")
                ):
                    continue
                if re.fullmatch(r"[\d\s.\-–—]+", cleaned):
                    continue
                pg = dest_page(item)
                if max_pages is not None and pg > max_pages:
                    continue
                bucket = top_items if depth == 0 else sub_items
                bucket.append((pg, cleaned))

    walk(outlines)
    chosen = top_items if len(top_items) >= 3 else (top_items + sub_items)
    seen: set[str] = set()
    out: list[str] = []
    for _, title in sorted(chosen, key=lambda x: x[0]):
        key = title.lower()
        if key in seen:
            continue
        seen.add(key)
        out.append(title)
        if len(out) >= limit:
            break
    return out


HEADING_PATTERNS = [
    re.compile(r"^제\s*\d{1,2}\s*[장절편](?:\s+.{1,40})?$"),
    re.compile(r"^[IVX]{1,4}\.\s+[가-힣A-Za-z0-9][^\n.·]{1,40}$"),
    re.compile(r"^\d{1,2}\.\s*(?:서론|연구\s*설계|연구\s*배경|연구\s*방법|연구\s*결과|결과|고찰|논의|결론|참고문헌|부록|요약|초록|Abstract|ABSTRACT|Introduction|Background|Methods?|Results|Discussion|Conclusion|References|Appendix)\b[^\n·;]{0,35}$", re.I),
    re.compile(r"^第\s*[0-9一二三四五六七八九十]{1,3}\s*[章節节編篇部讲講]\s+.{1,45}$"),
    re.compile(r"^\d{1,2}\s*[\.．]?\s*(?:はじめに|おわりに|まとめ|背景|関連研究|提案手法|手法|実験|評価|分析|考察|議論|結論|謝辞|参考文献|付録|概要|摘要|引言|绪论|研究方法|系统设计|实验|结果|讨论|结论|致谢|参考资料)[^\n·]{0,35}$"),
    re.compile(r"^(?:Chapter|CHAPTER)\s+[0-9IVXLCDM]+[\s.:：\-–—]+.{2,45}$"),
    re.compile(r"^(?:CHAPTER\s+[IVXLC]+)\.?$"),
    re.compile(r"^(?:[一二三四五六七八九十]+、|壹、|貳、|參、|肆、|伍、|陸、|柒、|捌、).{2,35}$"),
]

PROSE_OR_CITATION_NOISE_RE = re.compile(
    r"(?:\[Internet\]|cited\s+\d{4}|https?://|www\.|다\.\s*$|한다\.\s*$|이다\.\s*$|합니다\.\s*$|입니다\.\s*$|[;；]\s*$|\.{3,}|··|[\x00-\x1f\uf000-\uf8ff])",
    re.I,
)


def fallback_chapters(page_texts: list[str], limit: int = 24) -> list[str]:
    found: list[str] = []
    seen: set[str] = set()
    for txt in page_texts:
        for line in txt.splitlines():
            s = " ".join(line.split()).strip()
            if not s or len(s) < 3 or len(s) > 58:
                continue
            if PROSE_OR_CITATION_NOISE_RE.search(s):
                continue
            if any(p.match(s) for p in HEADING_PATTERNS):
                k = s.lower()
                if k not in seen:
                    seen.add(k)
                    found.append(s)
                    if len(found) >= limit:
                        return found
    return found


HF_SKIP_RE = re.compile(
    r"^(?:Figure|Fig\.|Table|그림|표|図|表|图|圖|상황|제\s*\d+|第\s*\d+|[\d\s/\-–—·•.,]+$)",
    re.I,
)


def detect_running_hf_patterns(page_texts: list[str], extra: list[str]) -> list[str]:
    counts: Counter[str] = Counter()
    n = max(len(page_texts), 1)
    for txt in page_texts:
        lines = [ln.strip() for ln in txt.splitlines() if ln.strip()]
        seen_on_page: set[str] = set()
        for ln in lines[:2] + lines[-2:]:
            if len(ln) < 4 or len(ln) > 85:
                continue
            if HF_SKIP_RE.match(ln):
                continue
            if any(ord(ch) < 32 or 0xF000 <= ord(ch) <= 0xF8FF for ch in ln):
                continue
            if ln.endswith((".", "。", "!", "！", "?", "？", ",", "，")) and len(ln) > 40:
                continue
            norm = re.sub(r"\d+", "<NUM>", ln)
            pat = re.escape(norm).replace("<NUM>", r"\d+")
            seen_on_page.add(pat)
        for p in seen_on_page:
            counts[p] += 1

    patterns = list(extra)
    threshold = max(5, int(n * 0.35))
    for pat, cnt in counts.most_common(6):
        if cnt >= threshold and pat not in patterns:
            try:
                re.compile(pat)
                patterns.append(pat)
            except re.error:
                continue
    return patterns[:8]


FIG_RE = re.compile(
    r"(?:(?<![A-Za-z])(?:Figure|Fig\.)\s*(\d{1,3})\b)|(?:(?<![가-힣])그림\s*(\d{1,3})(?![가-힣0-9]))|(?:(?<![一-龥ぁ-んァ-ン])図\s*(\d{1,3})(?![0-9]))|(?:(?<![一-龥])(?:图|圖)\s*(\d{1,3})(?![0-9]))",
    re.I,
)
TBL_RE = re.compile(
    r"(?:(?<![A-Za-z])Table\s*(\d{1,3})\b)|(?:(?<![가-힣])표\s*(\d{1,3})(?![가-힣0-9]))|(?:(?<![一-龥ぁ-んァ-ン])表\s*(\d{1,3})(?![0-9]))",
    re.I,
)
FN_RE = re.compile(r"(?:^|\n)\s*(?:\*|†|‡|§|※|\[\d{1,2}\])\s+[^\n]{8,}")


def count_unique_labels(page_texts: list[str], rx: re.Pattern[str]) -> int:
    ids: set[str] = set()
    for txt in page_texts:
        for m in rx.finditer(txt):
            num = next((g for g in m.groups() if g), None)
            if num and 1 <= int(num) <= 199:
                ids.add(num)
    return len(ids)


GARBAGE_SEAM_RE = re.compile(
    r"(?:Transform Matrix|····|\.{4,}|http://|https://|www\.|doi:|arXiv:|Copyright|ISBN|[\x00-\x1f\uf000-\uf8ff])",
    re.I,
)
HEADING_START_RE = re.compile(
    r"^(?:Chapter|Section|Figure|Fig\.|Table|그림|표|図|表|图|圖|第[0-9一二三四五六七八九十]+[章節节]|\d+\.\d+\s)",
    re.I,
)


def extract_cross_page_seams(page_texts: list[str], limit: int = 6) -> list[dict[str, Any]]:
    seams: list[dict[str, Any]] = []
    terminal = (".", "!", "?", "。", "！", "？", "”", "」", "』", ")", "）", ":", "：")
    n = len(page_texts)
    if n < 3:
        return seams
    # Skip front matter pages (cover/TOC) and sample across the body.
    start_idx = min(3, n // 6)
    step = max(1, (n - start_idx - 2) // max(limit * 3, 1))
    candidates = list(range(start_idx, n - 1, step)) + list(range(start_idx, n - 1))
    used_pages: set[int] = set()

    for idx in candidates:
        if idx in used_pages:
            continue
        p_from = [
            " ".join(ln.split()).strip()
            for ln in page_texts[idx].splitlines()
            if len(ln.strip()) >= 16
        ]
        p_to = [
            " ".join(ln.split()).strip()
            for ln in page_texts[idx + 1].splitlines()
            if len(ln.strip()) >= 16
        ]
        if len(p_from) < 4 or len(p_to) < 4:
            continue
        # Skip trailing page number / footer line heuristically.
        tail = p_from[-2] if re.fullmatch(r"[\d\s/·—–\-]+", p_from[-1]) else p_from[-1]
        head = p_to[1] if len(p_to[0]) < 45 else p_to[0]
        if (
            len(tail) < 24
            or len(head) < 24
            or tail.endswith(terminal)
            or GARBAGE_SEAM_RE.search(tail)
            or GARBAGE_SEAM_RE.search(head)
            or HEADING_START_RE.match(head)
            or re.fullmatch(r"[\d\s/·—–\-]+", head)
        ):
            continue
        used_pages.add(idx)
        seams.append(
            {
                "id": f"s{len(seams) + 1}",
                "page_from": idx + 1,
                "page_to": idx + 2,
                "tail": tail[-95:],
                "head": head[:95],
            }
        )
        if len(seams) >= limit:
            break
    return seams


def build_reference_pages(
    page_texts: list[str], max_samples: int = 5
) -> list[dict[str, Any]]:
    n = len(page_texts)
    if n == 0:
        return []
    fracs = [0.15, 0.35, 0.55, 0.75, 0.90]
    targets = [max(2, min(n - 1, int(round(n * f)))) for f in fracs]
    chosen: list[int] = []
    for t in targets:
        # Search small neighborhood for a rich non-TOC body page.
        best_p = None
        for offset in (0, 1, -1, 2, -2, 3, -3):
            p = t + offset
            if not (1 <= p <= n) or p in chosen:
                continue
            txt = page_texts[p - 1].strip()
            if len(txt) < 220 or txt.count("··") >= 3:
                continue
            if GARBAGE_SEAM_RE.search(txt[:80]) and len(txt) < 400:
                continue
            best_p = p
            break
        if best_p is not None:
            chosen.append(best_p)
    out: list[dict[str, Any]] = []
    for p in sorted(chosen)[:max_samples]:
        text = page_texts[p - 1].strip()
        out.append({"page_num": p, "text": text[:3500]})
    return out


def build_book_specs() -> list[dict[str, Any]]:
    """38 real books (19 dev + 19 test) across KO, EN, JA, ZH-Hans, ZH-Hant."""
    return [
        # ── KO (8: 4 dev + 4 test = 701p) ────────────────────────────────────
        {
            "book_id": "c_ko_phwr_measles",
            "split": "dev",
            "lang": "ko",
            "mode": "digital",
            "live_vlm_pick": True,
            "title": "국외 홍역 사건기반감시와 위험평가 결과 분석: 2023–2025년 우리나라 운영 경험",
            "publisher": "KDCA 질병관리청 (PHWR Vol.19 No.45, 2026)",
            "source_url": "https://www.phwr.org/journal/download_pdf.php?doi=10.56786/PHWR.2026.19.45.1",
            "landing_url": "https://www.phwr.org/journal/view.html?doi=10.56786/PHWR.2026.19.45.1",
            "license": "CC BY 4.0",
            "extra_hf": [r"www\.phwr\.org", r"Vol\s+19,\s+No\s+45,\s+2026"],
            "curated_chapters": [
                "초 록",
                "1. 연구 설계",
                "2. 국외 홍역 사건기반감시 운영",
                "3. 홍역 위험평가 방법",
                "1. 2023년 국외 홍역 감시분석 및 위험평가 결과",
                "2. 2024년 국외 홍역 감시분석 및 위험평가 결과",
                "3. 2025년 국외 홍역 감시분석 및 위험평가 결과",
            ],
        },
        {
            "book_id": "c_ko_prospect_thesis",
            "split": "dev",
            "lang": "ko",
            "mode": "digital",
            "title": "석사학위논문: 전망이론에 관한 실험적 연구",
            "publisher": "청주대학교 대학원 (Zenodo 8309280)",
            "zenodo_id": 8309280,
            "cache_file": "zen_ko_8309280.pdf",
            "source_url": "https://zenodo.org/records/8309280",
            "landing_url": "https://doi.org/10.5281/zenodo.8309280",
            "license": "CC BY 4.0",
            "extra_hf": [],
        },
        {
            "book_id": "c_ko_medical_ai_guide",
            "split": "dev",
            "lang": "ko",
            "mode": "digital",
            "title": "의료 데이터 기반 인공지능 모델 연구 가이드라인 (개정 최종)",
            "publisher": "Zenodo 22339326 (2026)",
            "zenodo_id": 22339326,
            "cache_file": "zen_ko_22339326.pdf",
            "source_url": "https://zenodo.org/records/22339326",
            "landing_url": "https://doi.org/10.5281/zenodo.22339326",
            "license": "CC BY 4.0",
            "extra_hf": [r"의료 데이터 기반 인공지능 모델 연구 가이드라인"],
        },
        {
            "book_id": "c_ko_phwr_korglass_scan",
            "split": "dev",
            "lang": "ko",
            "mode": "rasterized_scan",
            "scan": {"dpi": 180, "skew_deg": 0.9, "seed": 40101},
            "title": "제3기(2023–2025년) 국가 항균제 내성균 조사(Kor-GLASS) 운영 결과",
            "publisher": "KDCA 질병관리청 (PHWR Vol.19 No.44, 2026)",
            "source_url": "https://www.phwr.org/journal/download_pdf.php?doi=10.56786/PHWR.2026.19.44.1",
            "landing_url": "https://www.phwr.org/journal/view.html?doi=10.56786/PHWR.2026.19.44.1",
            "license": "CC BY 4.0",
            "extra_hf": [r"www\.phwr\.org", r"Vol\s+19,\s+No\s+44,\s+2026"],
        },
        {
            "book_id": "c_ko_phwr_translate",
            "split": "test",
            "lang": "ko",
            "mode": "digital",
            "title": "2025년 경남권 외국인 감염병 대응 관련 통‧번역 체계 현황 조사 연구",
            "publisher": "KDCA 질병관리청 (PHWR Vol.19 No.45, 2026)",
            "source_url": "https://www.phwr.org/journal/download_pdf.php?doi=10.56786/PHWR.2026.19.45.3",
            "landing_url": "https://www.phwr.org/journal/view.html?doi=10.56786/PHWR.2026.19.45.3",
            "license": "CC BY 4.0",
            "extra_hf": [r"www\.phwr\.org", r"Vol\s+19,\s+No\s+45,\s+2026"],
            "curated_chapters": [
                "초 록",
                "1. 연구 설계",
                "2. 국외 홍역 사건기반감시 운영",
                "3. 홍역 위험평가 방법",
                "1. 2023년 국외 홍역 감시분석 및 위험평가 결과",
                "2. 2024년 국외 홍역 감시분석 및 위험평가 결과",
                "3. 2025년 국외 홍역 감시분석 및 위험평가 결과",
            ],
        },
        {
            "book_id": "c_ko_dna_whitepaper",
            "split": "test",
            "lang": "ko",
            "mode": "digital",
            "title": "결정론적 DNA 해석 백서 (Mouse/mm39) v1.2",
            "publisher": "Zenodo 17963127",
            "zenodo_id": 17963127,
            "zenodo_prefer_key": "dna_interpretation_whitepaper_mm39_v1_2_ko_v1.pdf",
            "cache_file": "zen_ko_17963127.pdf",
            "source_url": "https://zenodo.org/records/17963127",
            "landing_url": "https://doi.org/10.5281/zenodo.17963127",
            "license": "CC BY 4.0",
            "extra_hf": [],
        },
        {
            "book_id": "c_ko_kcoc_accountability",
            "split": "test",
            "lang": "ko",
            "mode": "digital",
            "title": "국제개발협력 시민사회 회계 책무성·투명성 증진을 위한 연구보고서",
            "publisher": "KCOC (Zenodo 21333257)",
            "zenodo_id": 21333257,
            "cache_file": "zen_ko_21333257.pdf",
            "source_url": "https://zenodo.org/records/21333257",
            "landing_url": "https://doi.org/10.5281/zenodo.21333257",
            "license": "CC BY 4.0",
            "extra_hf": [],
        },
        {
            "book_id": "c_ko_kcoc_ngo_report",
            "split": "test",
            "lang": "ko",
            "mode": "digital",
            "title": "NGO봉사단 경험이 귀국 단원의 삶에 미친 영향에 관한 연구",
            "publisher": "KCOC / KOICA (Zenodo 21332887)",
            "zenodo_id": 21332887,
            "cache_file": "zen_ko_21332887.pdf",
            "source_url": "https://zenodo.org/records/21332887",
            "landing_url": "https://doi.org/10.5281/zenodo.21332887",
            "license": "CC BY 4.0",
            "extra_hf": [],
        },
        # ── EN (8: 4 dev + 4 test = 907p) ────────────────────────────────────
        {
            "book_id": "c_en_harness_handbook",
            "split": "dev",
            "lang": "en",
            "mode": "digital",
            "live_vlm_pick": True,
            "title": "Harness Handbook: Making Evolving Agent Harnesses Readable, Navigable, and Reliable",
            "publisher": "arXiv:2607.13285",
            "cache_file": "arxiv_2607.13285.pdf",
            "source_url": "https://arxiv.org/pdf/2607.13285",
            "landing_url": "https://arxiv.org/abs/2607.13285",
            "license": "CC BY 4.0",
            "extra_hf": [],
        },
        {
            "book_id": "c_en_llm_sem",
            "split": "dev",
            "lang": "en",
            "mode": "digital",
            "title": "Using LLM-Generated Scale Responses in Structural Equation Modeling",
            "publisher": "arXiv:2612.27941",
            "cache_file": "arxiv_2612.27941.pdf",
            "source_url": "https://arxiv.org/pdf/2612.27941",
            "landing_url": "https://arxiv.org/abs/2612.27941",
            "license": "CC BY 4.0",
            "extra_hf": [],
        },
        {
            "book_id": "c_en_rough_set_handbook",
            "split": "dev",
            "lang": "en",
            "mode": "digital",
            "title": "Handbook of Rough Set Extensions and Uncertainty Models",
            "publisher": "arXiv:2604.19794",
            "cache_file": "arxiv_2604.19794.pdf",
            "source_url": "https://arxiv.org/pdf/2604.19794",
            "landing_url": "https://arxiv.org/abs/2604.19794",
            "license": "CC BY 4.0",
            "extra_hf": [],
        },
        {
            "book_id": "c_en_game_of_life_scan",
            "split": "dev",
            "lang": "en",
            "mode": "real_scan",
            "title": "The Game of Life and How to Play It (1925)",
            "publisher": "Florence Scovel Shinn / Internet Archive (US Public Domain)",
            "cache_file": "ia_en_gameoflifehowtop00shin.pdf",
            "source_url": "https://archive.org/download/gameoflifehowtop00shin/gameoflifehowtop00shin.pdf",
            "landing_url": "https://archive.org/details/gameoflifehowtop00shin",
            "license": "Public Domain (1925)",
            "extra_hf": [r"The Game of Life and How to Play It"],
            "curated_chapters": [
                "The Game",
                "The Law of Prosperity",
                "The Power of the Word",
                "The Law of Nonresistance",
                "The Law of Karma and the Law of Forgiveness",
                "Casting the Burden",
                "Love",
                "Intuition or Guidance",
                "Perfect Self-Expression",
                "Denials and Affirmations",
            ],
        },
        {
            "book_id": "c_en_gazemem",
            "split": "test",
            "lang": "en",
            "mode": "digital",
            "title": "GazeMem: Gaze-Guided Object Memory for Long Egocentric Video QA",
            "publisher": "arXiv:2612.14510",
            "cache_file": "arxiv_2612.14510.pdf",
            "source_url": "https://arxiv.org/pdf/2612.14510",
            "landing_url": "https://arxiv.org/abs/2612.14510",
            "license": "CC BY 4.0",
            "extra_hf": [],
        },
        {
            "book_id": "c_en_forging_obstacles",
            "split": "test",
            "lang": "en",
            "mode": "digital",
            "title": "Forging Obstacles into Reasoning via Guided Exploration",
            "publisher": "arXiv:2612.27975",
            "cache_file": "arxiv_2612.27975.pdf",
            "source_url": "https://arxiv.org/pdf/2612.27975",
            "landing_url": "https://arxiv.org/abs/2612.27975",
            "license": "CC BY 4.0",
            "extra_hf": [],
        },
        {
            "book_id": "c_en_claude_code_handbook",
            "split": "test",
            "lang": "en",
            "mode": "digital",
            "title": "Claude Code Complete User Handbook",
            "publisher": "arXiv:2608.26742",
            "cache_file": "arxiv_2608.26742.pdf",
            "source_url": "https://arxiv.org/pdf/2608.26742",
            "landing_url": "https://arxiv.org/abs/2608.26742",
            "license": "CC BY 4.0",
            "extra_hf": [],
        },
        {
            "book_id": "c_en_kybalion_scan",
            "split": "test",
            "lang": "en",
            "mode": "real_scan",
            "title": "The Kybalion: A Study of the Hermetic Philosophy of Ancient Egypt and Greece (1908)",
            "publisher": "Three Initiates / Internet Archive (US Public Domain)",
            "cache_file": "ia_en_kybalionstudyofh00init.pdf",
            "source_url": "https://archive.org/download/kybalionstudyofh00init/kybalionstudyofh00init.pdf",
            "landing_url": "https://archive.org/details/kybalionstudyofh00init",
            "license": "Public Domain (1908)",
            "extra_hf": [r"THE KYBALION"],
            "curated_chapters": [
                "The Hermetic Philosophy",
                "The Seven Hermetic Principles",
                "Mental Transmutation",
                "The All",
                "The Mental Universe",
                "The Divine Paradox",
                "The All in All",
                "Planes of Correspondence",
                "Vibration",
                "Polarity",
                "Rhythm",
                "Causation",
                "Gender",
                "Mental Gender",
                "Hermetic Axioms",
            ],
        },
        # ── JA (8: 4 dev + 4 test = 693p) ────────────────────────────────────
        {
            "book_id": "c_ja_nanzan_verb_scan",
            "split": "dev",
            "lang": "ja",
            "mode": "real_scan",
            "live_vlm_pick": True,
            "image_only_real_scan": True,
            "title": "中国の大学における日本語専攻生を対象にした日本語の自他動詞の習得研究",
            "publisher": "南山言語科学 第12号 (2017) / Zenodo 5095171",
            "zenodo_id": 5095171,
            "cache_file": "zen_ja_5095171.pdf",
            "source_url": "https://zenodo.org/records/5095171",
            "landing_url": "https://doi.org/10.5281/zenodo.5095171",
            "license": "CC BY 4.0",
            "extra_hf": [r"南山言語科学\s*第\s*12\s*号", r"[-－−]\s*\d{2,3}\s*[-－−]"],
            "curated_chapters": [
                "1. はじめに",
                "2. 先行研究とその問題点",
                "3. 研究課題と研究仮説",
                "7. 本研究のまとめ",
            ],
            "curated_min_tables": 3,
            "curated_footnotes": 14,
        },
        {
            "book_id": "c_ja_fin_exclusion_wp",
            "split": "dev",
            "lang": "ja",
            "mode": "digital",
            "title": "外国人住民金融排除白書 ver1.02",
            "publisher": "Zenodo 16963317",
            "zenodo_id": 16963317,
            "cache_file": "zen_ja_16963317.pdf",
            "source_url": "https://zenodo.org/records/16963317",
            "landing_url": "https://doi.org/10.5281/zenodo.16963317",
            "license": "CC BY-SA 4.0",
            "extra_hf": [],
        },
        {
            "book_id": "c_ja_jnlp_jmteb",
            "split": "dev",
            "lang": "ja",
            "mode": "digital",
            "title": "JMTEBとJMTEB-lite：日本語テキスト埋め込みベンチマークおよびその軽量版",
            "publisher": "自然言語処理 Vol.33 No.4 / J-STAGE (2026)",
            "cache_file": "jnlp_33_1991.pdf",
            "source_url": "https://www.jstage.jst.go.jp/article/jnlp/33/4/33_1991/_pdf",
            "landing_url": "https://www.jstage.jst.go.jp/article/jnlp/33/4/33_1991/_article/-char/ja",
            "license": "CC BY 4.0",
            "extra_hf": [r"自然言語処理\s+Vol\.\s*33"],
        },
        {
            "book_id": "c_ja_statistics_1886",
            "split": "dev",
            "lang": "ja",
            "mode": "digital",
            "title": "『スタチスチック』雑誌第1号(1886年)に見る「統計は国家の眼なり」",
            "publisher": "Zenodo 19136073",
            "zenodo_id": 19136073,
            "cache_file": "zen_ja_19136073.pdf",
            "source_url": "https://zenodo.org/records/19136073",
            "landing_url": "https://doi.org/10.5281/zenodo.19136073",
            "license": "CC BY 4.0",
            "extra_hf": [],
        },
        {
            "book_id": "c_ja_soccer_thesis",
            "split": "test",
            "lang": "ja",
            "mode": "digital",
            "title": "サッカーにおける選手位置とパスコースの可聴化システム（卒業論文）",
            "publisher": "日本大学文理学部 / Zenodo 10652744",
            "zenodo_id": 10652744,
            "cache_file": "zen_ja_10652744.pdf",
            "source_url": "https://zenodo.org/records/10652744",
            "landing_url": "https://doi.org/10.5281/zenodo.10652744",
            "license": "CC BY 4.0",
            "extra_hf": [],
        },
        {
            "book_id": "c_ja_solar_potential",
            "split": "test",
            "lang": "ja",
            "mode": "digital",
            "title": "地域条例・建物特性を考慮した太陽光発電の導入ポテンシャル評価",
            "publisher": "日本エネルギー経済研究所 / Zenodo 13328721",
            "zenodo_id": 13328721,
            "cache_file": "zen_ja_13328721.pdf",
            "source_url": "https://zenodo.org/records/13328721",
            "landing_url": "https://doi.org/10.5281/zenodo.13328721",
            "license": "CC BY 4.0",
            "extra_hf": [],
        },
        {
            "book_id": "c_ja_jnlp_patent_mt",
            "split": "test",
            "lang": "ja",
            "mode": "digital",
            "title": "特許機械翻訳の課題解決に向けた機械翻訳技術解説",
            "publisher": "自然言語処理 Vol.29 No.3 / J-STAGE (2022)",
            "cache_file": "jnlp_29_925.pdf",
            "source_url": "https://www.jstage.jst.go.jp/article/jnlp/29/3/29_925/_pdf",
            "landing_url": "https://www.jstage.jst.go.jp/article/jnlp/29/3/29_925/_article/-char/ja",
            "license": "CC BY 4.0",
            "extra_hf": [r"自然言語処理\s+Vol\.\s*29"],
        },
        {
            "book_id": "c_ja_nspire_manual",
            "split": "test",
            "lang": "ja",
            "mode": "digital",
            "max_pages": 189,
            "slice_note": "p.1-189/414 (Ch.1-Ch.6 complete before Ch.7)",
            "title": "TI-Nspire CX CAS 操作マニュアル (Ch.1–Ch.6, p.1–189/414)",
            "publisher": "一関工業高等専門学校 / Zenodo 21388943",
            "zenodo_id": 21388943,
            "cache_file": "zen_ja_21388943.pdf",
            "source_url": "https://zenodo.org/records/21388943",
            "landing_url": "https://doi.org/10.5281/zenodo.21388943",
            "license": "CC BY 4.0",
            "extra_hf": [],
        },
        # ── ZH-Hans (7: 4 dev + 3 test = 443p) ───────────────────────────────
        {
            "book_id": "c_zhs_hydroagent_wp",
            "split": "dev",
            "lang": "zh_hans",
            "mode": "digital",
            "live_vlm_pick": True,
            "title": "水利行业智能体白皮书：现状、洞察与未来方向",
            "publisher": "HydroAgent-Lab / Zenodo 23230110",
            "zenodo_id": 23230110,
            "cache_file": "zen_zhs_23230110.pdf",
            "source_url": "https://zenodo.org/records/23230110",
            "landing_url": "https://doi.org/10.5281/zenodo.23230110",
            "license": "CC BY 4.0",
            "extra_hf": [],
        },
        {
            "book_id": "c_zhs_cpp_design",
            "split": "dev",
            "lang": "zh_hans",
            "mode": "digital_broken_cmap",
            "broken_cmap": True,
            "title": "面向对象技术与编程课程设计——宾馆房间管理系统",
            "publisher": "Zenodo 6364006",
            "zenodo_id": 6364006,
            "cache_file": "zen_zhs_6364006.pdf",
            "source_url": "https://zenodo.org/records/6364006",
            "landing_url": "https://doi.org/10.5281/zenodo.6364006",
            "license": "CC BY-SA 4.0",
            "extra_hf": [],
            "curated_chapters": [
                "1 问题描述",
                "2 基本要求",
                "3 需求分析",
                "4 概要设计",
                "5 详细设计",
                "6 调试分析",
                "7 用户使用说明",
                "8 测试结果",
                "9 程序设计总结",
            ],
            "curated_min_figures": 2,
        },
        {
            "book_id": "c_zhs_citespace_guide",
            "split": "dev",
            "lang": "zh_hans",
            "mode": "digital",
            "title": "CiteSpace 中文指南（第3版）",
            "publisher": "李杰 / Zenodo 14675599",
            "zenodo_id": 14675599,
            "zenodo_prefer_key": "CiteSpace 中文指南（第3版）.pdf",
            "cache_file": "zen_zhs_14675599.pdf",
            "source_url": "https://zenodo.org/records/14675599",
            "landing_url": "https://doi.org/10.5281/zenodo.14675599",
            "license": "CC BY 4.0",
            "extra_hf": [],
        },
        {
            "book_id": "c_zhs_nmt_manual_scan",
            "split": "dev",
            "lang": "zh_hans",
            "mode": "rasterized_scan",
            "scan": {"dpi": 180, "skew_deg": 0.8, "seed": 40102},
            "title": "非损伤微测技术 NMT 产品手册 (V2.0)",
            "publisher": "Zenodo 8437350",
            "zenodo_id": 8437350,
            "cache_file": "zen_zhs_8437350.pdf",
            "source_url": "https://zenodo.org/records/8437350",
            "landing_url": "https://doi.org/10.5281/zenodo.8437350",
            "license": "CC BY 4.0",
            "extra_hf": [],
        },
        {
            "book_id": "c_zhs_web6_whitepaper",
            "split": "test",
            "lang": "zh_hans",
            "mode": "digital",
            "title": "Web6.0 Whitepaper v5.6: 现实锚定·人机共治·社会共识网络",
            "publisher": "韩磊 / Zenodo 23387010",
            "zenodo_id": 23387010,
            "cache_file": "zen_zhs_23387010.pdf",
            "source_url": "https://zenodo.org/records/23387010",
            "landing_url": "https://doi.org/10.5281/zenodo.23387010",
            "license": "CC BY-SA 4.0",
            "extra_hf": [],
        },
        {
            "book_id": "c_zhs_sci_of_sci",
            "split": "test",
            "lang": "zh_hans",
            "mode": "digital",
            "title": "SCI of SCI 中文指南（第1版）",
            "publisher": "李杰 / Zenodo 14883077",
            "zenodo_id": 14883077,
            "cache_file": "zen_zhs_14883077.pdf",
            "source_url": "https://zenodo.org/records/14883077",
            "landing_url": "https://doi.org/10.5281/zenodo.14883077",
            "license": "CC BY 4.0",
            "extra_hf": [],
        },
        {
            "book_id": "c_zhs_mysql_notes",
            "split": "test",
            "lang": "zh_hans",
            "mode": "digital",
            "title": "全国计算机等级考试二级 MySQL 学习笔记",
            "publisher": "Zenodo 3518079",
            "zenodo_id": 3518079,
            "cache_file": "zen_zhs_3518079.pdf",
            "source_url": "https://zenodo.org/records/3518079",
            "landing_url": "https://doi.org/10.5281/zenodo.3518079",
            "license": "CC BY 4.0",
            "extra_hf": [],
        },
        # ── ZH-Hant (7: 3 dev + 4 test = 734p) ───────────────────────────────
        {
            "book_id": "c_zht_robot_street_ch0",
            "split": "dev",
            "lang": "zh_hant",
            "mode": "digital",
            "live_vlm_pick": True,
            "max_pages": 38,
            "slice_note": "p.1-38/318 (作者序 + 序章 + 第0章 complete before 第一篇)",
            "title": "機器人上街之後：實體 AI 時代，誰負責、誰叫得停？ (p.1–38/318)",
            "publisher": "盧建旭 Lancelot Lu / Zenodo 24647867",
            "zenodo_id": 24647867,
            "cache_file": "zen_zht_24647867.pdf",
            "source_url": "https://zenodo.org/records/24647867",
            "landing_url": "https://doi.org/10.5281/zenodo.24647867",
            "license": "CC BY 4.0",
            "extra_hf": [],
        },
        {
            "book_id": "c_zht_policy_wp",
            "split": "dev",
            "lang": "zh_hant",
            "mode": "digital",
            "title": "問題是用倒的：新市府上任前必須接住的三十二件事（政策白皮書 V1.3b）",
            "publisher": "盧建旭 Lancelot Lu / Zenodo 24657389",
            "zenodo_id": 24657389,
            "cache_file": "zen_zht_24657389.pdf",
            "source_url": "https://zenodo.org/records/24657389",
            "landing_url": "https://doi.org/10.5281/zenodo.24657389",
            "license": "CC BY 4.0",
            "extra_hf": [],
        },
        {
            "book_id": "c_zht_ai_mgmt_book",
            "split": "dev",
            "lang": "zh_hant",
            "mode": "digital",
            "title": "AI 治理的管理學（全書 V1.1）",
            "publisher": "盧建旭 Lancelot Lu / Zenodo 24456099",
            "zenodo_id": 24456099,
            "cache_file": "zen_zht_24456099.pdf",
            "source_url": "https://zenodo.org/records/24456099",
            "landing_url": "https://doi.org/10.5281/zenodo.24456099",
            "license": "CC BY 4.0",
            "extra_hf": [],
        },
        {
            "book_id": "c_zht_triathlon_thesis",
            "split": "test",
            "lang": "zh_hant",
            "mode": "digital",
            "title": "四週水中阻力訓練介入對鐵人三項選手身體組成之影響（碩士論文）",
            "publisher": "臺北市立大學 / Zenodo 19280314",
            "zenodo_id": 19280314,
            "cache_file": "zen_zht_19280314.pdf",
            "source_url": "https://zenodo.org/records/19280314",
            "landing_url": "https://doi.org/10.5281/zenodo.19280314",
            "license": "CC BY 4.0",
            "extra_hf": [],
        },
        {
            "book_id": "c_zht_ai_gov_part1",
            "split": "test",
            "lang": "zh_hant",
            "mode": "digital",
            "max_pages": 70,
            "slice_note": "p.1-70/605 (序言 + 全書摘要 + 導讀 + 第一篇 complete before 第二篇)",
            "title": "AI 治理：從技術生態系到國家與社會制度的轉型 (第一篇, p.1–70/605)",
            "publisher": "盧建旭 Lancelot Lu / Zenodo 24454949",
            "zenodo_id": 24454949,
            "cache_file": "zen_zht_24454949.pdf",
            "source_url": "https://zenodo.org/records/24454949",
            "landing_url": "https://doi.org/10.5281/zenodo.24454949",
            "license": "CC BY 4.0",
            "extra_hf": [],
        },
        {
            "book_id": "c_zht_public_org_book",
            "split": "test",
            "lang": "zh_hant",
            "mode": "digital",
            "max_pages": 175,
            "slice_note": "p.1-175/384 (前言 + 第一部 + 第二部 complete before 第三部)",
            "title": "治理時代的公共組織行為（第一、二部, p.1–175/384）",
            "publisher": "盧建旭 Lancelot Lu / Zenodo 24249986",
            "zenodo_id": 24249986,
            "cache_file": "zen_zht_24249986.pdf",
            "source_url": "https://zenodo.org/records/24249986",
            "landing_url": "https://doi.org/10.5281/zenodo.24249986",
            "license": "CC BY 4.0",
            "extra_hf": [],
        },
        {
            "book_id": "c_zht_bureaucracy_scan",
            "split": "test",
            "lang": "zh_hant",
            "mode": "rasterized_scan",
            "max_pages": 34,
            "slice_note": "p.1-34/403 (序章 + 第1章 complete before 第2章, rasterized 180 DPI)",
            "scan": {"dpi": 180, "skew_deg": 0.9, "seed": 40103},
            "title": "官僚心理學：簽押的千斤重擔（序章–第1章, p.1–34/403）",
            "publisher": "盧建旭 Lancelot Lu / Zenodo 24455107",
            "zenodo_id": 24455107,
            "cache_file": "zen_zht_24455107.pdf",
            "source_url": "https://zenodo.org/records/24455107",
            "landing_url": "https://doi.org/10.5281/zenodo.24455107",
            "license": "CC BY 4.0",
            "extra_hf": [],
        },
    ]


def main() -> None:
    parser = argparse.ArgumentParser(description="Build & freeze Layer C book corpus")
    parser.add_argument(
        "--local-cache",
        type=Path,
        default=None,
        help="Optional directory with pre-downloaded candidate PDFs",
    )
    parser.add_argument(
        "--refreeze",
        action="store_true",
        help="Overwrite FROZEN_CAMPAIGN_C.sha256 even if it already exists",
    )
    args = parser.parse_args()

    if FROZEN_PATH.exists() and not args.refreeze:
        raise SystemExit(
            f"{FROZEN_PATH} already exists; refusing to mutate frozen test split without --refreeze"
        )

    DEV_DIR.mkdir(parents=True, exist_ok=True)
    TEST_DIR.mkdir(parents=True, exist_ok=True)

    specs = build_book_specs()
    # Sanity check uniqueness of book_ids.
    ids = [s["book_id"] for s in specs]
    if len(ids) != len(set(ids)):
        raise RuntimeError("Duplicate book_id in specs")

    manifest_rows: list[dict[str, Any]] = []
    lang_counts: Counter[str] = Counter()
    lang_pages: Counter[str] = Counter()
    split_counts: Counter[str] = Counter()
    split_pages: Counter[str] = Counter()
    mode_counts: Counter[str] = Counter()
    total_pages = 0

    with tempfile.TemporaryDirectory() as tmp:
        tmp_dir = Path(tmp)
        for sp in specs:
            bid = sp["book_id"]
            split = sp["split"]
            target_dir = DEV_DIR if split == "dev" else TEST_DIR
            raw_pdf = tmp_dir / f"{bid}_raw.pdf"
            digital_pdf = tmp_dir / f"{bid}_digital.pdf"
            out_pdf = target_dir / f"{bid}.pdf"
            out_gt = target_dir / f"{bid}.book_truth.json"

            print(f"[{split}] Preparing {bid} ({sp['lang']}, {sp['mode']}) ...")
            src_sha = download_or_cache_pdf(sp, raw_pdf, args.local_cache)
            raw_pages = pdf_page_count(raw_pdf)
            slice_pdf_max_pages(raw_pdf, digital_pdf, sp.get("max_pages"))
            pages_count = pdf_page_count(digital_pdf)
            if not (20 <= pages_count <= 300):
                raise RuntimeError(f"{bid}: expected 20..300 pages, got {pages_count}")

            is_image_only_real_scan = bool(sp.get("image_only_real_scan"))
            has_broken_cmap = bool(sp.get("broken_cmap"))
            if is_image_only_real_scan or has_broken_cmap:
                chapters = sp.get("curated_chapters", [])
                hf_patterns = list(sp.get("extra_hf", []))
                min_figs = int(sp.get("curated_min_figures", 0))
                min_tbls = int(sp.get("curated_min_tables", 0))
                fn_est = int(sp.get("curated_footnotes", 0))
                seams: list[dict[str, Any]] = []
                ref_pages: list[dict[str, Any]] = []
            else:
                page_texts = extract_page_texts(digital_pdf)
                if len(page_texts) != pages_count:
                    # Pad/trim minor pdftotext trailing mismatch conservatively.
                    if len(page_texts) > pages_count:
                        page_texts = page_texts[:pages_count]
                    else:
                        page_texts.extend([""] * (pages_count - len(page_texts)))
                chapters = (
                    sp.get("curated_chapters")
                    or extract_outline_chapters(raw_pdf, sp.get("max_pages"))
                    or fallback_chapters(page_texts)
                )
                hf_patterns = detect_running_hf_patterns(
                    page_texts, sp.get("extra_hf", [])
                )
                min_figs = count_unique_labels(page_texts, FIG_RE)
                min_tbls = count_unique_labels(page_texts, TBL_RE)
                fn_est = sum(len(FN_RE.findall(t)) for t in page_texts)
                seams = extract_cross_page_seams(page_texts, limit=6)
                ref_pages = build_reference_pages(page_texts, max_samples=5)

            scan = sp.get("scan")
            if scan:
                print(
                    f"  Rasterizing {bid} ({pages_count}p @ {scan['dpi']} DPI, {scan['skew_deg']} deg skew) ..."
                )
                rasterize_multipage_scan(
                    digital_pdf, out_pdf, scan["dpi"], scan["skew_deg"], scan["seed"]
                )
                check_txt = subprocess.check_output(
                    ["pdftotext", str(out_pdf), "-"],
                    text=True,
                    stderr=subprocess.DEVNULL,
                ).strip()
                if check_txt:
                    raise RuntimeError(
                        f"Rasterized scan {bid} leaked {len(check_txt)} native chars"
                    )
            else:
                shutil.copy2(digital_pdf, out_pdf)

            final_pages = pdf_page_count(out_pdf)
            if final_pages != pages_count:
                raise RuntimeError(
                    f"{bid}: final page count {final_pages} != expected {pages_count}"
                )

            is_scanned = sp["mode"] in ("real_scan", "rasterized_scan")
            truth = {
                "book_id": bid,
                "lang": sp["lang"],
                "pages": final_pages,
                "is_scanned": is_scanned,
                "expected_chapters": chapters,
                "running_hf_patterns": hf_patterns,
                "min_expected_figures": min_figs,
                "min_expected_tables": min_tbls,
                "expected_footnotes": fn_est,
                "sample_cross_page_seams": seams,
                "reference_text_pages": ref_pages,
            }
            out_gt.write_text(
                json.dumps(truth, ensure_ascii=False, indent=2) + "\n",
                encoding="utf-8",
            )

            pdf_sha = sha256_file(out_pdf)
            gt_sha = sha256_file(out_gt)
            size_mb = round(out_pdf.stat().st_size / (1024 * 1024), 2)

            total_pages += final_pages
            lang_counts[sp["lang"]] += 1
            lang_pages[sp["lang"]] += final_pages
            split_counts[split] += 1
            split_pages[split] += final_pages
            mode_counts[sp["mode"]] += 1

            manifest_rows.append(
                {
                    "book_id": bid,
                    "split": split,
                    "lang": sp["lang"],
                    "title": sp["title"],
                    "publisher": sp["publisher"],
                    "mode": sp["mode"],
                    "is_scanned": is_scanned,
                    "broken_cmap": has_broken_cmap,
                    "live_vlm_pick": bool(sp.get("live_vlm_pick")),
                    "pages": final_pages,
                    "raw_pages": raw_pages,
                    "slice_note": sp.get("slice_note"),
                    "size_mb": size_mb,
                    "chapters": len(chapters),
                    "hf_patterns": len(hf_patterns),
                    "min_figs": min_figs,
                    "min_tbls": min_tbls,
                    "fn_est": fn_est,
                    "seams": len(seams),
                    "ref_pages": len(ref_pages),
                    "license": sp["license"],
                    "landing_url": sp["landing_url"],
                    "source_url": sp["source_url"],
                    "source_sha256": src_sha,
                    "pdf_sha256": pdf_sha,
                    "truth_sha256": gt_sha,
                }
            )
            print(
                f"  OK {bid}: {final_pages}p, {size_mb} MB, ch={len(chapters)}, "
                f"hf={len(hf_patterns)}, figs>={min_figs}, tbls>={min_tbls}, "
                f"fn~{fn_est}, seams={len(seams)}, refs={len(ref_pages)}"
            )

    # Freeze EVERY file inside test/ BEFORE any evaluation runs.
    frozen_lines = [
        f"{sha256_file(p)}  data/layer_c/test/{p.name}"
        for p in sorted(TEST_DIR.iterdir())
        if p.is_file() and not p.name.startswith(".")
    ]
    FROZEN_PATH.write_text("\n".join(frozen_lines) + "\n", encoding="utf-8")

    manifest = {
        "corpus": "layer_c_real_books",
        "version": "1.0",
        "total_books": len(manifest_rows),
        "total_pages": total_pages,
        "by_split": {
            k: {"books": split_counts[k], "pages": split_pages[k]}
            for k in sorted(split_counts)
        },
        "by_lang": {
            k: {"books": lang_counts[k], "pages": lang_pages[k]}
            for k in sorted(lang_counts)
        },
        "by_mode": dict(sorted(mode_counts.items())),
        "frozen_sha256_file": FROZEN_PATH.name,
        "frozen_entries": len(frozen_lines),
        "v1_overlap_count": 0,
        "note": (
            "Rasterized scans embed creation timestamps inside Pillow PDF headers, "
            "so freshly regenerated scan PDF hashes differ from FROZEN_CAMPAIGN_C.sha256. "
            "All digital book truth files are extracted strictly before rasterization. "
            "c_ja_nanzan_verb_scan is an authentic 0-char image-only scanned paper with "
            "visually curated chapters/HF/tables/footnotes and empty reference_text_pages."
        ),
        "books": manifest_rows,
    }
    MANIFEST_PATH.write_text(
        json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    print(
        f"\nDONE: {len(manifest_rows)} books, {total_pages} pages, "
        f"dev={split_counts['dev']} ({split_pages['dev']}p), "
        f"test={split_counts['test']} ({split_pages['test']}p), "
        f"frozen={len(frozen_lines)} entries -> {FROZEN_PATH}"
    )


if __name__ == "__main__":
    main()
