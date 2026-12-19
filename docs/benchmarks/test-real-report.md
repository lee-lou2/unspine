# Benchmark Report (Deterministic Evaluation)

> Failed, crashed, or timed-out documents stay in the denominator as `0.0` (no silent exclusions).  
> Markdown-only parsers are scored fairly in the **Core Extraction (M1–M5 / 90)** table and are never penalized for lacking native EPUB3 packaging.

## 1. End-to-End PDF → EPUB3 (M1–M6 / 100)

> Clearly distinguishes **Native EPUB3** converters from Markdown converters packaged via **`(+pandoc wrap)`**.

| Tool | Packaging | Version | Model / Provider | Docs | M1 Text | CER | CritTok | M2 Order | M3 Struct | M4 Table | M5 Fig | M6 EPUB | Core/90 | **Comp/100** | API $ | Cold/Warm ms | Tokens | Assert |
|---|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| pdf_craft | `Native EPUB3` | `2.7.1` | `deepseek-ai/DeepSeek-OCR` / `google-colab-nvidia-l4` | 16/16 | 0.867 | 0.173 | 0.847 | 0.772 | 0.689 | 1.000 | 0.903 | 0.986 | 75.41 | **85.28** | $0.0000 | 50422/50422 | 0 | 15/16 |
| unspine | `Native EPUB3` | `unspine 0.1.0` | `muse-ember-1.1` / `openai-compat` | 16/16 | 0.841 | 0.251 | 0.865 | 0.817 | 0.649 | 1.000 | 0.898 | 0.990 | 74.72 | **84.62** | $0.0302 | 13626/13626 | 0 | 14/16 |
| mineru_standard (+pandoc wrap) | `(+pandoc wrap)` | `4.4.6 + pandoc 3.10` | `MinerU2.5-Pro-2605-1.2B-GGUF` / `local` | 16/16 | 0.800 | 0.293 | 0.784 | 0.879 | 0.650 | 1.000 | 0.914 | 0.500 | 74.89 | **79.89** | $0.0000 | 8860/8860 | 0 | 16/16 |
| raw_vlm (+pandoc wrap) | `(+pandoc wrap)` | `muse-ember-1.1 + pandoc 3.10` | `muse-ember-1.1` / `openai-compat` | 16/16 | 0.797 | 0.305 | 0.792 | 0.897 | 0.689 | 0.875 | 0.750 | 0.500 | 72.10 | **77.10** | $0.0000 | 11124/11124 | 69222 | 16/16 |
| marker (+pandoc wrap) | `(+pandoc wrap)` | `2.2.1 + pandoc 3.10` | `indra-ocr-1.3.1` / `local` | 16/16 | 0.770 | 0.490 | 0.770 | 0.825 | 0.527 | 0.812 | 0.750 | 0.500 | 66.27 | **71.27** | $0.0000 | 2566/2566 | 0 | 16/16 |
| mineru_flash (+pandoc wrap) | `(+pandoc wrap)` | `4.4.6 + pandoc 3.10` | `mineru-4.4.6-flash` / `local` | 16/16 | 0.701 | 0.444 | 0.699 | 0.753 | 0.537 | 1.000 | 0.761 | 0.481 | 65.98 | **70.80** | $0.0000 | 3771/3771 | 0 | 16/16 |
| docling (+pandoc wrap) | `(+pandoc wrap)` | `2.159.1 + pandoc 3.10` | `docling-layout-heron+docling-models-v2.3.0` / `local` | 16/16 | 0.545 | 0.521 | 0.572 | 0.601 | 0.485 | 1.000 | 0.741 | 0.481 | 57.70 | **62.51** | $0.0000 | 6055/6055 | 0 | 16/16 |
| pdftotext_pandoc | `(+pandoc wrap)` | `pdftotext version 26.04.0 / pandoc 3.10` | `pdftotext version 26.04.0 / pandoc 3.10` / `local` | 16/16 | 0.393 | 0.817 | 0.438 | 0.195 | 0.221 | 1.000 | 0.750 | 0.500 | 41.50 | **46.50** | $0.0000 | 49/49 | 0 | 16/16 |
| pymupdf4llm (+pandoc wrap) | `(+pandoc wrap)` | `2.3 + pandoc 3.10` | `2.3` / `local` | 8/16 | 0.369 | 0.314 | 0.365 | 0.422 | 0.192 | 0.500 | 0.308 | 0.212 | 32.07 | **34.20** | $0.0000 | 472/472 | 0 | 8/16 |

