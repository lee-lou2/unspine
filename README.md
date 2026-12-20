# unspine

**Cut the rigid print spine off PDFs and turn them into clean, validated, reflowable EPUB 3.3 books.**

`unspine` is a production-grade open-source **PDF → EPUB 3.3** converter written in **Rust** (`axum` visual Web Studio + CLI + library crates). Instead of blindly sending every page to an expensive general-purpose VLM—or trusting brittle heuristic extractors that scramble multi-column layouts, Korean spacing, Japanese vertical text, and broken CJK CMaps—`unspine` pairs a fast **zero-output-token Decisions planner** (`d1.3-ultra` / `gpt-6-luna` / OpenAI-compatible fallback) with a configurable **OpenAI-schema Vision LLM** (defaulting to `muse-ember-1.1`) and a **4-tier deterministic + visual verification pipeline**.

![unspine Live Optical Analysis & EPUB 3.3 Conversion Demo](docs/screenshots/demo-analysis.gif)

*Live optical analysis of a 2-column Korean technical report with charts and tables: layout & region detection → real-time EPUB 3.3 reflow → plain-language human review → verified reader preview.*

---

## Why `unspine`?

Most modern document parsers stop at Markdown/JSON for RAG. Converting a real multilingual book or research PDF into a publication-grade EPUB 3.3 fails for structural—not merely OCR—reasons:

- **Decisions-First Planning & Routing**: A single zero-output-token Decisions pass per page classifies layout (`single`, `two_column`, `vertical_rl`, `table_heavy`, `scanned`, `cover`, `blank`), locates figure/table/header/footer bounding boxes, detects cross-page sentence continuation, and enforces a **12-clause fail-closed `NativeFastPath` gate** so clean digital prose converts at `$0` while scanned, broken-CMap, multi-column, or complex pages route to Vision LLM.
- **Zero-Poisoning CJK & Multilingual Engine**: Deterministic 8-step Unicode hygiene runs *before* health scoring, VLM anchoring, and EPUB emission — repairing macOS Hangul NFD decomposition while preserving Old Hangul (*옛한글*), mapping all 214 Kangxi Radicals (`U+2F00..=2FDF`) to Unified Ideographs, preserving Japanese IVS (`U+E0100..=E01EF`), stripping invisible `3 Tr` legacy OCR layers & faux-bold overstrikes, and splitting 2-up landscape RTL/LTR book spreads.
- **Set-of-Mark Grounding & 4-Rung Recovery**: Figure/table regions are cropped at 300 DPI using adaptive median+MAD whitespace-projection snapping (respecting caption/prose hard walls) and bound via Set-of-Mark overlays so figures land right beside their captions. Reasoning-model `finish_reason: "length"` or empty-content responses traverse a 4-rung recovery ladder (budget bump → 2-strip spatial split & stitch → optional supervisor VLM → clean native / lossless raster fallback) — guaranteeing **zero silent blank or dropped pages**.
- **Publication-Grade EPUB 3.3 + 7-Layer Validator**: Pure-Rust OCF/ZIP packager (stored zero-extra-field `mimetype`, `content.opf`, `nav.xhtml` with `toc`/`landmarks`/`page-list`, `toc.ncx`), theme-neutral CJK typography CSS (`:lang(ko)` `keep-all`, Japanese `vertical-rl` + W3C `<ruby>` + `tate-chu-yoko` + *kenten*), single-renderer preview parity, built-in 7-layer structural validator, and optional **W3C EPUBCheck 5.x** verification.
- **Visual Axum Web Studio with Human-in-the-Loop (HITL) Review**: Single embedded binary (`rust-embed`, zero Node runtime). Drop PDFs or raster images (`PNG`, `JPEG`, `WebP`, `GIF`, `BMP`, `TIFF` — multiple photos combine automatically in natural filename order into one multi-page EPUB with EXIF auto-rotation), watch the top-to-bottom optical scanning beam reveal detected regions on the left while real EPUB chapters materialize on the right, and resolve flagged crops or uncertain scans via a plain-language side-by-side modal.

