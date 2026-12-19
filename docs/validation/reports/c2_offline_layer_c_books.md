# Layer C Cycle 2 Offline Report (`2cad6b3` · `dev` + Blind Frozen `test`)

> **Binary**: `./target/release/unspine` built at `2cad6b3`.
> **Mode**: Offline `--replay` only (**zero live VLM calls**, staggered wave pending). **Zero `crates/` edits.**
> **Frozen Split**: `corpus/campaign/FROZEN_CAMPAIGN_C.sha256` verified **38/38 OK** immediately before the single blind `test` evaluation. All `test` diagnostics below are strictly metric-level (no `test` EPUB XHTML inspected or tuned on).
> **Outputs**: `bench/campaign/outputs/layer_c_dev_c2_offline/` and `bench/campaign/outputs/layer_c_test_c2_offline/`.

## 1. Executive Summary

- **`dev` (19 books, 1,524p) — `v0 → C1 → C2` (all scored by identical `2cad6b3` `eval-book`)**:
  - **Fixed**: `c_ko_medical_ai_guide` crash (`exit=1 → exit=0`, **19/19 EPUBCheck v5.4.0 PASS `0e/0w`**); **20% prose-loss regression fully recovered** (`Text NES`: `0.598 → 0.675`, `Δ=+0.078 [+0.005, +0.195]` vs C1; `Δ=-0.005 [-0.019, +0.006]` vs v0 — tied); `c_en_game_of_life_scan` duplicate PNGs stay fixed (`98/98`, `dup=0`).
  - **Unfixed**: `c_zhs_cpp_design` broken CMap (`2,644` `U+6210..U+6280` chars, `21/21` `NativeFast`, `0` deg); **H/F leak NOT restored** (`HF Leak%`: `v0 0.0% → C1 7.9% → C2 8.0%`, `c_ko_phwr_measles` `100.0%`, `c_ja_jnlp_jmteb` `50.0%`, `c_ko_medical_ai_guide` `1.3%`); **TOC bloat NOT reduced overall** (`TOC F1`: `0.374 → 0.378 → 0.356`, `Δ vs v0 = -0.018 [-0.045, +0.004]`); remaining dup images (`hydroagent` 34, `ai_mgmt` 12, `policy_wp` 8); offline `<table>` = 0, footnotes = 0.
  - **Latency**: `dev` `sec/page` rose (`0.26s → 0.44s → 0.70s`, `Δ vs v0 = +0.45s [+0.30, +0.63]`; total `16m 05.6s`, weighted `0.63s/p`). Peak RSS vs `v0` is statistically tied (`513.3 → 536.2 MB`, `Δ=+22.9 [-4.5, +47.8]`).
- **Blind Frozen `test` (19 books, 1,954p, `2cad6b3` offline)**:
  - **19/19 completed · 19/19 EPUBCheck v5.4.0 PASS (`0e/0w`)** in **`7m 59.7s` (`0.25s/p`)**, max RSS **`828.2 MB`** (`c_ja_nspire_manual`, 189p).
  - **Aggregate**: **`Mean Book/100 = 49.38`** (vs `dev` `53.01`), `TOC F1 = 0.326`, `Stitch = 15.8%`, **`HF Leak = 13.2%`**, `Text NES = 0.640`, `Fig% = 94.7%` (only `c_ko_dna_whitepaper` missed 1 figure), `NativeFast = 95.6%`.
  - Every `dev` pattern reproduced cleanly on blind `test` (`c_ko_phwr_translate` `HF=100.0%`, `c_ja_jnlp_patent_mt` `HF=49.2%`, `c_en_forging_obstacles` `HF=100.0%`, `0` offline tables/footnotes across all 38/38 books, real scan `c_en_kybalion_scan` 232p `NES=0.000` / `50.67 MiB` EPUB).

> **Note on `eval-book` `2cad6b3` changes**: `looks_like_regex()` now recognizes `\.` and `(`, unmasking `c_ko_phwr_measles` `HF Leak% = 100.0%` (`C1` rescored dropped `50.83 → 50.04`, `HF Leak% 2.6% → 7.9%`). Both `v0` and `C1` were re-scored with this exact `2cad6b3` binary for apples-to-apples comparison.
> **Note on blind `test` lockfile path**: `unspine eval-book --split test` expects `<corpus>/FROZEN.sha256` instead of `FROZEN_CAMPAIGN_C.sha256`, so `test` integrity was verified with `shasum -a 256 -c FROZEN_CAMPAIGN_C.sha256` (`38/38 OK`) and scored via the unmodified `eval-book` binary through a temporary symlink alias (`--split layer_c_test`).

