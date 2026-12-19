# W2 Report — Layer B Multilingual Ground-Truth Corpus & Dev Baseline (`val-gt-accuracy`)

**Date:** 2026-12-19  
**Binary evaluated:** `./target/release/unspine` (`0.1.0`, no Rust edits made in `crates/` during this wave)  
**Split discipline:** `FROZEN_CAMPAIGN_B.sha256` generated and verified (`346/346 OK`, `0` untracked files in `test/`) **before** any `unspine` invocation. **Only `dev` was evaluated**; `test/` remains completely untouched and frozen.

---

## 1. Corpus Overview (`layer_b_manifest.json`)

- **Total:** **349 unique real documents**, **2,487 total pages** (target: `>= 300` docs, `>= 2,000` pages, `>= 40` docs per language).
- **Split (stratified by `(lang, source, mode)` with indivisible `book_group`):**
  - `dev`: **176 docs / 1,241 pages** (`79` digital-native, `97` scan)
  - `test`: **173 docs / 1,246 pages** (`77` digital-native, `96` scan)
  - **`book_group` overlap between `dev` and `test`:** **`0`**
- **Mode balance:** **156 digital-native docs (1,317p)** + **193 scanned/rasterized docs (1,170p)**.
- **Frozen lockfile:** `corpus/campaign/FROZEN_CAMPAIGN_B.sha256` — **346 SHA-256 entries** covering every file in `corpus/campaign/data/layer_b/test/` (`173` PDFs + `173` `.ground_truth.json`). Verified via both `shasum -a 256 -c FROZEN_CAMPAIGN_B.sha256` and `run_layer_b_eval.py`'s pre-flight integrity gate.
- **Git hygiene:** Raw PDFs, downloaded caches, and `.ground_truth.json` live under gitignored `corpus/campaign/data/layer_b/`. Only the reproducible fetcher, manifest, lockfile, eval runner, and this report are tracked.

### 1.1 Per-Language Breakdown

| Language | Total Docs | Total Pages | Digital Docs | Scan Docs | `dev` Docs | `test` Docs |
|---|---:|---:|---:|---:|---:|---:|
| `ko` | 68 | 668 | 35 | 33 | 35 | 33 |
| `en` | 72 | 447 | 46 | 26 | 36 | 36 |
| `ja` | 68 | 602 | 29 | 39 | 34 | 34 |
| `zh_hans` | 73 | 277 | 27 | 46 | 36 | 37 |
| `zh_hant` | 68 | 493 | 19 | 49 | 35 | 33 |
| **Total** | **349** | **2,487** | **156** | **193** | **176** | **173** |

### 1.2 Per-Source, License & Ground-Truth Provenance Breakdown

