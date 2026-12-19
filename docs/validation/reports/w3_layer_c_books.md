# Layer C Real Book-Scale Validation Report (`w3_layer_c_books`)

> **Scope**: 38 unique real full books/monographs/theses/manuals/reports (**3,478 pages**, 21–287p each) across `ko`, `en`, `ja`, `zh_hans`, `zh_hant` — zero overlap with `corpus/v1/test-book/` (8 books) or `corpus/v1/dev-book/` (3 PDFs).
> **Split Integrity**: `test` (19 books, 1,954p) was frozen in `corpus/campaign/FROZEN_CAMPAIGN_C.sha256` (38 entries: 19 PDFs + 19 `.book_truth.json`, verified 38/38 `OK`) **before** any evaluation ran. All runs, inspections, and open-coded diagnoses below were performed strictly on `dev` (19 books, 1,524p).
> **No Rust files in `crates/` were edited during this wave.**

## 1. Corpus Summary

| Dimension | Breakdown |
|---|---|
| Total | **38 books · 3,478 pages** (`21–287p/book`) |
| Split | `dev`: **19 books (1,524p)** · `test` (frozen): **19 books (1,954p)** |
| Languages | `ko`: 8 (701p) · `en`: 8 (907p) · `ja`: 8 (693p) · `zh_hans`: 7 (443p) · `zh_hant`: 7 (734p) |
| Long books (`>=80p`) | **13 books** (6 `dev`: 98–287p · 7 `test`: 152–258p) |
| Scanned books | **6 books** (`3 real_scan`: `c_en_game_of_life_scan` 98p, `c_en_kybalion_scan` 232p, `c_ja_nanzan_verb_scan` 21p image-only · `3 rasterized_scan` 180 DPI skewed 0-char: `c_ko_phwr_korglass_scan` 25p, `c_zhs_nmt_manual_scan` 36p, `c_zht_bureaucracy_scan` 34p) |
| Special defect | **1 broken-CMap PDF**: `c_zhs_cpp_design` (`digital_broken_cmap`, Latin/punctuation ToUnicode shifted into `U+6210..U+6280`) |
| Licenses | 33 CC BY 4.0 · 3 CC BY-SA 4.0 · 2 US Public Domain (1908, 1925) |
| Freeze lock | `corpus/campaign/FROZEN_CAMPAIGN_C.sha256` (**38/38 OK**) |
| Reproducer | `python3 corpus/campaign/fetch_layer_c_books.py` · `python3 bench/campaign/run_layer_c_books.py --mode {offline,live} --split dev` |

### Note on Ground-Truth Provenance & Vacuous Metrics
- `expected_chapters` uses native PDF `/Outlines` (filtered to `page <= max_pages`, boilerplate removed) when available, else language-aware heading regexes or visually curated titles (for `c_ja_nanzan_verb_scan`, `c_zhs_cpp_design`, `c_ko_phwr_measles`, and the two IA English scans).
- For `rasterized_scan` books, `.book_truth.json` is captured from the authoritative digital PDF **before** rasterization; Pillow embeds timestamps inside scan PDF headers, so freshly regenerated scan PDFs will have different SHA-256 hashes than `FROZEN_CAMPAIGN_C.sha256`.
- `c_ja_nanzan_verb_scan` (real 0-char image-only scan) and `c_zhs_cpp_design` (shifted-CMap PDF) intentionally keep `reference_text_pages: []` and `sample_cross_page_seams: []` rather than using garbage OCR/CMap text as ground truth. Because `unspine eval-book` returns `1.0` for empty `expected_chapters`, `sample_cross_page_seams`, or `reference_text_pages`, raw `Book Comp/100` includes vacuous `1.0` terms on those rows; actual non-vacuous structural counts are shown in Sections 3 and 4.
- `min_expected_tables` / `min_expected_figures` use guarded unique numbered caption counts (1–199) and `expected_footnotes` is a conservative marker regex estimate (`*`, `†`, `‡`, `§`, `※`, `[n]`).

## 2. Full 38-Book Layer C Catalog

`★` marks the 5 diverse `dev` books (1 per language, 21–39p) used for the rate-limited live VLM run.

