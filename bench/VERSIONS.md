# Benchmark Baseline Versions & Smoke Verification

Verified on **2026-12-19** on **Apple M4 Pro** (14-core, 64 GiB unified RAM, macOS 26.6.2, `uv 0.9.22`, OpenJDK `17.0.20`).
All virtualenvs (`bench/.venv-*/`) and tools (`bench/.tools/`) are gitignored via `bench/.gitignore`.
*(Note: add `bench/.tools/` to root `.gitignore` as well if desired.)*

## Installed Tools & Exact Versions

| Baseline | Package / Tool | Exact Version | Release Date | Key Sub-Components / Models | License | Local Path |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **EPUBCheck (Oracle)** | `w3c/epubcheck` | **`v5.4.0`** | 2026-09-15 | SHA-256 `33350c61038e71dfb3d45a76aed04bf5481e6d5500cb780f6e98db8bbd15a28c` | BSD-3-Clause | `bench/.tools/epubcheck/epubcheck.jar` |
| **Floor (text→EPUB)** | `pdftotext` + `pandoc` | **`26.04.0` \| `3.10`** | system | Poppler + Pandoc (`-f markdown -t epub3`, strips `\x0c`, `--metadata lang=...`) | GPL-2.0 / GPL-3.0 | `/opt/homebrew/bin/` |
| **Floor (fast MD)** | `pymupdf4llm` | **`2.3`** | 2026-12-18 | `pymupdf==2.3`, `pymupdf-layout==2.3`, `onnxruntime==1.32.0` | **AGPL-3.0** *(bench-only!)* | `bench/.venv-pymupdf/` |
| **AI Baseline #1** | `docling[ocrmac]` | **`2.159.1`** | 2026-12-16 | `docling-layout-heron`, `docling-models v2.3.0`, Apple Vision `[ocrmac]` | **MIT** | `bench/.venv-docling/` |
| **AI Baseline #2** | `marker-pdf` | **`2.2.1`** | 2026-11-27 | `indra-ocr==1.3.1` (2026-12-15, Apache-2.0, ONNX CPU) | Apache-2.0 *(code; verify weight cards separately)* | `bench/.venv-marker/` |
| **AI Baseline #3 (flash & VLM)** | `mineru` | **`4.4.6`** | 2026-12-13 | `docvortex==0.8.13` (2026-12-18), `mineru-llama-cpp==0.2.3` (2026-11-18), `mineru-vl-utils==2.1.0` (2026-12-14), `MinerU-4_models_torch` (854 MB MPS), `MinerU2.5-Pro-2605-1.2B-GGUF` (1.2 GB Metal) | `LicenseRef-MinerU-Open-Source-License` *(Apache-2.0 + commercial caps)* | `bench/.venv-mineru/` |
| **Direct PDF→EPUB *(installed, CUDA-gated)*** | `pdf-craft[local]` | **`2.7.1`** | 2026-12-12 | `doc-page-extractor==1.2.4` (2026-11-26), `epub-generator==0.1.7` (2026-02-06), `transformers==4.47.1` | **MIT** | `bench/.venv-pdfcraft/` |
| **Raw VLM Ablation** | `run_baselines.py --tools raw_vlm` | configurable | — | OpenAI-compatible `/chat/completions` (`UNSPINE_VISION_*` via `.env`); zero hardcoded internal endpoints or keys | API ablation | `bench/run_baselines.py` |

*(Optional: `calibre` / `ebook-convert` is not installed yet on this host; install via `brew install --cask calibre` to add Calibre as a historical EPUB floor.)*

## 1-Page Smoke Test Results (2026-12-19)

Input: `/tmp/unspine_smoke.pdf` (1-page A4 reportlab fixture: H1 heading, body paragraph w/ numbers `94.2%, 1,280ms, v2.4`, 3×3 bordered table).  
All timings below were measured via `bench/run_baselines.py --smoke` (using macOS `/usr/bin/time -l` for per-process peak RSS) after model weights were cached, except where noted.

