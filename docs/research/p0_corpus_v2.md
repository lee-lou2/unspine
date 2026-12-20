# Phase 0 — Sealed Corpus v2 (`corpus/v2/`) & Sim-to-Real Gap Analysis

> **Track:** `T0-CORPUS` (Phase 0 Sealed Corpus v2 Builder)  
> **Date:** 2026-12-20  
> **External API Spend:** `$0.00`  
> **Seal Lockfile:** `corpus/v2/FROZEN_V2.sha256` (**48/48** sealed test files verified `OK`)  
> **Rust `BookTruthDoc` Schema Check:** **48/48** `.truth.json` files parsed cleanly by `unspine_eval::load_book_truth` (`0` errors, `490` physical pages)  
> **Sealed Test Isolation:** `unspine` was **never** executed against `corpus/v2/test/`.

---

## 1. Executive Summary

Because `corpus/v1/test` and `corpus/v1/test-book` are now exposed from prior development cycles, **Corpus v2** establishes a completely disjoint, two-track, book-scale evaluation suite across **`dev`** (`24` books, `244` physical pages) and **sealed `test`** (`24` books, `246` physical pages; `48` books / `490` physical pages / `502` logical pages total):

1. **Track A (`synthetic_exact`, 16 dev + 16 test = 32 books, 278 physical / 290 logical pages):**  
   Deterministically rendered from structured original multi-chapter sources via Playwright Chromium + Poppler + OpenCV/PIL, emitting **100% exact, non-circular ground truth** (exact chapter/TOC hierarchy with start pages, positive cross-page paragraph stitch pairs, negative non-stitch boundaries, exact running header/footer regexes, footnote marker/definition pairs, figure/table counts, critical numeric tokens, and clean per-page & full-book Unicode text). Covers 1-col literary essays, 2-col technical reports with SVG charts & merged tables, Korean statutes (`제N장/제N조/①②③`), dense multi-page table yearbooks, mixed academic journals, Japanese `vertical-rl` + `<ruby>` books (digital & scanned), degraded single-page scans (`185–210 DPI`), and 2-up landscape spread scans with realistic spine gutter shadows.
2. **Track B (`real_public`, 8 dev + 8 test = 16 books, 212 physical pages):**  
   Verified open-license (**CC BY 4.0** and **Public Domain Mark 1.0**) real-world multi-page publications with **zero overlap** against `corpus/v1/`, `corpus/campaign/`, or between `dev` and `test`. Sealed `corpus/v2/test/` specifically includes **two authentic 0-char real-world Korean scanned PDFs** untouched by synthetic rasterization:
   - `v2t_real_ko_dh_trier_scan` (`Zenodo 13293696`, 14p full, CC BY 4.0 — image-only 2024 Korean academic journal with `<표 1–2>`, `<그림 1–2>`, 14 footnotes, alternating headers, and cross-table/cross-figure paragraph stitches)
   - `v2t_real_ko_civdef_scan` (`Internet Archive`, 12p Ch.1 slice, Public Domain Mark 1.0 — authentic 1995 flatbed monochrome Korean book scan with inline Hanja+Hangul glosses, speckles, tilt, and centered folios)
3. **Heavy Korean Share (`>= 40%` enforced everywhere):**  
   Korean accounts for **45.83% of books** (`11/24`) and **48.36% of pages** (`118/244`) in `dev`, and **45.83% of books** (`11/24`) and **49.19% of pages** (`121/246`) in sealed `test` — exceeding 40% both overall and within each track individually (`synthetic_exact`: `44.93%` KO pages in `test`; `real_public`: `54.63%` KO pages in `test`).
4. **Guarded One-Shot Evaluator (`bench/research/eval_sealed_v2.py`):**  
   Verifies `FROZEN_V2.sha256` before every run, enforces a **hard maximum of 2 evaluations per `candidate_id`** via file-locked `bench/research/sealed_v2_eval_log.jsonl`, and **always** reports `synthetic_exact` subtotal, `real_public` subtotal (plus authentic real Korean scans sub-row), Combined score, explicit numerical **Sim-to-Real Gap (`synthetic_exact - real_public`)**, and **Paired Bootstrap 95% CI + W-T-L** (`10,000` deterministic resamples).

---

## 2. Corpus v2 Statistics

### 2.1 Split × Track Summary