| `book_id` | Split | Lang | Pages | PDF Size | Mode | License | Source / Publisher | Ch | Fig/Tbl/FN~ | Seams/Ref |
|---|---|---|---:|---:|---|---|---|---:|---:|---:|
| `c_ko_phwr_measles` ★ | dev | `ko` | 28 | 1.07 MB | digital | CC BY 4.0 | KDCA 질병관리청 (PHWR Vol.19 No.45, 2026) | 7 | 3/1/2 | 1/5 |
| `c_ko_prospect_thesis` | dev | `ko` | 27 | 0.71 MB | digital | CC BY 4.0 | 청주대학교 대학원 (Zenodo 8309280) | 4 | 1/5/0 | 6/5 |
| `c_ko_medical_ai_guide` | dev | `ko` | 157 | 30.97 MB | digital | CC BY 4.0 | Zenodo 22339326 (2026) | 8 | 12/102/21 | 6/5 |
| `c_ko_phwr_korglass_scan` | dev | `ko` | 25 | 8.73 MB | rasterized_scan | CC BY 4.0 | KDCA 질병관리청 (PHWR Vol.19 No.44, 2026) | 0 | 3/4/0 | 0/5 |
| `c_ko_phwr_translate` | test | `ko` | 31 | 1.15 MB | digital | CC BY 4.0 | KDCA 질병관리청 (PHWR Vol.19 No.45, 2026) | 7 | 3/3/1 | 3/5 |
| `c_ko_dna_whitepaper` | test | `ko` | 47 | 0.46 MB | digital | CC BY 4.0 | Zenodo 17963127 | 14 | 1/3/7 | 6/5 |
| `c_ko_kcoc_accountability` | test | `ko` | 152 | 2.52 MB | digital | CC BY 4.0 | KCOC (Zenodo 21333257) | 18 | 3/41/6 | 6/5 |
| `c_ko_kcoc_ngo_report` | test | `ko` | 234 | 2.25 MB | digital | CC BY 4.0 | KCOC / KOICA (Zenodo 21332887) | 6 | 0/0/11 | 6/5 |
| `c_en_harness_handbook` ★ | dev | `en` | 29 | 1.46 MB | digital | CC BY 4.0 | arXiv:2607.13285 | 10 | 6/4/36 | 6/5 |
| `c_en_llm_sem` | dev | `en` | 48 | 0.67 MB | digital | CC BY 4.0 | arXiv:2612.27941 | 15 | 3/16/0 | 6/5 |
| `c_en_rough_set_handbook` | dev | `en` | 159 | 2.07 MB | digital | CC BY 4.0 | arXiv:2604.19794 | 7 | 0/2/99 | 6/5 |
| `c_en_game_of_life_scan` | dev | `en` | 98 | 4.73 MB | real_scan | Public Domain (1925) | Florence Scovel Shinn / Internet Archive (US Public Domain) | 10 | 0/0/0 | 6/5 |
| `c_en_gazemem` | test | `en` | 30 | 4.24 MB | digital | CC BY 4.0 | arXiv:2612.14510 | 11 | 5/4/64 | 6/5 |
| `c_en_forging_obstacles` | test | `en` | 53 | 1.14 MB | digital | CC BY 4.0 | arXiv:2612.27975 | 12 | 13/18/51 | 6/5 |
| `c_en_claude_code_handbook` | test | `en` | 258 | 2.45 MB | digital | CC BY 4.0 | arXiv:2608.26742 | 11 | 7/35/25 | 6/5 |
| `c_en_kybalion_scan` | test | `en` | 232 | 14.79 MB | real_scan | Public Domain (1908) | Three Initiates / Internet Archive (US Public Domain) | 15 | 0/0/3 | 6/5 |
| `c_ja_nanzan_verb_scan` ★ | dev | `ja` | 21 | 5.54 MB | real_scan | CC BY 4.0 | 南山言語科学 第12号 (2017) / Zenodo 5095171 | 4 | 0/3/14 | 0/0 |
| `c_ja_fin_exclusion_wp` | dev | `ja` | 42 | 1.00 MB | digital | CC BY-SA 4.0 | Zenodo 16963317 | 14 | 0/0/0 | 6/5 |
| `c_ja_jnlp_jmteb` | dev | `ja` | 52 | 4.02 MB | digital | CC BY 4.0 | 自然言語処理 Vol.33 No.4 / J-STAGE (2026) | 0 | 17/18/0 | 6/5 |
| `c_ja_statistics_1886` | dev | `ja` | 227 | 4.31 MB | digital | CC BY 4.0 | Zenodo 19136073 | 1 | 1/104/3 | 6/5 |
| `c_ja_soccer_thesis` | test | `ja` | 50 | 0.84 MB | digital | CC BY 4.0 | 日本大学文理学部 / Zenodo 10652744 | 6 | 2/2/13 | 6/5 |
| `c_ja_solar_potential` | test | `ja` | 51 | 5.02 MB | digital | CC BY 4.0 | 日本エネルギー経済研究所 / Zenodo 13328721 | 0 | 0/0/31 | 4/5 |
| `c_ja_jnlp_patent_mt` | test | `ja` | 61 | 1.92 MB | digital | CC BY 4.0 | 自然言語処理 Vol.29 No.3 / J-STAGE (2022) | 0 | 7/1/1 | 6/5 |
| `c_ja_nspire_manual` | test | `ja` | 189 (p.1-189/414) | 4.36 MB | digital | CC BY 4.0 | 一関工業高等専門学校 / Zenodo 21388943 | 14 | 22/15/4 | 6/5 |
| `c_zhs_hydroagent_wp` ★ | dev | `zh_hans` | 39 | 1.50 MB | digital | CC BY 4.0 | HydroAgent-Lab / Zenodo 23230110 | 10 | 4/3/0 | 6/5 |
| `c_zhs_cpp_design` | dev | `zh_hans` | 21 | 1.20 MB | digital_broken_cmap | CC BY-SA 4.0 | Zenodo 6364006 | 9 | 2/0/0 | 0/0 |
| `c_zhs_citespace_guide` | dev | `zh_hans` | 117 | 17.36 MB | digital | CC BY 4.0 | 李杰 / Zenodo 14675599 | 11 | 26/0/0 | 0/2 |
| `c_zhs_nmt_manual_scan` | dev | `zh_hans` | 36 | 10.33 MB | rasterized_scan | CC BY 4.0 | Zenodo 8437350 | 3 | 0/0/0 | 1/5 |
| `c_zhs_web6_whitepaper` | test | `zh_hans` | 31 | 2.09 MB | digital | CC BY-SA 4.0 | 韩磊 / Zenodo 23387010 | 0 | 9/0/0 | 4/5 |
| `c_zhs_sci_of_sci` | test | `zh_hans` | 42 | 4.55 MB | digital | CC BY 4.0 | 李杰 / Zenodo 14883077 | 4 | 34/2/0 | 6/5 |
| `c_zhs_mysql_notes` | test | `zh_hans` | 157 | 5.79 MB | digital | CC BY 4.0 | Zenodo 3518079 | 21 | 1/4/112 | 6/5 |
| `c_zht_robot_street_ch0` ★ | dev | `zh_hant` | 38 (p.1-38/318) | 18.80 MB | digital | CC BY 4.0 | 盧建旭 Lancelot Lu / Zenodo 24647867 | 3 | 0/0/0 | 6/5 |
| `c_zht_policy_wp` | dev | `zh_hant` | 73 | 1.90 MB | digital | CC BY 4.0 | 盧建旭 Lancelot Lu / Zenodo 24657389 | 19 | 3/1/0 | 6/5 |
| `c_zht_ai_mgmt_book` | dev | `zh_hant` | 287 | 20.01 MB | digital | CC BY 4.0 | 盧建旭 Lancelot Lu / Zenodo 24456099 | 23 | 18/18/0 | 6/5 |
| `c_zht_triathlon_thesis` | test | `zh_hant` | 57 | 1.09 MB | digital | CC BY 4.0 | 臺北市立大學 / Zenodo 19280314 | 28 | 1/4/0 | 6/5 |
| `c_zht_ai_gov_part1` | test | `zh_hant` | 70 (p.1-70/605) | 17.96 MB | digital | CC BY 4.0 | 盧建旭 Lancelot Lu / Zenodo 24454949 | 4 | 3/3/0 | 6/5 |
| `c_zht_public_org_book` | test | `zh_hant` | 175 (p.1-175/384) | 10.44 MB | digital | CC BY 4.0 | 盧建旭 Lancelot Lu / Zenodo 24249986 | 28 | 12/11/0 | 6/5 |
| `c_zht_bureaucracy_scan` | test | `zh_hant` | 34 (p.1-34/403) | 5.02 MB | rasterized_scan | CC BY 4.0 | 盧建旭 Lancelot Lu / Zenodo 24455107 | 19 | 2/0/0 | 6/5 |

