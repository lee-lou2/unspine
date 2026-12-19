# W10: Multi-Family Judge Calibration & Position-Swapped Blind A/B Report

## 1. Executive Summary & Bias Disclosures

- **Calibration Corpus**: `N = 112` scored ground-truth items from `bench/results/` (`test`=32, `test-real`=48, `test-book`=32) spanning KO/EN/JA/ZH (`zh-Hans` & `zh-Hant`), digital/scan/adversarial pages, and 9 converters (`unspine`, `pdf_craft 2.7.1`, `mineru_standard`, `mineru_flash`, `marker`, `docling`, `raw_vlm`, `pymupdf4llm`, `pdftotext_pandoc`).
- **Judge Panel (2 Distinct Model Families)**:
  - **Family 1 (Meta API Judge)**: `muse-wonder-full-1.0` (distinct model from `unspine` transcription model `muse-ember-1.1` and verifier `d1.3-ultra`), executed sequentially (`concurrency=1`, `>= 7.6s` interval / `<= 7.9 RPM`, 429 exponential backoff `30s->60s->120s`). Prefix resolved dynamically from `UNSPINE_VISION_MODEL`.
  - **Family 2 (Cross-Family Direct Visual Judge)**: Gemini Helium (multimodal direct inspection of rendered PDF page JPEGs + anonymized EPUB/MD packets), `N = 32` calibration items + `20` blind position-swapped A/B pairs.
- **Critical Bias Disclosures**:
  1. **Same-Family Bias (Family 1)**: `muse-wonder-full-1.0` shares the Meta Muse model family with `unspine`'s transcription VLM (`muse-ember-1.1`) and the `raw_vlm` baseline. Even with blind anonymization and a separate judge model, stylistic/OCR-error correlations within the Meta family cannot be ruled out — which is why Family 2 (Gemini Helium) cross-verification is mandatory.
  2. **Family 2 Single-Session Memory Caveat**: Gemini Helium evaluated anonymized Order-1 and Order-2 packets in separate sequential batches without reading `ab_blind_key.json` until after recording scores; however, within a single conversation context, cross-turn memory of identical PDF page images cannot be mathematically zeroed out. Family 1 stateless API calls serve as the strict memoryless position-swap control.
  3. **Known `pdf_craft 2.7.1` Coverage Gap**: `pdf_craft` completed 16/16 `test-real` and 8/8 `test` docs, but 0/8 full books in `v2-test-book-pdfcraft` (4 timeouts) and `v2-test-book-pdfcraft-full` (8 `PDFError: Failed to extract PDF metadata`). Therefore the matched `unspine vs pdf_craft 2.7.1` blind A/B covers 8 stratified `test-real` pages (KO/EN/JA/ZH, digital+scan) rather than full-book pages.
  4. **Python Deterministic Mirror Note**: Per-item deterministic GT metrics were computed by a faithful Python mirror of `crates/unspine-eval/src/metrics.rs` and `book.rs` (note: `teds_proxy` uses row/col structural similarity + cell-multiset F1 rather than full Zhang-Shasha tree-edit distance, and `epubcheck` uses recorded `runs.jsonl` values).
  5. **Calibration Gate Summary**: **PASS (4/6)**: `reading_experience, reading_order, tables_figures, text_completeness` | **REJECT (2/6)**: `structure_headings, toc_navigation`.

- Languages (`N=112`): {'en': 27, 'ja': 26, 'ko': 33, 'zh-Hans': 3, 'zh_hans': 10, 'zh_hant': 13}
- Tools (`N=112`): {'docling': 12, 'marker': 12, 'mineru_flash': 12, 'mineru_standard': 16, 'pdf_craft': 8, 'pdftotext_pandoc': 16, 'pymupdf4llm': 11, 'raw_vlm': 6, 'unspine': 19}
- Mean API latency: calibration `16.68s` (p95 `26.42s`), A/B `15.48s`

## 2. Calibration Gate: Family 1 (`muse-wonder-full-1.0`) vs Deterministic GT

> Gate rule: **PASS** iff `Spearman rho >= 0.50` **AND** `quadratic weighted kappa (fixed equal-width 1-5 bins on [0,1]) >= 0.40`. Rank-matched quantile kappa is shown purely as a diagnostic to distinguish scale shift from ranking failure.