| Source | Languages | Verified License | GT Kind | Digital | Scan | Docs | Pages | `dev` / `test` |
|---|---|---|---|---:|---:|---:|---:|---:|
| `kdca_phwr` | `ko` | `CC-BY-4.0` | `publisher_html` (non-circular) | 22 | 12 | 34 | 375 | 17 / 17 |
| `wikisource_ko` | `ko` | `Public-Domain` | `wikisource_proofread` (`q>=3`) | 13 | 21 | 34 | 293 | 18 / 16 |
| `wikisource_ja` | `ja` | `Public-Domain` | `wikisource_proofread` (`q>=3`) | 7 | 39 | 46 | 426 | 23 / 23 |
| `wikisource_zh` | `zh_hant` (37), `zh_hans` (8) | `Public-Domain` | `wikisource_proofread` (`q>=3`) | 2 | 43 | 45 | 403 | 22 / 23 |
| `wikisource_en` | `en` | `Public-Domain` | `wikisource_proofread` (`q>=4`) | 13 | 1 | 14 | 154 | 7 / 7 |
| `omnidocbench` | `zh_hans` (39), `en` (16), `zh_hant` (13) | `OmniDocBench-Research-Only` | `human_annotated_layout` | 0 | 68 | 68 | 68 | 35 / 33 |
| `arxiv_latex` | `en` | `CC-BY-4.0` (verified on abs page) | `author_latex` (full 5–14p paper) | 22 | 0 | 22 | 257 | 11 / 11 |
| `olmocr_old_scans` | `en` | `ODC-BY-1.0` | `assertion_gt` (unit tests) | 0 | 6 | 6 | 6 | 3 / 3 |
| `olmocr_multi_column` | `en` | `ODC-BY-1.0` | `assertion_gt` (unit tests) | 3 | 1 | 4 | 4 | 2 / 2 |
| `olmocr_headers_footers` | `en` | `ODC-BY-1.0` | `assertion_gt` (unit tests) | 4 | 0 | 4 | 4 | 2 / 2 |
| `olmocr_table_tests` | `en` | `ODC-BY-1.0` | `assertion_gt` (unit tests) | 3 | 1 | 4 | 4 | 2 / 2 |
| `olmocr_long_tiny_text` | `en` | `ODC-BY-1.0` | `assertion_gt` (unit tests) | 1 | 1 | 2 | 2 | 1 / 1 |
| `zenodo_cc_by` | `ja` (22), `zh_hans` (26), `zh_hant` (18) | `CC-BY-4.0` (63), `CC-BY-ND-4.0` (2), `CC-BY-NC-ND-4.0` (1) | `dual_extracted_clean_pdf` | 66 | 0 | 66 | 491 | 33 / 33 |

### 1.3 Ground-Truth Integrity & Honesty Notes

- **263 docs / 1,976 pages** use **Tier-1 non-circular GT** (`publisher_html`, `wikisource_proofread`, `human_annotated_layout`, `author_latex`).
- **66 docs / 491 pages** (`zenodo_cc_by` across `ja`, `zh_hans`, `zh_hant`) lack author HTML/XML/LaTeX upstream, so they are honestly labeled `dual_extracted_clean_pdf` (accepted only when `pdftotext` and `pypdf` agree at length ratio `>= 0.72` and character-bigram F1 `>= 0.80`) and reported separately from Tier-1 GT.
- **20 docs / 20 pages** (`olmocr_*`) carry benchmark unit-test assertions (`present`, `absent`, `order`, `table` cells) rather than full-page transcripts, tagged `assertion_gt` and excluded from full-transcript CER aggregates.
- **License audit note:** Three Zenodo records matched `startswith("cc-by")` with non-derivative terms (`CC-BY-ND-4.0` ×2, `CC-BY-NC-ND-4.0` ×1). Raw files remain gitignored and unmodified for local evaluation only.
- **Known GT scope caveats surfaced on `dev`:**
  - `kdca_phwr` PDFs are **bilingual (KO + EN)** with an English section/metadata appended inside the PDF, while `phwr.org/journal/view.html?vmd=Full` supplies the **Korean-only** HTML body. Consequently, `pred_chars` is typically **3×–10× `gt_chars`** (e.g., `phwr_ko_digital_735`: `gt=492` vs `pred=4,942`; `phwr_ko_digital_358`: `gt=4,948` vs `pred=28,010`), inflating raw `CER` even when Korean extraction is good. **Cycle 2 action:** append the PHWR English HTML view (or slice PDFs to the Korean pages) before treating PHWR CER as a pure OCR metric.
  - Several `wikisource_ja` proofread pages (notably `ws_ja_ff57ba8c1c_p5_14`: `gt=207` vs `pred=986`; `ws_ja_ff57ba8c1c_p26_34`: `gt=601` vs `pred=1,306`) contain shorter proofread transcriptions than the visible text in the scanned PDF (e.g., sparse captions/layouts or omitted column text), inflating raw uncapped CER even when VLM OCR reads the Japanese accurately (`CritTok_F1 = 1.000`).
  - `omnidocbench` collected `39/40` `zh_hans` pages (1 candidate failed image/filter threshold), `16/16` `en`, and all `13/13` available `zh_hant` pages.
  - The 12 `kdca_phwr` scan PDFs are real publisher layouts rasterized at 165 DPI with subtle paper tint, Gaussian grain, and `0.85°–1.33°` deterministic skew (`0` embedded chars verified via `pdftotext`). All other 181 scan docs are genuine real-world scanned images (`omnidocbench`, `wikisource_*`, `olmocr_old_scans`).

