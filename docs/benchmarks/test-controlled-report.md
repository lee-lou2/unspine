# Benchmark Report (Deterministic Evaluation)

> Failed, crashed, or timed-out documents stay in the denominator as `0.0` (no silent exclusions).  
> Markdown-only parsers are scored fairly in the **Core Extraction (M1–M5 / 90)** table and are never penalized for lacking native EPUB3 packaging.

## 1. End-to-End PDF → EPUB3 (M1–M6 / 100)

| Tool | Version | Model / Provider | Docs | M1 Text | CER | CritTok | M2 Order | M3 Struct | M4 Table | M5 Fig | M6 EPUB | Core/90 | **Comp/100** | API $ | Cold/Warm ms | Tokens | Assert |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| unspine | `unspine 0.1.0` | `muse-ember-1.1` / `custom-openai-compat` | 8/8 | 0.836 | 0.212 | 0.926 | 0.875 | 0.894 | 1.000 | 0.963 | 1.000 | 80.80 | **90.80** | $0.0000 | 16472/16472 | 0 | 8/8 |
| pdf_craft | `2.7.1` | `deepseek-ai/DeepSeek-OCR` / `google-colab-nvidia-l4` | 8/8 | 0.762 | 0.248 | 0.755 | 0.739 | 0.683 | 0.993 | 0.864 | 0.992 | 71.21 | **81.13** | $0.0000 | 23572/23572 | 0 | 8/8 |
| pdftotext_pandoc | `pdftotext version 26.04.0 | pandoc 3.10` | `pdftotext version 26.04.0 | pandoc 3.10` / `local` | 8/8 | 0.396 | 0.845 | 0.618 | 0.181 | 0.209 | 0.875 | 0.625 | 0.500 | 37.87 | **42.87** | $0.0000 | 46/46 | 0 | 7/8 |

## 2. Core Extraction Comparison (M1–M5 / 90, EPUB-agnostic)

| Tool | Version | Model / Provider | Docs | M1 Text | CER | CritTok | M2 Order | M3 Struct | M4 Table | M5 Fig | **Core/90** | API $ | Cold/Warm ms | Tokens |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| unspine | `unspine 0.1.0` | `muse-ember-1.1` / `custom-openai-compat` | 8/8 | 0.836 | 0.212 | 0.926 | 0.875 | 0.894 | 1.000 | 0.963 | **80.80** | $0.0000 | 16472/16472 | 0 |
| raw_vlm | `muse-ember-1.1` | `muse-ember-1.1` / `custom-openai-compat` | 8/8 | 0.854 | 0.190 | 0.861 | 0.881 | 0.892 | 1.000 | 0.625 | **77.30** | $0.0000 | 8173/8173 | 32106 |
| mineru_standard | `4.4.6` | `MinerU2.5-Pro-2605-1.2B-GGUF` / `local` | 8/8 | 0.848 | 0.189 | 0.905 | 0.833 | 0.714 | 1.000 | 0.949 | **76.96** | $0.0000 | 5460/5460 | 0 |
| pdf_craft | `2.7.1` | `deepseek-ai/DeepSeek-OCR` / `google-colab-nvidia-l4` | 8/8 | 0.762 | 0.248 | 0.755 | 0.739 | 0.683 | 0.993 | 0.864 | **71.21** | $0.0000 | 23572/23572 | 0 |
| marker | `2.2.1` | `indra-ocr-1.3.1` / `local` | 8/8 | 0.822 | 0.223 | 0.876 | 0.853 | 0.725 | 0.708 | 0.625 | **68.83** | $0.0000 | 2274/2274 | 0 |
| mineru_flash | `4.4.6` | `mineru-4.4.6-flash` / `local` | 8/8 | 0.712 | 0.390 | 0.846 | 0.702 | 0.505 | 0.875 | 0.922 | **64.97** | $0.0000 | 2754/2754 | 0 |
| docling | `2.159.1` | `docling-layout-heron+docling-models-v2.3.0` / `local` | 7/8 | 0.571 | 0.395 | 0.742 | 0.605 | 0.645 | 0.824 | 0.758 | **59.12** | $0.0000 | 5195/5195 | 0 |
| pymupdf4llm | `2.3` | `2.3` / `local` | 8/8 | 0.414 | 0.687 | 0.534 | 0.500 | 0.450 | 0.750 | 0.810 | **48.91** | $0.0000 | 409/409 | 0 |
| pdftotext_pandoc | `pdftotext version 26.04.0 | pandoc 3.10` | `pdftotext version 26.04.0 | pandoc 3.10` / `local` | 8/8 | 0.396 | 0.845 | 0.618 | 0.181 | 0.209 | 0.875 | 0.625 | **37.87** | $0.0000 | 46/46 | 0 |