| Clean Landing & 1-Click Samples | Live Split-Screen Optical Scan & Reflow | Plain-Language Human Review Modal |
| :---: | :---: | :---: |
| ![Landing](docs/screenshots/01-landing.png) | ![Split Studio](docs/screenshots/03-split-studio.png) | ![HITL Review Modal](docs/screenshots/02-hitl-modal.png) |

---

## Benchmarks (Full Multi-Page Books, Real-World CC BY 4.0 & Adversarial Suites)

All numbers below are **100% deterministic, reproducible, and executed locally** via `unspine eval`, `unspine eval-book`, and `bench/run_baselines.py` on Apple M4 Pro (64 GiB RAM) — plus Google Colab NVIDIA L4 (23 GiB VRAM, 52 GiB RAM) for CUDA-only `pdf-craft 2.7.1` — against **three strictly frozen SHA-256 corpora** (`FROZEN_BOOK.sha256`, `FROZEN_REAL.sha256`, `FROZEN.sha256`).

- **No cherry-picking**: Failed, crashed, or timed-out documents/books remain in the denominator scored as `0.0`.
- **Fair E2E EPUB3 comparison**: Native EPUB3 tools (`unspine`, `pdf-craft 2.7.1`) are compared directly against Markdown parsers (`MinerU 4.4.6`, `Marker 2.2.1`, `Docling 2.159.1`, `PyMuPDF4LLM 2.3`, `raw_vlm`) wrapped with Pandoc 3.10 EPUB3 (`(+pandoc wrap)`), and Markdown parsers are also scored EPUB-agnostically on **Core Extraction (M1–M5 / 90)**.
- **Statistical honesty**: Every headline comparison reports **10,000-resample Paired Bootstrap 95% CIs** and per-doc `W-T-L` (tie band `|Δ| < 0.5`). Whenever a 95% CI crosses `0`, the verdict is explicitly reported as **`Statistically Tied`** — never exaggerated as superiority.

---

### 1. Full Multi-Page Books (`corpus/v1/test-book` — 8 Real CC BY 4.0 Books, 247 Pages)

8 complete multi-page CC BY 4.0 books/papers across **Korean, English, Japanese, and Chinese** (20–60 pages/book, 247 pages total, including 2 full-book 190-DPI image-only scans with 0 native text): `book_ko_phwr_pcr` (20p), `book_ko_phwr_travel_scan` (20p scan), `book_en_geodiffusion` (23p), `book_en_olmocr` (33p), `book_ja_ruri` (39p), `book_ja_matcha_scan` (20p scan), `book_zh_hant_wp002` (32p), and `book_zh_hans_capproxies` (60p). Reproducible via `python3 corpus/v1/fetch_book_corpus.py` (see [`corpus/v1/BOOK_SOURCES.md`](corpus/v1/BOOK_SOURCES.md) and [`docs/benchmarks/test-book-report.md`](docs/benchmarks/test-book-report.md)).

> **Evaluation disclosure:** `corpus/v1/test-book` was scored twice — **v1** baseline (`57.66`) before book-scale engine improvements, and **v2** (`63.70`) after tuning strictly on 3 disjoint `dev-book` PDFs; all tools below are scored identically by the fixed `eval-book` evaluator (TOC scoped to `nav[epub:type="toc"]`, no `page-list` inflation). `pdf-craft 2.7.1` was run end-to-end with **no per-book timeout** on Google Colab NVIDIA L4 (23 GiB VRAM, 52 GiB RAM); quality and speed are reported separately.
>
> Weights: TOC/Chapters 20 + Cross-Page Stitching 20 + H/F Cleanliness 15 + Sampled Text Fidelity 20 + Figures/Tables 15 + W3C EPUBCheck 5.4.0 Validity 10.

