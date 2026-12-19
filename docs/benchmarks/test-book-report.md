# Full-Book Evaluation Report (`eval-book`)

> Weights: TOC/Chapters 20 + Cross-Page Stitching 20 + HF Cleanliness 15 + Text Fidelity 20 + Figures/Tables 15 + EPUB3 Validity 10.
> Failed runs remain in the denominator scored as `0.0`.

## 1. Summary by Tool (Full Multi-Page Books)

| Tool | Packaging | Books | Pages | **Mean Book/100** | TOC F1 | Stitch% | HF Leak% | Text NES | Fig% | EPUBCheck | Total Time | Sec/Page | API $/100p | NativeFast% |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| pdf_craft [`deepseek-ai/DeepSeek-OCR`] | `Native EPUB3` | 8/8 | 247 | **64.33** | 0.313 | 38.8% | 3.2% | 0.643 | 100.0% | 7/8 | 184m 48.7s | 44.89s | $0.000 | N/A |
| unspine [`muse-ember-1.1`] | `Native EPUB3` | 8/8 | 247 | **63.70** | 0.341 | 26.2% | 3.8% | 0.733 | 100.0% | 7/8 | 14m 22.6s | 3.49s | $0.163 | N/A |
| mineru_standard (+pandoc wrap) [`MinerU2.5-Pro-2605-1.2B-GGUF`] | `(+pandoc wrap)` | 8/8 | 247 | **51.41** | 0.299 | 5.0% | 9.3% | 0.665 | 99.0% | 4/8 | 9m 44.9s | 2.37s | $0.000 | N/A |
| docling (+pandoc wrap) [`docling-layout-heron+docling-models-v2.3.0`] | `(+pandoc wrap)` | 8/8 | 247 | **51.15** | 0.242 | 2.5% | 4.4% | 0.592 | 100.0% | 5/8 | 2m 34.5s | 0.63s | $0.000 | N/A |
| mineru_flash (+pandoc wrap) [`mineru-4.4.6-flash`] | `(+pandoc wrap)` | 8/8 | 247 | **50.61** | 0.328 | 11.2% | 10.0% | 0.662 | 100.0% | 5/8 | 1m 46.2s | 0.43s | $0.000 | N/A |
| marker (+pandoc wrap) [`indra-ocr-1.3.1`] | `(+pandoc wrap)` | 8/8 | 247 | **49.40** | 0.253 | 18.8% | 8.9% | 0.751 | 25.0% | 4/8 | 1m 25.7s | 0.35s | $0.000 | N/A |
| pdftotext_pandoc [`pdftotext version 26.04.0 / pandoc 3.10`] | `(+pandoc wrap)` | 8/8 | 247 | **25.83** | 0.000 | 0.0% | 38.3% | 0.632 | 25.0% | 3/8 | 1.4s | 0.01s | $0.000 | N/A |

## 2. Paired Statistical Comparison (Book Comp/100)

> Paired bootstrap 95% CI (10,000 deterministic resamples) over matched `book_id`s. Tie band: `|Δ| < 0.5`. Whenever the 95% CI crosses 0, the verdict is **`Statistically Tied (동급)`**.