| Split | Track | Books | Physical Pages | Logical Pages | Digital | Scanned | KO Books (%) | KO Pages (%) |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| **`dev`** | `synthetic_exact` | 16 | 140 | 146 | 10 | 6 | 7 (43.75%) | 62 (44.29%) |
| **`dev`** | `real_public` | 8 | 104 | 104 | 6 | 2 | 4 (50.00%) | 56 (53.85%) |
| **`dev` Total** | **Combined** | **24** | **244** | **250** | **16** | **8** | **11 (45.83%)** | **118 (48.36%)** |
| **`test` (SEALED)** | `synthetic_exact` | 16 | 138 | 144 | 10 | 6 | 7 (43.75%) | 62 (44.93%) |
| **`test` (SEALED)** | `real_public` | 8 | 108 | 108 | 6 | 2* | 4 (50.00%) | 59 (54.63%) |
| **`test` Total** | **Combined (SEALED)** | **24** | **246** | **252** | **16** | **8** | **11 (45.83%)** | **121 (49.19%)** |
| **Grand Total** | **All Corpus v2** | **48** | **490** | **502** | **32** | **16** | **22 (45.83%)** | **239 (48.78%)** |

*\*Both scanned books in sealed `test` Track B are **authentic real-world 0-char image-only Korean scans** (not synthetic rasterizations).*

### 2.2 Language Distribution

| Language | `dev` Books (Synth + Real) | `dev` Pages | `test` Books (Synth + Real) | `test` Pages | Total Books | Total Pages | Page Share |
|---|---:|---:|---:|---:|---:|---:|---:|
| **`ko` (Korean)** | **11** (7 + 4) | **118** | **11** (7 + 4) | **121** | **22** | **239** | **48.78%** |
| `en` (English) | 4 (3 + 1) | 37 | 4 (3 + 1) | 35 | 8 | 72 | 14.69% |
| `ja` (Japanese) | 3 (2 + 1) | 32 | 3 (2 + 1) | 32 | 6 | 64 | 13.06% |
| `zh_hans` (Chinese Simp.) | 3 (2 + 1) | 29 | 3 (2 + 1) | 30 | 6 | 59 | 12.04% |
| `zh_hant` (Chinese Trad.) | 3 (2 + 1) | 28 | 3 (2 + 1) | 28 | 6 | 56 | 11.43% |
| **Total** | **24** | **244** | **24** | **246** | **48** | **490** | **100.00%** |

---

## 3. Complete 48-Book Inventory

### 3.1 Development Split (`corpus/v2/dev/`, 24 Books · 244 Pages)