## 3. `dev` Book-Scale Baseline Scores (19 Books Offline Replay + 5 Books Live VLM)

### 3.1 Aggregate Summary (`unspine eval-book`, EPUBCheck v5.4.0)

| Run | Books | Pages | Mean Book/100 | TOC F1 (raw) | Stitch% (raw) | HF Leak% | Text NES | Fig% | EPUBCheck | Wall Time | Sec/Page | API $/100p | NativeFast% |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `unspine_offline` (`--replay`) | 19/19 | 1,524 | **59.96** | 0.242 | 30.7% | 0.0% | 0.680 | 100.0% | **19/19 PASS** | 5m 59.2s | 0.24s | $0.000 | 92.1% |
| `unspine_live` (`muse-ember-1.1`, `concurrency=2`) | 5/5 | 155 | **67.07** | 0.184 | 33.3% | 0.0% | **0.849** | 100.0% | **5/5 PASS** | 17m 49.5s | 6.90s | **$0.197** | 20.0% |

> Note: `unspine eval-book` mis-labels both tools as `(+pandoc wrap)` because `crates/unspine-eval/src/book.rs:756` only matches `unspine-` (hyphen), not `unspine_` (underscore). Both runs produced native EPUB 3.3 archives directly from `unspine convert`.
> Note on `unspine convert --replay`: CLI uses `--replay` (there is no `--offline` flag). Zero API keys/bases were passed during offline runs.

