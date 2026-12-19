# Full-Book Evaluation Report (`eval-book`)

> Weights: TOC/Chapters 20 + Cross-Page Stitching 20 + HF Cleanliness 15 + Text Fidelity 20 + Figures/Tables 15 + EPUB3 Validity 10.
> Failed runs remain in the denominator scored as `0.0`.

## 1. Summary by Tool (Full Multi-Page Books)

| Tool | Packaging | Books | Pages | **Mean Book/100** | TOC F1 | Stitch% | HF Leak% | Text NES | Fig% | EPUBCheck | Total Time | Sec/Page | API $/100p | NativeFast% |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| unspine [`muse-ember-1.1`] | `Native EPUB3` | 8/8 | 247 | **57.66** | 0.204 | 21.2% | 4.6% | 0.681 | 82.9% | 8/8 | 14m 16.9s | 3.47s | $0.164 | 23.5% |
| mineru_standard (+pandoc wrap) [`MinerU2.5-Pro-2605-1.2B-GGUF`] | `(+pandoc wrap)` | 8/8 | 247 | **51.18** | 0.287 | 5.0% | 9.3% | 0.665 | 99.0% | 4/8 | 9m 44.9s | 2.37s | $0.000 | N/A |
| docling (+pandoc wrap) [`docling-layout-heron+docling-models-v2.3.0`] | `(+pandoc wrap)` | 8/8 | 247 | **50.99** | 0.234 | 2.5% | 4.4% | 0.592 | 100.0% | 5/8 | 2m 34.5s | 0.63s | $0.000 | N/A |
| mineru_flash (+pandoc wrap) [`mineru-4.4.6-flash`] | `(+pandoc wrap)` | 8/8 | 247 | **50.33** | 0.314 | 11.2% | 10.0% | 0.662 | 100.0% | 5/8 | 1m 46.2s | 0.43s | $0.000 | N/A |
| marker (+pandoc wrap) [`indra-ocr-1.3.1`] | `(+pandoc wrap)` | 8/8 | 247 | **49.36** | 0.244 | 18.8% | 8.0% | 0.751 | 25.0% | 4/8 | 1m 25.7s | 0.35s | $0.000 | N/A |
| pdftotext_pandoc [`pdftotext version 26.04.0 / pandoc 3.10`] | `(+pandoc wrap)` | 8/8 | 247 | **25.89** | 0.000 | 0.0% | 37.9% | 0.632 | 25.0% | 3/8 | 1.4s | 0.01s | $0.000 | N/A |
| pdf_craft [`deepseek-ai/DeepSeek-OCR`] | `Native EPUB3` | 0/4 | 95 | **0.00** | 0.000 | 0.0% | 0.0% | 0.000 | 0.0% | 0/4 | 28m 00.1s | 17.69s | $0.000 | N/A |

## 2. Paired Statistical Comparison (Book Comp/100)

> Paired bootstrap 95% CI (10,000 deterministic resamples) over matched `book_id`s. Tie band: `|Δ| < 0.5`. Whenever the 95% CI crosses 0, the verdict is **`Statistically Tied (동급)`**.

| Comparison | Paired Books | Mean Δ (Book/100) | 95% Bootstrap CI | W-T-L | Verdict |
|---|---:|---:|---:|---:|---|
| `unspine [`muse-ember-1.1`]` vs `mineru_standard (+pandoc wrap) [`MinerU2.5-Pro-2605-1.2B-GGUF`]` | 8 | +6.48 | [-0.69, +13.41] | 6-0-2 | **Statistically Tied (동급)** |
| `unspine [`muse-ember-1.1`]` vs `docling (+pandoc wrap) [`docling-layout-heron+docling-models-v2.3.0`]` | 8 | +6.67 | [-1.63, +14.18] | 6-0-2 | **Statistically Tied (동급)** |
| `unspine [`muse-ember-1.1`]` vs `mineru_flash (+pandoc wrap) [`mineru-4.4.6-flash`]` | 8 | +7.34 | [-1.30, +15.41] | 6-0-2 | **Statistically Tied (동급)** |
| `unspine [`muse-ember-1.1`]` vs `marker (+pandoc wrap) [`indra-ocr-1.3.1`]` | 8 | +8.30 | [+2.23, +14.28] | 6-0-2 | **Significantly Higher (95% CI > 0)** |
| `unspine [`muse-ember-1.1`]` vs `pdftotext_pandoc [`pdftotext version 26.04.0 / pandoc 3.10`]` | 8 | +31.77 | [+28.46, +36.24] | 8-0-0 | **Significantly Higher (95% CI > 0)** |
| `unspine [`muse-ember-1.1`]` vs `pdf_craft [`deepseek-ai/DeepSeek-OCR`]` | 4 | +57.33 | [+47.18, +66.94] | 4-0-0 | **Significantly Higher (95% CI > 0)** |