## 2. Core Extraction Comparison (M1–M5 / 90, EPUB-agnostic)

| Tool | Version | Model / Provider | Docs | M1 Text | CER | CritTok | M2 Order | M3 Struct | M4 Table | M5 Fig | **Core/90** | API $ | Cold/Warm ms | Tokens |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| mineru_standard | `4.4.6` | `MinerU2.5-Pro-2605-1.2B-GGUF` / `local` | 16/16 | 0.813 | 0.263 | 0.786 | 0.858 | 0.702 | 1.000 | 0.913 | **75.80** | $0.0000 | 8811/8811 | 0 |
| pdf_craft | `2.7.1` | `deepseek-ai/DeepSeek-OCR` / `google-colab-nvidia-l4` | 16/16 | 0.867 | 0.173 | 0.847 | 0.772 | 0.689 | 1.000 | 0.903 | **75.41** | $0.0000 | 50422/50422 | 0 |
| unspine | `unspine 0.1.0` | `muse-ember-1.1` / `openai-compat` | 16/16 | 0.841 | 0.251 | 0.865 | 0.817 | 0.649 | 1.000 | 0.898 | **74.72** | $0.0302 | 13626/13626 | 0 |
| raw_vlm | `muse-ember-1.1` | `muse-ember-1.1` / `openai-compat` | 16/16 | 0.811 | 0.275 | 0.793 | 0.891 | 0.750 | 0.875 | 0.750 | **73.49** | $0.0000 | 11082/11082 | 69222 |
| marker | `2.2.1` | `indra-ocr-1.3.1` / `local` | 16/16 | 0.791 | 0.434 | 0.772 | 0.825 | 0.594 | 0.812 | 0.750 | **68.07** | $0.0000 | 2525/2525 | 0 |
| mineru_flash | `4.4.6` | `mineru-4.4.6-flash` / `local` | 16/16 | 0.706 | 0.484 | 0.685 | 0.753 | 0.586 | 1.000 | 0.751 | **66.88** | $0.0000 | 3720/3720 | 0 |
| docling | `2.159.1` | `docling-layout-heron+docling-models-v2.3.0` / `local` | 16/16 | 0.555 | 0.486 | 0.560 | 0.601 | 0.517 | 1.000 | 0.757 | **58.75** | $0.0000 | 6012/6012 | 0 |
| pymupdf4llm | `2.3` | `2.3` / `local` | 16/16 | 0.395 | 0.789 | 0.430 | 0.422 | 0.379 | 1.000 | 0.680 | **47.64** | $0.0000 | 450/450 | 0 |
| pdftotext_pandoc | `pdftotext version 26.04.0 / pandoc 3.10` | `pdftotext version 26.04.0 / pandoc 3.10` / `local` | 16/16 | 0.393 | 0.817 | 0.438 | 0.195 | 0.221 | 1.000 | 0.750 | **41.50** | $0.0000 | 49/49 | 0 |

## 3. Statistical Significance & Honest Verdict Table

> Paired bootstrap 95% CI (10000 deterministic seeded resamples) over matched `doc_id`s (Core/90). Tie band: `|Δ| < 0.5`. Whenever the 95% CI crosses 0, the verdict is **`Statistically Tied (동급)`**.

