# unspine

**Cut the rigid print spine off PDFs and turn them into clean, validated, reflowable EPUB 3.3 books.**

`unspine` is a production-grade open-source **PDF → EPUB 3.3** converter written in **Rust** (`axum` visual Web Studio + CLI + library crates). Instead of blindly sending every page to an expensive general-purpose VLM—or trusting brittle heuristic extractors that scramble multi-column layouts, Korean spacing, Japanese vertical text, and broken CJK CMaps—`unspine` pairs a fast **zero-output-token Decisions planner** (`d1.3-ultra` / `gpt-6-luna` / OpenAI-compatible fallback) with a configurable **OpenAI-schema Vision LLM** (defaulting to `muse-ember-1.1`) and a **4-tier deterministic + visual verification pipeline**.

![unspine Web Studio — Landing](docs/screenshots/01-landing.png)

---

## Why `unspine`?

Most modern document parsers stop at Markdown/JSON for RAG. Converting a real multilingual book or research PDF into a publication-grade EPUB 3.3 fails for structural—not merely OCR—reasons:

- **Decisions-First Planning & Routing**: A single zero-output-token Decisions pass per page classifies layout (`single`, `two_column`, `vertical_rl`, `table_heavy`, `scanned`, `cover`, `blank`), locates figure/table/header/footer bounding boxes, detects cross-page sentence continuation, and enforces a **12-clause fail-closed `NativeFastPath` gate** so clean digital prose converts at `$0` while scanned, broken-CMap, multi-column, or complex pages route to Vision LLM.
- **Zero-Poisoning CJK & Multilingual Engine**: Deterministic 8-step Unicode hygiene runs *before* health scoring, VLM anchoring, and EPUB emission — repairing macOS Hangul NFD decomposition while preserving Old Hangul (*옛한글*), mapping all 214 Kangxi Radicals (`U+2F00..=2FDF`) to Unified Ideographs, preserving Japanese IVS (`U+E0100..=E01EF`), stripping invisible `3 Tr` legacy OCR layers & faux-bold overstrikes, and splitting 2-up landscape RTL/LTR book spreads.
- **Set-of-Mark Grounding & 4-Rung Recovery**: Figure/table regions are cropped at 300 DPI using adaptive median+MAD whitespace-projection snapping (respecting caption/prose hard walls) and bound via Set-of-Mark overlays so figures land right beside their captions. Reasoning-model `finish_reason: "length"` or empty-content responses traverse a 4-rung recovery ladder (budget bump → 2-strip spatial split & stitch → optional supervisor VLM → clean native / lossless raster fallback) — guaranteeing **zero silent blank or dropped pages**.
- **Publication-Grade EPUB 3.3 + 7-Layer Validator**: Pure-Rust OCF/ZIP packager (stored zero-extra-field `mimetype`, `content.opf`, `nav.xhtml` with `toc`/`landmarks`/`page-list`, `toc.ncx`), theme-neutral CJK typography CSS (`:lang(ko)` `keep-all`, Japanese `vertical-rl` + W3C `<ruby>` + `tate-chu-yoko` + *kenten*), single-renderer preview parity, built-in 7-layer structural validator, and optional **W3C EPUBCheck 5.x** verification.
- **Visual Axum Web Studio with Human-in-the-Loop (HITL) Review**: Single embedded binary (`rust-embed`, zero Node runtime). Drop multiple PDFs, watch the top-to-bottom optical scanning beam reveal detected regions on the left while real EPUB chapters materialize on the right, and resolve flagged crops or uncertain scans via a side-by-side halo-crop modal.

| Live Split-Screen Optical Scan & Reflow | Human-in-the-Loop Halo-Crop Review Modal |
| :---: | :---: |
| ![Split Studio](docs/screenshots/03-split-studio.png) | ![HITL Review Modal](docs/screenshots/02-hitl-modal.png) |

---

## Benchmarks (Full Multi-Page Books, Real-World CC BY 4.0 & Adversarial Suites)