| Tool | Status | Elapsed (`cold_ms` via CLI) | Inner Warm Time | Peak RSS | Output / Check |
| :--- | :--- | ---: | ---: | ---: | :--- |
| **`pdftotext_pandoc`** | **PASS** | 40 ms | — | 64.1 MB | 5,162 B EPUB3 — **EPUBCheck `0 fatals / 0 errors / 0 warnings`** *(after stripping `\x0c` and setting `--metadata lang=en`; raw `pdftotext` failed EPUBCheck on `0x0c` + `lang="C"`)* |
| **`pymupdf4llm 2.3`** | **PASS** | 404 ms | — | 323.7 MB | 288 B MD — exact H1, body, 3×3 table *(warns RapidOCR missing on CPU)* |
| **`marker 2.2.1`** (`indra-ocr`) | **PASS** | 2,418 ms | 0.47 s | 822.0 MB | 353 B MD — exact H1, body, aligned 3×3 table *(first-ever run w/ HF download: 20.56 s)* |
| **`docling 2.159.1`** | **PASS** | 5,403 ms | ~0.42 s *(doc convert)* | 1,127.7 MB | 361 B MD — exact H1, body, aligned 3×3 table *(first-ever run w/ HF download: 47.35 s; ran w/ `PYTORCH_ENABLE_MPS_FALLBACK=1`)* |
| **`mineru_flash 4.4.6`** | **PASS** | 1,205 ms | 0.315 s | 146.2 MB | 307 B MD — exact H1, body, 3×3 table |
| **`mineru_standard 4.4.6`** (`MinerU2.5-Pro-1.2B-GGUF`) | **PASS** | 18,659 ms | — | 2,696.5 MB | 307 B MD — exact H1, body, 3×3 table *(full local Metal VLM + MPS small backend)* |
| **`pdf-craft 2.7.1`** (`ocr=None` local on macOS) | **BLOCKED on macOS** | — | — | — | `doc-page-extractor 1.2.4` prints `Local OCR backends require CUDA, but torch.cuda.is_available() returned False` and raises `OCRError: Failed to extract page 1 layout at stage 1.` (Executed on Google Colab NVIDIA L4 instead — see section below.) |

## Google Colab CUDA Run: `pdf-craft 2.7.1` on Frozen `corpus/v1/test/` (2026-12-19)

Because `pdf-craft[local]` requires CUDA, all 8 frozen `corpus/v1/test/*.pdf` documents were benchmarked remotely via `google-colab-cli` (`pdfcraft-l4`, immediately terminated afterwards: `Active assignments: 0`, `Usage rate: 0.00/hr`, total spend **0.44 CU** across T4 probe + L4 run):