---

## 2. Baseline `dev` Evaluation Results

### 2.1 Official Rust `unspine eval` — Full `dev` Offline Replay (`176/176` docs, `1,241` pages, `$0.0000`)

From `bench/campaign/outputs/layer_b/replay/unspine_eval_official.md`:

| Track | Docs | M1 Text | CER | CritTok | M2 Order | M3 Struct | M4 Table | M5 Fig | M6 EPUB | Core/90 | **Comp/100** | API $ | Mean ms | Binary Assert |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `unspine_replay` (`offline`) | 176/176 | 0.376 | 31.492* | 0.603 | 0.137 | 0.500 | 0.756† | 0.423 | 0.980‡ | 37.67 | **47.47** | $0.0000 | 6,809 | 174/176 |

\* Uncapped CER is dominated by `assertion_gt` docs with 0 body blocks (e.g., `olmocr_en_headers_footers_0200bfb45c`: `CER=744.0`).  
† `M4 Table = 0.756` equals `133/176` (the docs with **zero** GT tables scoring `1.0`). Across all **43 docs with GT tables** (`14` digital, `29` scan), offline replay recovered **0 HTML `<table>` elements** (`0.000` TEDS).  
‡ `M6 EPUB = 0.980` reflects warning deductions (`1.0 - 0.02 * warnings`); **`0/176` failed Tier-A validation**, and **35/35 (`100%`) passed W3C EPUBCheck 5.4.0** in the stratified Python check.

**Official `unspine eval` Core/90 by language (replay):** `en` `36.97` (`n=36`), `ja` `42.10` (`n=34`), `ko` `34.35` (`n=35`), `zh-Hans` `34.04` (`n=36`), `zh-Hant` `41.18` (`n=35`).

### 2.2 Detailed Python Diagnostics — Full `dev` Offline Replay vs Live VLM Subset

*Live VLM subset:* **30 stratified `dev` docs** (6 per language, 14 digital + 16 scan, capped to max 3 pages/doc, `UNSPINE_VISION_CONCURRENCY=1`, `3.0s` pacing, `.env` loaded at runtime; **`773,846` in / `112,008` out tokens, `$0.1317` total API cost, `$0.0044`/doc avg**). All **30/30** exited `0` and passed **W3C EPUBCheck 5.4.0** (`30/30`).

#### By Subset / GT Tier