All numbers below are **100% deterministic, reproducible, and executed locally** via `unspine eval`, `unspine eval-book`, and `bench/run_baselines.py` on Apple M4 Pro (64 GiB RAM) — plus Google Colab NVIDIA L4 (23 GiB VRAM, 52 GiB RAM) for CUDA-only `pdf-craft 2.7.1` — against **three strictly frozen SHA-256 corpora** (`FROZEN_BOOK.sha256`, `FROZEN_REAL.sha256`, `FROZEN.sha256`).

- **No cherry-picking**: Failed, crashed, or timed-out documents/books remain in the denominator scored as `0.0`.
- **Fair E2E EPUB3 comparison**: Native EPUB3 tools (`unspine`, `pdf-craft 2.7.1`) are compared directly against Markdown parsers (`MinerU 4.4.6`, `Marker 2.2.1`, `Docling 2.159.1`, `PyMuPDF4LLM 2.3`, `raw_vlm`) wrapped with Pandoc 3.10 EPUB3 (`(+pandoc wrap)`), and Markdown parsers are also scored EPUB-agnostically on **Core Extraction (M1–M5 / 90)**.
- **Statistical honesty**: Every headline comparison reports **10,000-resample Paired Bootstrap 95% CIs** and per-doc `W-T-L` (tie band `|Δ| < 0.5`). Whenever a 95% CI crosses `0`, the verdict is explicitly reported as **`Statistically Tied`** — never exaggerated as superiority.

---

### 1. Full Multi-Page Books (`corpus/v1/test-book` — 8 Real CC BY 4.0 Books, 247 Pages)

8 complete multi-page CC BY 4.0 books/papers across **Korean, English, Japanese, and Chinese** (20–60 pages/book, 247 pages total, including 2 full-book 190-DPI image-only scans with 0 native text): `book_ko_phwr_pcr` (20p), `book_ko_phwr_travel_scan` (20p scan), `book_en_geodiffusion` (23p), `book_en_olmocr` (33p), `book_ja_ruri` (39p), `book_ja_matcha_scan` (20p scan), `book_zh_hant_wp002` (32p), and `book_zh_hans_capproxies` (60p). Reproducible via `python3 corpus/v1/fetch_book_corpus.py` (see [`corpus/v1/BOOK_SOURCES.md`](corpus/v1/BOOK_SOURCES.md) and [`docs/benchmarks/test-book-report.md`](docs/benchmarks/test-book-report.md)).

> Weights: TOC/Chapters 20 + Cross-Page Stitching 20 + H/F Cleanliness 15 + Sampled Text Fidelity 20 + Figures/Tables 15 + W3C EPUBCheck 5.4.0 Validity 10.

| Rank | Tool | Packaging | Books | Pages | **Mean Book/100** | TOC F1 | Stitch% | H/F Leak% (↓) | Text NES | Fig% | W3C EPUBCheck | Sec/Page | API $/100p | NativeFast% |
|---:|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **1** | **`unspine`** (`0.1.0`, `d1.3-ultra` + `muse-ember-1.1`) | `Native EPUB3` | **8/8** | 247 | **57.66** | 0.204 | **21.2%** | 4.6% | 0.681 | 82.9% | **8/8 (100%)** | 3.47s | $0.164 | 23.5% |
| 2 | `mineru_standard` (`4.4.6`, `MinerU2.5-Pro-1.2B` Metal) | `(+pandoc wrap)` | 8/8 | 247 | **51.18** | 0.287 | 5.0% | 9.3% | 0.665 | 99.0% | 4/8 (50%) | 2.37s | $0.000 | N/A |
| 3 | `docling` (`2.159.1`, `layout-heron` + `ocrmac`) | `(+pandoc wrap)` | 8/8 | 247 | **50.99** | 0.234 | 2.5% | **4.4%** | 0.592 | **100.0%** | 5/8 (62.5%) | 0.63s | $0.000 | N/A |
| 4 | `mineru_flash` (`4.4.6`) | `(+pandoc wrap)` | 8/8 | 247 | **50.33** | **0.314** | 11.2% | 10.0% | 0.662 | **100.0%** | 5/8 (62.5%) | 0.43s | $0.000 | N/A |
| 5 | `marker` (`2.2.1`, `indra-ocr 1.3.1` ONNX) | `(+pandoc wrap)` | 8/8 | 247 | **49.36** | 0.244 | 18.8% | 8.0% | **0.751** | 25.0% | 4/8 (50%) | 0.35s | $0.000 | N/A |
| 6 | `pdftotext + pandoc` (`26.04.0` / `3.10`) | `(+pandoc wrap)` | 8/8 | 247 | **25.89** | 0.000 | 0.0% | 37.9% | 0.632 | 25.0% | 3/8 (37.5%) | 0.01s | $0.000 | N/A |
| 7 | `pdf-craft` (`2.7.1`, `DeepSeek-OCR`, Colab NVIDIA L4) | `Native EPUB3` | 0/4* | 95 | **0.00*** | 0.000 | 0.0% | — | 0.000 | 0.0% | 0/4* | >17.7s* | $0.000 | N/A |

