# Phase 1 Dev Corpus GT v2.1 Rebuild, Authentic Scan Expansion & Long-Document Stress Tier (`P1-2A-DEV-GT`)

> **Date:** 2026-12-20  
> **Branch:** `m2/p1-2a-dev-gt`  
> **GT Version:** `v2.1` (`visual_non_circular_v2.1` / `wikisource_human_proofread_v2.1`)  
> **Updated `dev-A` / `dev-B` Split SHA-256:** `4d75fc4c7eeb7ab4596a64e314a3aa6abae626936770a39f4f6fd3e75801e75c` (`corpus/v2/dev_split.json`)  
> **External API Spend:** `$0.00` (`0` LLM API calls; `corpus/v2/test/` untouched)

---

## 1. Visual Non-Circular GT Rebuild of All 8 Original `real_public` Dev Books (`advice-22` #2)

All 8 existing `corpus/v2/dev/v2d_real_*.truth.json` files were rebuilt against rendered page PNGs and 2-column de-interleaved bounding boxes (`gt_method: "visual_non_circular_v2.1"`), eliminating circular extraction defects:

| `book_id` | Lang | Mode | Chapters (`old→new`) | TOC Hierarchy (`old→new`) | `+Seams` (`old→new`) | `-Seams` (`old→new`) | Footnotes (`old→new`) | Key Defects Fixed |
|---|---|---|---:|---:|---:|---:|---:|---|
| `v2d_real_en_sae_annot` | `en` | digital | `6 → 10` | `14 → 18` | `1 → 1` | `4 → 4` | `0 → 1` | Added visual L1 `Acknowledgments`, `Reproducibility Statement`, `AI Use Statement`, `References`; removed stray standalone section numbers (`1`, `3.2`, `6`) from `reference_text_pages`. |
| `v2d_real_ja_vqa_gaze` | `ja` | digital | `4 → 4` | `4 → 20` | `1 → 4` | `4 → 4` | `0 → 10` | Rebuilt full H1/H2/H3 hierarchy (`2.1–2.4`, `3.1–3.4`, `3.2.1–3.2.4`, `3.3.1–3.3.2`, `4.1.1`; corrected `3.3 統計的分析`); fixed mismatched `neg_p7_p8` head and stray `'2'` in `ref p4`. |
| `v2d_real_ko_healing_agri_scan` | `ko` | raster scan | `5 → 7` | `5 → 7` | `0 → 7` | `4 → 4` | `0 → 0` | Restored all 7 visually verified seams (`p2→3`..`p10→11`) and 7 headings (`서론`, `연구방법`, `연구 설계`..`자료 분석`; excerpt ends on p12 before Discussion); added Zenodo DOI footer pattern. |
| `v2d_real_ko_local_creators` | `ko` | digital | `4 → 4` | `4 → 4` | `6 → 6` | `4 → 4` | `3 → 24` | Replaced 5/6 footnote-contaminated old seams with true body seams; fixed remaining `neg_p8_p9` footnote-9 leak; expanded 2-char `seam_p12_p13` tail; updated footnote count (`3 → 24`). |
| `v2d_real_ko_phwr_walk_scan` | `ko` | raster scan | `9 → 9` | `9 → 9` | `5 → 11` | `4 → 1` | `1 → 1` | Fixed 2-column interleaving in `seam_p5_p6`; added 3 missed genuine seams (`p3→4`, `p10→11`, `p11→12`); removed invalid reference-list leak `neg_p13_p14`; preserved `"논 의"` and bilingual headings. |
| `v2d_real_ko_phwr_workforce` | `ko` | digital | `9 → 17` | `9 → 17` | `6 → 8` | `4 → 4` | `0 → 0` | De-interleaved 2-col seams & ref pages; added symmetric KO+EN L2 subheadings (`1. 조사 개요`..`2. Status in Local Municipal Governments`); normalized `·` (U+00B7). |
| `v2d_real_zhs_pubchoice` | `zh_hans` | digital | `5 → 5` | `11 → 13` | `6 → 5` | `2 → 2` | `0 → 1` | Replaced table-cell leak (`neg_p8_p9` Table 1 cell) with true p8 body paragraph ending; completed L2 subheadings. |
| `v2d_real_zht_steel_asean` | `zh_hant` | digital | `4 → 2` | `4 → 2` | `1 → 5` | `4 → 3` | `1 → 24` | Removed 2 phantom chapters scraped from p1 outline box (`參`, `肆` absent in 12p excerpt); added 4 missed prose seams; counted true 24 footnotes. |

---

## 2. Five Authentic 0-Char Real-World Scanned Books (`advice-22` #4 & `advice-23` A4)

Added **5 authentic 0-char real-world scanned books** (`56` pages total; **3 Korean**, 1 English/bilingual facing-page, 1 Simplified Chinese) to `corpus/v2/dev/`. Every PDF is verified at **`0` native text characters** via `pdftotext` (not rasterized digital PDFs) and has **zero overlap** with `corpus/v2/test/`, `corpus/v1/test-book/`, or `corpus/campaign/layer_c/`:

| `book_id` | Split | Lang | Pages | Native Chars | `gt_method` | Ch / TOC | `+S / -S` | Tbl / Fig / FN | Authentic Scan Characteristics |
|---|---|---|---:|---:|---|---:|---:|---:|---|
| `v2d_real_ko_pm_whitepaper_scan` | `dev-A` | `ko` | 12 | `0` | `visual_non_circular_v2.1` | 7 / 8 | 1 / 3 | 0 / 2 / 0 | 2007 Korean Gov whitepaper flatbed scan (`국회도서관`), scanner speckles, shaded footer rule, boxed summary, org charts, blank `여백` page. |
| `v2d_real_ko_butterfly_ws_scan` | `dev-A` | `ko` | 9 | `0` | `wikisource_human_proofread_v2.1` | 1 / 1 | 5 / 3 | 0 / 0 / 0 | 1947 Seok Joo-myung monograph scan (`朝鮮나비이름의由來記`), degraded ink & speckles, KO+Hanja+Latin binomials; Korean Wikisource `q>=3` GT + visual audit. |
| `v2d_real_zhs_hanzi1956_scan` | `dev-A` | `zh_hans` | 13 | `0` | `visual_non_circular_v2.1` | 4 / 4 | 0 / 1 | 3 / 0 / 0 | 1956 PRC State Council booklet scan (`汉字简化方案`), aged yellowed paper, stains, prose resolution + 3 dense 3-col simplification tables. |
| `v2d_real_ko_althusius_scan` | `dev-B` | `ko` | 12 | `0` | `visual_non_circular_v2.1` | 3 / 3 | 4 / 1 | 0 / 0 / 55 | Vintage SNU Library Canon flatbed thesis scan, page skew, faded Ch. II heading, KO+Hanja+German/French/Latin quotes, heavy footnotes, bottom library stamp. |
| `v2d_real_en_genzh_scan` | `dev-B` | `en` | 10 | `0` | `visual_non_circular_v2.1` | 5 / 14 | 0 / 4 | 0 / 0 / 5 | Yuen Ren Chao *General Chinese / 通字方案* facing-page EN/ZH vintage scan, skew, inline CJK examples, footnotes, non-stitch bilingual page pairs. |

### Authentic Korean Scan DPI Probe (`bench/research/hard_page_bench/ko_real_scans_manifest.json`)
Recorded **6 clean authentic 0-char Korean scan pages** (2 each from `pm_whitepaper` pp. 1, 4; `althusius` pp. 1, 10; `butterfly_ws` pp. 1, 5) with visually verified `oracle_blocks` so Phase 1 (`advice-23` A4) can test `muse-ember-1.1` vs `muse-spark-1.3` vs `muse-wonder-1.0` at `150 / 200 / 300 DPI` (`max_tokens=16384`).

---

## 3. Updated `dev-A` / `dev-B` Split (`corpus/v2/dev_split.json`)

| Split | Books | Physical / Logical Pages | `real_public` | KO Books | Scanned (`Authentic 0-char`) | `+Seams / -Seams` | Tables / Figs / FNs |
|---|---:|---:|---:|---:|---|---:|---:|
| **`dev-A`** (tuning & ablations) | **19** (`+3`) | 194 / 194 | 7 | 9 | 8 (`3` authentic) | 61 / 75 | 36 / 17 / 79 |
| **`dev-B`** (GATE-1 holdout) | **10** (`+2`) | 106 / 112 | **6** (`>=3`) | **5** (`>=3`) | 5 (`2` authentic) | 37 / 35 | 14 / 11 / 102 |
| **Total (`corpus/v2/dev/`)** | **29** (`+5`) | **300 / 306** | **13** | **14** (`48.3%`) | **13** (`5` authentic) | **98 / 110** | **50 / 28 / 181** |

- `advice-20` Condition 4 strictly satisfied on `dev-B`: `5 >= 3` KO books, `6 >= 3` `real_public` books, plus `2` authentic 0-char real scans (`althusius`, `genzh`).
- `split_sha256` / `split_definition_sha256`: `4d75fc4c7eeb7ab4596a64e314a3aa6abae626936770a39f4f6fd3e75801e75c`.

---

## 4. Long-Document Stress Tier (`corpus/v2/dev_long_manifest.json`, `advice-22` #3)

Catalogs **21 long documents / 2,449 pages** across 3 strictly non-sealed tiers:
1. **Tier 1 — Exposed `corpus/v1/test-book`** (`8` books / `247p`): full 7-tool competitor baselines recorded (`pdf_craft 64.31`, `unspine 62.53`, `mineru_standard 48.77`, `docling 46.49`, `mineru_flash 46.02`, `marker 45.70`, `pdftotext_pandoc 23.02` under `eval-ruler-v2.0`; ready for `eval-ruler-v2.1` re-index).
2. **Tier 2 — Layer C Long Books** (`5` books / `455p`): `c_ko_phwr_translate` (`31p`, `54.5s/p` pathology watch), `c_ko_medical_ai_guide` (`157p` KO), `c_en_game_of_life_scan` (`98p` EN scan), `c_ja_jnlp_jmteb` (`52p` JA), `c_zhs_citespace_guide` (`117p` ZH-Hans).
3. **Tier 3 — Layer A `100p+` Scale Stress PDFs** (`8` docs / `1,747p`, up to `492p` `NIST.SP.800-53r5`).

**Explicit Stress Invariants:** `dropped_pages == 0`, DSL text invariance `NES >= 0.995`, monotonic `h1..h3` heading & `nav.xhtml` integrity, `EPUBCheck 0 errors`, peak RSS `<= 250 MB` ARM64 streaming target (`<= 2048 MB` hard ceiling at `492p`), cost `<= $0.50`/book (`<= $0.25`/100p target), and `p99 <= 25s/p`.

---

## 5. Verification

- `cargo test -p unspine-eval`: **23 passed, 0 failed** (including new integration test `crates/unspine-eval/tests/corpus_v2_dev_truth.rs` validating **29/29** `corpus/v2/dev/*.truth.json` via `unspine_eval::load_book_truth`).
- `cargo clippy -p unspine-eval --all-targets -- -D warnings`: **0 warnings, 0 errors**.
- All 5 new authentic real-world scan PDFs verified `0` native text chars via `pdftotext`; `corpus/v2/test/` completely untouched; OSS hygiene grep `0` matches.