| Rank | Tool | Packaging | Books | Pages | **Mean Book/100** | TOC F1 | Stitch% | H/F Leak% (↓) | Text NES | Fig% | W3C EPUBCheck | Total Time | Sec/Page | API $/100p |
|---:|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | `pdf-craft` (`2.7.1`, `DeepSeek-OCR`, Colab L4 CUDA) | `Native EPUB3` | 8/8 | 247 | **64.33** | 0.313 | **38.8%** | **3.2%** | 0.643 | **100.0%** | **7/8** | 184m 48.7s | 44.89s | $0.000 |
| **2** | **`unspine`** (`0.1.0`, `d1.3-ultra` + `muse-ember-1.1`, CPU) | **`Native EPUB3`** | **8/8** | 247 | **63.70** | **0.341** | 26.2% | 3.8% | **0.733** | **100.0%** | **7/8** | **14m 22.6s** | **3.49s** | $0.163 |
| 3 | `mineru_standard` (`4.4.6`, `MinerU2.5-Pro-1.2B` Metal) | `(+pandoc wrap)` | 8/8 | 247 | **51.41** | 0.299 | 5.0% | 9.3% | 0.665 | 99.0% | 4/8 | 9m 44.9s | 2.37s | $0.000 |
| 4 | `docling` (`2.159.1`, `layout-heron` + `ocrmac`) | `(+pandoc wrap)` | 8/8 | 247 | **51.15** | 0.242 | 2.5% | 4.4% | 0.592 | **100.0%** | 5/8 | 2m 34.5s | 0.63s | $0.000 |
| 5 | `mineru_flash` (`4.4.6`) | `(+pandoc wrap)` | 8/8 | 247 | **50.61** | 0.328 | 11.2% | 10.0% | 0.662 | **100.0%** | 5/8 | 1m 46.2s | 0.43s | $0.000 |
| 6 | `marker` (`2.2.1`, `indra-ocr 1.3.1` ONNX) | `(+pandoc wrap)` | 8/8 | 247 | **49.40** | 0.253 | 18.8% | 8.9% | 0.751 | 25.0% | 4/8 | 1m 25.7s | 0.35s | $0.000 |
| 7 | `pdftotext + pandoc` (`26.04.0` / `3.10`) | `(+pandoc wrap)` | 8/8 | 247 | **25.83** | 0.000 | 0.0% | 38.3% | 0.632 | 25.0% | 3/8 | 1.4s | 0.01s | $0.000 |

#### Paired Bootstrap 95% CI (`test-book`, 10,000 Resamples)

| Comparison | Paired Books | Mean Δ (Book/100) | 95% Bootstrap CI | W-T-L | Honest Verdict |
|---|---:|---:|---:|---:|---|
| `unspine` vs `pdf-craft 2.7.1` *(Colab L4 CUDA)* | 8 | -0.63 | [-7.47, +4.02] | **6-0-2** | **Statistically Tied** *(quality tied; `unspine` **12.9× faster** on CPU)* |
| `unspine` vs `mineru_standard (+pandoc wrap)` | 8 | **+12.29** | **[+8.09, +16.59]** | **8-0-0** | **Significantly Higher (95% CI > 0)** |
| `unspine` vs `docling (+pandoc wrap)` | 8 | **+12.55** | **[+8.06, +17.43]** | **8-0-0** | **Significantly Higher (95% CI > 0)** |
| `unspine` vs `mineru_flash (+pandoc wrap)` | 8 | **+13.09** | **[+6.71, +19.11]** | **7-0-1** | **Significantly Higher (95% CI > 0)** |
| `unspine` vs `marker (+pandoc wrap)` | 8 | **+14.30** | **[+7.22, +20.76]** | **7-0-1** | **Significantly Higher (95% CI > 0)** |
| `unspine` vs `pdftotext + pandoc` | 8 | **+37.87** | **[+31.76, +44.28]** | **8-0-0** | **Significantly Higher (95% CI > 0)** |

#### Why Decisions + Hybrid Pipeline Beats Raw VLM at Book Scale (Same `muse-ember-1.1`, Fair Pandoc Wrapping)

Direct head-to-head ablation on a 33-page digital book and a 20-page scanned Korean book (with Pandoc frontmatter sanitization so `raw_vlm` completes cleanly on both books; see [`docs/benchmarks/test-book-rawvlm-ablation.md`](docs/benchmarks/test-book-rawvlm-ablation.md)):