*\*`pdf-craft 2.7.1` was evaluated on 4 representative books (`book_ko_phwr_pcr` 20p, `book_en_geodiffusion` 23p, `book_ja_matcha_scan` 20p scan, `book_zh_hant_wp002` 32p) on Google Colab NVIDIA L4 (23 GiB VRAM, 52 GiB RAM); all 4/4 hit the 420 s/book timeout because serial `DeepSeek-OCR` without a native fast-path requires ~11–35 min per 20–32p book.*

#### Paired Bootstrap 95% CI (`test-book`, 10,000 Resamples)

| Comparison | Paired Books | Mean Δ (Book/100) | 95% Bootstrap CI | W-T-L | Honest Verdict |
|---|---:|---:|---:|---:|---|
| `unspine` vs `mineru_standard (+pandoc wrap)` | 8 | +6.48 | [-0.69, +13.41] | 6-0-2 | **Statistically Tied** *(6/6 CJK wins, 2 EN arXiv losses)* |
| `unspine` vs `docling (+pandoc wrap)` | 8 | +6.67 | [-1.63, +14.18] | 6-0-2 | **Statistically Tied** *(6/6 CJK wins, 2 EN arXiv losses)* |
| `unspine` vs `mineru_flash (+pandoc wrap)` | 8 | +7.34 | [-1.30, +15.41] | 6-0-2 | **Statistically Tied** *(6/6 CJK wins, 2 EN arXiv losses)* |
| `unspine` vs `marker (+pandoc wrap)` | 8 | +8.30 | [+2.23, +14.28] | 6-0-2 | **Significantly Higher (95% CI > 0)** |
| `unspine` vs `pdftotext + pandoc` | 8 | +31.77 | [+28.46, +36.24] | 8-0-0 | **Significantly Higher (95% CI > 0)** |
| `unspine` vs `pdf-craft 2.7.1` *(Colab L4)* | 4 | +57.33 | [+47.18, +66.94] | 4-0-0 | **Significantly Higher** *(4/4 timeouts on L4)* |

#### Why Decisions + Hybrid Pipeline Beats Raw VLM at Book Scale (Same `muse-ember-1.1`, Same 6-Way Parallelism)

Direct head-to-head ablation on a 33-page digital book and a 20-page scanned Korean book ([`docs/benchmarks/test-book-rawvlm-ablation.md`](docs/benchmarks/test-book-rawvlm-ablation.md)):

| Book | Tool (both `muse-ember-1.1`, 6-way parallel) | **Book/100** | Fig% | W3C EPUBCheck | Total Time | Sec/Page | API $/Book | $/100p | NativeFast% |
|---|---|---:|---:|---|---:|---:|---:|---:|---:|
| `book_en_olmocr` (33p digital) | **`unspine`** (`Native EPUB3`) | **61.24** | 16.7% | **PASS** | **51.4s** | **1.56s** | **$0.0142** | **$0.043** | **84.8%** |
| `book_en_olmocr` (33p digital) | `raw_vlm (+pandoc wrap)` | **0.00** | 0.0% | FAIL *(Pandoc exit 64)* | 71.0s | 2.15s | $0.0589 | $0.179 | 0% |
| `book_ko_phwr_travel_scan` (20p scan) | **`unspine`** (`Native EPUB3`) | **52.70** | **100.0%** | **PASS** | 98.4s | 4.92s | $0.0471 | $0.236 | 0% |
| `book_ko_phwr_travel_scan` (20p scan) | `raw_vlm (+pandoc wrap)` | 34.79 | 0.0% | FAIL *(2 errors)* | **57.6s** | **2.88s** | **$0.0315** | **$0.157** | 0% |