| `book_id` | Track | Lang | Pages | Mode / Authenticity | Layout Profile | Ch | Seams (`+/-`) | Fig / Tbl / FN | License |
|---|---|---|---:|---|---|---:|---:|---:|---|
| `v2d_ko_essay_1col` | `synthetic_exact` | `ko` | 14 | digital-native | 1-col literary essay (A5) | 4 | +5 / -5 | 0 / 0 / 5 | CC0-1.0 Synthetic |
| `v2d_ko_tech_2col` | `synthetic_exact` | `ko` | 7 | digital-native | 2-col tech report + SVG charts (B5) | 5 | +2 / -3 | 3 / 3 / 4 | CC0-1.0 Synthetic |
| `v2d_ko_law_statute` | `synthetic_exact` | `ko` | 12 | digital-native | Korean statute hierarchy (A5) | 4 | +6 / -4 | 0 / 2 / 5 | CC0-1.0 Synthetic |
| `v2d_ko_tables_report` | `synthetic_exact` | `ko` | 8 | digital-native | Dense multi-page merged tables (B5) | 4 | +1 / -5 | 2 / 7 / 4 | CC0-1.0 Synthetic |
| `v2d_ko_monograph_scan` | `synthetic_exact` | `ko` | 9 | synthetic scan (`190 DPI`, `+1.35°`) | Historical monograph (A5) | 4 | +3 / -4 | 0 / 0 / 4 | CC0-1.0 Synthetic |
| `v2d_ko_twoup_scan` | `synthetic_exact` | `ko` | 6 *(12 log)* | synthetic 2-up spread (`200 DPI`) | Paired landscape spread w/ spine shadow | 4 | +4 / -6 | 0 / 0 / 4 | CC0-1.0 Synthetic |
| `v2d_ko_journal_mixed` | `synthetic_exact` | `ko` | 6 | digital-native | Mixed 2-col academic journal (B5) | 5 | +0 / -5 | 2 / 3 / 3 | CC0-1.0 Synthetic |
| `v2d_en_acad_2col` | `synthetic_exact` | `en` | 7 | digital-native | 2-col ML paper w/ math & plots (B5) | 4 | +2 / -3 | 2 / 2 / 4 | CC0-1.0 Synthetic |
| `v2d_en_book_1col` | `synthetic_exact` | `en` | 12 | digital-native | Multi-chapter classic prose (A5) | 4 | +4 / -6 | 0 / 0 / 4 | CC0-1.0 Synthetic |
| `v2d_en_degraded_scan` | `synthetic_exact` | `en` | 6 | synthetic scan (`185 DPI`, `-1.55°`) | 2-col field manual scan (B5) | 5 | +1 / -3 | 1 / 2 / 3 | CC0-1.0 Synthetic |
| `v2d_ja_tategaki_digital` | `synthetic_exact` | `ja` | 10 | digital-native | `vertical-rl` + `<ruby>` novel (A5) | 4 | +4 / -5 | 0 / 0 / 3 | CC0-1.0 Synthetic |
| `v2d_ja_tategaki_scan` | `synthetic_exact` | `ja` | 10 | synthetic scan (`195 DPI`, `+1.25°`) | `vertical-rl` + `<ruby>` monograph (A5) | 4 | +4 / -5 | 0 / 0 / 3 | CC0-1.0 Synthetic |
| `v2d_zhs_book_digital` | `synthetic_exact` | `zh_hans` | 9 | digital-native | Engineering handbook + charts/tables | 4 | +1 / -6 | 2 / 3 / 4 | CC0-1.0 Synthetic |
| `v2d_zhs_mono_scan` | `synthetic_exact` | `zh_hans` | 8 | synthetic scan (`190 DPI`, `+1.30°`) | Historical monograph w/ tables | 4 | +1 / -5 | 0 / 1 / 3 | CC0-1.0 Synthetic |
| `v2d_zht_book_digital` | `synthetic_exact` | `zh_hant` | 8 | digital-native | Ecological annual report + tables | 4 | +1 / -3 | 1 / 3 / 4 | CC0-1.0 Synthetic |
| `v2d_zht_mono_scan` | `synthetic_exact` | `zh_hant` | 8 | synthetic scan (`200 DPI`, `+1.25°`) | Maritime trade archive monograph | 4 | +2 / -4 | 0 / 1 / 3 | CC0-1.0 Synthetic |
| `v2d_real_ko_phwr_workforce` | `real_public` | `ko` | 16 | digital-native | KDCA PHWR Vol.18 No.1 (2-col gov) | 9 | +6 / -4 | 0 / 3 / 0 | CC BY 4.0 |
| `v2d_real_ko_local_creators` | `real_public` | `ko` | 14 | digital-native | Zenodo 19130238 (PhD thesis, p.11–24) | 4 | +6 / -4 | 0 / 0 / 3 | CC BY 4.0 |
| `v2d_real_ko_phwr_walk_scan` | `real_public` | `ko` | 14 | real-layout scan (`190 DPI`, `+1.15°`) | KDCA PHWR Vol.18 No.2 (2-col scan) | 9 | +5 / -4 | 2 / 0 / 1 | CC BY 4.0 |
| `v2d_real_ko_healing_agri_scan` | `real_public` | `ko` | 12 | real-layout scan (`200 DPI`, `-1.25°`) | Zenodo 23966028 (report scan, p.1–12) | 5 | +0 / -4 | 0 / 2 / 0 | CC BY 4.0 |
| `v2d_real_en_sae_annot` | `real_public` | `en` | 12 | digital-native | arXiv:2612.29416 (ICLR paper, p.1–12) | 6 | +1 / -4 | 4 / 2 / 0 | CC BY 4.0 |
| `v2d_real_ja_vqa_gaze` | `real_public` | `ja` | 12 | digital-native | J-STAGE `jnlp/32/1/32_3` (p.1–12) | 4 | +1 / -4 | 4 / 5 / 0 | CC BY 4.0 |
| `v2d_real_zhs_pubchoice` | `real_public` | `zh_hans` | 12 | digital-native | Zenodo 20098330 (monograph, p.1–12) | 5 | +6 / -2 | 0 / 2 / 0 | CC BY 4.0 |
| `v2d_real_zht_steel_asean` | `real_public` | `zh_hant` | 12 | digital-native | Zenodo 13957799 (monograph, p.1–12) | 4 | +1 / -4 | 1 / 6 / 1 | CC BY 4.0 |

### 3.2 Sealed Test Split (`corpus/v2/test/`, 24 Books · 246 Pages · SEALED in `FROZEN_V2.sha256`)