| Comparison | Paired Books | Mean Δ (Book/100) | 95% Bootstrap CI | W-T-L | Verdict |
|---|---:|---:|---:|---:|---|
| `unspine [`muse-ember-1.1`]` vs `pdf_craft [`deepseek-ai/DeepSeek-OCR`]` | 8 | -0.63 | [-7.47, +4.02] | 6-0-2 | **Statistically Tied (동급)** |
| `unspine [`muse-ember-1.1`]` vs `mineru_standard (+pandoc wrap) [`MinerU2.5-Pro-2605-1.2B-GGUF`]` | 8 | +12.29 | [+8.09, +16.59] | 8-0-0 | **Significantly Higher (95% CI > 0)** |
| `unspine [`muse-ember-1.1`]` vs `docling (+pandoc wrap) [`docling-layout-heron+docling-models-v2.3.0`]` | 8 | +12.55 | [+8.06, +17.43] | 8-0-0 | **Significantly Higher (95% CI > 0)** |
| `unspine [`muse-ember-1.1`]` vs `mineru_flash (+pandoc wrap) [`mineru-4.4.6-flash`]` | 8 | +13.09 | [+6.71, +19.11] | 7-0-1 | **Significantly Higher (95% CI > 0)** |
| `unspine [`muse-ember-1.1`]` vs `marker (+pandoc wrap) [`indra-ocr-1.3.1`]` | 8 | +14.30 | [+7.22, +20.76] | 7-0-1 | **Significantly Higher (95% CI > 0)** |
| `unspine [`muse-ember-1.1`]` vs `pdftotext_pandoc [`pdftotext version 26.04.0 / pandoc 3.10`]` | 8 | +37.87 | [+31.76, +44.28] | 8-0-0 | **Significantly Higher (95% CI > 0)** |

## 3. Per-Book Detailed Results