- On **digital books**, Decisions + `NativeFastPath` cuts API spend by **4.15×** (`$0.043` vs `$0.179/100p`), runs **1.38× faster** (`1.56s/p` vs `2.15s/p`), and avoids Pandoc crashes (`61.24` vs `0.00`).
- On **100%-scanned books**, Decisions planning + 300-DPI figure cropping + Tier-1 verification adds `$0.0156` and `~41s` over blind `raw_vlm` in exchange for **+17.91 Book/100**, **100% vs 0% figures**, and **W3C EPUBCheck PASS vs FAIL**.

---

### 2. Real-World Single-Page Suite (`corpus/v1/test-real` — 16 CC BY 4.0 Docs, 4 Languages)

16 real-world CC BY 4.0 documents across **Korean (4), English (4), Japanese (4), and Chinese (4)** — 8 digital-native + 8 190-DPI skewed image-only scans (`0` native text chars). Reproducible via `python3 corpus/v1/fetch_real_corpus.py` (see [`corpus/v1/REAL_SOURCES.md`](corpus/v1/REAL_SOURCES.md) and [`docs/benchmarks/test-real-report.md`](docs/benchmarks/test-real-report.md)).

#### End-to-End PDF → EPUB 3.3 (M1–M6 / 100)

| Rank | Tool | Packaging | Version / Model | Docs | M1 Text | CritTok | M5 Fig | M6 EPUB3 | Core/90 | **Comp/100** | Mean s/doc |
|---:|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | `pdf-craft` *(Colab L4)* | `Native EPUB3` | `2.7.1` (`DeepSeek-OCR`, NVIDIA L4) | 16/16 | **0.867** | 0.847 | 0.903 | 0.986 | **75.41** | **85.28** | 50.4s |
| **2** | **`unspine`** | `Native EPUB3` | `0.1.0` (`d1.3-ultra` + `muse-ember-1.1`) | 16/16 | 0.841 | **0.865** | 0.898 | **0.990** | 74.72 | **84.62** | **13.6s** |
| 3 | `mineru_standard` | `(+pandoc wrap)` | `4.4.6` (`MinerU2.5-Pro` Metal) | 16/16 | 0.800 | 0.784 | **0.914** | 0.500 | 74.89 | **79.89** | 8.9s |
| 4 | `raw_vlm` *(ablation)* | `(+pandoc wrap)` | `muse-ember-1.1` | 16/16 | 0.797 | 0.792 | 0.750 | 0.500 | 72.10 | **77.10** | 11.1s |
| 5 | `marker` | `(+pandoc wrap)` | `2.2.1` (`indra-ocr 1.3.1` ONNX) | 16/16 | 0.770 | 0.770 | 0.750 | 0.500 | 66.27 | **71.27** | 2.6s |
| 6 | `mineru_flash` | `(+pandoc wrap)` | `4.4.6` | 16/16 | 0.701 | 0.699 | 0.761 | 0.481 | 65.98 | **70.80** | 3.8s |
| 7 | `docling` | `(+pandoc wrap)` | `2.159.1` (`ocrmac`) | 16/16 | 0.545 | 0.572 | 0.741 | 0.481 | 57.70 | **62.51** | 6.1s |
| 8 | `pdftotext + pandoc` | `(+pandoc wrap)` | `26.04.0` / `3.10` | 16/16 | 0.393 | 0.438 | 0.750 | 0.500 | 41.50 | **46.50** | 0.05s |
| 9 | `pymupdf4llm` | `(+pandoc wrap)` | `2.3` *(non-OCR)* | 8/16 | 0.369 | 0.365 | 0.308 | 0.212 | 32.07 | **34.20** | 0.47s |