- **T4 Standard attempt (`gpu-t4`, 15,360 MiB VRAM, 12 GiB host RAM, 0 swap):** `predownload_models()` succeeded in `56,227 ms`, then **`exit_code=-9` (host OOM SIGKILL)** during `deepseek-ai/DeepSeek-OCR` model loading. T4 session was immediately terminated.
- **L4 run (`NVIDIA L4`, 23,034 MiB VRAM, compute cap `8.9`, Driver `580.82.07`, CUDA `13.0`, 52 GiB host RAM, Python `3.13.18`):**
  - **Installed versions:** `pdf-craft==2.7.1`, `doc-page-extractor==1.2.4`, `epub-generator==0.1.7`, `torch==2.14.1+cu130`, `torchvision==0.29.1+cu130`, `transformers==4.47.1`, `huggingface-hub==0.36.2`, `accelerate==1.16.0`, `tokenizers==0.21.4`, `safetensors==0.8.0`, `einops==0.8.2`, `pypdf==6.21.4`, `pdf2image==1.17.1`, `flash-attn=null` (`eager` attention fallback).
  - **Model:** `deepseek-ai/DeepSeek-OCR` (`predownload_models()`: `24,908 ms` on L4).
  - **Peak resources:** **30,679.6 MB host RSS** (~30.0 GiB — confirms why T4 12 GiB OOM'd!) · **7,217.3 MB VRAM**.
  - **Outputs & JSONL:** `bench/results/v1-test-20261219/outputs/pdf_craft/test/<doc_id>.epub` + `bench/results/v1-test-20261219/pdf_craft_runs.jsonl` (note: Pass 1 hit `ValueError: PDFCraftExtraction path must end with .pcex` after OCR completed and wrote `analysing/`; Pass 2 fixed `.pcex` and packed all 8 EPUBs in 112–151 ms each. `elapsed_ms` in `pdf_craft_runs.jsonl` sums uncached Pass-1 OCR ms + Pass-2 EPUB-pack ms honestly).

| `doc_id` | OCR ms (Pass 1) | Pack ms (Pass 2) | Total `elapsed_ms` | EPUB Bytes | XHTML Chars | EPUBCheck v5.4.0 |
| :--- | ---: | ---: | ---: | ---: | ---: | :--- |
| `adv_ja_twoup_rtl_scan` *(cold)* | 34,426 | 151 | 34,577 | 4,564 | 454 | `0 fatal / 1 error / 0 warn` |
| `adv_ko_scanned_skew` | 24,738 | 151 | 24,889 | 184,426 | 1,193 | `0 / 0 / 0` |
| `adv_zh_kangxi` | 18,018 | 118 | 18,136 | 5,023 | 578 | `0 / 0 / 0` |
| `en_magazine_mixed_test` | 22,747 | 119 | 22,866 | 30,271 | 1,445 | `0 / 0 / 0` |
| `en_scanned_multi_col_test` | 20,122 | 123 | 20,245 | 6,384 | 1,814 | `0 / 0 / 0` |
| `ja_tategaki_novel_test` | 14,816 | 112 | 14,928 | 4,486 | 479 | `0 fatal / 1 error / 0 warn` |
| `ko_headers_footnotes_test` | 31,048 | 129 | 31,177 | 31,917 | 1,609 | `0 / 0 / 0` |
| `zh_hant_book_test` | 21,633 | 121 | 21,754 | 5,581 | 967 | `0 / 0 / 0` |

- **EPUBCheck failure detail:** On both Japanese vertical/two-up docs (`ja_tategaki_novel_test`, `adv_ja_twoup_rtl_scan`), `pdf-craft 2.7.1` emitted `ERROR(RSC-005): OEBPS/nav.xhtml(23,10): element "ol" incomplete; missing required element "li"` (empty TOC `<ol></ol>`).

### Google Colab L4 Extended Runs: `test-real` (16/16) & Full `test-book` (8/8, 247 Pages, No Timeout)

- **`corpus/v1/test-real` (16 real CC BY 4.0 docs):** Completed **16/16** on Colab NVIDIA L4 (`33.0–74.6s/page`, median `44.5s/page`, peak `31.6 GiB` host RAM / `7.2 GiB` VRAM, **16/16 EPUBCheck v5.4.0 PASS**).
- **`corpus/v1/test-book` (8 real CC BY 4.0 full books, 247 pages, NO timeout cap):** Initially hit `420s/book` timeout on 4/4 books, then re-run end-to-end with **no per-book timeout** on Colab NVIDIA L4 (`libpoppler-glib8` installed on VM for Pass-2 EPUB packing). Completed **8/8 books (247 pages)** in **`184m 48.7s` (`44.89 s/page`)**, **7/8 EPUBCheck v5.4.0 PASS** (`book_en_olmocr` failed with 1 error), `Mean Book/100 = 64.33` (paired vs `unspine` `63.70`: Δ `-0.63`, 95% CI `[-7.47, +4.02]`, `6W-0T-2L` → **`Statistically Tied`**; `unspine` is **12.9× faster** on CPU-only at `3.49 s/page` and `$0.163/100p`). Colab session was terminated immediately after downloading all 8 EPUBs (`Active assignments: 0`).

## Reproduction Commands

```bash
# Install core isolated venvs + EPUBCheck 5.4.0
./bench/setup_baselines.sh

# Add MinerU 4.4.6 + local standard VLM weights (~2.1 GB in ~/.mineru/models)
./bench/setup_baselines.sh mineru
./bench/.venv-mineru/bin/mineru-kit models download --tier standard --source huggingface

# Smoke check (single PDF)
./bench/run_baselines.py --smoke /path/to/sample.pdf \
  --tools pdftotext_pandoc,pymupdf4llm,marker,docling,mineru_flash,mineru_standard

# Full corpus run (reads optional .env at runtime; never logs secrets or private endpoints)
# --wrap-epub is ON by default: wraps Markdown baselines into out_wrapped.epub via Pandoc
# (emitting "<tool>_epub_wrap" rows with EPUBCheck 5.4.0 counts alongside untouched out.md).
./bench/run_baselines.py --corpus corpus/v1 --splits dev,test --tools all

# Multi-page book split (.book_truth.json supported; increase per-doc timeout)
./bench/run_baselines.py --corpus corpus/v1 --splits test-book --timeout 600 --tools all
```

## Notes & License Hygiene

- **Fair E2E EPUB wrapping (`--wrap-epub`, default ON):** For `pymupdf4llm`, `marker`, `docling`, `mineru_flash`, `mineru_standard`, and `raw_vlm`, `run_baselines.py` keeps native `out.md` untouched for Core M1–M5 scoring and additionally runs `pandoc -f markdown -t epub3 --resource-path ... --metadata title=... --metadata lang=... --toc` into `out_wrapped.epub`, validating with W3C EPUBCheck `v5.4.0` and appending a `<tool>_epub_wrap` row (`output_kind: "epub3"`, `pandoc_wrapped: true`, `wrap_ms`). Pass `--no-wrap-epub` to skip wrapping.
- **Exact `unspine` cost & fast-path capture:** `run_baselines.py` passes `--report <out_dir>/report.json` to `unspine convert` and parses `cost_by_tier_usd.total_usd`, `pages_total`, `degraded_pages`, `pages_native_basis`, `pages_native_fast` (honestly reported as `null` when `report.json` only carries `"native_match"` without an explicit per-page route and `transcription_usd > 0`), and any JSON/stdout token counts. Non-public endpoint hosts serialize as `"openai-compat"` and proxy account prefixes (e.g., `org/`) are stripped from `model_id`.
- **Multi-page telemetry:** `discover_docs` recognizes both `.ground_truth.json` and `.book_truth.json` (plus `meta.json`) across any split including `test-book`, and every row records `pages` (from truth metadata or `pdfinfo`) and `sec_per_page`.
- **Never bundle `pymupdf4llm` (AGPL-3.0)** inside `unspine` crates; subprocess benchmark comparison only.
- **`pdf-craft[local]`** pins `transformers>=4.46,<4.48` vs `mineru` pinning `transformers>=5.10.1` — keep separate `uv` venvs.
- **EPUBCheck localization**: `run_baselines.py` passes `-Duser.language=en` so JSON/CLI diagnostics stay locale-independent.
- **Secret redaction**: `manifest.json` and `runs.jsonl` sanitize non-public API hosts to `"openai-compat"` and strip API keys/base URLs from error tails.