| Comparison | Paired Docs | Mean Δ (Core/90) | 95% Bootstrap CI | W-T-L | Verdict |
|---|---:|---:|---:|---:|---|
| `mineru_standard [MinerU2.5-Pro-2605-1.2B-GGUF]` vs `pdf_craft [deepseek-ai/DeepSeek-OCR]` | 16 | +0.39 | [-3.53, +3.87] | 8-4-4 | **Statistically Tied (동급)** |
| `mineru_standard [MinerU2.5-Pro-2605-1.2B-GGUF]` vs `unspine [muse-ember-1.1]` | 16 | +1.08 | [-4.15, +7.01] | 4-3-9 | **Statistically Tied (동급)** |
| `mineru_standard [MinerU2.5-Pro-2605-1.2B-GGUF]` vs `raw_vlm [muse-ember-1.1]` | 16 | +2.31 | [-1.97, +7.44] | 5-2-9 | **Statistically Tied (동급)** |
| `mineru_standard [MinerU2.5-Pro-2605-1.2B-GGUF]` vs `marker [indra-ocr-1.3.1]` | 16 | +7.73 | [+3.21, +12.68] | 12-2-2 | **Significantly Higher (95% CI > 0)** |
| `mineru_standard [MinerU2.5-Pro-2605-1.2B-GGUF]` vs `mineru_flash [mineru-4.4.6-flash]` | 16 | +8.92 | [+1.94, +17.14] | 7-5-4 | **Significantly Higher (95% CI > 0)** |
| `mineru_standard [MinerU2.5-Pro-2605-1.2B-GGUF]` vs `docling [docling-layout-heron+docling-models-v2.3.0]` | 16 | +17.05 | [+7.63, +27.44] | 11-2-3 | **Significantly Higher (95% CI > 0)** |
| `mineru_standard [MinerU2.5-Pro-2605-1.2B-GGUF]` vs `pymupdf4llm [2.3]` | 16 | +28.16 | [+17.63, +38.96] | 14-1-1 | **Significantly Higher (95% CI > 0)** |
| `mineru_standard [MinerU2.5-Pro-2605-1.2B-GGUF]` vs `pdftotext_pandoc [pdftotext version 26.04.0 / pandoc 3.10]` | 16 | +34.30 | [+27.12, +41.47] | 16-0-0 | **Significantly Higher (95% CI > 0)** |
| `unspine [muse-ember-1.1]` vs `pdf_craft [deepseek-ai/DeepSeek-OCR]` | 16 | -0.69 | [-7.06, +4.68] | 11-0-5 | **Statistically Tied (동급)** |
| `unspine [muse-ember-1.1]` vs `raw_vlm [muse-ember-1.1]` | 16 | +1.23 | [-5.47, +7.75] | 7-2-7 | **Statistically Tied (동급)** |
| `unspine [muse-ember-1.1]` vs `marker [indra-ocr-1.3.1]` | 16 | +6.65 | [+0.95, +12.55] | 13-0-3 | **Significantly Higher (95% CI > 0)** |
| `unspine [muse-ember-1.1]` vs `mineru_flash [mineru-4.4.6-flash]` | 16 | +7.84 | [+0.23, +16.57] | 10-3-3 | **Significantly Higher (95% CI > 0)** |
| `unspine [muse-ember-1.1]` vs `docling [docling-layout-heron+docling-models-v2.3.0]` | 16 | +15.98 | [+4.46, +27.94] | 13-0-3 | **Significantly Higher (95% CI > 0)** |
| `unspine [muse-ember-1.1]` vs `pymupdf4llm [2.3]` | 16 | +27.09 | [+13.94, +39.57] | 12-1-3 | **Significantly Higher (95% CI > 0)** |
| `unspine [muse-ember-1.1]` vs `pdftotext_pandoc [pdftotext version 26.04.0 / pandoc 3.10]` | 16 | +33.22 | [+23.45, +42.48] | 15-1-0 | **Significantly Higher (95% CI > 0)** |

## 4. Per-Language Core/90 Breakdown