| Book | Tool (both `muse-ember-1.1`) | **Book/100** | Fig% | W3C EPUBCheck | Total Time | Sec/Page | API $/Book | $/100p | NativeFast% |
|---|---|---:|---:|---|---:|---:|---:|---:|---:|
| `book_en_olmocr` (33p digital) | **`unspine`** (`Native EPUB3`) | **66.61** | **100.0%** | **PASS** | 1m 40.4s | 3.04s | **$0.0467** | **$0.141** | **57.6%** |
| `book_en_olmocr` (33p digital) | `raw_vlm (+pandoc wrap)` | 47.89 | 16.7% | FAIL *(5 errors)* | **1m 11.0s** | **2.15s** | $0.0589 | $0.179 | 0% |
| `book_ko_phwr_travel_scan` (20p scan) | **`unspine`** (`Native EPUB3`) | **52.62** | **100.0%** | **PASS** | 1m 29.6s | 4.48s | $0.0394 | $0.197 | 0% |
| `book_ko_phwr_travel_scan` (20p scan) | `raw_vlm (+pandoc wrap)` | 34.79 | 0.0% | FAIL *(2 errors)* | **57.6s** | **2.88s** | **$0.0315** | **$0.157** | 0% |
| **2-Book Mean (53p)** | **`unspine` vs `raw_vlm (+pandoc wrap)`** | **59.62 vs 41.34** | **100.0% vs 8.3%** | **2/2 vs 0/2** | 3m 10.0s vs 2m 08.6s | 3.58s vs 2.43s | **$0.0861 vs $0.0904** | **$0.162 vs $0.171** | **35.8% vs 0%** |

- Paired bootstrap (`unspine` vs `raw_vlm (+pandoc wrap)`): **Δ = `+18.28`**, 95% CI **`[+17.83, +18.72]`**, **`2-0-0` (Significantly Higher)** — delivering **100% vs 8.3% figure preservation**, **2/2 vs 0/2 W3C EPUBCheck pass**, and lower total API spend (`$0.162` vs `$0.171/100p`).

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

### 4. Large-Scale Validation Campaign (2,051 PDFs · 12,500+ Pages · 2-Cycle Hardening)

Beyond the `v1` benchmark splits above, `unspine` underwent a 4-layer large-scale validation, security/side-effects audit, and 2-family calibrated judge campaign (**full report: [`docs/validation/REPORT.md`](docs/validation/REPORT.md)**), tuning strictly on `dev` across two cycles (`v0 → C1 → C2`) and evaluating frozen `test` splits once blind:

| Validation Layer | Scale | Frozen `test` / Scope | Key Verified Outcome (`C2`, commit `2cad6b3`) |
|---|---|---|---|
| **Layer A — Real PDF Robustness** | **1,424** real PDFs (6,627p: `pdf.js`, `veraPDF`, `qpdf`, `pypdf`, `lopdf`, 102 KO/JA/ZH/EN gov & arXiv) | Full sweep + 131 affected re-run | **0** signal crashes, **0** Rust panics (`2→0`), **100%** W3C EPUBCheck 5.4.0 (`1,365/1,365` + `114/114`), **0** Kangxi/NFD/PUA leaks, Arabic `ar` `5/5`, `zh-Hant` `70/70p` |
| **Layer B — Multilingual GT (`5` langs)** | **349** real docs (2,487p: 156 digital + 193 scan; 263 Tier-1 non-circular GT) | `FROZEN_CAMPAIGN_B.sha256` (173 test) + **60 hard test docs live (146p)** | Offline: **349/349 EPUBCheck** (`test Core/90=37.25`, 2-col XY-cut `+0.1255` sig. on PHWR, H/F leaks `-61.5%`). **Live VLM (60 hard test docs, `$0.3249`):** **60/60 EPUBCheck**, **`Core/90=58.69` / `Comp/100=68.62`**, median `CER=0.209 / NES=0.792`, `Kendall τ=0.9658`, 1-page ODB `TEDS=0.728`, `0/0/0` NFD/Kangxi/TC→SC drift |
| **Layer C — Real Full Books (21–287p)** | **38** real books (3,478p; 13 books ≥ 80p, 6 scans, 1 broken CMap) | `FROZEN_CAMPAIGN_C.sha256` (19 test) + **5 hard test books live (176p)** | Offline: **38/38 EPUBCheck** (`dev 53.01`, `test 49.38`, `0.25s/p`). **Live VLM (5 blind test books, `$0.198/100p`):** **4/4 completed EPUBCheck** (`61.63` completed mean vs `44.12` offline; `c_zht_bureaucracy_scan` `40.00→78.93`, `NES 0.942`, 13.1× smaller EPUB; strict 5-book `49.30` incl. 1 timeout at `conc=1`) |
| **Layer D — Controlled Compound Edge** (`controlled_experiment`) | **240** synthetic 3–6 fault PDFs (D-1 CJK, D-2 Tables, D-3 Scans, D-4 Acad/Math) | 80 held-out test offline + **32 hard test live (54p)** | **100%** EPUBCheck across all offline & live runs; `3 Tr` leaks **`8/8→0/8`** (`test 0/6`), `/Rotate 90/270` crops unclipped (`2220px`, `4/4 TEDS=1.000`), `RSC-012` **`5→0`**, `eq-label` `10/10`, D-3 blind live `NES=0.9866 / CritTok=0.9926`, D-4 blind live **`+30.83`** (`8-0-0`) |
| **Security & System Side-Effects** | **66** adversarial/web/XSS/PI checks + **8** server fault/concurrency scenarios | Local `unspine serve` (`v0 → C1 → C2`) | **7/10** security findings fixed (loopback CORS, 100 MB Flate bomb bounded `20s`, `/ObjStm` RSS `-75.1%`, 18/18 public-mode cookie isolation, XSS/PI clean); TOCTOU `2/8`, 503/timeout `3×3` short-circuit (`95.9s→32.8s`), degraded raster `proxy_score` capped at `50.0`, concurrent RSS `-41.2%` |
| **2-Family Calibrated Judge Panel** | `N=112` GT calibration + 36 position-swapped A/B pairs | Meta `muse-wonder-full-1.0` + Gemini Helium (4 calibrated axes only) | 4/6 axes passed calibration (`ρ=0.62–0.75`, `κ=0.52–0.87`; `structure_headings` & `toc_navigation` excluded). Beat Docling (`7W–1L` / `5W–2L`) & `pdf-craft` on `test-real` (`7W–1L` / `5W–1L`); Cycle 2 flipped 4 previously lost `MinerU` slices unanimously **`0W–4L → 3W–1L`** (100% agreement). On full `test-book` (v3 vs `pdf-craft`), Gemini scored `2W–6L` while Meta scored `4W–3L–1 Pos-Inc`. |

### Honest Trade-Offs & Known Limitations

We report every loss and trade-off transparently (full logs in [`docs/benchmarks/`](docs/benchmarks/), [`docs/validation/REPORT.md`](docs/validation/REPORT.md), and exact tool versions in [`bench/VERSIONS.md`](bench/VERSIONS.md)):