| Tool | Book | Pages | **Book Comp/100** | TOC F1 | Stitch% | HF Leak% | NES | FN% | Fig% | EPUBCheck | Total Time | Sec/Page | API $/Book | $/100p | NativeFast% |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|
| unspine [`muse-ember-1.1`] | `book_en_geodiffusion` | 23 | **70.45** | 0.267 | 60.0% | 0.0% | 0.866 | 0.0% | 100.0% | PASS | 1m 20.1s | 3.48s | $0.0224 | $0.098 | N/A |
| pdf_craft [`deepseek-ai/DeepSeek-OCR`] | `book_en_geodiffusion` | 23 | **66.93** | 0.414 | 40.0% | 0.0% | 0.608 | 0.0% | 100.0% | PASS | 18m 14.4s | 47.58s | $0.0000 | $0.000 | N/A |
| docling (+pandoc wrap) [`docling-layout-heron+docling-models-v2.3.0`] | `book_en_geodiffusion` | 23 | **56.92** | 0.353 | 0.0% | 0.0% | 0.644 | 0.0% | 100.0% | PASS | 17.4s | 0.76s | $0.0000 | $0.000 | N/A |
| mineru_flash (+pandoc wrap) [`mineru-4.4.6-flash`] | `book_en_geodiffusion` | 23 | **52.63** | 0.462 | 0.0% | 0.0% | 0.824 | 0.0% | 100.0% | FAIL(26e/0w) | 14.5s | 0.63s | $0.0000 | $0.000 | N/A |
| mineru_standard (+pandoc wrap) [`MinerU2.5-Pro-2605-1.2B-GGUF`] | `book_en_geodiffusion` | 23 | **52.58** | 0.375 | 0.0% | 0.0% | 0.829 | 0.0% | 100.0% | FAIL(23e/0w) | 23.9s | 1.04s | $0.0000 | $0.000 | N/A |
| marker (+pandoc wrap) [`indra-ocr-1.3.1`] | `book_en_geodiffusion` | 23 | **44.42** | 0.343 | 0.0% | 4.3% | 0.823 | 0.0% | 0.0% | FAIL(27e/0w) | 9.6s | 0.42s | $0.0000 | $0.000 | N/A |
| pdftotext_pandoc [`pdftotext version 26.04.0 / pandoc 3.10`] | `book_en_geodiffusion` | 23 | **16.39** | 0.000 | 0.0% | 100.0% | 0.744 | 0.0% | 0.0% | FAIL(1e/0w) | 0.2s | 0.01s | $0.0000 | $0.000 | N/A |
| mineru_flash (+pandoc wrap) [`mineru-4.4.6-flash`] | `book_en_olmocr` | 33 | **72.24** | 0.657 | 40.0% | 0.0% | 0.807 | 0.0% | 100.0% | PASS | 7.5s | 0.23s | $0.0000 | $0.000 | N/A |
| unspine [`muse-ember-1.1`] | `book_en_olmocr` | 33 | **68.94** | 0.521 | 20.0% | 0.0% | 0.858 | 100.0% | 100.0% | PASS | 1m 40.4s | 3.04s | $0.0467 | $0.141 | N/A |
| pdf_craft [`deepseek-ai/DeepSeek-OCR`] | `book_en_olmocr` | 33 | **67.94** | 0.630 | 60.0% | 0.0% | 0.617 | 0.0% | 100.0% | FAIL(1e/0w) | 39m 07.6s | 71.14s | $0.0000 | $0.000 | N/A |
| mineru_standard (+pandoc wrap) [`MinerU2.5-Pro-2605-1.2B-GGUF`] | `book_en_olmocr` | 33 | **65.30** | 0.571 | 20.0% | 0.0% | 0.728 | 0.0% | 91.7% | PASS | 51.1s | 1.55s | $0.0000 | $0.000 | N/A |
| docling (+pandoc wrap) [`docling-layout-heron+docling-models-v2.3.0`] | `book_en_olmocr` | 33 | **63.32** | 0.545 | 20.0% | 0.0% | 0.546 | 0.0% | 100.0% | PASS | 17.4s | 0.53s | $0.0000 | $0.000 | N/A |
| marker (+pandoc wrap) [`indra-ocr-1.3.1`] | `book_en_olmocr` | 33 | **47.77** | 0.462 | 0.0% | 3.0% | 0.862 | 0.0% | 0.0% | FAIL(27e/0w) | 13.4s | 0.41s | $0.0000 | $0.000 | N/A |
| pdftotext_pandoc [`pdftotext version 26.04.0 / pandoc 3.10`] | `book_en_olmocr` | 33 | **32.35** | 0.000 | 0.0% | 3.0% | 0.815 | 0.0% | 0.0% | FAIL(2e/0w) | 0.3s | 0.01s | $0.0000 | $0.000 | N/A |
| pdf_craft [`deepseek-ai/DeepSeek-OCR`] | `book_ja_matcha_scan` | 20 | **51.86** | 0.242 | 0.0% | 15.0% | 0.538 | 0.0% | 100.0% | PASS | 13m 22.2s | 40.11s | $0.0000 | $0.000 | N/A |
| unspine [`muse-ember-1.1`] | `book_ja_matcha_scan` | 20 | **48.35** | 0.381 | 0.0% | 15.0% | 0.697 | 89.5% | 100.0% | FAIL(2e/0w) | 1m 41.0s | 5.05s | $0.0388 | $0.194 | N/A |
| marker (+pandoc wrap) [`indra-ocr-1.3.1`] | `book_ja_matcha_scan` | 20 | **42.09** | 0.294 | 0.0% | 45.0% | 0.685 | 0.0% | 0.0% | PASS | 10.1s | 0.50s | $0.0000 | $0.000 | N/A |
| mineru_flash (+pandoc wrap) [`mineru-4.4.6-flash`] | `book_ja_matcha_scan` | 20 | **41.68** | 0.303 | 0.0% | 60.0% | 0.693 | 0.0% | 100.0% | PASS | 19.5s | 0.98s | $0.0000 | $0.000 | N/A |
| docling (+pandoc wrap) [`docling-layout-heron+docling-models-v2.3.0`] | `book_ja_matcha_scan` | 20 | **41.17** | 0.000 | 0.0% | 5.0% | 0.221 | 0.0% | 100.0% | PASS | 18.1s | 0.90s | $0.0000 | $0.000 | N/A |
| mineru_standard (+pandoc wrap) [`MinerU2.5-Pro-2605-1.2B-GGUF`] | `book_ja_matcha_scan` | 20 | **37.57** | 0.303 | 0.0% | 60.0% | 0.601 | 0.0% | 100.0% | FAIL(27e/0w) | 1m 29.5s | 4.47s | $0.0000 | $0.000 | N/A |
| pdftotext_pandoc [`pdftotext version 26.04.0 / pandoc 3.10`] | `book_ja_matcha_scan` | 20 | **24.00** | 0.000 | 0.0% | 0.0% | 0.000 | 0.0% | 0.0% | PASS | 0.0s | 0.00s | $0.0000 | $0.000 | N/A |
| unspine [`muse-ember-1.1`] | `book_ja_ruri` | 39 | **59.24** | 0.267 | 20.0% | 10.3% | 0.666 | 100.0% | 100.0% | PASS | 3m 14.2s | 4.98s | $0.0913 | $0.234 | N/A |
| pdf_craft [`deepseek-ai/DeepSeek-OCR`] | `book_ja_ruri` | 39 | **52.96** | 0.207 | 0.0% | 10.3% | 0.518 | 0.0% | 100.0% | PASS | 31m 27.6s | 48.40s | $0.0000 | $0.000 | N/A |
| marker (+pandoc wrap) [`indra-ocr-1.3.1`] | `book_ja_ruri` | 39 | **52.65** | 0.114 | 0.0% | 15.4% | 0.759 | 0.0% | 100.0% | PASS | 16.5s | 0.42s | $0.0000 | $0.000 | N/A |
| docling (+pandoc wrap) [`docling-layout-heron+docling-models-v2.3.0`] | `book_ja_ruri` | 39 | **51.39** | 0.154 | 0.0% | 28.2% | 0.752 | 0.0% | 100.0% | PASS | 22.5s | 0.58s | $0.0000 | $0.000 | N/A |
| mineru_standard (+pandoc wrap) [`MinerU2.5-Pro-2605-1.2B-GGUF`] | `book_ja_ruri` | 39 | **49.86** | 0.194 | 0.0% | 12.8% | 0.521 | 0.0% | 100.0% | PASS | 4m 05.3s | 6.29s | $0.0000 | $0.000 | N/A |
| mineru_flash (+pandoc wrap) [`mineru-4.4.6-flash`] | `book_ja_ruri` | 39 | **33.82** | 0.194 | 0.0% | 15.4% | 0.488 | 0.0% | 100.0% | PASS | 31.6s | 0.81s | $0.0000 | $0.000 | N/A |
| pdftotext_pandoc [`pdftotext version 26.04.0 / pandoc 3.10`] | `book_ja_ruri` | 39 | **23.33** | 0.000 | 0.0% | 100.0% | 0.791 | 0.0% | 100.0% | PASS | 0.2s | 0.00s | $0.0000 | $0.000 | N/A |
| unspine [`muse-ember-1.1`] | `book_ko_phwr_pcr` | 20 | **68.97** | 0.250 | 50.0% | 0.0% | 0.698 | 0.0% | 100.0% | PASS | 57.8s | 2.89s | $0.0354 | $0.177 | N/A |
| pdf_craft [`deepseek-ai/DeepSeek-OCR`] | `book_ko_phwr_pcr` | 20 | **64.67** | 0.105 | 50.0% | 0.0% | 0.703 | 0.0% | 100.0% | PASS | 17m 23.5s | 52.18s | $0.0000 | $0.000 | N/A |
| mineru_flash (+pandoc wrap) [`mineru-4.4.6-flash`] | `book_ko_phwr_pcr` | 20 | **64.31** | 0.093 | 50.0% | 0.0% | 0.823 | 0.0% | 100.0% | PASS | 3.2s | 0.16s | $0.0000 | $0.000 | N/A |
| marker (+pandoc wrap) [`indra-ocr-1.3.1`] | `book_ko_phwr_pcr` | 20 | **56.59** | 0.089 | 50.0% | 0.0% | 0.778 | 0.0% | 0.0% | PASS | 7.4s | 0.37s | $0.0000 | $0.000 | N/A |
| mineru_standard (+pandoc wrap) [`MinerU2.5-Pro-2605-1.2B-GGUF`] | `book_ko_phwr_pcr` | 20 | **53.27** | 0.080 | 0.0% | 0.0% | 0.784 | 0.0% | 100.0% | PASS | 13.7s | 0.69s | $0.0000 | $0.000 | N/A |
| docling (+pandoc wrap) [`docling-layout-heron+docling-models-v2.3.0`] | `book_ko_phwr_pcr` | 20 | **47.07** | 0.080 | 0.0% | 0.0% | 0.774 | 0.0% | 100.0% | FAIL(10e/0w) | 10.2s | 0.51s | $0.0000 | $0.000 | N/A |
| pdftotext_pandoc [`pdftotext version 26.04.0 / pandoc 3.10`] | `book_ko_phwr_pcr` | 20 | **20.28** | 0.000 | 0.0% | 100.0% | 0.939 | 0.0% | 0.0% | FAIL(1e/0w) | 0.2s | 0.01s | $0.0000 | $0.000 | N/A |
| pdf_craft [`deepseek-ai/DeepSeek-OCR`] | `book_ko_phwr_travel_scan` | 20 | **76.77** | 0.294 | 100.0% | 0.0% | 0.619 | 100.0% | 100.0% | PASS | 16m 36.4s | 49.82s | $0.0000 | $0.000 | N/A |
| marker (+pandoc wrap) [`indra-ocr-1.3.1`] | `book_ko_phwr_travel_scan` | 20 | **57.49** | 0.057 | 100.0% | 0.0% | 0.618 | 100.0% | 0.0% | PASS | 9.3s | 0.47s | $0.0000 | $0.000 | N/A |
| unspine [`muse-ember-1.1`] | `book_ko_phwr_travel_scan` | 20 | **53.92** | 0.154 | 0.0% | 0.0% | 0.542 | 100.0% | 100.0% | PASS | 1m 29.6s | 4.48s | $0.0394 | $0.197 | N/A |
| mineru_standard (+pandoc wrap) [`MinerU2.5-Pro-2605-1.2B-GGUF`] | `book_ko_phwr_travel_scan` | 20 | **49.66** | 0.118 | 0.0% | 0.0% | 0.565 | 100.0% | 100.0% | PASS | 2m 06.0s | 6.30s | $0.0000 | $0.000 | N/A |
| docling (+pandoc wrap) [`docling-layout-heron+docling-models-v2.3.0`] | `book_ko_phwr_travel_scan` | 20 | **49.12** | 0.080 | 0.0% | 0.0% | 0.501 | 100.0% | 100.0% | PASS | 30.8s | 1.54s | $0.0000 | $0.000 | N/A |
| mineru_flash (+pandoc wrap) [`mineru-4.4.6-flash`] | `book_ko_phwr_travel_scan` | 20 | **39.56** | 0.074 | 0.0% | 0.0% | 0.366 | 100.0% | 100.0% | PASS | 22.7s | 1.14s | $0.0000 | $0.000 | N/A |
| pdftotext_pandoc [`pdftotext version 26.04.0 / pandoc 3.10`] | `book_ko_phwr_travel_scan` | 20 | **24.00** | 0.000 | 0.0% | 0.0% | 0.000 | 100.0% | 0.0% | PASS | 0.0s | 0.00s | $0.0000 | $0.000 | N/A |
| unspine [`muse-ember-1.1`] | `book_zh_hans_capproxies` | 60 | **64.10** | 0.159 | 40.0% | 1.7% | 0.659 | 0.0% | 100.0% | PASS | 2m 42.2s | 2.70s | $0.0831 | $0.138 | N/A |
| pdf_craft [`deepseek-ai/DeepSeek-OCR`] | `book_zh_hans_capproxies` | 60 | **62.58** | 0.034 | 40.0% | 0.0% | 0.694 | 0.0% | 100.0% | PASS | 27m 08.1s | 27.13s | $0.0000 | $0.000 | N/A |
| marker (+pandoc wrap) [`indra-ocr-1.3.1`] | `book_zh_hans_capproxies` | 60 | **43.40** | 0.148 | 0.0% | 3.3% | 0.547 | 0.0% | 100.0% | FAIL(9e/0w) | 12.0s | 0.20s | $0.0000 | $0.000 | N/A |
| mineru_standard (+pandoc wrap) [`MinerU2.5-Pro-2605-1.2B-GGUF`] | `book_zh_hans_capproxies` | 60 | **40.97** | 0.128 | 0.0% | 1.7% | 0.433 | 0.0% | 100.0% | FAIL(9e/0w) | 20.8s | 0.35s | $0.0000 | $0.000 | N/A |
| docling (+pandoc wrap) [`docling-layout-heron+docling-models-v2.3.0`] | `book_zh_hans_capproxies` | 60 | **40.70** | 0.098 | 0.0% | 1.7% | 0.449 | 0.0% | 100.0% | FAIL(9e/0w) | 23.8s | 0.40s | $0.0000 | $0.000 | N/A |
| mineru_flash (+pandoc wrap) [`mineru-4.4.6-flash`] | `book_zh_hans_capproxies` | 60 | **40.53** | 0.118 | 0.0% | 1.7% | 0.421 | 0.0% | 100.0% | FAIL(9e/0w) | 3.9s | 0.07s | $0.0000 | $0.000 | N/A |
| pdftotext_pandoc [`pdftotext version 26.04.0 / pandoc 3.10`] | `book_zh_hans_capproxies` | 60 | **31.07** | 0.000 | 0.0% | 3.3% | 0.829 | 0.0% | 100.0% | FAIL(12e/0w) | 0.4s | 0.01s | $0.0000 | $0.000 | N/A |
| unspine [`muse-ember-1.1`] | `book_zh_hant_wp002` | 32 | **75.64** | 0.727 | 20.0% | 3.1% | 0.878 | 100.0% | 100.0% | PASS | 1m 17.2s | 2.41s | $0.0467 | $0.146 | N/A |
| pdf_craft [`deepseek-ai/DeepSeek-OCR`] | `book_zh_hant_wp002` | 32 | **70.92** | 0.575 | 20.0% | 0.0% | 0.846 | 100.0% | 100.0% | PASS | 21m 28.8s | 40.27s | $0.0000 | $0.000 | N/A |
| mineru_standard (+pandoc wrap) [`MinerU2.5-Pro-2605-1.2B-GGUF`] | `book_zh_hant_wp002` | 32 | **62.09** | 0.620 | 20.0% | 0.0% | 0.860 | 100.0% | 100.0% | FAIL(15e/0w) | 14.7s | 0.46s | $0.0000 | $0.000 | N/A |
| mineru_flash (+pandoc wrap) [`mineru-4.4.6-flash`] | `book_zh_hant_wp002` | 32 | **60.10** | 0.727 | 0.0% | 3.1% | 0.876 | 100.0% | 100.0% | FAIL(9e/0w) | 3.2s | 0.10s | $0.0000 | $0.000 | N/A |
| docling (+pandoc wrap) [`docling-layout-heron+docling-models-v2.3.0`] | `book_zh_hant_wp002` | 32 | **59.51** | 0.623 | 0.0% | 0.0% | 0.852 | 100.0% | 100.0% | FAIL(9e/0w) | 14.3s | 0.45s | $0.0000 | $0.000 | N/A |
| marker (+pandoc wrap) [`indra-ocr-1.3.1`] | `book_zh_hant_wp002` | 32 | **50.78** | 0.519 | 0.0% | 0.0% | 0.933 | 100.0% | 0.0% | FAIL(9e/0w) | 7.4s | 0.23s | $0.0000 | $0.000 | N/A |
| pdftotext_pandoc [`pdftotext version 26.04.0 / pandoc 3.10`] | `book_zh_hant_wp002` | 32 | **35.25** | 0.000 | 0.0% | 0.0% | 0.938 | 100.0% | 0.0% | FAIL(9e/0w) | 0.1s | 0.00s | $0.0000 | $0.000 | N/A |
