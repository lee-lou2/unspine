# Cycle 2 (`2cad6b3`) Final Live VLM Evaluation — Layer B Stratified 60-Doc Real-World `test`

> **Mode:** **LIVE VLM ONLY** (`--preset balanced`, `UNSPINE_VISION_CONCURRENCY=1`, `4.0s` pacing between docs, fresh cache `bench/campaign/raw/layer_b_test_live_cache/`).  
> **Scope Isolation:** Strictly separated from offline results (`bench/campaign/outputs/layer_b_c2_test/` untouched) and from synthetic `controlled_experiment` suites.  
> **Integrity Check:** `corpus/campaign/FROZEN_CAMPAIGN_B.sha256` verified **`346/346 OK`** before selection. Zero Rust edits in `crates/`.  
> **Outputs:** `bench/campaign/outputs/layer_b_c2_test_live/` · EPUBCheck JSONs: `bench/campaign/raw/layer_b_test_live_epubcheck/` · Slices & aligned GT: `bench/campaign/raw/layer_b_test_live_slices/`.  
> **Binary:** `./target/release/unspine` at commit **`2cad6b3`** (configured live VLM + Decisions endpoints loaded at runtime from `.env`).

---

## 1. Executive Scorecard (`60` Stratified Hard Real-World Docs, `12` per Language)

| Metric | Value | Notes |
|---|---:|---|
| Docs selected / converted (`exit=0`) | **`60 / 60 (100.0%)`** | `12` each: `en`, `ko`, `ja`, `zh_hans`, `zh_hant` |
| W3C **EPUBCheck 5.4.0** pass (0 FATAL/ERROR) | **`60 / 60 (100.0%)`** | Zero fatal/error issues across all 60 EPUBs |
| Input PDF pages (after slicing `>3p` to first `3p`) | **`146`** | Expanded via 2-up spread splitting to **`150+`** logical pages |
| Live VLM pages / `NativeFastPath` pages | **`135` / `15`** | Inside target `[130, 170]` live VLM page budget |
| Degraded pages (`degraded_pages`) | **`7 / 146 (4.8%)`** | 5 `raster_fallback` + 2 `vlm_length_exhausted` (see §5) |
| **Total API Cost (USD)** | **`$0.324904`** | **`$0.002407` / VLM page** (`$0.005415` / doc) |
| Convert time (excl. pacing) / Wall time | `3,453.0s` / `3,793s` | **`23.65s` / PDF page** (`25.58s` / VLM page; `25.98s` wall incl. 4s pacing) |
| Official `unspine eval` **Core/90 / Comp/100** (`n=56` aligned) | **`58.69` / `68.62`** | `M1=0.657`, `CritTok=0.713`, `M2=0.524`, `M3=0.523`, **`M4=0.813`**, `M5=0.839`, **`M6=0.992`** |
| Doc-level **Prose CER / NES** (`n=53` aligned w/ blocks) | Median **`0.209` / `0.792`** | Mean `1.160` / `0.655` (skewed by Wikisource partial-GT & bilingual PHWR; see §4) |
| Exact 1-page **ODB Table Docs** (`n=9`) | **`M4 TEDS = 0.728`** | `CER=0.450`, `CritTok=0.790`, `Core/90=57.74`, `M6=1.000`, `7/9` assert |
| Matched-block **Reading Order Kendall `τ`** (`n=42`) | **`0.9658`** | `ko=1.0000`, `zh_hant=0.9844`, `ja=0.9815`, `en=0.9484`, `zh_hans=0.9436` |
| **Unicode Integrity (NFD / Kangxi / TC→SC drift)** | **`0 / 0 / 0` (60/60 clean)** | Zero composable NFD, zero Kangxi residuals, zero TC→SC drift across all 60 EPUBs |
| **H/F Noise Leaks** | **`6 / 60` docs (`16 / 175` items)** | `10/16` concentrated in single `olmocr_en_headers_footers_34e2361c1a` |
| Official `unspine eval` Assertions (`n=56`) | **`45 / 56`** | `8` `noteref_bijection`, `2` `zero_dot_leaders`, `1` both (see §5) |

---

## 2. Results by Language (Strictly Live VLM)