| Tool | Lang | Docs | Mean Core/90 |
|---|---|---:|---:|
| docling [docling-layout-heron+docling-models-v2.3.0] | `en` | 4 | 66.28 |
| docling [docling-layout-heron+docling-models-v2.3.0] | `ja` | 4 | 57.18 |
| docling [docling-layout-heron+docling-models-v2.3.0] | `ko` | 4 | 49.06 |
| docling [docling-layout-heron+docling-models-v2.3.0] | `zh-Hans` | 2 | 61.62 |
| docling [docling-layout-heron+docling-models-v2.3.0] | `zh-Hant` | 2 | 63.32 |
| marker [indra-ocr-1.3.1] | `en` | 4 | 55.34 |
| marker [indra-ocr-1.3.1] | `ja` | 4 | 71.17 |
| marker [indra-ocr-1.3.1] | `ko` | 4 | 63.41 |
| marker [indra-ocr-1.3.1] | `zh-Hans` | 2 | 83.44 |
| marker [indra-ocr-1.3.1] | `zh-Hant` | 2 | 81.26 |
| mineru_flash [mineru-4.4.6-flash] | `en` | 4 | 66.42 |
| mineru_flash [mineru-4.4.6-flash] | `ja` | 4 | 73.54 |
| mineru_flash [mineru-4.4.6-flash] | `ko` | 4 | 44.37 |
| mineru_flash [mineru-4.4.6-flash] | `zh-Hans` | 2 | 85.69 |
| mineru_flash [mineru-4.4.6-flash] | `zh-Hant` | 2 | 80.68 |
| mineru_standard [MinerU2.5-Pro-2605-1.2B-GGUF] | `en` | 4 | 71.18 |
| mineru_standard [MinerU2.5-Pro-2605-1.2B-GGUF] | `ja` | 4 | 71.20 |
| mineru_standard [MinerU2.5-Pro-2605-1.2B-GGUF] | `ko` | 4 | 77.27 |
| mineru_standard [MinerU2.5-Pro-2605-1.2B-GGUF] | `zh-Hans` | 2 | 84.09 |
| mineru_standard [MinerU2.5-Pro-2605-1.2B-GGUF] | `zh-Hant` | 2 | 83.00 |
| pdf_craft [deepseek-ai/DeepSeek-OCR] | `en` | 4 | 71.21 |
| pdf_craft [deepseek-ai/DeepSeek-OCR] | `ja` | 4 | 80.22 |
| pdf_craft [deepseek-ai/DeepSeek-OCR] | `ko` | 4 | 70.95 |
| pdf_craft [deepseek-ai/DeepSeek-OCR] | `zh-Hans` | 2 | 81.78 |
| pdf_craft [deepseek-ai/DeepSeek-OCR] | `zh-Hant` | 2 | 76.77 |
| pdftotext_pandoc [pdftotext version 26.04.0 / pandoc 3.10] | `en` | 4 | 35.43 |
| pdftotext_pandoc [pdftotext version 26.04.0 / pandoc 3.10] | `ja` | 4 | 45.00 |
| pdftotext_pandoc [pdftotext version 26.04.0 / pandoc 3.10] | `ko` | 4 | 35.92 |
| pdftotext_pandoc [pdftotext version 26.04.0 / pandoc 3.10] | `zh-Hans` | 2 | 53.62 |
| pdftotext_pandoc [pdftotext version 26.04.0 / pandoc 3.10] | `zh-Hant` | 2 | 45.67 |
| pymupdf4llm [2.3] | `en` | 4 | 42.39 |
| pymupdf4llm [2.3] | `ja` | 4 | 51.37 |
| pymupdf4llm [2.3] | `ko` | 4 | 39.22 |
| pymupdf4llm [2.3] | `zh-Hans` | 2 | 59.16 |
| pymupdf4llm [2.3] | `zh-Hant` | 2 | 55.96 |
| raw_vlm [muse-ember-1.1] | `en` | 4 | 66.22 |
| raw_vlm [muse-ember-1.1] | `ja` | 4 | 76.04 |
| raw_vlm [muse-ember-1.1] | `ko` | 4 | 65.97 |
| raw_vlm [muse-ember-1.1] | `zh-Hans` | 2 | 86.16 |
| raw_vlm [muse-ember-1.1] | `zh-Hant` | 2 | 85.32 |
| unspine [muse-ember-1.1] | `en` | 4 | 59.58 |
| unspine [muse-ember-1.1] | `ja` | 4 | 82.05 |
| unspine [muse-ember-1.1] | `ko` | 4 | 74.08 |
| unspine [muse-ember-1.1] | `zh-Hans` | 2 | 85.60 |
| unspine [muse-ember-1.1] | `zh-Hant` | 2 | 80.75 |

## 5. Failures, Assertion Misses & Losses