### 3.2 Offline Replay Per-Book Results (`19 dev books · 1,524 pages · 0e/0w EPUBCheck`)

| `book_id` | Lang | Pages | Comp/100 | TOC F1 | `nav[toc]` / `page-list` / exp | Stitch | HF hits | FN res/tot (exp~) | Img refs (uniq) | `<table>` / exp | EPUB MB (ratio) | Sec/p | Peak RSS | Deg |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `c_ko_phwr_measles` | ko | 28 | 53.46 | 0.095 | 8 / 26 / 7 | 1/1 | 0 | 0/0 (2) | 6 (6u) | 0 / 1 | 0.32 (0.30×) | 0.23s | 463.4 MB | 0 |
| `c_ko_prospect_thesis` | ko | 27 | 63.85 | 0.182 | 8 / 20 / 4 | 2/6 | 0 | 0/0 (0) | 13 (13u) | 0 / 5 | 0.17 (0.24×) | 0.17s | 438.2 MB | 0 |
| `c_ko_medical_ai_guide` | ko | 157 | 54.68 | 0.049 | 185 / 131 / 8 | 0/6 | 0 | 0/0 (21) | 181 (178u) | 0 / 102 | 41.37 (1.27×) | 0.31s | 696.6 MB | 2 |
| `c_ko_phwr_korglass_scan` | ko | 25 | 74.75 | 1.000* | 1 / 24 / 0 | 0/0* | 0 | 0/0 (0) | 25 (25u) | 0 / 4 | 36.01 (3.93×) | 0.44s | 471.4 MB | 25 |
| `c_en_harness_handbook` | en | 29 | 63.98 | 0.260 | 47 / 19 / 10 | 2/6 | 0 | 0/0 (36) | 43 (43u) | 0 / 4 | 4.25 (2.77×) | 0.22s | 446.4 MB | 0 |
| `c_en_llm_sem` | en | 48 | 79.84 | 0.429 | 21 / 33 / 15 | 5/6 | 0 | 0/0 (0) | 23 (23u) | 0 / 16 | 0.82 (1.22×) | 0.14s | 444.0 MB | 0 |
| `c_en_rough_set_handbook` | en | 159 | 46.26 | 0.057 | 86 / 152 / 7 | 1/6 | 0 | 0/0 (99) | 31 (31u) | 0 / 2 | 4.79 (2.21×) | 0.15s | 698.2 MB | 1 |
| `c_en_game_of_life_scan` | en | 98 | 40.36 | 0.018 | 1 / 97 / 10 | 0/6 | 0 | 0/0 (0) | **192 (98u)** | 0 / 0 | 21.79 (4.39×) | 0.67s | 406.5 MB | 4 |
| `c_ja_nanzan_verb_scan` | ja | 21 | 65.00 | 0.000 | 1 / 20 / 4 | 0/0* | 0 | 0/0 (14) | 21 (21u) | 0 / 3 | 11.99 (2.06×) | 0.26s | 437.8 MB | 21 |
| `c_ja_fin_exclusion_wp` | ja | 42 | 69.37 | 0.349 | 30 / 18 / 14 | 1/6 | 0 | 0/0 (0) | 49 (49u) | 0 / 0 | 2.76 (2.63×) | 0.18s | 432.3 MB | 0 |
| `c_ja_jnlp_jmteb` | ja | 52 | 59.73 | 1.000* | 22 / 50 / 0 | 0/6 | 0 | 0/0 (0) | 52 (52u) | 0 / 18 | 1.12 (0.28×) | 0.18s | 440.7 MB | 0 |
| `c_ja_statistics_1886` | ja | 227 | 37.23 | 0.000 | 26 / 212 / 1 | 0/6 | 0 | 0/0 (3) | 1 (1u) | 0 / 104 | 0.12 (0.03×) | 0.20s | 554.2 MB | 0 |
| `c_zhs_hydroagent_wp` | zh_hans | 39 | 47.12 | 0.250 | 41 / 28 / 10 | 0/6 | 3 | 0/0 (0) | **49 (18u)** | 0 / 3 | 2.75 (1.75×) | 0.24s | 438.2 MB | 0 |
| `c_zhs_cpp_design` | zh_hans | 21 | 86.55 | 0.327 | 26 / 19 / 9 | 0/0* | 0 | 0/0 (0) | 42 (42u) | 0 / 0 | 2.35 (1.87×) | 0.18s | 460.5 MB | 0 |
| `c_zhs_citespace_guide` | zh_hans | 117 | 82.42 | 0.132 | 49 / 91 / 11 | 0/0* | 0 | 0/0 (0) | 341 (341u) | 0 / 0 | 43.04 (2.36×) | 0.16s | 642.1 MB | 25 |
| `c_zhs_nmt_manual_scan` | zh_hans | 36 | 40.00 | 0.000 | 1 / 35 / 3 | 0/1 | 0 | 0/0 (0) | 36 (36u) | 0 / 0 | 48.48 (4.48×) | 0.59s | 573.9 MB | 36 |
| `c_zht_robot_street_ch0` | zh_hant | 38 | 60.55 | 0.125 | 11 / 32 / 3 | 0/6 | 0 | 0/0 (0) | 25 (25u) | 0 / 0 | 5.13 (0.27×) | 0.27s | 443.8 MB | 1 |
| `c_zht_policy_wp` | zh_hant | 73 | 59.44 | 0.246 | 64 / 54 / 19 | 0/6 | 0 | 0/0 (0) | 77 (69u) | 0 / 1 | 3.61 (1.82×) | 0.13s | 538.9 MB | 0 |
| `c_zht_ai_mgmt_book` | zh_hant | 287 | 54.72 | 0.072 | 208 / 268 / 23 | 0/6 | 11 | 0/0 (0) | 465 (453u) | 0 / 18 | 26.04 (1.24×) | 0.17s | **725.7 MB** | 1 |