| `book_id` | Track | Lang | Pages | Mode / Authenticity | Layout Profile | Ch | Seams (`+/-`) | Fig / Tbl / FN | License |
|---|---|---|---:|---|---|---:|---:|---:|---|
| `v2t_ko_essay_1col` | `synthetic_exact` | `ko` | 14 | digital-native | 1-col mountain essay (A5) | 4 | +6 / -4 | 0 / 0 / 5 | CC0-1.0 Synthetic |
| `v2t_ko_tech_2col` | `synthetic_exact` | `ko` | 7 | digital-native | 2-col LEO-6G whitepaper + SVG charts (B5) | 5 | +4 / -1 | 3 / 3 / 4 | CC0-1.0 Synthetic |
| `v2t_ko_law_statute` | `synthetic_exact` | `ko` | 12 | digital-native | Marine ecosystem statute hierarchy (A5) | 4 | +3 / -7 | 0 / 2 / 5 | CC0-1.0 Synthetic |
| `v2t_ko_tables_report` | `synthetic_exact` | `ko` | 8 | digital-native | Renewable LCOE dense tables yearbook (B5) | 4 | +1 / -5 | 2 / 7 / 4 | CC0-1.0 Synthetic |
| `v2t_ko_monograph_scan` | `synthetic_exact` | `ko` | 9 | synthetic scan (`200 DPI`, `-1.45°`) | Modern port warehouses monograph (A5) | 4 | +1 / -6 | 0 / 0 / 4 | CC0-1.0 Synthetic |
| `v2t_ko_twoup_scan` | `synthetic_exact` | `ko` | 6 *(12 log)* | synthetic 2-up spread (`210 DPI`) | Hanji science 2-up spread w/ spine shadow | 4 | +3 / -7 | 0 / 0 / 4 | CC0-1.0 Synthetic |
| `v2t_ko_journal_mixed` | `synthetic_exact` | `ko` | 6 | digital-native | Regional dialect ASR mixed journal (B5) | 5 | +1 / -4 | 2 / 3 / 3 | CC0-1.0 Synthetic |
| `v2t_en_acad_2col` | `synthetic_exact` | `en` | 6 | digital-native | 2-col spectral mobility paper + math (B5) | 4 | +2 / -3 | 2 / 2 / 4 | CC0-1.0 Synthetic |
| `v2t_en_book_1col` | `synthetic_exact` | `en` | 11 | digital-native | Observatory letters classic prose (A5) | 4 | +3 / -6 | 0 / 0 / 4 | CC0-1.0 Synthetic |
| `v2t_en_degraded_scan` | `synthetic_exact` | `en` | 6 | synthetic scan (`195 DPI`, `+1.40°`) | 2-col wetland botany scan (B5) | 5 | +1 / -3 | 1 / 2 / 3 | CC0-1.0 Synthetic |
| `v2t_ja_tategaki_digital` | `synthetic_exact` | `ja` | 10 | digital-native | `vertical-rl` + `<ruby>` railway essay (A5) | 4 | +4 / -5 | 0 / 0 / 3 | CC0-1.0 Synthetic |
| `v2t_ja_tategaki_scan` | `synthetic_exact` | `ja` | 10 | synthetic scan (`205 DPI`, `-1.35°`) | `vertical-rl` + `<ruby>` typography scan | 4 | +4 / -5 | 0 / 0 / 3 | CC0-1.0 Synthetic |
| `v2t_zhs_book_digital` | `synthetic_exact` | `zh_hans` | 9 | digital-native | Flood-control digital twin guide + charts | 4 | +2 / -5 | 2 / 3 / 4 | CC0-1.0 Synthetic |
| `v2t_zhs_mono_scan` | `synthetic_exact` | `zh_hans` | 8 | synthetic scan (`200 DPI`, `-1.35°`) | Jiangnan canal history scan w/ table | 4 | +2 / -4 | 0 / 1 / 3 | CC0-1.0 Synthetic |
| `v2t_zht_book_digital` | `synthetic_exact` | `zh_hant` | 8 | digital-native | Coastal geology & seagrass report | 4 | +1 / -3 | 1 / 3 / 4 | CC0-1.0 Synthetic |
| `v2t_zht_mono_scan` | `synthetic_exact` | `zh_hant` | 8 | synthetic scan (`210 DPI`, `-1.40°`) | Temple woodcarving & architecture scan | 4 | +2 / -4 | 0 / 1 / 3 | CC0-1.0 Synthetic |
| `v2t_real_ko_phwr_hcv` | `real_public` | `ko` | 19 | digital-native | KDCA PHWR Vol.18 No.6 (2-col gov) | 11 | +6 / -4 | 1 / 3 / 0 | CC BY 4.0 |
| `v2t_real_ko_teacher_rights` | `real_public` | `ko` | 14 | digital-native | Zenodo 22925309 (policy book, p.21–34) | 3 | +6 / -3 | 0 / 0 / 0 | CC BY 4.0 |
| `v2t_real_ko_dh_trier_scan` | `real_public` | `ko` | 14 | **authentic 0-char real scan** | Zenodo 13293696 (Digital+Humanities v30) | 5 | +6 / -3 | 2 / 2 / 14 | CC BY 4.0 |
| `v2t_real_ko_civdef_scan` | `real_public` | `ko` | 12 | **authentic 1995 flatbed scan** | Internet Archive (Ch.1 p.16–27, Hanja+KO) | 5 | +4 / -1 | 0 / 0 / 0 | Public Domain 1.0 |
| `v2t_real_en_crisp_cot` | `real_public` | `en` | 12 | digital-native | arXiv:2612.29399 (p.1–12) | 5 | +1 / -4 | 4 / 4 / 0 | CC BY 4.0 |
| `v2t_real_ja_ner_uncert` | `real_public` | `ja` | 12 | digital-native | J-STAGE `jnlp/32/3/32_829` (p.1–12) | 4 | +3 / -4 | 2 / 1 / 0 | CC BY 4.0 |
| `v2t_real_zhs_inst_econ` | `real_public` | `zh_hans` | 13 | digital-native | Zenodo 20687421 (full monograph) | 5 | +6 / -4 | 0 / 1 / 0 | CC BY 4.0 |
| `v2t_real_zht_class_tw` | `real_public` | `zh_hant` | 12 | digital-native | Zenodo 15429528 (monograph, p.1–12) | 3 | +4 / -4 | 0 / 0 / 0 | CC BY 4.0 |