## 3. Per-Language Core/90 Breakdown

| Tool | Lang | Docs | Mean Core/90 |
|---|---|---:|---:|
| docling [docling-layout-heron+docling-models-v2.3.0] | `en` | 2 | 77.40 |
| docling [docling-layout-heron+docling-models-v2.3.0] | `ja` | 1 | 53.62 |
| docling [docling-layout-heron+docling-models-v2.3.0] | `ko` | 2 | 49.97 |
| docling [docling-layout-heron+docling-models-v2.3.0] | `unknown` | 1 | 0.00 |
| docling [docling-layout-heron+docling-models-v2.3.0] | `zh-Hans` | 1 | 82.88 |
| docling [docling-layout-heron+docling-models-v2.3.0] | `zh-Hant` | 1 | 81.74 |
| marker [indra-ocr-1.3.1] | `en` | 2 | 72.10 |
| marker [indra-ocr-1.3.1] | `ja` | 2 | 55.94 |
| marker [indra-ocr-1.3.1] | `ko` | 2 | 61.56 |
| marker [indra-ocr-1.3.1] | `zh-Hans` | 1 | 89.70 |
| marker [indra-ocr-1.3.1] | `zh-Hant` | 1 | 81.74 |
| mineru_flash [mineru-4.4.6-flash] | `en` | 2 | 79.82 |
| mineru_flash [mineru-4.4.6-flash] | `ja` | 2 | 54.39 |
| mineru_flash [mineru-4.4.6-flash] | `ko` | 2 | 47.43 |
| mineru_flash [mineru-4.4.6-flash] | `zh-Hans` | 1 | 82.78 |
| mineru_flash [mineru-4.4.6-flash] | `zh-Hant` | 1 | 73.68 |
| mineru_standard [MinerU2.5-Pro-2605-1.2B-GGUF] | `en` | 2 | 85.96 |
| mineru_standard [MinerU2.5-Pro-2605-1.2B-GGUF] | `ja` | 2 | 61.16 |
| mineru_standard [MinerU2.5-Pro-2605-1.2B-GGUF] | `ko` | 2 | 78.47 |
| mineru_standard [MinerU2.5-Pro-2605-1.2B-GGUF] | `zh-Hans` | 1 | 82.78 |
| mineru_standard [MinerU2.5-Pro-2605-1.2B-GGUF] | `zh-Hant` | 1 | 81.74 |
| pdf_craft [deepseek-ai/DeepSeek-OCR] | `en` | 2 | 85.78 |
| pdf_craft [deepseek-ai/DeepSeek-OCR] | `ja` | 2 | 45.99 |
| pdf_craft [deepseek-ai/DeepSeek-OCR] | `ko` | 2 | 68.90 |
| pdf_craft [deepseek-ai/DeepSeek-OCR] | `zh-Hans` | 1 | 90.00 |
| pdf_craft [deepseek-ai/DeepSeek-OCR] | `zh-Hant` | 1 | 78.30 |
| pdftotext_pandoc [pdftotext version 26.04.0 | pandoc 3.10] | `en` | 2 | 32.25 |
| pdftotext_pandoc [pdftotext version 26.04.0 | pandoc 3.10] | `ja` | 2 | 38.26 |
| pdftotext_pandoc [pdftotext version 26.04.0 | pandoc 3.10] | `ko` | 2 | 19.93 |
| pdftotext_pandoc [pdftotext version 26.04.0 | pandoc 3.10] | `zh-Hans` | 1 | 74.36 |
| pdftotext_pandoc [pdftotext version 26.04.0 | pandoc 3.10] | `zh-Hant` | 1 | 47.73 |
| pymupdf4llm [2.3] | `en` | 2 | 54.15 |
| pymupdf4llm [2.3] | `ja` | 2 | 26.47 |
| pymupdf4llm [2.3] | `ko` | 2 | 36.17 |
| pymupdf4llm [2.3] | `zh-Hans` | 1 | 82.88 |
| pymupdf4llm [2.3] | `zh-Hant` | 1 | 74.77 |
| raw_vlm [muse-ember-1.1] | `en` | 2 | 76.08 |
| raw_vlm [muse-ember-1.1] | `ja` | 2 | 78.96 |
| raw_vlm [muse-ember-1.1] | `ko` | 2 | 66.25 |
| raw_vlm [muse-ember-1.1] | `zh-Hans` | 1 | 90.00 |
| raw_vlm [muse-ember-1.1] | `zh-Hant` | 1 | 85.87 |
| unspine [muse-ember-1.1] | `en` | 2 | 87.37 |
| unspine [muse-ember-1.1] | `ja` | 2 | 85.00 |
| unspine [muse-ember-1.1] | `ko` | 2 | 86.02 |
| unspine [muse-ember-1.1] | `zh-Hans` | 1 | 40.70 |
| unspine [muse-ember-1.1] | `zh-Hant` | 1 | 88.92 |