#### Core Extraction (M1–M5 / 90) & Paired Bootstrap 95% CI (16 Docs, 10,000 Resamples)

| Comparison vs `unspine` (`Core/90 = 74.72`, total API `$0.0302` for 16 docs) | Rival Core/90 | Mean Δ | 95% Bootstrap CI | W-T-L | Honest Verdict |
|---|---:|---:|---:|---:|---|
| `unspine` vs `mineru_standard` (`MinerU2.5-Pro` Metal) | 75.80 | -1.08 | [-7.01, +4.15] | **9-3-4** | **Statistically Tied** |
| `unspine` vs `pdf-craft 2.7.1` (`DeepSeek-OCR`, Colab L4, **3.7× slower**) | 75.41 | -0.69 | [-7.06, +4.68] | **11-0-5** | **Statistically Tied** |
| `unspine` vs `raw_vlm` (`muse-ember-1.1` single-pass) | 73.49 | +1.23 | [-5.47, +7.75] | 7-2-7 | **Statistically Tied** *(E2E: 84.62 vs 77.10)* |
| `unspine` vs `marker 2.2.1` (`indra-ocr 1.3.1`) | 68.07 | +6.65 | [+0.95, +12.55] | **13-0-3** | **Significantly Higher (95% CI > 0)** |
| `unspine` vs `mineru_flash` (`4.4.6`) | 66.88 | +7.84 | [+0.23, +16.57] | **10-3-3** | **Significantly Higher (95% CI > 0)** |
| `unspine` vs `docling 2.159.1` (`ocrmac`) | 58.75 | +15.98 | [+4.46, +27.94] | **13-0-3** | **Significantly Higher (95% CI > 0)** |
| `unspine` vs `pymupdf4llm 2.3` | 47.64 | +27.09 | [+13.94, +39.57] | **12-1-3** | **Significantly Higher (95% CI > 0)** |
| `unspine` vs `pdftotext + pandoc` | 41.50 | +33.22 | [+23.45, +42.48] | **15-1-0** | **Significantly Higher (95% CI > 0)** |