*Every single one of the 24 sealed `test` books (`24/24`) has non-zero `expected_chapters`, non-zero positive `sample_cross_page_seams`, non-zero `negative_non_stitch_seams`, non-zero `running_hf_patterns`, and `5` clean `reference_text_pages`.*

---

## 4. Ground Truth Construction, Non-Circularity & Verification

### 4.1 Why Corpus v2 Ground Truth Is Non-Circular
- **Track A (`synthetic_exact`)**: Ground truth is derived directly from our structured Python source AST (`synth_content_ko.py`, `synth_content_en_ja.py`, `synth_content_zh.py`, `synth_chapters_extra_*.py`) — never from `unspine` and never by dumping noisy raw `pdftotext` output.
  - For horizontal books, `pdftotext` is used *solely* as a page-membership oracle on the pre-rasterized digital PDF to locate the exact character index `k` where Chromium broke an authored paragraph across page `p -> p+1`; both `tail` and `head` and all `reference_text_pages` are sliced verbatim from the clean authored Unicode string (zero running headers, zero ligatures, zero 2-column scrambling).
  - For Japanese `vertical-rl` + `<ruby>` books, `pdftotext` scrambles vertical columns and interleaves furigana; therefore pages are rendered in overflow-checked `.vpage` frames with explicit `continues_to_next` / `continued_from_prev` boundaries, yielding 100% exact Unicode ground truth without touching `pdftotext`.
  - For degraded and 2-up spread scans, all ground truth is finalized **before** rasterization, and every generated scan PDF is asserted to have `0` embedded native text characters.