## 2. `dev` Paired Bootstrap 95% CIs (`v0 → C1 → C2`, 19 Books, Same `2cad6b3` `eval-book`)

10,000 deterministic resamples (seed `4242`). `W–T–L` treats lower `HF Leak%` as a win.

### 2.1 Aggregate Means

| Version | Books OK | EC v5.4.0 | Book/100 | TOC F1 | Stitch% | HF Leak% | Text NES | Fig% | Mean RSS | Mean s/p | Wall Time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **`v0` offline** (rescored) | 19/19 | 19/19 PASS | **54.86** | 0.374 | 30.7% | **0.0%** | **0.680** | 100.0% | 513.3 MB | 0.26s | 5m 59.2s |
| **`C1` offline** (`3dfb1c4`, rescored) | 18/19 | 18/19 PASS | **50.04** | 0.378 | 30.7% | 7.9% | 0.598 | 94.7% | 533.4 MB | 0.44s | 9m 28.5s |
| **`C2` offline** (`2cad6b3`) | **19/19** | **19/19 PASS** | **53.01** | 0.356 | 30.7% | 8.0% | **0.675** | **100.0%** | 536.2 MB | 0.70s | 16m 05.6s |

### 2.2 Paired Deltas (95% Bootstrap CI)

| Comparison | Book/100 Δ | TOC F1 Δ | Stitch% Δ | HF Leak% Δ (lower better) | Text NES Δ | Peak RSS MB Δ | Sec/Page Δ |
|---|---:|---:|---:|---:|---:|---:|---:|
| **C1 vs v0** | **-4.815** `[-11.365, -0.725]` (1–9–9) | +0.004 `[-0.013, +0.024]` (4–11–4) | +0.000 | +7.895 `[+0.000, +21.053]` (0–17–2) | **-0.083** `[-0.196, -0.012]` (2–8–9) | +20.13 `[-26.89, +52.75]` | **+0.18** `[+0.07, +0.33]` |
| **C2 vs C1** | +2.970 `[-0.621, +9.083]` (6–10–3) | -0.022 `[-0.051, +0.004]` (3–9–7) | +0.000 | +0.068 `[+0.000, +0.205]` (0–18–1) | **+0.078** `[+0.005, +0.195]` (8–8–3) | +2.75 `[-29.07, +43.55]` | **+0.27** `[+0.09, +0.45]` |
| **C2 vs v0** | **-1.845** `[-3.871, -0.268]` (3–8–8) | -0.018 `[-0.045, +0.004]` (4–8–7) | +0.000 | +7.963 `[+0.000, +21.053]` (0–16–3) | -0.005 `[-0.019, +0.006]` (3–14–2) | +22.88 `[-4.53, +47.75]` | **+0.45** `[+0.30, +0.63]` |

## 3. Targeted `dev` Checklist (`v0 → C1 → C2`)

| Target | `v0` | `C1` (`3dfb1c4`) | `C2` (`2cad6b3`) | Verdict |
|---|---|---|---|---|
| **`c_ko_medical_ai_guide` (157p, 31 MB)** | `exit=0`, 48.6s, 696.6 MB, `toc=185`, `d=3` | **`exit=1`** (`pdftoppm` 25s timeout) | **`exit=0`**, 264.5s, **649.9 MB**, `toc=130`, `d=1`, `hf=1.3%`, `NES=0.948` | **Fixed crash** (slower; 2 HF leaks) |
| **20% prose loss (`ja_fin_excl`, `en_harness`, `ai_mgmt`, `policy_wp`)** | `27,969 / 95,788 / 216,478 / 44,808` chars | `22,341 / 74,421 / 198,588 / 40,133` chars | **`27,911 / 95,146 / 216,519 / 44,664`** chars | **Fully recovered** (`NES 0.598→0.675`) |
| **`c_zhs_cpp_design` broken CMap** | `nf=21/21`, `deg=0`, `U+62xx=2,636` | `nf=21/21`, `deg=0`, `U+62xx=2,644` | `nf=21/21`, `deg=0`, **`U+62xx=2,644`** | **Unfixed** |
| **`c_en_game_of_life_scan` dup PNGs** | `192` tags (`98u`, `dup=94`), `p=0` | `98` tags (`98u`, `dup=0`), `p=0` | **`98` tags (`98u`, `dup=0`)**, `p=0`, `417 MB` | **Fixed dup** (`p=0` / 4.4× size open) |
| **Other dup `<img>` (`hydroagent`, `ai_mgmt`, `policy_wp`)** | `31 / 12 / 8` dups | `31 / 12 / 8` dups | **`34` (`49/15u`) / `12` / `8`** dups | **Unfixed** |
| **H/F leaks (`measles`, `jmteb`, `medical_ai`)** | `0% / 0% / 0%` | `100.0% / 50.0% / crash` | **`100.0% / 50.0% / 1.3%`** | **Unfixed** (still regressed vs `v0`) |
| **`nav[toc]` bloat (`ai_mgmt`, `measles`, `harness`)** | `208 / 8 / 47` | `226 / 9 / 30` | **`268 / 28 / 40`** (`medical_ai 185→130`, `jmteb 22→18`, `stats 26→21`) | **Mixed** (overall `TOC F1` `-0.018`) |
| **Offline `<table>` / footnotes** | `0 / 0` (19/19) | `0 / 0` (18/18) | `0 / 0` (19/19) | **Unfixed** (offline `NativeFast`) |