- **Per-Language Core/90 (`test-real`)**: `unspine` leads **Japanese (`82.05` #1** vs `pdf-craft 80.22` / `MinerU 71.20`), ranks at the top in **Simplified Chinese (`85.60`** vs `MinerU 84.09` / `pdf-craft 81.78`) and **Korean (`74.08`** vs `pdf-craft 70.95` / `Marker 63.41`), and trails on **English (`59.58`** vs `71.21` on dense 2-column arXiv slices).

![Real-World Pareto](docs/benchmarks/test-real-pareto.svg)

---

### 3. Controlled Stress Suite — Adversarial & CJK Edge Cases (`corpus/v1/test`)

8 frozen synthetic & adversarial stress PDFs (`FROZEN.sha256`): skewed 2-up RTL Japanese scan, skewed Korean scan with chart & table, Chinese Kangxi radical trap (52 injected `U+2F00..2FDF` glyphs), vertical Japanese *tategaki* + `<ruby>`, Korean headers/footnotes, Traditional Chinese book, English mixed magazine, and English scanned 2-column paper ([`docs/benchmarks/test-controlled-report.md`](docs/benchmarks/test-controlled-report.md)).

| Rank | Tool | Version | **Core / 90** | **Comp / 100** | KO | EN | JA | ZH-Hant | ZH-Hans | Hard Asserts |
|---:|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **1** | **`unspine`** | `0.1.0` (`d1.3-ultra` + `muse-ember-1.1`) | **80.80** | **90.80** | **86.02** | **87.37** | **85.00** | **88.92** | 40.70 | **8/8** |
| 2 | `raw_vlm` *(ablation)* | `muse-ember-1.1` | **77.30** | — | 66.25 | 76.08 | 78.96 | 85.87 | **90.00** | 8/8 |
| 3 | `mineru_standard` | `4.4.6` (`MinerU2.5-Pro` Metal) | **76.96** | — | 78.47 | 85.96 | 61.16 | 81.74 | 82.78 | 7/8 *(Kangxi fail)* |
| 4 | `pdf-craft` *(Colab L4)* | `2.7.1` (`DeepSeek-OCR`, NVIDIA L4 CUDA) | **71.21** | **81.13** | 68.90 | 85.78 | 45.99 | 78.30 | **90.00** | 8/8 *(6/8 EPUBCheck)* |
| 5 | `marker` | `2.2.1` (`indra-ocr 1.3.1`) | **68.83** | — | 61.56 | 72.10 | 55.94 | 81.74 | 89.70 | 8/8 |
| 6 | `mineru_flash` | `4.4.6` | **64.97** | — | 47.43 | 79.82 | 54.39 | 73.68 | 82.78 | 7/8 *(Kangxi fail)* |
| 7 | `docling` | `2.159.1` (`ocrmac`) | **59.12** | — | 49.97 | 77.40 | 53.62 | 81.74 | 82.88 | 6/8 *(crash + Kangxi)* |
| 8 | `pymupdf4llm` | `2.3` | **48.91** | — | 36.17 | 54.15 | 26.47 | 74.77 | 82.88 | 5/8 |
| 9 | `pdftotext + pandoc` | `26.04.0` / `3.10` | **37.87** | **42.87** | 19.93 | 32.25 | 38.26 | 47.73 | 74.36 | 7/8 *(Kangxi fail)* |

### Honest Trade-Offs & Known Limitations

We report every loss and trade-off transparently (full logs in [`docs/benchmarks/`](docs/benchmarks/) and exact tool versions in [`bench/VERSIONS.md`](bench/VERSIONS.md)):

- **English dense LaTeX papers**: On `test-book`, `unspine` won all 6 KO/JA/ZH books against `MinerU`/`Docling` (`6-0`), but trailed on the 2 English arXiv LaTeX papers (`book_en_geodiffusion` & `book_en_olmocr`) where TOC heading recall and multi-panel figure cropping on dense math layouts lagged `MinerU`/`Docling`. Similarly on `test-real`, English Core/90 (`59.58`) was our weakest language.
- **Latency & API cost vs local CPU/Metal parsers**: On 247 real book pages, `unspine` averaged **3.47 s/page** (`1.56 s/page` on 84.8% `NativeFast` digital books) at **$0.164 / 100 pages** (`$0.043 / 100p` on digital books), with ~450 MB RAM and zero local GPU. Local `Marker` (`0.35 s/p`) and `Docling` (`0.63 s/p`) are faster at `$0` API cost, while `MinerU2.5-Pro` (`2.37 s/p`, up to 5.8 GB RAM) and `pdf-craft` (>17.7 s/p, 31.6 GB RAM + 7.2 GB CUDA VRAM) require heavier hardware and failed EPUBCheck on 37.5–50%+ of books.
- **Statistical ties**: On `test-real` Core/90 (16 docs), `unspine` is statistically tied with `MinerU2.5-Pro` (`W-T-L 9-3-4`) and `pdf-craft 2.7.1` (`W-T-L 11-0-5`, 3.7× slower on L4). On `test-book` (8 books), `unspine` leads mean score (`57.66` vs `51.18`, `6-0-2`) and is the only tool with `8/8` W3C EPUBCheck pass, though the 8-book bootstrap CI against `MinerU2.5-Pro` (`[-0.69, +13.41]`) and `Docling` (`[-1.63, +14.18]`) still crosses zero.
- **Orphan footnotes on 1-page slices**: On 2 single-page `test-real` Japanese academic slices, `noteref_bijection` flagged superscript citations whose footnote definitions live on a later page outside the 1-page slice.
- **Controlled `adv_zh_kangxi` loss**: `unspine` passed `zero_kangxi` (5 competitors leaked raw Kangxi radicals), but scored `40.70` on that frozen fixture due to an early heading-split heuristic (fixed afterward; original frozen score preserved above).

---

## Architecture

```text
PDF Input
  │
  ▼
[unspine-pdf]    Poppler (pdftoppm / pdftotext -bbox-layout / pdfinfo) + lopdf
  │              CMapHealth, 3 Tr / faux-bold / occlusion guard, 2-up spread split
  ▼
[unspine-core]   8-step CJK Normalizer (NFC, 214 Kangxi map, Old Hangul & IVS safe)
  │
  ▼
[unspine-ai]     Decisions Planner (Liquid d1.3-ultra / OpenAI gpt-6-luna / Compat)
  │              12-clause NativeFastPath gate + box detection + cross-page seam probe
  ├─► Clean Digital Prose ──────────► NativeFastPath ($0, 0 LLM calls)
  └─► Complex / Scanned / CJK ──────► 300-DPI Whitespace-Snap Crop + Set-of-Mark VLM
                                      (OpenAI-schema, 4-Rung Length/Error Recovery)
  │
  ▼
[unspine-verify] Tier 0 Deterministic (NFC, CritTok F1, Slot Ledger, Footnote Bijection)
  │              Tier 1 Fast Decisions + Crop-Halo Check · Tier 2 Auto-Repair + HITL
  │              Tier 3 Whole-Book Audit (VerifyReport)
  ▼
[unspine-epub]   Single-Renderer BookIr → XHTML5 + Theme-Neutral CJK CSS
  │              Pure-Rust EPUB 3.3 Packager + 7-Layer Validator (+ EPUBCheck 5.x)
  ▼
Validated .epub  +  [unspine-app] Axum 0.8 Live Scanning Web Studio & CLI
```

### Workspace Crates

| Crate | Purpose |
|---|---|
| `unspine-core` | Canonical `BookIr`, `NormBox`, `PageDraft`, `ReviewItem`, `JobEvent`, `AppConfig`, and pure 8-step `cjk` normalizer |
| `unspine-pdf` | Poppler + `lopdf` structural inspection, `PageTransform`, 2-up spread detection, adaptive whitespace-snap cropper, halo cropper |
| `unspine-ai` | `DecisionsProvider` (`liquid` `d1.3-ultra`, `openai` `gpt-6-luna`, `openai_compat`, `heuristic`), OpenAI-schema `VlmClient`, SoM overlays, 4-rung recovery, `DiskCache`, `AimdLimiter`, offline `ReplayProvider` |
| `unspine-verify` | Tier 0 deterministic invariants, Tier 1 Decisions + crop-halo verifier, Park-and-Release HITL CAS queue, Tier 3 book audit |
| `unspine-epub` | Pure-Rust EPUB 3.3 packager, single-renderer Preview/EPUB XHTML5 parity, theme-neutral CJK/vertical-rl CSS, 7-layer validator + EPUBCheck bridge |
| `unspine-eval` | Deterministic M1–M6 & full-book (`eval-book`) evaluator, pure-Rust table `TEDS`, CJK canonicalization, frozen SHA-256 gates, paired bootstrap 95% CI, Markdown/SVG Pareto reporter |
| `unspine-app` | `unspine` binary: bounded-parallel pipeline engine, CLI (`convert`, `serve`, `inspect`, `validate`, `doctor`, `eval`, `eval-book`), Axum 0.8 REST/SSE server, and `rust-embed` Web Studio |

---

## Quick Start

### Prerequisites

- **Rust** `1.89+`
- **Poppler** (`pdftoppm`, `pdftotext`, `pdfinfo`):
  - macOS: `brew install poppler`
  - Ubuntu/Debian: `sudo apt-get install poppler-utils`
- Optional: Java 17+ and [W3C EPUBCheck 5.x](https://github.com/w3c/epubcheck/releases) for external EPUBCheck certification.

### Configure Providers

Copy `.env.example` to `.env` and configure any **OpenAI-compatible Vision LLM** (`muse-ember-1.1`, OpenAI, OpenRouter, Ollama, vLLM, etc.) and a **Decisions model** (`liquid` `d1.3-ultra`, `openai` `gpt-6-luna`, `openai_compat`, or `none`):

```bash
cp .env.example .env
# Edit .env with your UNSPINE_VISION_API_BASE, UNSPINE_VISION_API_KEY, UNSPINE_VISION_MODEL
# and UNSPINE_DECISIONS_PROVIDER / UNSPINE_DECISIONS_API_KEY
```

### Build & Run

```bash
# Build release binary (includes embedded Web Studio)
cargo build --release

# Verify local Poppler, EPUBCheck, and AI provider connectivity
./target/release/unspine doctor

# Launch the visual Axum Web Studio (http://127.0.0.1:8787)
./target/release/unspine serve --port 8787

# Convert a PDF from the CLI
./target/release/unspine convert input.pdf -o output.epub --report report.json

# Inspect PDF health & CMap diagnostics offline ($0)
./target/release/unspine inspect input.pdf

# Validate any EPUB 3.3 file (7-layer Rust validator + optional EPUBCheck)
./target/release/unspine validate output.epub --epubcheck
```

### Docker & Public Deployment

```bash
docker build -t unspine .
docker run --rm -p 8787:8787 --env-file .env unspine
```

The container builds natively for `linux/arm64` and `linux/amd64`, binds `0.0.0.0:8787`, exposes `GET /api/health`, and supports conservative server-side cost and abuse protections via environment variables (also listed in [`.env.example`](.env.example)):

| Env Var | Default | Public Recommended | Purpose |
|---|---:|---:|---|
| `UNSPINE_PUBLIC_MODE` | `false` | `true` | Locks provider URLs/API keys from client `PUT /api/config` edits |
| `UNSPINE_TRUST_PROXY_HEADERS` | `false` | `true` | Honors `CF-Connecting-IP` only when peer is a private/loopback proxy |
| `UNSPINE_MAX_COST_USD_CAP` | `2.0` | `1.5`–`2.0` | Hard server ceiling on per-job `max_cost_usd` (cannot be raised by clients) |
| `UNSPINE_DAILY_BUDGET_USD` | `10.0` | `5.0`–`10.0` | Server-wide UTC daily budget; rejects new jobs (`429`) + shows UI banner |
| `UNSPINE_MAX_CONCURRENT_JOBS` | `2` | `1`–`2` | Global concurrent job cap (safe for small ARM64 nodes) |
| `UNSPINE_IP_MAX_JOBS_PER_DAY` | `10` | `5`–`10` | Max jobs per client IP per UTC day |
| `UNSPINE_IP_MAX_CONCURRENT_JOBS` | `1` | `1` | Max simultaneous active jobs per client IP |
| `UNSPINE_MAX_UPLOAD_MB` | `25` | `25` | Max size (MiB) per uploaded PDF |
| `UNSPINE_MAX_PAGES_PER_PDF` | `80` | `60`–`80` | Max page count per uploaded PDF (checked before queueing) |
| `UNSPINE_MAX_FILES_PER_UPLOAD` | `3` | `3` | Max PDFs per batch upload |
| `UNSPINE_JOB_TTL_SECS` | `3600` | `3600` | Auto-deletes finished/idle job artifacts (PDF + EPUB + state) after TTL |

### Reproducing Benchmarks

```bash
# 1. Fetch copyright-clean CC BY 4.0 real-world single-page & multi-page book corpora
python3 corpus/v1/fetch_real_corpus.py   # verifies FROZEN_REAL.sha256 (16 docs)
python3 corpus/v1/fetch_book_corpus.py   # verifies FROZEN_BOOK.sha256 (8 books, 247 pages)

# 2. Install isolated baseline virtualenvs & W3C EPUBCheck 5.4.0
bash bench/setup_baselines.sh

# 3. Run unspine + all baselines (Pandoc EPUB3 wrapping enabled by default)
python3 bench/run_baselines.py --corpus corpus/v1 --splits test-real --unspine-bin ./target/release/unspine --env-file .env
python3 bench/run_baselines.py --corpus corpus/v1 --splits test-book --timeout 600 --unspine-bin ./target/release/unspine --env-file .env

# 4. Score deterministically (10,000-resample paired bootstrap 95% CI + full-book evaluator)
./target/release/unspine eval --corpus corpus/v1 --results bench/results/<real-run-id> --split test-real --out-md report.md --out-svg pareto.svg
./target/release/unspine eval-book --corpus corpus/v1 --results bench/results/<book-run-id> --out-md book-report.md
```

---

## License

MIT © 2026 Seungguk Jang