`*` Vacuous `1.0` term in `eval-book` because expected list is empty. Note: `EPUB MB` ratios use raw binary bytes vs PDF file size (some rows match rounded `MiB` ratio from `inspect`). All 19/19 offline books passed EPUBCheck v5.4.0 with `0 fatal / 0 error / 0 warning`. Across all 19 books, `<table>` count = **0**, `noteref`/`aside[footnote]` = **0**.

### 3.3 Live VLM Per-Book Results (`5 diverse dev books · 155 pages · UNSPINE_VISION_CONCURRENCY=2`)

Model: `muse-ember-1.1` (Decisions planner + Tier 1 verifier enabled via `.env` at runtime, no keys logged).

| `book_id` | Lang | Pages (NF/VLM/Fix) | Comp/100 (Δ vs off) | TOC F1 | `nav[toc]` / `pl` / exp | Stitch | HF hits | FN res/tot (`<aside>`) | Img | `<table>` / exp | EPUB MB | Time (s/p) | Peak RSS | Deg | API USD (`$/100p`) |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `c_ko_phwr_measles` | ko | 28 (5/23/0) | 59.10 (+5.64) | 0.111 | 23 / 23 / 7 | 0/1 | 0 | 0/0 (0) | 8 | **4** / 1 | 3.83 | 218.0s (7.79s) | 442.9 MB | 3 | $0.0599 ($0.214) |
| `c_en_harness_handbook` | en | 29 (15/14/0) | 65.26 (+1.28) | 0.274 | 43 / 19 / 10 | 2/6 | 0 | 0/0 (0) | 6 | **3** / 4 | 1.33 | 148.3s (5.11s) | 442.5 MB | 1 | $0.0432 ($0.149) |
| `c_ja_nanzan_verb_scan` | ja | 21 (0/21/0) | **83.81** (+18.81) | 0.190 | 18 / 19 / 4 | 0/0* | 0 | **9/9** (**16**) | 2 | **6** / 3 | **0.71** | 170.2s (8.11s) | 439.3 MB | **0** | $0.0535 ($0.255) |
| `c_zhs_hydroagent_wp` | zh_hans | 39 (2/36/1) | 66.32 (+19.20) | 0.253 | 40 / 28 / 10 | **3/6** | 3 | 0/0 (0) | 5 | **16** / 3 | 4.48 | 328.8s (8.43s) | 442.4 MB | 3 | $0.0897 ($0.230) |
| `c_zht_robot_street_ch0` | zh_hant | 38 (9/29/0) | 60.88 (+0.33) | 0.094 | 31 / 29 / 3 | 0/6 | 0 | 0/0 (0) | 23 | **2** / 0 | 6.51 | 204.2s (5.37s) | 436.2 MB | **0** | $0.0587 ($0.154) |