## 4. Single Blind Frozen `test` Offline Evaluation (`2cad6b3`, 19 Books · 1,954 Pages)

### 4.1 By Language (`test`)

| Lang | Books | Pages | Mean Book/100 | TOC F1 | Stitch% | HF Leak% | Text NES | Max Peak RSS | EPUBCheck v5.4.0 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `en` | 4 | 573 | 48.69 | 0.292 | 4.2% | 25.0% | 0.687 | 802.6 MB | 4/4 PASS |
| `ja` | 4 | 351 | 37.92 | 0.500 | 0.0% | 12.3% | 0.414 | **828.2 MB** | 4/4 PASS |
| `ko` | 4 | 464 | 54.92 | 0.106 | 41.6% | 25.0% | **0.887** | 665.3 MB | 4/4 PASS |
| `zh_hans` | 3 | 230 | 48.84 | 0.510 | 11.1% | **0.0%** | 0.553 | 668.8 MB | 3/3 PASS |
| `zh_hant` | 4 | 336 | **56.38** | 0.266 | 20.8% | 0.4% | 0.635 | 651.8 MB | 4/4 PASS |
| **All `test`** | **19** | **1,954** | **49.38** | **0.326** | **15.8%** | **13.2%** | **0.640** | **828.2 MB** | **19/19 PASS** |

### 4.2 Per-Book Blind `test` Metrics (`test` EPUB contents NOT inspected)