| Rubric Axis | Primary Deterministic GT | N | Spearman ρ | p-value | Weighted κ (fixed) | Weighted κ (quintile diag.) | GT mean±sd | Judge mean±sd | Gate |
|---|---|---:|---:|---:|---:|---:|---:|---:|---|
| `text_completeness` | nes_sym (single+book target page) | 112 | 0.620 | <0.0001 | 0.700 | 0.652 | 0.66±0.34 | 3.28±1.44 | **PASS** |
| `reading_order` | reading_order_tau (single/2p Kendall*rec) | 80 | 0.750 | <0.0001 | 0.865 | 0.666 | 0.61±0.42 | 3.54±1.63 | **PASS** |
| `structure_headings` | m3_structure (heading+para+HF+rich) | 112 | 0.441 | <0.0001 | 0.411 | 0.444 | 0.60±0.25 | 2.89±1.30 | **REJECT** |
| `tables_figures` | media_combined (table OR figure GT) | 61 | 0.648 | <0.0001 | 0.578 | 0.516 | 0.58±0.44 | 2.85±1.47 | **PASS** |
| `toc_navigation` | toc_chapter_f1 (book split) | 32 | 0.510 | 0.0028 | 0.226 | 0.367 | 0.25±0.22 | 2.44±1.14 | **REJECT** |
| `reading_experience` | composite_100 / 100 (all) | 112 | 0.744 | <0.0001 | 0.524 | 0.695 | 0.67±0.22 | 2.87±1.31 | **PASS** |

### 2.1 Detailed Axis Diagnostics (Subsets & Secondary GT Metrics)

| Rubric Axis | GT Metric / Subset | N | Spearman ρ | p-value | Weighted κ (fixed) | Weighted κ (quintile) | Gate |
|---|---|---:|---:|---:|---:|---:|---|
| `text_completeness` | nes_sym (single+book target page) | 112 | 0.620 | <0.0001 | 0.700 | 0.652 | PASS |
| `text_completeness` | m1_text (single/2p only) | 80 | 0.697 | <0.0001 | 0.759 | 0.697 | PASS |
| `reading_order` | reading_order_tau (single/2p Kendall*rec) | 80 | 0.750 | <0.0001 | 0.865 | 0.666 | PASS |
| `reading_order` | m2_reading_order (single+book stitch) | 112 | 0.613 | <0.0001 | 0.718 | 0.594 | PASS |
| `structure_headings` | m3_structure (heading+para+HF+rich) | 112 | 0.441 | <0.0001 | 0.411 | 0.444 | REJECT |
| `structure_headings` | hf_score (1 - hf_leak_rate) | 112 | 0.218 | 0.0211 | 0.148 | 0.119 | REJECT |
| `tables_figures` | media_combined (all items) | 112 | 0.782 | <0.0001 | 0.723 | 0.746 | PASS |
| `tables_figures` | m4_tables (GT table subset) | 41 | 0.584 | <0.0001 | 0.448 | 0.482 | PASS |
| `tables_figures` | figure_recall (GT figure subset) | 44 | 0.623 | <0.0001 | 0.555 | 0.470 | PASS |
| `tables_figures` | media_combined (table OR figure GT) | 61 | 0.648 | <0.0001 | 0.578 | 0.516 | PASS |
| `toc_navigation` | toc_chapter_f1 (book split) | 32 | 0.510 | 0.0028 | 0.226 | 0.367 | REJECT |
| `reading_experience` | composite_100 / 100 (all) | 112 | 0.744 | <0.0001 | 0.524 | 0.695 | PASS |

### 2.2 Family 2 (Gemini Helium Direct Visual Judge, `N = 32`) vs Deterministic GT