**Live Cost Breakdown (155 pages total, `$0.3050`, `$0.197 / 100p`)**:
- Planning (Decisions API): `$0.0243` (8.0%)
- Transcription (VLM): `$0.2547` (83.5%)
- Verification (Tier 1): `$0.0259` (8.5%)
- Escalation: `$0.0000` (0.0%)
- **250-page book extrapolation** (at `concurrency=2`): **`$0.37–$0.64/book`**, **`~21–35 min` wall time**, peak RSS ~`440 MB` (+ image buffering on large books).
- On the authentic 0-char Japanese scanned paper (`c_ja_nanzan_verb_scan`), live VLM cut EPUB size **16.9×** (`11.99 MB -> 0.71 MB`), recovered **all 16/16 footnotes** (9 with `noteref` links, 0 dangling `RSC-012`), **6 HTML tables**, and **0 degraded pages** while passing EPUBCheck v5.4.0 (`0e/0w`).

## 4. Open-Coding Failure Mode Catalog (`dev` Only)

| ID | Severity | Category | Scope Observed (`dev`) | Concrete Evidence |
|---|---|---|---|---|
| **FM-01** | **P0** | **`eval-book` `nav.xhtml` `page-list` bug** | ALL 19 offline + 5 live books | `crates/unspine-eval/src/adapter.rs:562` uses `Selector::parse("nav a")`, counting every `<nav epub:type="page-list">` page anchor as a false-positive chapter. Example: `c_ko_phwr_measles` offline had `toc=8` vs `exp=7`, yet `page_list=26` pushed candidates to `35` (`TOC F1 = 0.095`). Also `crates/unspine-eval/src/book.rs:756` (`starts_with("unspine-")`) mislabels `unspine_offline`/`unspine_live` as `(+pandoc wrap)`. |
| **FM-02** | **P0** | **True `<nav epub:type="toc">` over-generation & table/box heading promotion** | 12/19 offline, 5/5 live | Even excluding `page-list`, real `toc` explodes: `c_zht_ai_mgmt_book` **208/23** (9.0×), `c_ko_medical_ai_guide` **185/8** (23.1× — table column headers like `'지점 시점 항목'`, `'의사결정'`, `'지점'` promoted to TOC!), `c_en_rough_set_handbook` **86/7** (12.3×), `c_en_harness_handbook` **47/10** (live: **43/10**, dup `'Related Work'` + `'2 Related Work'`), `c_zht_robot_street_ch0` live **31/3** (dup `'機器人上街之後'`, `'目次'` promoted). Multi-level `h2`/`h3` and callout labels (`第一層：原則與價值`) collapse flat into top-level TOC. |
| **FM-03** | **P0** | **Broken ToUnicode CMap silently accepted by `NativeFast`** | `c_zhs_cpp_design` (`21/21` `NativeFast`, `0` deg) | Latin/punctuation ToUnicode is shifted into `U+6210..U+6280` (`戵戮戱 扄扡扴扥类戮戮戮`, `戶戮戱 执扵扥扳扴类的日期传递问题`). **2,633 shifted-CMap garbage chars** flowed directly into `OEBPS/text/ch-002.xhtml` unchecked because `NativeFast` did not trigger CMap corruption fallback. |
| **FM-04** | **P0** | **Scanned book with OCR layer emitted as 2× duplicated full-page PNGs with 0 prose** | `c_en_game_of_life_scan` (98p real 1925 scan) | Despite 1,251 chars/page of embedded OCR, `94/98` pages reported `native_fast_pages`, yet `OEBPS/text/ch-001.xhtml` has **0 `<p>` tags** and **192 `<img>` tags (98 unique PNGs duplicated 2× on pages 3–98)**, bloating 4.73 MB PDF → 21.79 MB EPUB (`4.39×`). Duplicate `<img>` refs also hit `c_zhs_hydroagent_wp` (**31 dup** offline, 0 live), `c_zht_ai_mgmt_book` (12 dup), `c_zht_policy_wp` (8 dup), `c_ko_medical_ai_guide` (3 dup). |
| **FM-05** | **P0** | **Zero `<table>` emission in offline `NativeFast` (+ recovery on live VLM)** | 19/19 offline (`0` tables total) | Even on `c_ko_medical_ai_guide` (`tbl>=102`), `c_ja_statistics_1886` (`tbl>=104`), `c_ja_jnlp_jmteb` (`tbl>=18`), `c_zht_ai_mgmt_book` (`tbl>=18`), `c_en_llm_sem` (`tbl>=16`), `NativeFast` flattens tables into space-separated `<p>` runs (`cl-nagoya/ruri-large BERT Weakly-sup. 337 71.07...`). Live VLM fixes this dramatically (`0→4`, `0→3`, `0→6`, `0→16`, `0→2`). |
| **FM-06** | **P1** | **Cross-page stitch breaks & inline word-spacing loss** | 10/14 non-vacuous offline books = `0%`; 2/4 live = `0%` | Three distinct causes: (a) **spurious chapter splits** mid-sentence (`c_ja_fin_exclusion_wp` p.8→9 splits verb `併</p><p>用した</p>` before starting `ch-006.xhtml`; `c_zht_policy_wp` p.4→5 splits across `ch-003`/`ch-004`); (b) **un-stitched page breaks** around `<span epub:type="pagebreak">` (`c_ko_medical_ai_guide` p.100→101); (c) **space stripping inside inline math/English-in-CJK** (`c_en_rough_set_handbook`: `βincludedinX,andwriteA⊆βX...\|A\|Definition2.29.2(Variableprecisionr`, `c_zht_ai_mgmt_book`: `ScientificManagement`). *Nuance*: on `c_zht_robot_street_ch0` p.8→9, live output actually ended a sidebar sentence cleanly; some `stitch=0/6` hits reflect heuristic seam selection in `pdftotext` multi-column order. |
| **FM-07** | **P1** | **Running header/footer glued onto body prose survives H/F removal** | `c_zht_ai_mgmt_book` (11 hits), `c_zhs_hydroagent_wp` (3 hits offline & live) | Examples: `...42001AI 治`, `...客觀評估AI 治理的管理學 ｜ 第 6 章 管理者與決策制定`, `HydroAgent-Lab i大语言模型（LLM）`. Stripping only drops standalone H/F lines, missing H/F fused into paragraph tails/heads. (Live `HydroAgent-Lab` count includes 2 legitimate body mentions of the lab + 1 leaked standalone header line.) |
| **FM-08** | **P1** | **Footnote extraction missing in `NativeFast`; unreferenced `<aside>` in live VLM** | 19/19 offline (`0/0`); 1/5 live (`c_ja_nanzan_verb_scan`) | Offline emits zero `<a epub:type="noteref">` / `<aside epub:type="footnote">` across books with `exp~2..99` footnotes. On live `c_ja_nanzan_verb_scan`, VLM extracted **all 16/16** consecutive footnotes (`fn-p0009_fn_1`..`fn-p0017_fn_16`), with **9/9** `noteref` links resolved (0 dangling `RSC-012`), leaving **7 footnote `<aside>` elements with no incoming `noteref` link** (still passes EPUBCheck). |
| **FM-09** | **P1** | **Live VLM `vlm_length_exhausted` silent fallback on dense pages** | 3/5 live books (**6/155 pages = 3.9%**) | At `UNSPINE_VISION_MAX_TOKENS=6144`, dense table/appendix/reference pages (`c_ko_phwr_measles` p.7,17,27; `c_en_harness_handbook` p.23; `c_zhs_hydroagent_wp` p.35,36) truncated and fell back to `NativeFast`; `c_zhs_hydroagent_wp` p.22 hit `raster_fallback`. Properly logged in `degraded_pages`. |
| **FM-10** | **P1** | **Outline-less chapter splitting absent & EPUB image bloat + RSS scaling** | `c_ko_phwr_measles` (`spine=2`), `c_ja_jnlp_jmteb` (`spine=2`), scans & long books | Outline-less PDFs often emit **1 monolithic body XHTML** (`ch-002.xhtml` holds all 28–52 pages). Scanned/image-heavy books bloat **2.36×–4.48×** (`c_zhs_nmt_manual_scan` 10.33→48.48 MB, `c_ko_phwr_korglass_scan` 8.73→36.01 MB, `c_zhs_citespace_guide` 17.36→43.04 MB with 341 PNGs). Peak RSS rises from `~435–465 MB` (21–52p) to **`642–726 MB`** at 117–287p (+~1.0–1.5 MB/page, likely buffered PNG assets held in RAM until ZIP packing). |
| **FM-11** | **P2** | **Vacuous `1.0` defaults in `eval-book` composite & missing per-book NES/FN columns** | `c_ja_nanzan_verb_scan`, `c_zhs_cpp_design`, `c_ko_phwr_korglass_scan`, `c_ja_jnlp_jmteb` | Empty `expected_chapters`, `sample_cross_page_seams`, or `reference_text_pages` score `1.0` instead of `N/A` (excluded from denominator). Per-book Markdown table also omits `sampled_text_nes` and `footnote_bijection_rate`. |

