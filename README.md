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

## Benchmarks (Real-World CC BY 4.0 & Controlled Multilingual Suites)

All scores below are **100% deterministic, reproducible, and executed locally** via `unspine eval` and `bench/run_baselines.py` on Apple M4 Pro (64 GiB RAM) with **strictly frozen SHA-256 test splits** (`FROZEN_REAL.sha256` and `FROZEN.sha256`). Failed, crashed, or empty outputs stay in the denominator as `0.0`. Markdown-only parsers are compared fairly on **Core Extraction (M1–M5 / 90)** without penalizing them for lacking native EPUB3 packaging.

### 1. Headline Benchmark — Real-World CC BY 4.0 Documents (`corpus/v1/test-real`)

8 real-world CC BY 4.0 documents across **Korean, English, Japanese, and Chinese** (4 digital-native + 4 190-DPI skewed image-only scans with 0 native text chars): KDCA `PHWR.2025.18.11suppl.5`, Zenodo `22795712`, `arXiv:2603.04205v2` (Real5-OmniDocBench), `arXiv:2502.18443v3` (olmOCR), J-STAGE `jnlp/33/2/33_591`, J-STAGE `jnlp/30/4/30_1128`, Zenodo `23323276`, and Zenodo `23104146`. Reproducible via `python3 corpus/v1/fetch_real_corpus.py` (see [`corpus/v1/REAL_SOURCES.md`](corpus/v1/REAL_SOURCES.md)).

#### Core Extraction Comparison (M1–M5 / 90, EPUB-agnostic)

| Rank | Tool | Version | Model / Engine | Docs | M1 Text | CER (↓) | CritTok F1 | M2 Order | M3 Struct | M4 Table | M5 Fig | **Core / 90** | Mean ms |
|---:|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **1** | **`unspine`** | `0.1.0` | `d1.3-ultra` + `muse-ember-1.1` | 8/8 | **0.950** | **0.068** | **0.966** | 0.902 | **0.832** | **1.000** | **0.959** | **83.34** | 17,762 |
| 2 | `raw_vlm` *(ablation)* | `muse-ember-1.1` | Single-pass VLM → Markdown | 8/8 | 0.928 | 0.089 | 0.936 | **0.929** | 0.802 | **1.000** | 0.875 | **81.64** | 10,811 |
| 3 | `mineru_standard` | `4.4.6` | `MinerU2.5-Pro-2605-1.2B-GGUF` (Metal) | 8/8 | 0.939 | 0.073 | 0.950 | 0.881 | 0.773 | **1.000** | 0.953 | **81.48** | 7,543 |
| 4 | `marker` | `2.2.1` | `indra-ocr 1.3.1` (ONNX) | 8/8 | 0.924 | 0.097 | 0.932 | 0.905 | 0.642 | 0.875 | 0.875 | **76.46** | 2,465 |
| 5 | `mineru_flash` | `4.4.6` | `mineru-4.4.6-flash` | 8/8 | 0.816 | 0.237 | 0.876 | 0.753 | 0.671 | **1.000** | 0.703 | **70.89** | 3,224 |
| 6 | `docling` | `2.159.1` | `docling-layout-heron` + `ocrmac` (MIT) | 8/8 | 0.621 | 0.409 | 0.673 | 0.599 | 0.516 | **1.000** | 0.656 | **59.33** | 5,409 |
| 7 | `pymupdf4llm` | `2.3` | MuPDF layout (non-OCR) | 8/8 | 0.431 | 0.598 | 0.442 | 0.422 | 0.442 | **1.000** | 0.625 | **49.13** | 420 |
| 8 | `pdftotext + pandoc` | `26.04.0` / `3.10` | Plain text → EPUB3 floor | 8/8 | 0.431 | 0.616 | 0.466 | 0.245 | 0.270 | **1.000** | 0.875 | **45.83** | 87 |

#### End-to-End PDF → EPUB 3.3 (M1–M6 / 100)

| Tool | Version | Model / Engine | Docs | Core / 90 | M6 EPUB3 | **Comp / 100** |
|---|---|---|---:|---:|---:|---:|
| **`unspine`** | `0.1.0` | `d1.3-ultra` + `muse-ember-1.1` | 8/8 | **83.34** | **0.990** | **93.24** |
| `pdftotext + pandoc` | `26.04.0` / `3.10` | Plain text → EPUB3 | 8/8 | 45.83 | 0.500 | **50.83** |

![Real-World Pareto](docs/benchmarks/test-real-pareto.svg)

---

### 2. Controlled Stress Suite — Adversarial & CJK Edge Cases (`corpus/v1/test`)

8 frozen synthetic & adversarial stress PDFs (`FROZEN.sha256`): skewed 2-up RTL Japanese scan, skewed Korean scan with chart & table, Chinese Kangxi radical trap (52 injected `U+2F00..2FDF` glyphs), vertical Japanese *tategaki* + `<ruby>`, Korean headers/footnotes, Traditional Chinese book, English mixed magazine, and English scanned 2-column paper.