| Rubric Axis | Primary Deterministic GT | N | Spearman ρ | p-value | Weighted κ (fixed) | Weighted κ (quintile) | Gate |
|---|---|---:|---:|---:|---:|---:|---|
| `text_completeness` | nes_sym (single+book target page) | 32 | 0.565 | 0.0007 | 0.668 | 0.468 | PASS |
| `reading_order` | reading_order_tau (single/2p Kendall*rec) | 26 | 0.760 | <0.0001 | 0.885 | 0.706 | PASS |
| `structure_headings` | m3_structure (heading+para+HF+rich) | 32 | 0.453 | 0.0093 | 0.438 | 0.481 | REJECT |
| `tables_figures` | media_combined (table OR figure GT) | 22 | 0.826 | <0.0001 | 0.815 | 0.739 | PASS |
| `toc_navigation` | toc_chapter_f1 (book split) | 6 | -0.313 | 0.5452 | -0.062 | -0.435 | REJECT |
| `reading_experience` | composite_100 / 100 (all) | 32 | 0.583 | 0.0005 | 0.412 | 0.547 | PASS |

## 3. Inter-Family Agreement (Meta `muse-wonder-full-1.0` vs Gemini Helium)

Shared stratified calibration subset: `N = 32` items.

| Rubric Axis | N | Spearman ρ | p-value | Weighted κ | Exact Match | Within ±1 | Mean Bias (Meta−Gemini) |
|---|---:|---:|---:|---:|---:|---:|---:|
| `text_completeness` | 32 | 0.858 | <0.0001 | 0.799 | 46.9% | 93.8% | -0.53 |
| `reading_order` | 32 | 0.939 | <0.0001 | 0.954 | 78.1% | 100.0% | -0.09 |
| `structure_headings` | 32 | 0.883 | <0.0001 | 0.887 | 68.8% | 96.9% | -0.03 |
| `tables_figures` | 32 | 0.846 | <0.0001 | 0.849 | 75.0% | 93.8% | -0.06 |
| `toc_navigation` | 6 | 0.746 | 0.0884 | 0.609 | 50.0% | 83.3% | -0.67 |
| `reading_experience` | 32 | 0.909 | <0.0001 | 0.886 | 65.6% | 96.9% | -0.06 |

### 3.1 Major Calibration Disagreements (`|Meta − Gemini| >= 2`)

Total major disagreements: **7** across all shared `(item, axis)` pairs. Showing up to 12:

| Item ID | Axis | Meta | Gemini | Meta Rationale | Gemini Rationale |
|---|---|---:|---:|---|---|
| `cal_book__book_en_geodiffusion_p5__docling` | `text_completeness` | 2 | 4 | Body prose and section order are largely preserved with header/footer removed, but core equations are missing  | Fig 3 kept (generic alt), equations omitted, clean TOC (1 minor item), 9 tables/16 imgs in book. |
| `cal_book__book_ko_phwr_pcr_p5__unspine` | `text_completeness` | 2 | 4 | Most words are present and header/footer are removed, but two-column interleaving makes the body unreadable an | Severe 2-column interleaving and Table 3 flattened on p5 (4 HTML tables elsewhere in book), H/F leaked, partia |
| `cal_book__book_en_geodiffusion_p5__unspine` | `structure_headings` | 4 | 2 | Most body text, headings, and Figure 3 with caption are preserved and header/page number removed, but duplicat | Fig 3 + 3 LaTeX equations (5)-(7) preserved (2 tables in book); duplicated paragraph across seam, raw LaTeX, b |
| `cal_book__book_ja_ruri_p9__unspine` | `tables_figures` | 2 | 4 | Main paragraphs up to ハイパーパラメータ are preserved in order with headers removed, but footnotes are lost, the last  | Mid-sentence splice/truncation, fell back to rendered facsimile of p10, missing footnotes, partial TOC (21 HTM |
| `cal_real__real_ja_nlp2024_scan__pymupdf4llm` | `tables_figures` | 5 | 1 | Empty output preserves none of the source page content, making it unusable; no tables/figures exist in source  | Completely empty output. |
| `cal_book__book_ko_phwr_pcr_p5__docling` | `toc_navigation` | 2 | 4 | Body and table content are largely preserved in correct two-column order with header/footer removed, but Korea | Clean order and HTML table (repeated th caption), rich TOC with 1 junk item, small stray logo img. |
| `cal_real__real_ja_matcha_digital__docling` | `reading_experience` | 3 | 5 | Main Japanese/English titles, authors, abstracts and footnotes are preserved in correct order with proper head | Exact bilingual text and affiliation separated cleanly, de-hyphenated; minor h2/spacing. |

## 4. Position-Swapped Blind A/B Pairwise Results

> Every pair `(X, Y)` was anonymized (`Candidate A` / `Candidate B`, paths/classes/generator/tool names stripped) and judged in **BOTH** orderings `(A=X, B=Y)` and `(A=Y, B=X)`. A Win or Loss counts **only** when both orderings agree; disagreements are recorded as `Tie / Position-Inconsistent`.

### 4.1 Family 1: Meta `muse-wonder-full-1.0` (Stateless API)

- Calls: `48` | Position-selection distribution: `A = 24 (50.0%)`, `B = 24 (50.0%)`, `TIE = 0 (0.0%)`
- **Position-consistency rate**: `24/24` (**100.0%**)

| Matchup (`unspine` vs Opponent) | Pairs | `unspine` Win | Loss | Tie (both) | Pos-Inconsistent | Consistency% |
|---|---:|---:|---:|---:|---:|---:|
| `unspine` vs `mineru_standard (+pandoc)` | 8 | **3** | 5 | 0 | 0 | 100.0% |
| `unspine` vs `docling (+pandoc)` | 8 | **7** | 1 | 0 | 0 | 100.0% |
| `unspine` vs `pdf_craft 2.7.1` | 8 | **7** | 1 | 0 | 0 | 100.0% |

**Per-Axis Swapped A/B (Headline vs Rejected Axes)**:

| Axis | Calibration Gate | `unspine` Win | Loss | Tie/Pos-Inc |
|---|---|---:|---:|---:|
| `text_completeness` | PASS (used) | 14 | 7 | 3 |
| `reading_order` | PASS (used) | 13 | 6 | 5 |
| `structure_headings` | REJECT (excluded from headline) | 15 | 6 | 3 |
| `tables_figures` | PASS (used) | 9 | 6 | 9 |
| `toc_navigation` | REJECT (excluded from headline) | 2 | 5 | 1 |
| `reading_experience` | PASS (used) | 16 | 7 | 1 |

### 4.2 Family 2: Gemini Helium (Direct Visual Inspection)

- Calls: `40` | Position-selection distribution: `A = 19 (47.5%)`, `B = 19 (47.5%)`, `TIE = 2 (5.0%)`
- **Position-consistency rate**: `20/20` (**100.0%**)

| Matchup (`unspine` vs Opponent) | Pairs | `unspine` Win | Loss | Tie (both) | Pos-Inconsistent | Consistency% |
|---|---:|---:|---:|---:|---:|---:|
| `unspine` vs `mineru_standard (+pandoc)` | 7 | **2** | 4 | 1 | 0 | 100.0% |
| `unspine` vs `docling (+pandoc)` | 7 | **5** | 2 | 0 | 0 | 100.0% |
| `unspine` vs `pdf_craft 2.7.1` | 6 | **5** | 1 | 0 | 0 | 100.0% |

**Per-Axis Swapped A/B (Headline vs Rejected Axes)**:

| Axis | Calibration Gate | `unspine` Win | Loss | Tie/Pos-Inc |
|---|---|---:|---:|---:|
| `text_completeness` | PASS (used) | 10 | 5 | 5 |
| `reading_order` | PASS (used) | 8 | 5 | 7 |
| `structure_headings` | REJECT (excluded from headline) | 13 | 6 | 1 |
| `tables_figures` | PASS (used) | 9 | 6 | 5 |
| `toc_navigation` | REJECT (excluded from headline) | 2 | 4 | 0 |
| `reading_experience` | PASS (used) | 12 | 7 | 1 |

### 4.3 Cross-Family Blind A/B Agreement (Meta vs Gemini Helium)

- Overlapping blind pairs judged by both families (both swapped orders each): **20**
- Exact swapped-verdict agreement: **17/20 (85.0%)**

| Pair ID | Lang | Meta Verdict (O1 / O2) | Gemini Verdict (O1 / O2) | Agree? |
|---|---|---|---|---|
| `ab_01_real_ko_hypertension_scan_p1_vs_mineru_standard` | `ko` | `WIN` (unspine/unspine) | `WIN` (unspine/unspine) | YES |
| `ab_02_real_en_geodiffusion_digital_p1_vs_mineru_standard` | `en` | `LOSS` (mineru_standard/mineru_standard) | `LOSS` (mineru_standard/mineru_standard) | YES |
| `ab_03_real_ja_nlp2024_scan_p1_vs_mineru_standard` | `ja` | `LOSS` (mineru_standard/mineru_standard) | `TIE` (TIE/TIE) | **NO** |
| `ab_04_real_zh_hant_wp070_digital_p1_vs_mineru_standard` | `zh_hant` | `WIN` (unspine/unspine) | `WIN` (unspine/unspine) | YES |
| `ab_05_book_ko_phwr_pcr_p5_vs_mineru_standard` | `ko` | `LOSS` (mineru_standard/mineru_standard) | `LOSS` (mineru_standard/mineru_standard) | YES |
| `ab_06_book_en_geodiffusion_p5_vs_mineru_standard` | `en` | `LOSS` (mineru_standard/mineru_standard) | `LOSS` (mineru_standard/mineru_standard) | YES |
| `ab_07_book_ja_ruri_p9_vs_mineru_standard` | `ja` | `LOSS` (mineru_standard/mineru_standard) | `LOSS` (mineru_standard/mineru_standard) | YES |
| `ab_09_real_ko_breakfast_digital_p1_vs_docling` | `ko` | `WIN` (unspine/unspine) | `WIN` (unspine/unspine) | YES |
| `ab_10_real_en_olmocr_scan_p1_vs_docling` | `en` | `WIN` (unspine/unspine) | `WIN` (unspine/unspine) | YES |
| `ab_11_real_ja_matcha_digital_p1_vs_docling` | `ja` | `WIN` (unspine/unspine) | `LOSS` (docling/docling) | **NO** |
| `ab_12_real_zh_hans_optbound_scan_p1_vs_docling` | `zh_hans` | `WIN` (unspine/unspine) | `WIN` (unspine/unspine) | YES |
| `ab_13_book_ko_phwr_travel_scan_p5_vs_docling` | `ko` | `WIN` (unspine/unspine) | `WIN` (unspine/unspine) | YES |
| `ab_14_book_en_olmocr_p8_vs_docling` | `en` | `WIN` (unspine/unspine) | `LOSS` (docling/docling) | **NO** |
| `ab_15_book_ja_matcha_scan_p10_vs_docling` | `ja` | `WIN` (unspine/unspine) | `WIN` (unspine/unspine) | YES |
| `ab_17_real_ko_breakfast_digital_p1_vs_pdf_craft` | `ko` | `WIN` (unspine/unspine) | `WIN` (unspine/unspine) | YES |
| `ab_18_real_ko_hypertension_scan_p1_vs_pdf_craft` | `ko` | `WIN` (unspine/unspine) | `WIN` (unspine/unspine) | YES |
| `ab_19_real_en_geodiffusion_digital_p1_vs_pdf_craft` | `en` | `LOSS` (pdf_craft/pdf_craft) | `LOSS` (pdf_craft/pdf_craft) | YES |
| `ab_20_real_en_olmocr_scan_p1_vs_pdf_craft` | `en` | `WIN` (unspine/unspine) | `WIN` (unspine/unspine) | YES |
| `ab_21_real_ja_matcha_digital_p1_vs_pdf_craft` | `ja` | `WIN` (unspine/unspine) | `WIN` (unspine/unspine) | YES |
| `ab_23_real_zh_hans_optbound_scan_p1_vs_pdf_craft` | `zh_hans` | `WIN` (unspine/unspine) | `WIN` (unspine/unspine) | YES |

## 5. Reproducibility & Artifacts

- Harness: `bench/campaign/judge_harness.py` (resumable, `concurrency=1`, `>= 7.5s` interval / `<= 8 RPM`, dynamic model prefix from `UNSPINE_VISION_MODEL`, exponential 429 backoff `30s->60s->120s`).
- Calibration & analysis: `bench/campaign/judge_calibration.py`.
- Raw gitignored logs: `bench/campaign/raw/judge/` (`calibration_manifest.json`, `calibration_meta.jsonl`, `calibration_gemini.jsonl`, `ab_manifest.json`, `ab_meta.jsonl`, `ab_gemini.jsonl`, `det_gt_scores.json`).

## 6. Key Conclusions & Actionable Findings (Calibrated Axes Only)

- **Usable calibrated rubric axes (`PASS`)**: `reading_experience, reading_order, tables_figures, text_completeness`.
- **Rejected / uncalibrated rubric axes (`REJECT` — excluded from headline verdicts)**: `structure_headings, toc_navigation`.
  - `structure_headings` failed `rho >= 0.50` (0.441 vs `m3_structure`; `hf_score` alone 0.218) — judges penalize `<pre>` dumps / duplicate `<h1>` more strongly than `m3_structure`'s paragraph-F1 blend.
  - `toc_navigation` passed rank order (`rho = 0.510`) but failed `kappa >= 0.40` (0.226 fixed, 0.367 quintile) due to severe scale shift between strict string-match `toc_chapter_f1` (mean `0.25±0.22`) and LLM ordinal scoring (mean `2.44±1.14`).
- **Cross-family blind verdict takeaway**: Both model families agree `unspine` beats `docling (+pandoc)` (Meta `7W-1L`, Gemini `5W-2L`) and `pdf_craft 2.7.1` on `test-real` (Meta `7W-1L`, Gemini `5W-1L`), **but loses to `mineru_standard (+pandoc)` on inspected page slices** (Meta `3W-5L`, Gemini `2W-4L-1T`), with `85.0%` (`17/20`) exact cross-family agreement and `100%` position-consistency on both judges.
- **Concrete defects exposed by blind inspection**:
  - `real_en_geodiffusion_digital`: `unspine` fast-path native extraction emits `0` embedded images, scrambles chart axis labels, and splices the vertical arXiv watermark into `<h1>`/caption (unanimous loss to both `mineru_standard` and `pdf_craft`).
  - `book_ko_phwr_pcr` p5: `unspine` interleaves two columns and flattens Table 3 into plain text (unanimous loss to `mineru_standard`).
  - `book_ja_ruri` p9: `unspine` truncates/splices mid-sentence, drops footnotes 23–26, and falls back to a rendered facsimile of p10 (unanimous loss to `mineru_standard`).
  - `book_ko_phwr_travel_scan` p5: `unspine` reports `slot_ledger_ok=False` and replaces the Korean form table with a raster facsimile of p5 (English Table 1 on p14 is extracted as HTML).
  - `book_en_geodiffusion` p5: `unspine` duplicates a paragraph across the page seam and breaks TOC nesting (`4 EXPERIMENTS` wraps `3.3`).
  - `real_ja_matcha_digital`: `unspine` OCR typo `パラレレル` in both title and TOC (flagged by Gemini; `ab_11` disagreement with Meta).
- **Harness QA & caveats captured for v2**:
  - Fixed a `<figure><table>` and `<div class="equation">` extraction bug mid-run, re-ran all 112+48 Family 1 API calls from scratch on fixed packets, and verified exact XML table-count parity across all 8 `unspine` full books (`2/2`, `5/5`, `9/9`, `21/21`, `4/4`, `1/1`, `35/35`, `12/12`). Note: 6 affected Family 2 A/B pairs (`AB05`–`AB07`, `AB12`–`AB14`) were re-inspected after that fix (post-unblinding disclosure; Family 1 remained 100% blind/stateless).
  - Rubric edge case caught in Table 3.1: on empty outputs with zero source tables/figures (`pymupdf4llm` on `real_ja_nlp2024_scan`), Meta scored `tables_figures = 5` ("none hallucinated") vs Gemini `1` ("empty output"); v2 prompt should force all axes to `1` on empty outputs.
  - `book_truth.json` `reference_text_pages` yield `nes = 1.00` for `pdftotext_pandoc` on born-digital English PDFs, confirming why deterministic `NES` alone must be paired with calibrated visual judging.
  - Subtle stylistic cue disclosure: `unspine` emits rich English image `alt` descriptions whereas `pandoc`/local baselines leave `alt="Image"` or blank; kept intentionally because accessibility alt text is a genuine EPUB3 output feature.
  - Optional `muse-spark-1.3` intra-family spot-check subcommand (`run-spark-spot`) is implemented in `judge_harness.py` and was skipped to conserve shared endpoint quota after 160/160 `muse-wonder-full-1.0` calls succeeded cleanly.
- See Sections 4.1–4.3 for exact position-swapped W/L/T counts and cross-family panel disagreements before citing any pairwise LLM preference.