| Lang | Docs | PDF p | VLM p | NF p | EC 5.4.0 | Deg | API USD | Median/Mean NES\* | Mean CER\* | CritTok\* | Kendall `τ` | `unspine eval` Core/90† | NFD / KX / TC→SC | H/F Leak Docs |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `en` | 12 | 24 | 21 | 1 | 12/12 | 1 | `$0.0442` | `0.760` mean | 0.434 | 0.544 | `0.9484` (`9`) | **66.45** (`12`) | `0 / 0 / 0` | 1 |
| `ko` | 12 | 34 | 24 | 8 | 12/12 | 4 | `$0.0635` | `0.367` mean | 2.423 | 0.575 | **`1.0000`** (`4`) | 50.78 (`8`) | `0 / 0 / 0` | 0 |
| `ja` | 12 | 36 | 42 | 2 | 12/12 | 1 | `$0.0907` | **`0.776`** mean | 1.824 | **`0.920`** | **`0.9815`** (`10`) | 57.56 (`12`) | `0 / 0 / 0` | 0 |
| `zh_hans` | 12 | 26 | 25 | 2 | 12/12 | 0 | `$0.0689` | `0.733` mean | **`0.269`** | 0.660 | `0.9436` (`12`) | **63.10** (`12`) | `0 / 0 / 0` | 2 |
| `zh_hant` | 12 | 26 | 23 | 2 | 12/12 | 1 | `$0.0575` | `0.553` mean | 1.149 | 0.728 | **`0.9844`** (`7`) | 52.93 (`12`) | `0 / 0 / 0` | 3 |
| **Total** | **60** | **146** | **135** | **15** | **60/60** | **7** | **`$0.3249`** | **`0.655` (`0.792` med)** | **1.160 (`0.209` med)** | **0.699** | **`0.9658`** (`42`) | **58.69** (`56`) | **`0 / 0 / 0`** | **6** |

*\*Doc-level prose CER/NES/CritTok exclude `tables` and unaligned `phwr_ko_scan_*` slices (`n=4`, lacking `block.page` in frozen GT) and empty-block `olmocr` assertion fixtures (`n=2`).*  
*†Official `unspine eval` covers `56` page-aligned docs (`ko` excludes the `4` unaligned `phwr_ko_scan_*` slices). Raw official `unspine eval` mean CER reads `83.976` (and `204.008` on the 16 1-page subset) solely because the 2 assertion-only `olmocr` fixtures (`headers_footers`, `table_tests`) have `blocks: []` (`gt_len = 0` → `dist / 1 ≈ 1,600` per doc).*

---

## 3. Results by Source Category

| Source | Docs | PDF p | VLM p | EC 5.4.0 | Deg | Mean NES | Mean CER | H/F Leak Docs | Notes |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `zenodo` | 8 | 24 | 18 | **8/8** | **0** | **`0.832`** | **`0.171`** | 1 | Cleanest academic/scan recovery across JA/ZH |
| `ws` (Wikisource) | 30 | 90 | 92 | **30/30** | 1 | **`0.700`** | 1.548 | **0** | Auto-split 2-up JA spreads (`vlm=6` on 2 docs, `5` on 1); mean CER skewed by partial GT on `ws_ja_347b16c434_p26_35` |
| `odb` (OmniDocBench) | 12 | 12 | 12 | **12/12** | 1 | 0.590 | 0.410 | 4 | Exact 1-page GT; **`M4 TEDS = 0.728`** on 9 table docs (`en 75.01`, `zh-Hans 53.80`, `zh-Hant 51.48`) |
| `phwr` (KDCA) | 6 | 16 | 12 | **6/6** | 4 | 0.225 | 3.384 | **0** | 2 digital bilingual docs + 4 real scans (`mb` matched blocks: `2/35`, `14/49`, `17/47`, `20/48` on 3p slices of 13–16p PDFs) |
| `olmocr` | 4 | 4 | 1 | **4/4** | 1 | 0.123 | 1.764 | 1 | 1 `NativeFast` multi-col, 1 `FixedLayoutRaster` old handwritten letter, 1 `raster_fallback` table test, 1 H/F leak (`10/12`) |

### Exact 1-Page ODB Table Docs (`n=9`, `eval_odb_tbl.md`)

| Doc ID | Lang | Pred / GT Tables | NES | CER | Degraded |
|---|---|---:|---:|---:|---:|
| `odb_en_book_dd9f040b3b74` | `en` | 2 / 3 | **0.962** | **0.038** | 0 |
| `odb_zh_hant_book_0efde9ca3260` | `zh_hant` | 1 / 1 | **0.946** | **0.054** | 0 |
| `odb_en_academic_liter_3385ce347000` | `en` | 2 / 2 | **0.848** | **0.152** | 0 |
| `odb_zh_hans_academic_liter_4e709623116f` | `zh_hans` | 1 / 1 | **0.725** | 0.275 | 0 |
| `odb_zh_hant_research_repor_e728d9bef2d4` | `zh_hant` | 2 / 1 | 0.578 | 0.422 | 0 |
| `odb_zh_hans_exam_paper_af0a79c87eac` | `zh_hans` | 3 / 3 | 0.482 | 0.518 | 0 |
| `odb_zh_hans_newspaper_8360f15ffbe5` | `zh_hans` | 2 / 3 | 0.380 | 0.620 | 0 |
| `odb_zh_hans_colorful_textb_752ef6c4b394` | `zh_hans` | 2 / 2 | 0.180 | 0.824 | 0 |
| `odb_zh_hant_research_repor_0da5ee88f572` | `zh_hant` | 0 / 2 | 0.000 | 1.000 | 1 (`raster_fallback`) |

---

## 4. Separating True Product Failures from GT/Slice Artifacts