| Rank | Tool | Version | **Core / 90** | **Comp / 100** | KO | EN | JA | ZH-Hant | ZH-Hans | Hard Asserts |
|---:|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **1** | **`unspine`** | `0.1.0` (`d1.3-ultra` + `muse-ember-1.1`) | **80.80** | **90.80** | **86.02** | **87.37** | **85.00** | **88.92** | 40.70 | **8/8** |
| 2 | `raw_vlm` *(ablation)* | `muse-ember-1.1` | **77.30** | — | 66.25 | 76.08 | 78.96 | 85.87 | **90.00** | 8/8 |
| 3 | `mineru_standard` | `4.4.6` (`MinerU2.5-Pro` Metal) | **76.96** | — | 78.47 | 85.96 | 61.16 | 81.74 | 82.78 | 7/8 *(Kangxi fail)* |
| 4 | `pdf_craft` *(Colab L4)* | `2.7.1` (`DeepSeek-OCR`, NVIDIA L4 CUDA) | **71.21** | **81.13** | 68.90 | 85.78 | 45.99 | 78.30 | **90.00** | 8/8 *(6/8 EPUBCheck)* |
| 5 | `marker` | `2.2.1` (`indra-ocr 1.3.1`) | **68.83** | — | 61.56 | 72.10 | 55.94 | 81.74 | 89.70 | 8/8 |
| 6 | `mineru_flash` | `4.4.6` | **64.97** | — | 47.43 | 79.82 | 54.39 | 73.68 | 82.78 | 7/8 *(Kangxi fail)* |
| 7 | `docling` | `2.159.1` (`ocrmac`) | **59.12** | — | 49.97 | 77.40 | 53.62 | 81.74 | 82.88 | 6/8 *(crash + Kangxi)* |
| 8 | `pymupdf4llm` | `2.3` | **48.91** | — | 36.17 | 54.15 | 26.47 | 74.77 | 82.88 | 5/8 |
| 9 | `pdftotext + pandoc` | `26.04.0` / `3.10` | **37.87** | **42.87** | 19.93 | 32.25 | 38.26 | 47.73 | 74.36 | 7/8 *(Kangxi fail)* |

### Honest Caveats & Losses

We report every loss and trade-off transparently (full per-document logs in [`docs/benchmarks/test-real-report.md`](docs/benchmarks/test-real-report.md) and [`docs/benchmarks/test-controlled-report.md`](docs/benchmarks/test-controlled-report.md)):

- **Latency vs local CPU/Metal parsers**: API-backed `unspine` averages ~16–18 s/page in single-page serial runs (vs ~2.4 s for `marker` ONNX and ~5.5–7.5 s for `mineru_standard` Metal), while costing ~$0.0016–$0.0028/page (~$0.20 per 100 complex pages; `$0` on `NativeFastPath` prose pages).
- **Per-document losses on `test-real`**: `unspine` narrowly trailed `mineru_standard` on `real_en_olmocr_scan` (-0.15) and `real_en_omnidocbench_digital` (-0.29), and trailed `raw_vlm` on `real_ja_nlp2024_scan` (-3.83). On 3 single-page academic slices, `noteref_bijection` flagged dangling superscript citations whose footnote definitions live on a later page outside the 1-page slice.
- **Controlled `adv_zh_kangxi` loss**: `unspine` was the only pipeline alongside `marker`/`raw_vlm` to pass the `zero_kangxi` assertion (5 competitors leaked raw Kangxi radicals), but lost on `adv_zh_kangxi` Core/90 (`40.70`) due to aggressive native line-heading splitting on that fixture (fixed in `classify_heading_level` after the frozen run; original frozen score preserved above).
- **`pdf-craft 2.7.1` (NVIDIA L4 CUDA)**: Executed on Google Colab NVIDIA L4 (23 GiB VRAM, 52 GiB RAM; macOS local execution is blocked upstream by `doc-page-extractor 1.2.4` requiring CUDA). Averaged 23.6 s/doc (30.7 GiB peak RAM); 6/8 EPUBs passed W3C EPUBCheck 5.4.0 while both Japanese vertical/2-up docs failed with `RSC-005` empty TOC. `unspine` outperformed `pdf-craft` by **+9.67 Comp/100** (`90.80` vs `81.13`), while `pdf-craft` beat `unspine` on `adv_zh_kangxi` (`90.00` vs `40.70`). See [`bench/VERSIONS.md`](bench/VERSIONS.md).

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
| `unspine-eval` | Deterministic M1–M6 evaluator, pure-Rust table `TEDS`, CJK canonicalization, `FROZEN.sha256` gate, bootstrap 95% CI, Markdown/SVG Pareto reporter |
| `unspine-app` | `unspine` binary: full pipeline engine, CLI (`convert`, `serve`, `inspect`, `validate`, `doctor`, `eval`), Axum 0.8 REST/SSE server, and `rust-embed` Web Studio |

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

### Docker

```bash
docker build -t unspine .
docker run --rm -p 8787:8787 --env-file .env unspine
```

### Reproducing Benchmarks

```bash
# 1. Fetch copyright-clean CC BY 4.0 real-world corpus (verifies FROZEN_REAL.sha256)
python3 corpus/v1/fetch_real_corpus.py

# 2. Install isolated baseline virtualenvs & W3C EPUBCheck 5.4.0
bash bench/setup_baselines.sh

# 3. Run unspine + all baselines on frozen test-real split
python3 bench/run_baselines.py --corpus corpus/v1 --splits test-real --unspine-bin ./target/release/unspine --env-file .env

# 4. Score deterministically and generate Markdown + SVG Pareto report
./target/release/unspine eval --corpus corpus/v1 --results bench/results/<run-id> --split test-real --out-md report.md --out-svg pareto.svg
```

---

## License

MIT © 2026 Seungguk Jang
