# Benchmark Report (Deterministic Evaluation)

> Failed, crashed, or timed-out documents stay in the denominator as `0.0` (no silent exclusions).  
> Markdown-only parsers are scored fairly in the **Core Extraction (M1–M5 / 90)** table and are never penalized for lacking native EPUB3 packaging.

## 1. End-to-End PDF → EPUB3 (M1–M6 / 100)

| Tool | Version | Model / Provider | Docs | M1 Text | CER | CritTok | M2 Order | M3 Struct | M4 Table | M5 Fig | M6 EPUB | Core/90 | **Comp/100** | API $ | Cold/Warm ms | Tokens | Assert |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| unspine | `unspine 0.1.0` | `muse-ember-1.1` / `custom-openai-compat` | 8/8 | 0.950 | 0.068 | 0.966 | 0.902 | 0.832 | 1.000 | 0.959 | 0.990 | 83.34 | **93.24** | $0.0000 | 17762/17762 | 0 | 5/8 |
| pdftotext_pandoc | `pdftotext version 26.04.0 | pandoc 3.10` | `pdftotext version 26.04.0 | pandoc 3.10` / `local` | 8/8 | 0.431 | 0.616 | 0.466 | 0.245 | 0.270 | 1.000 | 0.875 | 0.500 | 45.83 | **50.83** | $0.0000 | 87/87 | 0 | 8/8 |

## 2. Core Extraction Comparison (M1–M5 / 90, EPUB-agnostic)

| Tool | Version | Model / Provider | Docs | M1 Text | CER | CritTok | M2 Order | M3 Struct | M4 Table | M5 Fig | **Core/90** | API $ | Cold/Warm ms | Tokens |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| unspine | `unspine 0.1.0` | `muse-ember-1.1` / `custom-openai-compat` | 8/8 | 0.950 | 0.068 | 0.966 | 0.902 | 0.832 | 1.000 | 0.959 | **83.34** | $0.0000 | 17762/17762 | 0 |
| raw_vlm | `muse-ember-1.1` | `muse-ember-1.1` / `custom-openai-compat` | 8/8 | 0.928 | 0.089 | 0.936 | 0.929 | 0.802 | 1.000 | 0.875 | **81.64** | $0.0000 | 10811/10811 | 33228 |
| mineru_standard | `4.4.6` | `MinerU2.5-Pro-2605-1.2B-GGUF` / `local` | 8/8 | 0.939 | 0.073 | 0.950 | 0.881 | 0.773 | 1.000 | 0.953 | **81.48** | $0.0000 | 7543/7543 | 0 |
| marker | `2.2.1` | `indra-ocr-1.3.1` / `local` | 8/8 | 0.924 | 0.097 | 0.932 | 0.905 | 0.642 | 0.875 | 0.875 | **76.46** | $0.0000 | 2465/2465 | 0 |
| mineru_flash | `4.4.6` | `mineru-4.4.6-flash` / `local` | 8/8 | 0.816 | 0.237 | 0.876 | 0.753 | 0.671 | 1.000 | 0.703 | **70.89** | $0.0000 | 3224/3224 | 0 |
| docling | `2.159.1` | `docling-layout-heron+docling-models-v2.3.0` / `local` | 8/8 | 0.621 | 0.409 | 0.673 | 0.599 | 0.516 | 1.000 | 0.656 | **59.33** | $0.0000 | 5409/5409 | 0 |
| pymupdf4llm | `2.3` | `2.3` / `local` | 8/8 | 0.431 | 0.598 | 0.442 | 0.422 | 0.442 | 1.000 | 0.625 | **49.13** | $0.0000 | 420/420 | 0 |
| pdftotext_pandoc | `pdftotext version 26.04.0 | pandoc 3.10` | `pdftotext version 26.04.0 | pandoc 3.10` / `local` | 8/8 | 0.431 | 0.616 | 0.466 | 0.245 | 0.270 | 1.000 | 0.875 | **45.83** | $0.0000 | 87/87 | 0 |

## 3. Per-Language Core/90 Breakdown