| Outlier Doc | Apparent CER | Forensic Classification | Evidence |
|---|---:|---|---|
| `ws_ja_347b16c434_p26_35` | `20.09` | **GT incompleteness** (not a model bug) | Unspine transcribed all 3 Meiji gazette pages cleanly (`3,300` chars); frozen `page<=3` GT holds only `2` blocks (`152` chars). |
| `ws_ko_b87a882c70_p1_8` | `8.46` | **GT table-exclusion + `NativeFastPath`** | Clean Supreme Court PDF routed to `NativeFastPath` (`$0.00`, `2.4s`), emitting `2,044` chars incl. metadata table cells excluded from GT prose (`215` chars). |
| `phwr_ko_digital_691` / `671` | `3.42` / `3.35` | **Bilingual GT + real `vlm_length_exhausted`** | Page 1 KO is clean; Page 2 English translation (`~2,060` chars vs KO-only GT `459` chars) hit **`vlm_length_exhausted` → `NativeFastPath`** (`deg=1` each), and `691` labeled `dc:language=en`. |
| `ws_zh_hant_4e395793d3_p4_11` | `7.66` | **Real TOC / dot-leader bugs** + partial GT | Dropped leading `一` on vertical TOC (`一八七二年` → `八七二年`, `一八八二年` → `八八二年`), emitted raw dot leaders (`…………………………`), duplicated `目錄` and a TOC row. |
| `olmocr_en_old_scans_5808765c72` | `1.00` | **Planned `FixedLayoutRaster` (image-only)** | Handwritten letter scan routed to `FixedLayoutRaster` (`fixed_raster_pages=1`, `state=pending_review`, `p_complete=0.125`, `fidelity=0.82/4.0`); visually preserved, no text layer. |
| `odb_zh_hant_research_repor_0da5ee88f572` | `1.00` | **Real `raster_fallback`** | Dense cash-flow financial table exhausted VLM repair (`vlm=0, deg=1`, image-only fixed-layout EPUB). |
| `ws_ko_f7e31e2235_p31_39` | `0.81` | **Real truncation + `dc:language` mismatch** | *Samguk Yusa* Classical Hanja inside Korean Wikisource emitted `opf_lang=zh-Hant` and stopped at `625` chars vs `106` GT blocks (`2,806` chars). |

---

## 5. Degraded Pages, Assertion Failures & Cycle 3 Priorities

### Degraded Pages (`7 / 146`)
1. `phwr_ko_scan_344` (`p.2`, `p.3`): `raster_fallback` (`262.5s`, `$0.0039`).
2. `olmocr_en_table_tests_663e413deb` (`p.1`): `raster_fallback` (`118.9s`, `$0.0003`).
3. `odb_zh_hant_research_repor_0da5ee88f572` (`p.1`): `raster_fallback` (`127.7s`, `$0.0005`).
4. `ws_ja_7b14953d71_p1_10` (`p.2`): `raster_fallback` (`136.8s`, `$0.0120`, 5 logical spread pages).
5. `phwr_ko_digital_671` (`p.2`) & `phwr_ko_digital_691` (`p.2`): `vlm_length_exhausted` → `NativeFastPath` (`97.2s`, `91.9s`).

### Official Assertion Misses (`11 / 56` aligned docs)
- **`noteref_bijection` (9 docs):** `odb_zh_hans_colorful_textb_752ef6c4b394`, `odb_zh_hant_historical_doc_bc640a7c2700`, `odb_zh_hant_research_repor_0da5ee88f572`, `ws_ja_347b16c434_p8_13`, `ws_ko_805106dfda_p6_13`, `ws_ko_f7e31e2235_p31_39`, `ws_zh_hans_d0e1abb02c_p1_5`, `ws_zh_hant_4e395793d3_p4_11`, `zenodo_zh_hans_13846576`.
- **`zero_dot_leaders` (3 docs, all vertical Traditional Chinese Wikisource TOCs):** `ws_zh_hant_10d686158c_p4_8`, `ws_zh_hant_4e395793d3_p4_11`, `ws_zh_hant_97419077a1_p4_9`.

### Top 5 Cycle 3 Action Items
1. **Strip dot leaders (`…{3,}` / `·{4,}`) & guard vertical TOC `一` drops:** eliminates all 3 `zero_dot_leaders` failures on vertical Traditional Chinese books.
2. **Fix `vlm_length_exhausted` on dense bilingual PDF pages (`phwr_ko_digital_671`/`691`):** raise/chunk dense-page output budget or fall back cleanly before spending ~90s.
3. **Orphan footnote / `noteref` linker:** single largest remaining assertion failure (`9/56` on real-world Layer B, matching D-1).
4. **English/mixed header-footer detector (`olmocr_en_headers_footers_34e2361c1a`, `10/12` leaks):** single-page documents lack cross-page repetition signals and need stronger margin-band geometric/semantic filtering.
5. **Evaluation harness guard:** skip `CER` division (or compute `N/A`) when `gt_blocks` is empty on assertion-only `olmocr` fixtures so raw mean CER is not inflated to `83.976` / `204.008`, and annotate `phwr_ko_scan_*` blocks with page numbers in a future corpus revision.