| `book_id` | Lang | Pages (NF/Fix/Deg) | Comp/100 | TOC F1 | `toc`/`pl`/exp | Stitch% | HF Leak% | NES | Fig% | `<table>` / FN | EPUB MB | Sec/p | Peak RSS | EC v5.4.0 |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `c_en_claude_code_handbook` | en | 258 (253/0/0) | 59.07 | 0.218 | 90 / 246 / 11 | 0.0% | 0.0% | 0.998 | 100.0% | 0 / 0 | 1.50 | 0.15s | 696.7 MB | PASS |
| `c_en_forging_obstacles` | en | 53 (53/0/0) | 43.57 | 0.358 | 55 / 41 / 12 | 0.0% | **100.0%** | 0.833 | 100.0% | 0 / 0 | 5.56 | 0.23s | 440.6 MB | PASS |
| `c_en_gazemem` | en | 30 (30/0/0) | 59.75 | 0.468 | 36 / 19 / 11 | 16.7% | 0.0% | 0.917 | 100.0% | 0 / 0 | 1.08 | 0.27s | 476.9 MB | PASS |
| `c_en_kybalion_scan` | en | 232 (215/17/17) | 32.35 | 0.125 | 1 / 231 / 15 | 0.0% | 0.0% | 0.000 | 100.0% | 0 / 0 | 50.67 | 0.80s | 802.6 MB | PASS |
| `c_ja_jnlp_patent_mt` | ja | 61 (61/0/0) | 46.42 | 1.000* | 4 / 59 / 0 | 0.0% | **49.2%** | 0.488 | 100.0% | 0 / 0 | 0.92 | 0.17s | 678.0 MB | PASS |
| `c_ja_nspire_manual` | ja | 189 (184/0/0) | 29.10 | 0.000 | 7 / 186 / 14 | 0.0% | 0.0% | 0.249 | 100.0% | 0 / 0 | 21.59 | 0.21s | **828.2 MB** | PASS |
| `c_ja_soccer_thesis` | ja | 50 (45/0/0) | 28.62 | 0.000 | 8 / 43 / 6 | 0.0% | 0.0% | 0.229 | 100.0% | 0 / 0 | 0.67 | 0.13s | 459.8 MB | PASS |
| `c_ja_solar_potential` | ja | 51 (45/6/6) | 47.55 | 1.000* | 12 / 40 / 0 | 0.0% | 0.0% | 0.689 | 100.0% | 0 / 0 | 13.69 | 0.30s | 484.3 MB | PASS |
| `c_ko_dna_whitepaper` | ko | 47 (47/0/0) | 41.54 | 0.219 | 114 / 32 / 14 | 0.0% | 0.0% | 0.972 | **0.0%** | 0 / 0 | 0.06 | 0.16s | 458.6 MB | PASS |
| `c_ko_kcoc_accountability` | ko | 152 (148/2/2) | 68.93 | 0.129 | 75 / 138 / 18 | 83.3% | 0.0% | 0.747 | 100.0% | 0 / 0 | 2.27 | 0.12s | 616.4 MB | PASS |
| `c_ko_kcoc_ngo_report` | ko | 234 (231/2/2) | 64.74 | 0.075 | 74 / 224 / 6 | 50.0% | 0.0% | 0.927 | 100.0% | 0 / 0 | 1.51 | 0.13s | 665.3 MB | PASS |
| `c_ko_phwr_translate` | ko | 31 (31/0/0) | 44.49 | 0.000 | 23 / 29 / 7 | 33.3% | **100.0%** | 0.904 | 100.0% | 0 / 0 | 5.30 | 0.22s | 419.2 MB | PASS |
| `c_zhs_mysql_notes` | zh_hans | 157 (157/0/0) | 49.24 | 0.233 | 159 / 135 / 21 | 16.7% | 0.0% | 0.705 | 100.0% | 0 / 0 | 3.45 | 0.14s | 668.8 MB | PASS |
| `c_zhs_sci_of_sci` | zh_hans | 42 (40/2/2) | 49.19 | 0.296 | 23 / 35 / 4 | 16.7% | 0.0% | 0.640 | 100.0% | 0 / 0 | 6.43 | 0.19s | 413.0 MB | PASS |
| `c_zhs_web6_whitepaper` | zh_hans | 31 (31/0/0) | 48.10 | 1.000* | 15 / 23 / 0 | 0.0% | 0.0% | 0.313 | 100.0% | 0 / 0 | 10.69 | 0.21s | 424.8 MB | PASS |
| `c_zht_ai_gov_part1` | zh_hant | 70 (69/1/1) | 66.37 | 0.286 | 17 / 64 / 4 | 33.3% | 0.0% | 0.962 | 100.0% | 0 / 0 | 2.72 | 0.17s | 478.8 MB | PASS |
| `c_zht_bureaucracy_scan` | zh_hant | 34 (0/34/34) | 40.00 | 0.000 | 1 / 33 / 19 | 0.0% | 0.0% | 0.000 | 100.0% | 0 / 0 | 19.79 | 0.24s | 438.5 MB | PASS |
| `c_zht_public_org_book` | zh_hant | 175 (174/1/1) | 67.55 | 0.176 | 74 / 160 / 28 | 50.0% | 1.7% | 0.976 | 100.0% | 0 / 0 | 6.69 | 0.19s | 651.8 MB | PASS |
| `c_zht_triathlon_thesis` | zh_hant | 57 (54/3/3) | 51.59 | 0.603 | 45 / 42 / 28 | 0.0% | 0.0% | 0.602 | 100.0% | 0 / 0 | 9.01 | 0.19s | 405.2 MB | PASS |

`*` `TOC F1` column displays `1.000` in the `eval-book` Markdown table when `expected_chapters` is empty, though `2cad6b3` excludes empty terms from `Book Comp/100`.

## 5. Pending Next Wave & Top Remaining Risks

- **Pending**: 5-book staggered **live VLM** `test` wave (`2cad6b3`, awaiting coordinator signal).
- **Top remaining defects before shipping**:
  1. **H/F wipe guard over-protection**: `8.0%` `dev` / `13.2%` `test` (`100%` on both PHWR journals and `c_en_forging_obstacles`, `~50%` on both J-STAGE journals).
  2. **`c_zhs_cpp_design` shifted-CMap gate** (`2,644` `U+6210..U+6280` chars silently routed `NativeFast`).
  3. **True `nav[toc]` bloat & `dev` latency regression** (`0.26s → 0.70s/p` on `dev`; `c_ko_phwr_measles` `<p>` count jumped `361 → 1,001`).
  4. **Remaining dup `<img>` refs (`hydroagent` 34, `ai_mgmt` 12, `policy_wp` 8), scan PNG bloat (`50.67 MiB` on 232p `c_en_kybalion_scan`), and max RSS `828.2 MB` on 189p**.
  5. **`eval-book --split test`** hardcoded `FROZEN.sha256` instead of accepting a custom manifest path (`FROZEN_CAMPAIGN_C.sha256`).