## 4. Failures, Assertion Misses & Losses

- **ASSERTION** `pdftotext_pandoc` on `adv_zh_kangxi` (`test`): failed `zero_kangxi` (Core/90=74.36)
- **ASSERTION** `pymupdf4llm` on `adv_zh_kangxi` (`test`): failed `zero_kangxi` (Core/90=82.88)
- **ASSERTION** `pymupdf4llm` on `ja_tategaki_novel_test` (`test`): failed `zero_kangxi` (Core/90=12.25)
- **ASSERTION** `pymupdf4llm` on `zh_hant_book_test` (`test`): failed `zero_kangxi` (Core/90=74.77)
- **FAIL** `docling` on `adv_ja_twoup_rtl_scan` (`test`): exit_code=1, score=none
- **ASSERTION** `docling` on `adv_zh_kangxi` (`test`): failed `zero_kangxi` (Core/90=82.88)
- **ASSERTION** `mineru_flash` on `adv_zh_kangxi` (`test`): failed `zero_kangxi` (Core/90=82.78)
- **ASSERTION** `mineru_standard` on `adv_zh_kangxi` (`test`): failed `zero_kangxi` (Core/90=82.78)
- **LOSS** leader `unspine` (40.70) trailed `pdftotext_pandoc` (74.36) on `adv_zh_kangxi` (Δ=-33.66)
- **LOSS** leader `unspine` (40.70) trailed `pymupdf4llm` (82.88) on `adv_zh_kangxi` (Δ=-42.18)
- **LOSS** leader `unspine` (40.70) trailed `docling` (82.88) on `adv_zh_kangxi` (Δ=-42.18)
- **LOSS** leader `unspine` (84.73) trailed `docling` (84.83) on `en_magazine_mixed_test` (Δ=-0.10)
- **LOSS** leader `unspine` (40.70) trailed `marker` (89.70) on `adv_zh_kangxi` (Δ=-49.00)
- **LOSS** leader `unspine` (80.00) trailed `marker` (85.17) on `ja_tategaki_novel_test` (Δ=-5.17)
- **LOSS** leader `unspine` (40.70) trailed `mineru_flash` (82.78) on `adv_zh_kangxi` (Δ=-42.08)
- **LOSS** leader `unspine` (40.70) trailed `raw_vlm` (90.00) on `adv_zh_kangxi` (Δ=-49.30)
- **LOSS** leader `unspine` (40.70) trailed `mineru_standard` (82.78) on `adv_zh_kangxi` (Δ=-42.08)
- **LOSS** leader `unspine` (84.73) trailed `mineru_standard` (84.86) on `en_magazine_mixed_test` (Δ=-0.12)
- **LOSS** leader `unspine` (40.70) trailed `pdf_craft` (90.00) on `adv_zh_kangxi` (Δ=-49.30)