- **Track B (`real_public`)**:
  - For the two authentic 0-char real Korean scans in sealed `test/` (`v2t_real_ko_dh_trier_scan`, `v2t_real_ko_civdef_scan`), ground truth was visually curated directly from rendered page PNGs (`toc_hierarchy`, alternating headers, cross-table/cross-figure positive seams, negative seams, footnotes, and 5 clean reference body pages each). For `v2t_real_ko_civdef_scan`, positive stitch seams deliberately select pure-Hangul boundaries to avoid penalizing legitimate Hanja-vs-Hangul inline-gloss rendering differences.
  - For real digital PDFs, `expected_chapters` use curated verified headings or PDF `/Outlines` (eliminating v1's bibliography/decimal false positives), running headers/footers are explicitly stripped from `reference_text_pages`, and seam candidates filter out URLs/DOIs/emails/folios.

### 4.2 Schema, Integrity & Overlap Verification
- **Zero-overlap assertions**: `build_corpus_v2.py` enforces zero overlap across `book_id`, `title`, and `landing_url`/`source_url` against 58 excluded source tokens spanning all of `corpus/v1/` (`test`, `test-real`, `test-book`, `dev-book`) and `corpus/campaign/` (`layer_b`, `layer_c`), as well as strict disjointness between `corpus/v2/dev/` and `corpus/v2/test/`.
- **Rust `BookTruthDoc` verification**: Verified directly against `crates/unspine-eval/src/book.rs` via `unspine_eval::load_book_truth`:
  - Result: **`48/48` `.truth.json` files parsed with `0` errors (`490` total physical pages)**.
  - Extended Corpus v2 fields (`track`, `toc_hierarchy`, `negative_non_stitch_seams`, `running_hf_details`, `footnote_pairs`, `critical_numeric_tokens`, `all_pages_clean_text`, `full_text`, `source_provenance`) coexist cleanly with `BookTruthDoc` without breaking `unspine eval-book`.
- **SHA-256 Seal Verification**:
  ```bash
  cd corpus/v2 && shasum -a 256 -c FROZEN_V2.sha256
  # 48/48 files (24 test/*.pdf + 24 test/*.truth.json): OK
  ```
- **Guarded Evaluator Verification**:
  ```bash
  python3 bench/research/eval_sealed_v2.py --verify-only
  # OK: FROZEN_V2.sha256 verified (48 files); Recorded sealed evaluations: 0 total
  python3 bench/research/eval_sealed_v2.py --self-test
  # SELF-TEST PASSED: FROZEN_V2.sha256 verified (48 files), hard 2-eval lock blocked attempt #3
  ```

---

## 5. Quantitative Sim-to-Real Gap Analysis

To prevent optimizing solely for clean synthetic PDFs and overstating Phase 3 gains, we measured concrete structural PDF differences across **Corpus v2 Track A (`synthetic_exact`)**, **Corpus v2 Track B (`real_public`)**, and **`corpus/v1/test-book`** (8 real CC BY 4.0 books, read-only structural inspection via `pypdf` / `pdftotext`):

| Structural Dimension | Corpus v2 Track A (`synthetic_exact`, 32 books / 278p) | Corpus v2 Track B (`real_public`, 16 books / 212p) | `corpus/v1/test-book` (Real CC-BY, 8 books / 247p) | Observed Sim-to-Real Gap |
|---|---:|---:|---:|---|
| **Unique Base Fonts** | `20` | `103` | `84` | **5.15× higher font diversity** in real PDFs (`103` vs `20`) |
| **Median Fonts / Doc** | `2.0` (max `7`) | `10.0` (max `24`) | `10.0` (max `33`) | **5.0× more font switches/subsets per book** in real publisher PDFs |
| **Distinct Page Geometries** | `4` (A5, B5, A4, 2-up) | `8` | `7` | **2.0× more non-standard trim boxes** in real books |
| **Zero-Char Image-Only PDFs** | `12` *(synthetic scans)* | `4` *(2 authentic + 2 real-layout)* | `2` *(real-layout rasterized)* | Real flatbed scans exhibit non-Gaussian ink bleed, speckle & gutter curl |
| **Median File Size / Page** | `114.9 KB` | `72.2 KB` | `198.6 KB` | Real papers often contain dense high-res bitmap figures/screenshots |
| **Median Embedded Raster Images / Page** | `0.00` *(inline SVG vectors)* | `0.00` *(mixed vectors + scans)* | `0.12` *(embedded bitmap plots/photos)* | Synthetic SVG charts lack photographic/bitmap figure extraction noise |

### Key Qualitative Sim-to-Real Gaps Remaining in Track A (and How Track B Mitigates Them)

1. **Font Subsetting & CMap Anomalies**: Chromium emits clean, well-formed Unicode `/ToUnicode` CMaps with `2–7` system fonts per book. Real Korean/CJK publisher PDFs (Hangul Word Processor, InDesign, LaTeX `xeCJK`, older Word-to-PDF) embed `10–33` subsetted fonts with ligatures, PUA bullet glyphs (`\x07`, `\uE001`), broken spacing (`초 록`, `방 법`), and occasional hidden overlay layers. **Mitigation**: Track B contributes `103` real base fonts (`10.0` median/doc — matching `v1/test-book`'s `10.0` exactly).
2. **Authentic Historical & Flatbed Scan Artifacts**: Even with paper tint, radial illumination vignette, Gaussian noise, blur, ADF skew jitter, and 2-up spine gutter shadows, synthetic rasterizations start from razor-sharp vector text. Real flatbed scans like `v2t_real_ko_civdef_scan` (1995 monochrome Korean book) exhibit **inline small-point Hangul glosses fused to Hanja characters (`戰爭전쟁없이`, `說得설득`)**, uneven letterpress ink density, scanner thresholding speckle, and variable margins; `v2t_real_ko_dh_trier_scan` exhibits **mid-sentence cross-page splits jumping over full-width tables (`<표 1>`, `<표 2>`) and web screenshot figures (`<그림 1>`)**.
3. **Publisher Layout Messiness & Bilingual Switching**: Real KDCA PHWR journals (`v2d_real_ko_phwr_workforce`, `v2t_real_ko_phwr_hcv`) switch mid-document from Korean 2-column articles to English 2-column translations with mixed footnotes, author correspondence blocks, and multi-line table headers.
4. **Embedded Photographic Figures**: Track A charts are crisp inline SVG vector graphics rather than bitmap photos/screenshots. Real academic PDFs in Track B (`arXiv`, `J-STAGE`, `Zenodo 13293696`) supply genuine bitmap diagrams, plots, and web screenshots.

### Mandatory Phase 3 Evaluation Policy
- **Never promote an architecture based on `synthetic_exact` alone.**
- Every Phase 3 run through `bench/research/eval_sealed_v2.py` **must** report:
  1. `synthetic_exact` subtotal (`16` books),
  2. `real_public` subtotal (`8` books, plus the `2` authentic real Korean scans sub-row),
  3. Combined Sealed v2 score (`24` books),
  4. Explicit numerical **Sim-to-Real Gap** (`synthetic_exact - real_public`, overall Book/100 and per-metric),
  5. **Paired Bootstrap 95% CI + W-T-L** against the baseline across Combined, Track A, Track B, and Korean subsets.
- In addition to Sealed Corpus v2, final Phase 3 release sign-off should cross-check real-world generalization on held-out public PDFs (`corpus/campaign/data/layer_c/test/`).

---

## 6. Reproducibility & Usage Commands

```bash
# 1. Reproducibly build Corpus v2 (dev + test PDFs & .truth.json, $0.00 API cost)
python3 corpus/v2/build_corpus_v2.py --freeze

# 2. Verify sealed test SHA-256 lockfile (48/48 files)
cd corpus/v2 && shasum -a 256 -c FROZEN_V2.sha256

# 3. Verify lockfile & check eval slot usage without consuming a slot
python3 bench/research/eval_sealed_v2.py --verify-only

# 4. Phase 3 guarded evaluation (hard max 2 evaluations per candidate_id)
python3 bench/research/eval_sealed_v2.py \
  --candidate <candidate-id> \
  --results <dir-with-test-epubs> \
  --baseline <optional-baseline-scores.json> \
  --out-dir bench/research/raw/sealed_v2_<candidate-id>
```

---

## 7. v2.0 → v2.1 Sealed GT Changelog & SHA-256 (`visual_non_circular_v2.1`)

> **Audit Scope:** All **8** `real_public` books (`108` physical pages, `40` reference pages, `85` seams across digital & authentic scan PDFs) in `corpus/v2/test/` were visually audited page-by-page at 150 DPI alongside column-aware `pdftotext -bbox-layout` geometry (and `pdftotext -layout` where Poppler's `-bbox-layout` aborted) with **strict blindness** (`unspine` and competitor tools were **never** run; no prediction files or benchmark logs were read; `$0.00` API spend).  
> **Untouched Files:** All **24** `test/*.pdf` binaries and all **16** `synthetic_exact` `test/*.truth.json` files are **byte-for-byte identical** to `FROZEN_V2.sha256`.  
> **Active Seal Lockfile:** `corpus/v2/FROZEN_V2.1.sha256` — **48/48 OK**  
> **SHA-256 (`FROZEN_V2.1.sha256`):** `54e6b3d624ad696f47f433ce27cf67dc59383c1b1aa47739d14721e6ec45f260`  
> **Legacy Archive:** `corpus/v2/FROZEN_V2.sha256` preserved read-only for provenance; `bench/research/eval_sealed_v2.py` now defaults to `FROZEN_V2.1.sha256` (global 3-run / per-candidate 2-run hard caps unchanged).

### 7.1 Aggregate Defect Counts Fixed (v2.0 → v2.1)

| Metric | Fixed / Updated Count | Primary Circular `pdftotext` / Curation Defect Classes Resolved |
|---|---:|---|
| **`reference_text_pages`** | **31 / 40** pages | 2-column line interleaving, embedded tables/chart labels/display equations/footnotes/margin watermarks leaked into prose, ligature corruptions, broken URL wraps, CJK & Korean line-wrap word splits, superscript baseline swaps, and missing parenthetical phrase on 1 scan page. |
| **Positive seams (`sample_cross_page_seams`)** | **51** edits (`19` mod, `28` added, `4` removed) | Removed table/chart/footnote-corrupted positive seams (`4`); reclassified **9** false-negative prose continuations (interrupted by footnotes, figures, or columns) to positive; repaired interleaved/truncated endpoints (`19`); added verified cross-table/cross-figure/cross-page stitches. |
| **Negative seams (`negative_non_stitch_seams`)** | **31** edits (`15` mod, `7` added, `9` removed) | Reclassified **9** false-negative continuations to positive; cleaned figure/table/footnote leaks in negative endpoints (`15`); added verified non-stitch boundaries (`7`, incl. **2** former false-positive table/chart/footnote seams flipped to negative). |
| **TOC / headings (`expected_chapters` / `toc_hierarchy`)** | **6 / 8** books | Added missing L1 headings & back-matter sections (and nested L2/L3 entries in `toc_hierarchy`); removed 1 bogus title-fragment chapter (`ja`). |
| **Media & footnote counts** | **5 / 8** books | Corrected missed figures (`+1`), tables (`+5`), and footnotes (`+43`) across real publisher PDFs. |
| **`running_hf_patterns`** | **2 / 8** books | Eliminated false-positive prose collisions (anchored prose-colliding journal/title regexes; cleared empty HF list on 1 headerless/footerless monograph PDF where the title phrase occurs in body prose). |

### 7.2 Per-Book Summary (Counts & Defect Types Only)

| `book_id` | Ref Pages Fixed | Pos Seams (v2.0→v2.1) | Neg Seams (v2.0→v2.1) | Chapters / TOC (v2.0→v2.1) | Fig / Tbl / FN (v2.0→v2.1) | HF Pats | Defect Types Fixed |
|---|---:|---:|---:|---:|---:|---:|---|
| `v2t_real_ko_civdef_scan` | 1/5 | 4→4 (m1) | 1→2 (+1) | 5/5 → 5/5 | 0/0/0 → 0/0/0 | 2→2 | Scan punctuation (`:`→`;`), restored parentheticals/spacing on 1 ref page, +1 neg seam |
| `v2t_real_ko_dh_trier_scan` | 0/5 | 6→6 (m1) | 3→3 (m1) | 5/9 → 5/9 | 2/2/14 → 2/2/14 | 3→3 | Restored 1 omitted word in neg seam tail; trimmed inline superscript marker in pos seam |
| `v2t_real_ko_phwr_hcv` | 5/5 | 6→13 (m5/+8/−1) | 4→5 (m3/+2/−1) | 11/11 → 14/26 | 1/3/0 → 2/6/0 | 4→4 | 2-col interleaving, table/chart prose leaks, KO wrap splits, broken ref URLs, missing L1/L2 headings & fig/tbl counts, chart FP seam→neg, EN FN seam→pos |
| `v2t_real_ko_teacher_rights` | 5/5 | 6→9 (m2/+3) | 3→3 (m3) | 3/3 → 3/10 | 0/0/0 → 0/1/0 | 6→6 | KO wrap splits, quote-box/heading separation, missed table count, nested L2/L3 TOC hierarchy, trimmed seam fragments |
| `v2t_real_en_crisp_cot` | 5/5 | 1→4 (+3) | 4→4 (m4) | 5/5 → 8/8 | 4/4/0 → 4/4/0 | 1→1 | Margin stamp/table/fig-axis/equation prose leaks, broken URLs & hyphens, +3 cross-table/fig stitches, back-matter L1 headings |
| `v2t_real_ja_ner_uncert` | 5/5 | 3→9 (m3/+6) | 4→2 (m1/+1/−3) | 4/4 → 6/14 | 2/1/0 → 2/1/7 | 7→6 | Fig/table/eq/footnote leaks, ligatures, JP wrap splits, bogus title chapter removed & 3 missing chapters + 7 FN added, 3 FN→pos, HF patterns anchored |
| `v2t_real_zhs_inst_econ` | 5/5 | 6→7 (m4/+3/−2) | 4→3 (m2/+1/−2) | 5/5 → 6/15 | 0/1/0 → 0/1/1 | 1→1 | FN/eq prose leaks, ZH wrap splits, 2 FN→pos, table-row & eq seams removed, refs heading + L2 TOC + 1 FN added |
| `v2t_real_zht_class_tw` | 5/5 | 4→8 (m3/+5/−1) | 4→3 (m1/+2/−3) | 3/3 → 5/5 | 0/0/0 → 0/1/35 | 2→0 | FN prose leaks, superscript baseline swaps, ZH wrap splits, 3 FN→pos, FN FP seam→neg, missing headings + table + 35 FN added, false-positive HF cleared |

### 7.3 Post-Rebuild Verification

- **`unspine_eval::load_book_truth` (Rust):** `24/24` sealed `test/*.truth.json` files parsed with `0` errors (`246` physical pages).
- **Digital seam membership vs. column-aware PDF geometry:** `70/70` exact (`0` failures); both real KO scans verified visually against 150 DPI PNGs.
- **Automated prose/HF sweep:** `0` ligatures, `0` leaked table/chart/figure captions, `0` CJK wrap spaces, `0` HF pattern collisions on clean reference prose.
- **SHA-256 Seal:** `cd corpus/v2 && shasum -a 256 -c FROZEN_V2.1.sha256` → **`48/48 OK`** (`FROZEN_V2.1.sha256` differs from `FROZEN_V2.sha256` strictly on the 8 `test/v2t_real_*.truth.json` lines).