| Tool | Lang | Docs | Mean Core/90 |
|---|---|---:|---:|
| docling [docling-layout-heron+docling-models-v2.3.0] | `en` | 2 | 68.17 |
| docling [docling-layout-heron+docling-models-v2.3.0] | `ja` | 2 | 57.93 |
| docling [docling-layout-heron+docling-models-v2.3.0] | `ko` | 2 | 47.89 |
| docling [docling-layout-heron+docling-models-v2.3.0] | `zh-Hans` | 1 | 83.02 |
| docling [docling-layout-heron+docling-models-v2.3.0] | `zh-Hant` | 1 | 43.59 |
| marker [indra-ocr-1.3.1] | `en` | 2 | 62.71 |
| marker [indra-ocr-1.3.1] | `ja` | 2 | 81.69 |
| marker [indra-ocr-1.3.1] | `ko` | 2 | 78.98 |
| marker [indra-ocr-1.3.1] | `zh-Hans` | 1 | 83.53 |
| marker [indra-ocr-1.3.1] | `zh-Hant` | 1 | 81.36 |
| mineru_flash [mineru-4.4.6-flash] | `en` | 2 | 71.52 |
| mineru_flash [mineru-4.4.6-flash] | `ja` | 2 | 81.31 |
| mineru_flash [mineru-4.4.6-flash] | `ko` | 2 | 45.65 |
| mineru_flash [mineru-4.4.6-flash] | `zh-Hans` | 1 | 86.75 |
| mineru_flash [mineru-4.4.6-flash] | `zh-Hant` | 1 | 83.37 |
| mineru_standard [MinerU2.5-Pro-2605-1.2B-GGUF] | `en` | 2 | 79.68 |
| mineru_standard [MinerU2.5-Pro-2605-1.2B-GGUF] | `ja` | 2 | 79.81 |
| mineru_standard [MinerU2.5-Pro-2605-1.2B-GGUF] | `ko` | 2 | 83.08 |
| mineru_standard [MinerU2.5-Pro-2605-1.2B-GGUF] | `zh-Hans` | 1 | 83.33 |
| mineru_standard [MinerU2.5-Pro-2605-1.2B-GGUF] | `zh-Hant` | 1 | 83.38 |
| pdftotext_pandoc [pdftotext version 26.04.0 | pandoc 3.10] | `en` | 2 | 37.61 |
| pdftotext_pandoc [pdftotext version 26.04.0 | pandoc 3.10] | `ja` | 2 | 45.65 |
| pdftotext_pandoc [pdftotext version 26.04.0 | pandoc 3.10] | `ko` | 2 | 46.27 |
| pdftotext_pandoc [pdftotext version 26.04.0 | pandoc 3.10] | `zh-Hans` | 1 | 73.06 |
| pdftotext_pandoc [pdftotext version 26.04.0 | pandoc 3.10] | `zh-Hant` | 1 | 34.53 |
| pymupdf4llm [2.3] | `en` | 2 | 42.56 |
| pymupdf4llm [2.3] | `ja` | 2 | 51.69 |
| pymupdf4llm [2.3] | `ko` | 2 | 43.12 |
| pymupdf4llm [2.3] | `zh-Hans` | 1 | 86.03 |
| pymupdf4llm [2.3] | `zh-Hant` | 1 | 32.30 |
| raw_vlm [muse-ember-1.1] | `en` | 2 | 72.00 |
| raw_vlm [muse-ember-1.1] | `ja` | 2 | 86.83 |
| raw_vlm [muse-ember-1.1] | `ko` | 2 | 83.82 |
| raw_vlm [muse-ember-1.1] | `zh-Hans` | 1 | 86.57 |
| raw_vlm [muse-ember-1.1] | `zh-Hant` | 1 | 81.23 |
| unspine [muse-ember-1.1] | `en` | 2 | 79.46 |
| unspine [muse-ember-1.1] | `ja` | 2 | 84.80 |
| unspine [muse-ember-1.1] | `ko` | 2 | 83.67 |
| unspine [muse-ember-1.1] | `zh-Hans` | 1 | 86.66 |
| unspine [muse-ember-1.1] | `zh-Hant` | 1 | 84.20 |

## 4. Failures, Assertion Misses & Losses

- **ASSERTION** `unspine` on `real_en_omnidocbench_digital` (`test-real`): failed `noteref_bijection` (Core/90=82.47)
- **ASSERTION** `unspine` on `real_ja_ruri_digital` (`test-real`): failed `noteref_bijection` (Core/90=83.46)
- **ASSERTION** `unspine` on `real_ko_phwr_digital` (`test-real`): failed `noteref_bijection` (Core/90=77.36)
- **LOSS** leader `unspine` (76.45) trailed `mineru_standard` (76.60) on `real_en_olmocr_scan` (Δ=-0.15)
- **LOSS** leader `unspine` (82.47) trailed `mineru_standard` (82.76) on `real_en_omnidocbench_digital` (Δ=-0.29)
- **LOSS** leader `unspine` (86.66) trailed `mineru_flash` (86.75) on `real_zh_hans_book_digital` (Δ=-0.10)
- **LOSS** leader `unspine` (86.14) trailed `raw_vlm` (89.97) on `real_ja_nlp2024_scan` (Δ=-3.83)
- **LOSS** leader `unspine` (83.46) trailed `raw_vlm` (83.69) on `real_ja_ruri_digital` (Δ=-0.23)
- **LOSS** leader `unspine` (77.36) trailed `raw_vlm` (77.67) on `real_ko_phwr_digital` (Δ=-0.31)