## 3. Per-Book Detailed Results

| Tool | Book | Pages | **Book Comp/100** | TOC F1 | Stitch% | HF Leak% | Fig% | EPUBCheck | Total Time | Sec/Page | API $/Book | $/100p | NativeFast% |
|---|---|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|
| docling (+pandoc wrap) [`docling-layout-heron+docling-models-v2.3.0`] | `book_en_geodiffusion` | 23 | **56.53** | 0.333 | 0.0% | 0.0% | 100.0% | PASS | 17.4s | 0.76s | $0.0000 | $0.000 | N/A |
| mineru_standard (+pandoc wrap) [`MinerU2.5-Pro-2605-1.2B-GGUF`] | `book_en_geodiffusion` | 23 | **52.14** | 0.353 | 0.0% | 0.0% | 100.0% | FAIL(4e/0w) | 23.9s | 1.04s | $0.0000 | $0.000 | N/A |
| mineru_flash (+pandoc wrap) [`mineru-4.4.6-flash`] | `book_en_geodiffusion` | 23 | **51.97** | 0.429 | 0.0% | 0.0% | 100.0% | FAIL(3e/0w) | 14.5s | 0.63s | $0.0000 | $0.000 | N/A |
| marker (+pandoc wrap) [`indra-ocr-1.3.1`] | `book_en_geodiffusion` | 23 | **44.71** | 0.324 | 0.0% | 0.0% | 0.0% | FAIL(3e/0w) | 9.6s | 0.42s | $0.0000 | $0.000 | N/A |
| unspine [`muse-ember-1.1`] | `book_en_geodiffusion` | 23 | **41.03** | 0.171 | 0.0% | 0.0% | 46.2% | PASS | 1m 37.0s | 4.22s | $0.0123 | $0.054 | 0.0% |
| pdftotext_pandoc [`pdftotext version 26.04.0 / pandoc 3.10`] | `book_en_geodiffusion` | 23 | **16.39** | 0.000 | 0.0% | 100.0% | 0.0% | FAIL(1e/0w) | 0.2s | 0.01s | $0.0000 | $0.000 | N/A |
| pdf_craft [`deepseek-ai/DeepSeek-OCR`] | `book_en_geodiffusion` | 23 | **0.00** | 0.000 | 0.0% | 0.0% | 0.0% | FAIL(exit -1) | 7m 00.0s | 18.26s | $0.0000 | $0.000 | N/A |
| mineru_flash (+pandoc wrap) [`mineru-4.4.6-flash`] | `book_en_olmocr` | 33 | **71.88** | 0.639 | 40.0% | 0.0% | 100.0% | PASS | 7.5s | 0.23s | $0.0000 | $0.000 | N/A |
| mineru_standard (+pandoc wrap) [`MinerU2.5-Pro-2605-1.2B-GGUF`] | `book_en_olmocr` | 33 | **65.03** | 0.558 | 20.0% | 0.0% | 91.7% | PASS | 51.1s | 1.55s | $0.0000 | $0.000 | N/A |
| docling (+pandoc wrap) [`docling-layout-heron+docling-models-v2.3.0`] | `book_en_olmocr` | 33 | **63.08** | 0.533 | 20.0% | 0.0% | 100.0% | PASS | 17.4s | 0.53s | $0.0000 | $0.000 | N/A |
| unspine [`muse-ember-1.1`] | `book_en_olmocr` | 33 | **61.24** | 0.455 | 20.0% | 0.0% | 16.7% | PASS | 51.4s | 1.56s | $0.0142 | $0.043 | 84.8% |
| marker (+pandoc wrap) [`indra-ocr-1.3.1`] | `book_en_olmocr` | 33 | **48.05** | 0.453 | 0.0% | 0.0% | 0.0% | FAIL(3e/0w) | 13.4s | 0.41s | $0.0000 | $0.000 | N/A |
| pdftotext_pandoc [`pdftotext version 26.04.0 / pandoc 3.10`] | `book_en_olmocr` | 33 | **32.81** | 0.000 | 0.0% | 0.0% | 0.0% | FAIL(2e/0w) | 0.3s | 0.01s | $0.0000 | $0.000 | N/A |
| unspine [`muse-ember-1.1`] | `book_ja_matcha_scan` | 20 | **54.40** | 0.174 | 0.0% | 15.0% | 100.0% | PASS | 1m 43.3s | 5.17s | $0.0493 | $0.246 | 0.0% |
| marker (+pandoc wrap) [`indra-ocr-1.3.1`] | `book_ja_matcha_scan` | 20 | **41.76** | 0.278 | 0.0% | 45.0% | 0.0% | PASS | 10.1s | 0.50s | $0.0000 | $0.000 | N/A |
| mineru_flash (+pandoc wrap) [`mineru-4.4.6-flash`] | `book_ja_matcha_scan` | 20 | **41.33** | 0.286 | 0.0% | 60.0% | 100.0% | PASS | 19.5s | 0.98s | $0.0000 | $0.000 | N/A |
| docling (+pandoc wrap) [`docling-layout-heron+docling-models-v2.3.0`] | `book_ja_matcha_scan` | 20 | **41.17** | 0.000 | 0.0% | 5.0% | 100.0% | PASS | 18.1s | 0.90s | $0.0000 | $0.000 | N/A |
| mineru_standard (+pandoc wrap) [`MinerU2.5-Pro-2605-1.2B-GGUF`] | `book_ja_matcha_scan` | 20 | **37.23** | 0.286 | 0.0% | 60.0% | 100.0% | FAIL(3e/0w) | 1m 29.5s | 4.47s | $0.0000 | $0.000 | N/A |
| pdftotext_pandoc [`pdftotext version 26.04.0 / pandoc 3.10`] | `book_ja_matcha_scan` | 20 | **24.00** | 0.000 | 0.0% | 0.0% | 0.0% | PASS | 0.0s | 0.00s | $0.0000 | $0.000 | N/A |
| pdf_craft [`deepseek-ai/DeepSeek-OCR`] | `book_ja_matcha_scan` | 20 | **0.00** | 0.000 | 0.0% | 0.0% | 0.0% | FAIL(exit -1) | 7m 00.0s | 21.00s | $0.0000 | $0.000 | N/A |
| unspine [`muse-ember-1.1`] | `book_ja_ruri` | 39 | **54.92** | 0.068 | 40.0% | 10.3% | 100.0% | PASS | 3m 16.3s | 5.03s | $0.0905 | $0.232 | 0.0% |
| marker (+pandoc wrap) [`indra-ocr-1.3.1`] | `book_ja_ruri` | 39 | **52.53** | 0.108 | 0.0% | 15.4% | 100.0% | PASS | 16.5s | 0.42s | $0.0000 | $0.000 | N/A |
| docling (+pandoc wrap) [`docling-layout-heron+docling-models-v2.3.0`] | `book_ja_ruri` | 39 | **51.24** | 0.146 | 0.0% | 28.2% | 100.0% | PASS | 22.5s | 0.58s | $0.0000 | $0.000 | N/A |
| mineru_standard (+pandoc wrap) [`MinerU2.5-Pro-2605-1.2B-GGUF`] | `book_ja_ruri` | 39 | **49.63** | 0.182 | 0.0% | 12.8% | 100.0% | PASS | 4m 05.3s | 6.29s | $0.0000 | $0.000 | N/A |
| mineru_flash (+pandoc wrap) [`mineru-4.4.6-flash`] | `book_ja_ruri` | 39 | **33.58** | 0.182 | 0.0% | 15.4% | 100.0% | PASS | 31.6s | 0.81s | $0.0000 | $0.000 | N/A |
| pdftotext_pandoc [`pdftotext version 26.04.0 / pandoc 3.10`] | `book_ja_ruri` | 39 | **23.33** | 0.000 | 0.0% | 100.0% | 100.0% | PASS | 0.2s | 0.00s | $0.0000 | $0.000 | N/A |
| unspine [`muse-ember-1.1`] | `book_ko_phwr_pcr` | 20 | **65.65** | 0.082 | 50.0% | 0.0% | 100.0% | PASS | 1m 02.9s | 3.14s | $0.0405 | $0.203 | 20.0% |
| mineru_flash (+pandoc wrap) [`mineru-4.4.6-flash`] | `book_ko_phwr_pcr` | 20 | **64.23** | 0.089 | 50.0% | 0.0% | 100.0% | PASS | 3.2s | 0.16s | $0.0000 | $0.000 | N/A |
| marker (+pandoc wrap) [`indra-ocr-1.3.1`] | `book_ko_phwr_pcr` | 20 | **56.51** | 0.085 | 50.0% | 0.0% | 0.0% | PASS | 7.4s | 0.37s | $0.0000 | $0.000 | N/A |
| mineru_standard (+pandoc wrap) [`MinerU2.5-Pro-2605-1.2B-GGUF`] | `book_ko_phwr_pcr` | 20 | **53.21** | 0.077 | 0.0% | 0.0% | 100.0% | PASS | 13.7s | 0.69s | $0.0000 | $0.000 | N/A |
| docling (+pandoc wrap) [`docling-layout-heron+docling-models-v2.3.0`] | `book_ko_phwr_pcr` | 20 | **47.01** | 0.077 | 0.0% | 0.0% | 100.0% | FAIL(2e/0w) | 10.2s | 0.51s | $0.0000 | $0.000 | N/A |
| pdftotext_pandoc [`pdftotext version 26.04.0 / pandoc 3.10`] | `book_ko_phwr_pcr` | 20 | **20.28** | 0.000 | 0.0% | 100.0% | 0.0% | FAIL(1e/0w) | 0.2s | 0.01s | $0.0000 | $0.000 | N/A |
| pdf_craft [`deepseek-ai/DeepSeek-OCR`] | `book_ko_phwr_pcr` | 20 | **0.00** | 0.000 | 0.0% | 0.0% | 0.0% | FAIL(exit -1) | 7m 00.0s | 21.00s | $0.0000 | $0.000 | N/A |
| marker (+pandoc wrap) [`indra-ocr-1.3.1`] | `book_ko_phwr_travel_scan` | 20 | **57.43** | 0.054 | 100.0% | 0.0% | 0.0% | PASS | 9.3s | 0.47s | $0.0000 | $0.000 | N/A |
| unspine [`muse-ember-1.1`] | `book_ko_phwr_travel_scan` | 20 | **52.70** | 0.091 | 0.0% | 0.0% | 100.0% | PASS | 1m 38.4s | 4.92s | $0.0471 | $0.236 | 0.0% |
| mineru_standard (+pandoc wrap) [`MinerU2.5-Pro-2605-1.2B-GGUF`] | `book_ko_phwr_travel_scan` | 20 | **49.53** | 0.111 | 0.0% | 0.0% | 100.0% | PASS | 2m 06.0s | 6.30s | $0.0000 | $0.000 | N/A |
| docling (+pandoc wrap) [`docling-layout-heron+docling-models-v2.3.0`] | `book_ko_phwr_travel_scan` | 20 | **49.00** | 0.074 | 0.0% | 0.0% | 100.0% | PASS | 30.8s | 1.54s | $0.0000 | $0.000 | N/A |
| mineru_flash (+pandoc wrap) [`mineru-4.4.6-flash`] | `book_ko_phwr_travel_scan` | 20 | **39.46** | 0.069 | 0.0% | 0.0% | 100.0% | PASS | 22.7s | 1.14s | $0.0000 | $0.000 | N/A |
| pdftotext_pandoc [`pdftotext version 26.04.0 / pandoc 3.10`] | `book_ko_phwr_travel_scan` | 20 | **24.00** | 0.000 | 0.0% | 0.0% | 0.0% | PASS | 0.0s | 0.00s | $0.0000 | $0.000 | N/A |
| unspine [`muse-ember-1.1`] | `book_zh_hans_capproxies` | 60 | **63.11** | 0.099 | 40.0% | 8.3% | 100.0% | PASS | 2m 41.6s | 2.69s | $0.0946 | $0.158 | 31.7% |
| marker (+pandoc wrap) [`indra-ocr-1.3.1`] | `book_zh_hans_capproxies` | 60 | **43.35** | 0.145 | 0.0% | 3.3% | 100.0% | FAIL(3e/0w) | 12.0s | 0.20s | $0.0000 | $0.000 | N/A |
| mineru_standard (+pandoc wrap) [`MinerU2.5-Pro-2605-1.2B-GGUF`] | `book_zh_hans_capproxies` | 60 | **40.92** | 0.125 | 0.0% | 1.7% | 100.0% | FAIL(3e/0w) | 20.8s | 0.35s | $0.0000 | $0.000 | N/A |
| docling (+pandoc wrap) [`docling-layout-heron+docling-models-v2.3.0`] | `book_zh_hans_capproxies` | 60 | **40.67** | 0.097 | 0.0% | 1.7% | 100.0% | FAIL(3e/0w) | 23.8s | 0.40s | $0.0000 | $0.000 | N/A |
| mineru_flash (+pandoc wrap) [`mineru-4.4.6-flash`] | `book_zh_hans_capproxies` | 60 | **40.48** | 0.115 | 0.0% | 1.7% | 100.0% | FAIL(3e/0w) | 3.9s | 0.07s | $0.0000 | $0.000 | N/A |
| pdftotext_pandoc [`pdftotext version 26.04.0 / pandoc 3.10`] | `book_zh_hans_capproxies` | 60 | **31.07** | 0.000 | 0.0% | 3.3% | 100.0% | FAIL(4e/0w) | 0.4s | 0.01s | $0.0000 | $0.000 | N/A |
| unspine [`muse-ember-1.1`] | `book_zh_hant_wp002` | 32 | **68.23** | 0.495 | 20.0% | 3.1% | 100.0% | PASS | 1m 26.0s | 2.69s | $0.0561 | $0.175 | 21.9% |
| mineru_standard (+pandoc wrap) [`MinerU2.5-Pro-2605-1.2B-GGUF`] | `book_zh_hant_wp002` | 32 | **61.75** | 0.603 | 20.0% | 0.0% | 100.0% | FAIL(3e/0w) | 14.7s | 0.46s | $0.0000 | $0.000 | N/A |
| mineru_flash (+pandoc wrap) [`mineru-4.4.6-flash`] | `book_zh_hant_wp002` | 32 | **59.67** | 0.706 | 0.0% | 3.1% | 100.0% | FAIL(3e/0w) | 3.2s | 0.10s | $0.0000 | $0.000 | N/A |
| docling (+pandoc wrap) [`docling-layout-heron+docling-models-v2.3.0`] | `book_zh_hant_wp002` | 32 | **59.19** | 0.608 | 0.0% | 0.0% | 100.0% | FAIL(3e/0w) | 14.3s | 0.45s | $0.0000 | $0.000 | N/A |
| marker (+pandoc wrap) [`indra-ocr-1.3.1`] | `book_zh_hant_wp002` | 32 | **50.53** | 0.506 | 0.0% | 0.0% | 0.0% | FAIL(3e/0w) | 7.4s | 0.23s | $0.0000 | $0.000 | N/A |
| pdftotext_pandoc [`pdftotext version 26.04.0 / pandoc 3.10`] | `book_zh_hant_wp002` | 32 | **35.25** | 0.000 | 0.0% | 0.0% | 0.0% | FAIL(3e/0w) | 0.1s | 0.00s | $0.0000 | $0.000 | N/A |
| pdf_craft [`deepseek-ai/DeepSeek-OCR`] | `book_zh_hant_wp002` | 32 | **0.00** | 0.000 | 0.0% | 0.0% | 0.0% | FAIL(exit -1) | 7m 00.0s | 13.13s | $0.0000 | $0.000 | N/A |