## 5. Recommended Next-Wave Priorities (Deferred — No `crates/` Edits in W3)

1. **Fix `unspine-eval` first** (`adapter.rs:562` scope to `nav[epub|type~="toc"] a`; `book.rs:756` handle `unspine_`; skip vacuous `1.0` terms) so subsequent waves measure true TOC F1 and stitching without `page-list` distortion.
2. **Fix `NativeFast` CMap corruption gate** (detect shifted `U+6210..U+6280` / rare CJK-in-Latin ToUnicode anomalies like `c_zhs_cpp_design`) and **scanned-PDF duplicate image emission** (`c_en_game_of_life_scan` `192` tags / `98` unique PNGs, `c_zhs_hydroagent_wp` `31` dups).
3. **Tighten heading/TOC promotion & outline-less chapter splitting** (reject table header cells, captions, callouts, duplicates; avoid mid-sentence chapter splits like `併</p><p>用した`).
4. **H/F inline fusion stripping + inline math word-spacing preservation** (`c_zht_ai_mgmt_book`, `c_en_rough_set_handbook`).
5. **Streaming/JPEG asset packing & higher `max_tokens` retry for `vlm_length_exhausted`** (cut 3.9–4.5× scan PNG bloat and cap peak RSS flat across 200–300p books).
6. **Keep `FROZEN_CAMPAIGN_C.sha256` untouched** until all fixes land and verify cleanly on `dev`, then run **one blind final evaluation on `test`**.