- **ASSERTION** `unspine` on `real_ja_diachronic_scan` (`test-real`): failed `noteref_bijection` (Core/90=80.30)
- **ASSERTION** `unspine` on `real_ja_matcha_digital` (`test-real`): failed `noteref_bijection` (Core/90=73.96)
- **FAIL** `pymupdf4llm_epub_wrap` on `real_en_llm_survey_scan` (`test-real`): exit_code=0, score=none
- **FAIL** `pymupdf4llm_epub_wrap` on `real_en_olmocr_scan` (`test-real`): exit_code=0, score=none
- **FAIL** `pymupdf4llm_epub_wrap` on `real_ja_diachronic_scan` (`test-real`): exit_code=0, score=none
- **FAIL** `pymupdf4llm_epub_wrap` on `real_ja_nlp2024_scan` (`test-real`): exit_code=0, score=none
- **FAIL** `pymupdf4llm_epub_wrap` on `real_ko_hypertension_scan` (`test-real`): exit_code=0, score=none
- **FAIL** `pymupdf4llm_epub_wrap` on `real_ko_rrf_scan` (`test-real`): exit_code=0, score=none
- **FAIL** `pymupdf4llm_epub_wrap` on `real_zh_hans_optbound_scan` (`test-real`): exit_code=0, score=none
- **FAIL** `pymupdf4llm_epub_wrap` on `real_zh_hant_gov_scan` (`test-real`): exit_code=0, score=none
- **ASSERTION** `pdf_craft` on `real_ko_phwr_digital` (`test-real`): failed `zero_pua_fffd` (Core/90=76.53)
- **LOSS** leader `mineru_standard` (70.05) trailed `unspine` (73.59) on `real_en_llm_survey_scan` (Δ=-3.54)
- **LOSS** leader `mineru_standard` (62.03) trailed `unspine` (80.30) on `real_ja_diachronic_scan` (Δ=-18.27)
- **LOSS** leader `mineru_standard` (63.15) trailed `unspine` (73.96) on `real_ja_matcha_digital` (Δ=-10.80)
- **LOSS** leader `mineru_standard` (81.53) trailed `unspine` (89.98) on `real_ja_nlp2024_scan` (Δ=-8.46)
- **LOSS** leader `mineru_standard` (78.09) trailed `unspine` (83.97) on `real_ja_ruri_digital` (Δ=-5.88)
- **LOSS** leader `mineru_standard` (72.75) trailed `unspine` (74.00) on `real_ko_breakfast_digital` (Δ=-1.25)
- **LOSS** leader `mineru_standard` (70.18) trailed `unspine` (71.75) on `real_ko_hypertension_scan` (Δ=-1.56)
- **LOSS** leader `mineru_standard` (89.97) trailed `unspine` (89.98) on `real_ko_rrf_scan` (Δ=-0.02)
- **LOSS** leader `mineru_standard` (83.33) trailed `unspine` (85.61) on `real_zh_hans_book_digital` (Δ=-2.28)
- **LOSS** leader `mineru_standard` (84.84) trailed `unspine` (85.58) on `real_zh_hans_optbound_scan` (Δ=-0.74)
- **LOSS** leader `mineru_standard` (55.31) trailed `mineru_standard_epub_wrap` (55.91) on `real_en_geodiffusion_digital` (Δ=-0.60)
- **LOSS** leader `mineru_standard` (70.05) trailed `mineru_standard_epub_wrap` (70.08) on `real_en_llm_survey_scan` (Δ=-0.03)
- **LOSS** leader `mineru_standard` (62.03) trailed `mineru_standard_epub_wrap` (64.51) on `real_ja_diachronic_scan` (Δ=-2.48)
- **LOSS** leader `mineru_standard` (63.15) trailed `mineru_standard_epub_wrap` (64.82) on `real_ja_matcha_digital` (Δ=-1.66)
- **LOSS** leader `mineru_standard` (78.09) trailed `mineru_standard_epub_wrap` (78.95) on `real_ja_ruri_digital` (Δ=-0.86)
- **LOSS** leader `mineru_standard` (70.05) trailed `mineru_flash` (70.16) on `real_en_llm_survey_scan` (Δ=-0.11)
- **LOSS** leader `mineru_standard` (62.03) trailed `mineru_flash` (64.74) on `real_ja_diachronic_scan` (Δ=-2.72)
- **LOSS** leader `mineru_standard` (62.03) trailed `mineru_flash_epub_wrap` (63.73) on `real_ja_diachronic_scan` (Δ=-1.70)
- **LOSS** leader `mineru_standard` (63.15) trailed `mineru_flash` (66.81) on `real_ja_matcha_digital` (Δ=-3.65)
- **LOSS** leader `mineru_standard` (63.15) trailed `mineru_flash_epub_wrap` (64.96) on `real_ja_matcha_digital` (Δ=-1.81)
- **LOSS** leader `mineru_standard` (81.53) trailed `mineru_flash` (82.00) on `real_ja_nlp2024_scan` (Δ=-0.48)
- **LOSS** leader `mineru_standard` (78.09) trailed `mineru_flash` (80.61) on `real_ja_ruri_digital` (Δ=-2.52)
- **LOSS** leader `mineru_standard` (78.09) trailed `mineru_flash_epub_wrap` (78.96) on `real_ja_ruri_digital` (Δ=-0.87)
- **LOSS** leader `mineru_standard` (83.33) trailed `mineru_flash` (86.75) on `real_zh_hans_book_digital` (Δ=-3.42)
- **LOSS** leader `mineru_standard` (83.33) trailed `mineru_flash_epub_wrap` (85.17) on `real_zh_hans_book_digital` (Δ=-1.84)
- **LOSS** leader `mineru_standard` (63.15) trailed `marker` (66.38) on `real_ja_matcha_digital` (Δ=-3.22)
- **LOSS** leader `mineru_standard` (63.15) trailed `marker_epub_wrap` (64.49) on `real_ja_matcha_digital` (Δ=-1.33)
- **LOSS** leader `mineru_standard` (81.53) trailed `marker` (85.47) on `real_ja_nlp2024_scan` (Δ=-3.95)
- **LOSS** leader `mineru_standard` (83.33) trailed `marker` (83.53) on `real_zh_hans_book_digital` (Δ=-0.20)
- **LOSS** leader `mineru_standard` (55.31) trailed `docling` (59.49) on `real_en_geodiffusion_digital` (Δ=-4.18)
- **LOSS** leader `mineru_standard` (55.31) trailed `docling_epub_wrap` (56.93) on `real_en_geodiffusion_digital` (Δ=-1.63)
- **LOSS** leader `mineru_standard` (63.15) trailed `docling` (72.43) on `real_ja_matcha_digital` (Δ=-9.28)
- **LOSS** leader `mineru_standard` (63.15) trailed `docling_epub_wrap` (70.55) on `real_ja_matcha_digital` (Δ=-7.39)
- **LOSS** leader `mineru_standard` (78.09) trailed `docling` (80.48) on `real_ja_ruri_digital` (Δ=-2.39)
- **LOSS** leader `mineru_standard` (78.09) trailed `docling_epub_wrap` (80.29) on `real_ja_ruri_digital` (Δ=-2.20)
- **LOSS** leader `mineru_standard` (82.62) trailed `docling` (83.05) on `real_zh_hant_wp070_digital` (Δ=-0.43)
- **LOSS** leader `mineru_standard` (82.62) trailed `docling_epub_wrap` (82.86) on `real_zh_hant_wp070_digital` (Δ=-0.25)
- **LOSS** leader `mineru_standard` (63.15) trailed `pymupdf4llm` (63.20) on `real_ja_matcha_digital` (Δ=-0.05)
- **LOSS** leader `mineru_standard` (83.33) trailed `pymupdf4llm` (86.03) on `real_zh_hans_book_digital` (Δ=-2.69)
- **LOSS** leader `mineru_standard` (83.33) trailed `pymupdf4llm_epub_wrap` (84.66) on `real_zh_hans_book_digital` (Δ=-1.33)
- **LOSS** leader `mineru_standard` (70.05) trailed `raw_vlm` (74.33) on `real_en_llm_survey_scan` (Δ=-4.28)
- **LOSS** leader `mineru_standard` (70.05) trailed `raw_vlm_epub_wrap` (73.67) on `real_en_llm_survey_scan` (Δ=-3.62)
- **LOSS** leader `mineru_standard` (62.03) trailed `raw_vlm` (67.75) on `real_ja_diachronic_scan` (Δ=-5.72)
- **LOSS** leader `mineru_standard` (62.03) trailed `raw_vlm_epub_wrap` (66.31) on `real_ja_diachronic_scan` (Δ=-4.28)
- **LOSS** leader `mineru_standard` (63.15) trailed `raw_vlm` (72.04) on `real_ja_matcha_digital` (Δ=-8.88)
- **LOSS** leader `mineru_standard` (63.15) trailed `raw_vlm_epub_wrap` (69.47) on `real_ja_matcha_digital` (Δ=-6.31)
- **LOSS** leader `mineru_standard` (81.53) trailed `raw_vlm` (86.11) on `real_ja_nlp2024_scan` (Δ=-4.59)
- **LOSS** leader `mineru_standard` (81.53) trailed `raw_vlm_epub_wrap` (83.60) on `real_ja_nlp2024_scan` (Δ=-2.07)
- **LOSS** leader `mineru_standard` (78.09) trailed `raw_vlm` (78.26) on `real_ja_ruri_digital` (Δ=-0.17)
- **LOSS** leader `mineru_standard` (78.09) trailed `raw_vlm_epub_wrap` (79.03) on `real_ja_ruri_digital` (Δ=-0.94)
- **LOSS** leader `mineru_standard` (76.19) trailed `raw_vlm` (77.66) on `real_ko_phwr_digital` (Δ=-1.47)
- **LOSS** leader `mineru_standard` (76.19) trailed `raw_vlm_epub_wrap` (77.12) on `real_ko_phwr_digital` (Δ=-0.93)
- **LOSS** leader `mineru_standard` (89.97) trailed `raw_vlm` (90.00) on `real_ko_rrf_scan` (Δ=-0.03)
- **LOSS** leader `mineru_standard` (83.33) trailed `raw_vlm` (86.03) on `real_zh_hans_book_digital` (Δ=-2.69)
- **LOSS** leader `mineru_standard` (83.33) trailed `raw_vlm_epub_wrap` (84.66) on `real_zh_hans_book_digital` (Δ=-1.33)
- **LOSS** leader `mineru_standard` (84.84) trailed `raw_vlm` (86.29) on `real_zh_hans_optbound_scan` (Δ=-1.45)
- **LOSS** leader `mineru_standard` (83.38) trailed `raw_vlm` (85.68) on `real_zh_hant_gov_scan` (Δ=-2.30)
- **LOSS** leader `mineru_standard` (83.38) trailed `raw_vlm_epub_wrap` (83.88) on `real_zh_hant_gov_scan` (Δ=-0.50)
- **LOSS** leader `mineru_standard` (82.62) trailed `raw_vlm` (84.96) on `real_zh_hant_wp070_digital` (Δ=-2.35)
- **LOSS** leader `mineru_standard` (82.62) trailed `raw_vlm_epub_wrap` (84.14) on `real_zh_hant_wp070_digital` (Δ=-1.52)
- **LOSS** leader `mineru_standard` (55.31) trailed `pdf_craft` (62.00) on `real_en_geodiffusion_digital` (Δ=-6.69)
- **LOSS** leader `mineru_standard` (82.76) trailed `pdf_craft` (83.21) on `real_en_omnidocbench_digital` (Δ=-0.45)
- **LOSS** leader `mineru_standard` (62.03) trailed `pdf_craft` (80.98) on `real_ja_diachronic_scan` (Δ=-18.96)
- **LOSS** leader `mineru_standard` (63.15) trailed `pdf_craft` (76.17) on `real_ja_matcha_digital` (Δ=-13.02)
- **LOSS** leader `mineru_standard` (81.53) trailed `pdf_craft` (85.17) on `real_ja_nlp2024_scan` (Δ=-3.65)
- **LOSS** leader `mineru_standard` (78.09) trailed `pdf_craft` (78.56) on `real_ja_ruri_digital` (Δ=-0.47)
- **LOSS** leader `mineru_standard` (76.19) trailed `pdf_craft` (76.53) on `real_ko_phwr_digital` (Δ=-0.34)
- **LOSS** leader `mineru_standard` (83.33) trailed `pdf_craft` (83.51) on `real_zh_hans_book_digital` (Δ=-0.17)