| Track & Subset | Docs (OK) | CER Mean / Med | NES Mean | CritTok F1 | Order τ (matched / wtd) | H/F Leak | Table TEDS~ / Cell F1 (`n`) | NFD / Kangxi / PUA / FigPH | Dot Leader | EPUBCheck | Mean ms | API $ |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Replay: All `dev`** | 176 (176) | 31.33 / 1.000 | 0.349 | 0.603 | 0.365 / 0.089 | 13 / 364 | 0.000 / 0.000 (43) | 0 / 0 / 0 / 0 | 2 | 35 / 35 | 6,809 | $0.0000 |
| **Replay: Full-transcript GT** | 166 (166) | 0.795 / 1.000 | 0.361 | 0.618 | 0.375 / 0.088 | 6 / 342 | 0.000 / 0.000 (43) | 0 / 0 / 0 / 0 | 2 | 35 / 35 | 7,028 | $0.0000 |
| **Replay: Tier-1 non-circular** | 133 (133) | 0.981 / 1.000 | 0.213 | 0.562 | 0.231 / 0.052 | 0 / 257 | 0.000 / 0.000 (43) | 0 / 0 / 0 / 0 | 2 | 35 / 35 | 8,052 | $0.0000 |
| **Replay: `digital` only** | 79 (79) | 68.58 / 0.057 | 0.778 | 0.735 | 0.812 / 0.199 | 13 / 200 | 0.000 / 0.000 (14) | 0 / 0 / 0 / 0 | 2 | 14 / 14 | 3,442 | $0.0000 |
| **Replay: `scan` only** | 97 (97) | 1.000 / 1.000 | 0.000 | 0.495 | 0.000 / 0.000 | 0 / 164 | 0.000 / 0.000 (29) | 0 / 0 / 0 / 0 | 0 | 21 / 21 | 9,551 | $0.0000 |
| **Replay: `author_latex` (`en`)** | 11 (11) | 0.066 / 0.063 | 0.951 | 0.541 | 0.931 / 0.108 | 0 / 0 | 0.000 / 0.000 (7) | 0 / 0 / 0 / 0 | 1 | 7 / 7 | 4,663 | $0.0000 |
| **Replay: `dual_extracted` (Zenodo)** | 33 (33) | 0.044 / 0.032 | 0.956 | 0.844 | 0.953 / 0.232 | 6 / 85 | — (0) | 0 / 0 / 0 / 0 | 0 | — | 2,898 | $0.0000 |
| **Live VLM: All 30 docs** | 30 (30) | 25.71 / 0.347 | 0.616 | 0.783 | 0.900 / 0.457 | 8 / 36 | 0.530 / 0.387 (4) | 0 / 0 / 0 / 0 | 1 | 30 / 30 | 39,381 | $0.1317 |
| **Live VLM: Exact-page GT** | 26 (26) | 0.906 / 0.320 | 0.648 | 0.835 | 0.923 / 0.510 | 1 / 26 | 0.530 / 0.387 (4) | 0 / 0 / 0 / 0 | 1 | 26 / 26 | 41,494 | $0.1214 |
| **Live VLM: `digital` (14)** | 14 (14) | 54.29 / 0.076 | 0.637 | 0.689 | 0.857 / 0.378 | 7 / 12 | — (0) | 0 / 0 / 0 / 0 | 0 | 14 / 14 | 30,634 | $0.0496 |
| **Live VLM: `scan` (16)** | 16 (16) | 0.698 / 0.378 | 0.597 | 0.865 | 0.938 / 0.526 | 1 / 24 | 0.530 / 0.387 (4) | 0 / 0 / 0 / 0 | 1 | 16 / 16 | 47,033 | $0.0821 |

#### By Language — Offline Replay (`n=176`) vs Live VLM (`n=30`, 6/lang)