- **Full-book comparison vs `pdf-craft 2.7.1`**: On `v1/test-book` (8 books, 247p), `unspine` (`63.70`) and CUDA-only `pdf-craft 2.7.1` (`64.33`, no timeout) are **statistically tied** (`Δ = -0.63`, CI `[-7.47, +4.02]`, `6W-0T-2L`), with `unspine` running **12.9× faster on CPU** (`3.49s/p` vs `44.89s/p` on L4) while outperforming all 5 wrapped Markdown baselines significantly (`+12.29` to `+37.87`). However, in cross-family blind A/B on v3 full books, Gemini Helium preferred `pdf-craft` `6-2` (specifically where v3 dropped a 9-row checklist table on `book_zh_hans_capproxies` p45 or rasterized `book_ko_phwr_travel_scan` p5).
- **Dense-page `vlm_length_exhausted` & single-concurrency latency**: At `UNSPINE_VISION_CONCURRENCY=1`, dense 31p `c_ko_phwr_translate` hit the `1,200s` timeout (`exit=124`), and `c_en_gazemem` (6/30p) / `phwr_ko_digital_671,691` (p2) hit `vlm_length_exhausted`. Offline `NativeFast` is much faster (`0.25s/p` on Layer C `test`), but does not reconstruct HTML `<table>`, `<pre>`, or footnotes, still has H/F over-protection leaks (`dev 8.0% / test 13.2%`), and slowed on `dev` (`0.26→0.70s/p`).
- **Remaining Cycle 3 defects**: Cross-page `p0001_fn_*` vs `p0002_fn_*` footnote namespace mismatches (`noteref-unresolved`), vertical Traditional Chinese TOC dot leaders (`3` Wikisource books), shifted-CMap `c_zhs_cpp_design` (`NativeFast` bypass), `pdfjs_0012_Type3WordSpacing` `SkipBlank`, 1 baked-270° rotated Japanese scan misclassified as `vertical-rl`, 3 Low security items (`SEC-06` `400` vs `413` on raw multipart overflow, `SEC-07`, `SEC-08`), and `7f`/`7h` malformed-JSON/loop retry amplification.
- **Latency & API cost vs local CPU/Metal parsers**: On real books, `unspine` averages **3.49 s/page** at **`$0.163–$0.223 / 100 pages`** with ~450 MB RAM and zero GPU. Local `Marker` (`0.35 s/p`) and `Docling` (`0.63 s/p`) are faster at `$0` API cost, while `MinerU2.5-Pro` (up to 5.8 GB RAM) and `pdf-craft` (31.6 GB RAM + 7.2 GB CUDA VRAM, `44.89 s/p`) require substantially heavier hardware.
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

# Convert a PDF, single image, multiple images, or an image folder from the CLI
./target/release/unspine convert input.pdf -o output.epub --report report.json
./target/release/unspine convert page_1.jpg page_2.png page_3.webp -o book.epub
./target/release/unspine convert ./scanned_pages/ -o book.epub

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
| `UNSPINE_PUBLIC_MODE` | `false` | `true` | Locks provider URLs/API keys from client edits (`403`) & enforces per-visitor `HttpOnly; Secure; SameSite=Lax` cookie isolation (`404` across visitors) |
| `UNSPINE_TRUST_PROXY_HEADERS` | `false` | `true` | Honors `CF-Connecting-IP` only when peer is a private/loopback proxy |
| `UNSPINE_MAX_COST_USD_CAP` | `2.0` | `1.5`–`2.0` | Hard server ceiling on per-job `max_cost_usd` (cannot be raised by clients) |
| `UNSPINE_DAILY_BUDGET_USD` | `10.0` | `5.0`–`10.0` | Server-wide UTC daily budget; rejects new jobs (`402`) + shows UI banner |
| `UNSPINE_MAX_CONCURRENT_JOBS` | `2` | `1`–`2` | Global concurrent job cap (atomic admission guard, safe for small ARM64 nodes) |
| `UNSPINE_IP_MAX_JOBS_PER_DAY` | `10` | `5`–`10` | Max jobs per client IP per UTC day (alias: `UNSPINE_MAX_JOBS_PER_IP_PER_DAY`) |
| `UNSPINE_IP_MAX_CONCURRENT_JOBS` | `1` | `1` | Max simultaneous active jobs per client IP |
| `UNSPINE_MAX_UPLOAD_MB` | `25` | `25` | Max size (MiB) per uploaded PDF |
| `UNSPINE_MAX_PAGES_PER_PDF` | `80` | `60`–`80` | Max page count per uploaded PDF (checked before queueing) |
| `UNSPINE_MAX_FILES_PER_UPLOAD` | `3` | `3` | Max PDFs per batch upload |
| `UNSPINE_JOB_TTL_SECS` | `3600` | `3600` | Auto-deletes finished/idle & orphaned job artifacts after TTL |
| `UNSPINE_RENDER_TIMEOUT_SECS` | `60` | `90`–`120` | `pdftoppm` render timeout (auto-scaled 1.5× at ≥240 DPI; raise on slow ARM boards) |
| `UNSPINE_PDFTOTEXT_TIMEOUT_SECS` | `20` | `20`–`30` | `pdftotext` subprocess timeout (bounds FlateDecode bombs with 32 MiB stdout cap) |
| `UNSPINE_PDFINFO_TIMEOUT_SECS` | `15` | `15`–`20` | `pdfinfo` / `pdfimages` subprocess timeout |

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