| Lang | Track | `n` | CER Mean / Med | NES Mean | CritTok F1 | Order τ (matched / wtd) | H/F Leak | Table TEDS~ (`n`) | EPUBCheck | Mean ms | API $ |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ko` | Replay | 35 | 1.334 / 1.000 | 0.400 | 0.547 | 0.474 / 0.096 | 0 / 151 | 0.000 (11) | 7 / 7 | 3,294 | $0.0000 |
| `ko` | **Live VLM** | 6 | 2.209 / 2.655* | 0.442* | 0.837 | **1.000** / 0.629 | 0 / 4 | — (0) | 6 / 6 | 32,157 | $0.0217 |
| `en` | Replay | 36 | 149.84 / 1.000 | 0.442 | 0.363 | 0.449 / 0.130 | 7 / 38 | 0.000 (13) | 7 / 7 | 3,883 | $0.0000 |
| `en` | **Live VLM** | 6 | 124.84 / 0.790* | 0.401 | 0.442 | 0.667 / 0.238 | **7 / 12** | 0.000 (1) | 6 / 6 | 36,273 | $0.0173 |
| `ja` | Replay | 34 | 0.693 / 1.000 | 0.307 | 0.842 | 0.303 / 0.073 | 4 / 15 | — (0) | 7 / 7 | 14,168 | $0.0000 |
| `ja` | **Live VLM** | 6 | 1.130 / 0.841* | 0.601 | **0.995** | **1.000** / 0.559 | 0 / 0 | — (0) | 6 / 6 | 44,079 | $0.0364 |
| `zh_hans` | Replay | 36 | 0.657 / 1.000 | 0.343 | 0.443 | 0.337 / 0.094 | 2 / 133 | 0.000 (15) | 7 / 7 | 2,700 | $0.0000 |
| `zh_hans` | **Live VLM** | 6 | **0.144 / 0.089** | **0.856** | 0.863 | **1.000** / 0.604 | 0 / 11 | **0.750** (2) | 6 / 6 | 32,600 | $0.0263 |
| `zh_hant` | Replay | 35 | 0.750 / 1.000 | 0.250 | 0.837 | 0.257 / 0.052 | 0 / 27 | 0.000 (4) | 7 / 7 | 10,411 | $0.0000 |
| `zh_hant` | **Live VLM** | 6 | **0.222 / 0.207** | **0.779** | 0.779 | 0.833 / 0.253 | 1 / 9 | **0.619** (1) | 6 / 6 | 51,795 | $0.0299 |

\* `ko` live VLM includes 4/6 bilingual PHWR PDFs against KO-only HTML GT (the 2 Wikisource KO docs scored `nes=0.793` scan and `nes=0.979` digital!). `en` live VLM includes 2 `assertion_gt` docs (`olmocr_en_headers_footers_0200bfb45c` `CER=744.0`) + 1 degraded fallback (`odb_en_academic_liter_5b0636ee741c` `nes=0.000`). `ja` live VLM includes 3 sparse-GT historical scans (`CritTok_F1=0.995` overall; the 2 Zenodo JA docs scored `nes=0.977` and `nes=0.953`!).

**Hygiene highlights (both tracks):** **`0`** NFD Hangul jamo leaks, **`0`** Kangxi radical leaks, **`0`** PUA/`U+FFFD` leaks, **`0`** `{{FIGURE:...}}` placeholder leaks, **`0`** TC→SC drift across all 6 `zh_hant` live VLM docs, and **100% EPUBCheck 5.4.0 pass** (`35/35` replay sample + `30/30` live VLM).

### 2.3 Notable Live VLM Highlights (Real Scans)

- `ws_zh_hans_c1afbf462f_p1_7` (`zh_hans` scan, 3p): `CER=0.036`, `NES=0.965`, `ro_w=0.958`
- `ws_zh_hant_9496b46364_p31_37` (`zh_hant` scan, 3p): `CER=0.045`, `NES=0.955` (spread-split `3->6`, `112.2s`, `$0.0101`)
- `odb_zh_hans_academic_liter_14c6a4472f5f` (`zh_hans` scan, 1p): `CER=0.105`, `NES=0.895`, `ro_w=0.846`, table `TEDS~=0.61`
- `odb_zh_hans_book_6bb780c3516b` (`zh_hans` scan, 1p): `CER=0.298`, `NES=0.702`, **table `TEDS~=0.89`, `cell_f1=0.78`**, `hf_leak=0/7`
- `ws_ko_2330785d95_p41_49` (`ko` scan, 3p): `CER=0.222`, `NES=0.793`
- `ws_en_ad5ed4d354_p2_12` (`en` scan, 3p): `CER=0.315`, `NES=0.792`, `ro_w=1.000`
- `zenodo_zh_hant_23170435` (`zh_hant` digital, 3p): `CER=0.003`, `NES=0.998`
- `ws_ko_850c118e4c_p10_18` (`ko` digital, 3p): `CER=0.021`, `NES=0.979`
- `zenodo_ja_10795806` (`ja` digital, 3p): `CER=0.023`, `NES=0.977`
- `zenodo_ja_21311185` (`ja` digital NativeFast, 3p): `CER=0.047`, `NES=0.953`, `$0.0000`, `3.15s`

---

## 3. Open-Coding Failure Modes Found on `dev`

| # | Failure Mode | Severity | Affected `dev` Doc IDs | Observed Evidence & Root Cause |
|---|---|---|---|---|
| 1 | **Silent empty `Tr=3`/OCR'd PDFs claiming `native_match`** | **High** | `ws_en_791bc91964_p1_11`, `ws_en_c26ede7327_p5_16`, `ws_ja_ff57ba8c1c_p5_14`, `ws_ja_ff57ba8c1c_p26_34`, `ws_ja_ff57ba8c1c_p45_54`, `olmocr_en_long_tiny_text_fbc31b9ed7`, `olmocr_en_table_tests_8cf96ad53b` | In offline replay, all 7 PDFs emit full-page raster `<figure><img>` with **0 extracted text chars**, yet report `char_check_basis=native_match`, `caveats=[]`, and `dc:language=en` (even for Japanese!). Preflight trusted the invisible `Tr=3` OCR layer, then the `Tr=3` sanitizer dropped all text without re-routing to VLM or warning. (Live VLM correctly escalated `ws_ja_ff57ba8c1c_p5_14` and `p26_34` to `scan_unverified` and recovered Japanese text cleanly.) |
| 2 | **Systematic `dc:language` misclassification** | **High** | Replay: **11/11** `phwr_ko_digital_*` (`1071`, `1085`, `358`, `735`, `750`, `773`, `784`, `827`, `915`, `937`, `939`) → `en`; `zenodo_zh_hans_13846323` & `zenodo_zh_hant_25400661` → `ja`; 3× `ws_ja_ff57ba8c1c_*` → `en`. Live VLM: `ws_zh_hans_c758cc4a10_p38_42` → `zh-Hant`; `odb_zh_hant_exam_paper_1029688ad100` → `zh-Hans`. | Bilingual KO+EN academic/gov PDFs flip to `dc:language=en` (100% of KO PHWR digital docs!); Simplified/Traditional Chinese pages misclassify against each other or as `ja` (affecting CJK typography, font fallback, vertical/horizontal defaults, and TC/SC drift checks). |
| 3 | **Zero HTML table reconstruction in native/offline mode** | **High** | All **14/14** digital table docs (`arxiv_en_2612_{21330,22744,26269,28814,28930,29261,29285}v1`, `phwr_ko_digital_{1071,1085,358,773,784,827,937}`) | Every single digital-native doc with GT tables emitted **`epub_tables=0`** (`TEDS~=0.00`) in replay. By contrast, live VLM recovered tables on 3/3 non-degraded scanned table docs (`TEDS~ = 0.61–0.89`). Native PDF extraction path lacks table-grid reconstruction. |
| 4 | **Degraded VLM fallback produces empty body while passing EPUBCheck** | **High** | Live VLM: `odb_en_academic_liter_5b0636ee741c` (`en/scan/1p`) | Took **66.4s**, cost `$0.0003`, ended in `degraded_pages=1/1` (`pending_review`), emitted only filename title twice (`pred_len=69`), `CER=1.000`, `NES=0.000`, `TEDS~=0.00`, yet `epubcheck=True`. Needs faster timeout/retry or fallback OCR plus stricter `non_empty_content` check so stub title blocks never pass. |
| 5 | **2-column reading-order interleaving, mid-sentence footer splice & space drops** | **Med-High** | `phwr_ko_digital_358`, `phwr_ko_digital_784` | Right-column text and running footer spliced directly inside left-column sentences (`"Public Health Wkly Rep 2024;17:455-69. est to declare ."`), and reference words concatenated (`"reventiondisease"`, `"KoreaAgencyDisease"`, `"anceinfluenzareport"`). |
| 6 | **Header/Footer leak (higher on live VLM for `olmocr_headers_footers`)** | **Med** | Live VLM: `olmocr_en_headers_footers_0200bfb45c` (`7/10` leaked, up from `1/10` in replay!), `odb_zh_hant_exam_paper_1029688ad100` (`1/5`). Replay: `olmocr_en_headers_footers_42f34a7486` (`6/9`), `zenodo_ja_23306571` (`4/3`), `zenodo_zh_hans_13846323` (`1/11`), `zenodo_zh_hans_13846385` (`1/9`). | Single-page spec sheets/headers and non-repeating banners evade multi-page H/F repetition detectors; VLM transcription emits header labels literally (`PRODUCT SPECIFICATIONS Date: 2019–03–15`). |
| 7 | **Duplicate page-1 heading/title emission** | **Med** | `ws_ja_ff57ba8c1c_p5_14`, `ws_ja_a373e4a3f3_p111_116`, `odb_en_academic_liter_5b0636ee741c`, `olmocr_en_headers_footers_0200bfb45c`, `phwr_ko_digital_735` (`"질병 통계 질병 통계"`), `phwr_ko_digital_358` (`"정책 보고 정책 보고"`) | Synthesized chapter title/banner appears twice back-to-back in XHTML output, inflating CER and degrading reader UX. |
| 8 | **False-positive spread splitting on 4:3 slides / near-square scans** | **Med** | Confirmed FP: `odb_en_ppt2pdf_fdf076396d71` (`684×513`, ratio `1.33`, `1→2p`), `olmocr_en_old_scans_99fcb20615` (`2344×1921`, ratio `1.22`, `1→2p`, `asr=0.12`). Legit 2-up spreads (verified landscape): `ws_ja_3e079b4ee7_*` (`1161×801`, `10→20p`, `56–59s` in replay), `ws_ja_4a27a14c20_*` (`840×594`, `10→20p`), `ws_zh_hant_9496b46364_*` (`672×562`, `10→20p`, `112s` live VLM). | Spread detector splits 4:3 PowerPoint slides and low-aspect scans without checking for a central gutter/spine seam, doubling page count and VLM cost. (19/176 replay docs changed page count.) |
| 9 | **Raw LaTeX leaked into EPUB prose** | **Low-Med** | Live VLM: `odb_zh_hant_exam_paper_1029688ad100` | Outputs literal `\operatorname{Var}(2X+a^2)=8\opera...` in body prose rather than MathML or readable math rendering. |
| 10 | **`zero_dot_leaders` false/edge positives & H1→H3 jumps** | **Low** | Dot leaders: replay `arxiv_en_2612_28814v1` (`"the middle .... Embedding]"`), `ws_en_4fc0163789_p49_60` (`"Ordinance No. .... Entitled"`); live VLM `ws_ko_2330785d95_p41_49`. Heading jumps: `29/176` replay docs emit `H1 -> H3`. | Legitimate inline ellipses/blank placeholders (`....`) trip the `\.{4,}` assertion, and `29/176` chapters skip `H2`. |
| 11 | **Offline replay latency on dense scanned spreads** | **Low** | `ws_ja_3e079b4ee7_p11_20` (`59.1s`), `ws_ja_8345f317f6_p31_40` (`56.7s`), `ws_zh_hant_9496b46364_p21_30` (`44.4s`) | 10-page scanned books split to 20 pages take `~2.2–3.0s/page` purely in local preflight/image processing before any VLM call. |

---

## 4. Reproducibility & Artifacts

- Corpus builder: `corpus/campaign/fetch_layer_b_groundtruth.py`
- Corpus manifest: `corpus/campaign/layer_b_manifest.json` (`349` docs, `2,487` pages)
- Frozen lockfile: `corpus/campaign/FROZEN_CAMPAIGN_B.sha256` (`346` SHA-256 entries, all `OK`)
- Dev eval runner: `bench/campaign/run_layer_b_eval.py`
- Raw outputs (gitignored): `bench/campaign/outputs/layer_b/{layer_b_eval_summary.json,replay/,live_vlm/}`
- Re-verify lockfile anytime: `cd corpus/campaign && shasum -a 256 -c FROZEN_CAMPAIGN_B.sha256`
