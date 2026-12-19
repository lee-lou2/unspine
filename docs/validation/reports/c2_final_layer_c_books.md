# Layer C Final Real Book-Scale Report (`2cad6b3` · Offline + Live VLM)

> **Corpus**: 38 unique real open-license books (**3,478 pages**, 21–287p each) across `ko` (8/701p), `en` (8/907p), `ja` (8/693p), `zh_hans` (7/443p), `zh_hant` (7/734p); 13 books ≥ 80p, 3 real scans + 3 skewed 180-DPI rasterized scans + 1 broken-CMap PDF; zero `corpus/v1/` overlap.
> **Frozen Split Integrity**: `corpus/campaign/FROZEN_CAMPAIGN_C.sha256` (19 `test` books, 38 entries) verified **38/38 OK** before every evaluation run. **Zero `crates/` edits.** No `test` EPUB XHTML contents were inspected.
> **Strict Separation**: Offline (`--replay`, `$0`, zero API calls) and Live VLM tables are kept **strictly separated** throughout this report.
> **Scorer Consistency**: Every score in Sections 1–3 uses the **identical `2cad6b3` `eval-book` binary** (`adapter.rs` scopes TOC to `nav[epub:type="toc"]` and excludes `.table-wrap` from figure counts; `book.rs` removes vacuous `1.0` weights and recognizes `\.`/`(` in `looks_like_regex()`; EPUBCheck v5.4.0). Because `eval-book --split test` hardcodes `<corpus>/FROZEN.sha256`, `test` splits were verified via `shasum -a 256 -c FROZEN_CAMPAIGN_C.sha256` and scored via the unmodified `eval-book` binary through a temporary read-only symlink alias (`--split layer_c_test`).

---

## Part A — Offline Replay (`--replay`, `$0`, Zero External API Calls)

### A.1 `dev` Offline Progression (`v0 → C1 → C2`, 19 Books · 1,524 Pages)

| Version | Books OK | EC v5.4.0 | Book/100 | TOC F1 | Stitch% | HF Leak% | Text NES | Fig% | Mean RSS | Mean s/p | Wall Time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **`v0` offline** (C2 rescore) | 19/19 | 19/19 PASS | **54.86** | 0.374 | 30.7% | **0.0%** | **0.680** | 100.0% | 513.3 MB | 0.26s | 5m 59.2s |
| **`C1` offline** (`3dfb1c4`, C2 rescore) | 18/19 | 18/19 PASS | **50.04** | 0.378 | 30.7% | 7.9% | 0.598 | 94.7% | 533.4 MB | 0.44s | 9m 28.5s |
| **`C2` offline** (`2cad6b3`) | **19/19** | **19/19 PASS** | **53.01** | 0.356 | 30.7% | 8.0% | **0.675** | **100.0%** | 536.2 MB | 0.70s | 16m 05.6s |

#### Paired Bootstrap 95% CIs (`dev` Offline, 10,000 Resamples, Seed `4242`)

`W–T–L` treats lower `HF Leak%` as a win.

| Comparison | Book/100 Δ | TOC F1 Δ | Stitch% Δ | HF Leak% Δ | Text NES Δ | Peak RSS MB Δ | Sec/Page Δ |
|---|---:|---:|---:|---:|---:|---:|---:|
| **C1 vs v0** | **-4.815** `[-11.365, -0.725]` (1–9–9) | +0.004 `[-0.013, +0.024]` (4–11–4) | +0.000 | +7.895 `[+0.000, +21.053]` (0–17–2) | **-0.083** `[-0.196, -0.012]` (2–8–9) | +20.13 `[-26.89, +52.75]` | **+0.18** `[+0.07, +0.33]` |
| **C2 vs C1** | +2.970 `[-0.621, +9.083]` (6–10–3) | -0.022 `[-0.051, +0.004]` (3–9–7) | +0.000 | +0.068 `[+0.000, +0.205]` (0–18–1) | **+0.078** `[+0.005, +0.195]` (8–8–3) | +2.75 `[-29.07, +43.55]` | **+0.27** `[+0.09, +0.45]` |
| **C2 vs v0** | **-1.845** `[-3.871, -0.268]` (3–8–8) | -0.018 `[-0.045, +0.004]` (4–8–7) | +0.000 | +7.963 `[+0.000, +21.053]` (0–16–3) | -0.005 `[-0.019, +0.006]` (3–14–2) | +22.88 `[-4.53, +47.75]` | **+0.45** `[+0.30, +0.63]` |

#### Targeted `dev` Defect Status (`v0 → C1 → C2` Offline)
- **Fixed**: `c_ko_medical_ai_guide` 157p crash (`exit=1 → exit=0`, 264.5s, RSS `696.6 → 649.9 MB`); C1's 20% prose-loss regression fully recovered (`NES 0.598 → 0.675`, tied vs `v0`); `c_en_game_of_life_scan` duplicate PNG refs remain fixed (`192 → 98`, `dup=0`).
- **Still open**: `c_zhs_cpp_design` broken CMap (`2,644` `U+6210..U+6280` chars via `NativeFast`); H/F wipe-guard leak (`c_ko_phwr_measles` `100.0%`, `c_ja_jnlp_jmteb` `50.0%`, `c_ko_medical_ai_guide` `1.3%`); `nav[toc]` bloat (`c_zht_ai_mgmt_book` `208→268`, `c_ko_phwr_measles` `8→28`); duplicate images (`hydroagent` 34, `ai_mgmt` 12, `policy_wp` 8); offline `<table>` = 0, footnotes = 0 across all 19/19.

### A.2 Blind Frozen `test` Offline (`2cad6b3`, 19 Books · 1,954 Pages)

| Lang | Books | Pages | Mean Book/100 | TOC F1 | Stitch% | HF Leak% | Text NES | Max RSS | EPUBCheck v5.4.0 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `en` | 4 | 573 | 48.69 | 0.292 | 4.2% | 25.0% | 0.687 | 802.6 MB | 4/4 PASS |
| `ja` | 4 | 351 | 37.92 | 0.500 | 0.0% | 12.3% | 0.414 | **828.2 MB** | 4/4 PASS |
| `ko` | 4 | 464 | 54.92 | 0.106 | 41.6% | 25.0% | **0.887** | 665.3 MB | 4/4 PASS |
| `zh_hans` | 3 | 230 | 48.84 | 0.510 | 11.1% | **0.0%** | 0.553 | 668.8 MB | 3/3 PASS |
| `zh_hant` | 4 | 336 | **56.38** | 0.266 | 20.8% | 0.4% | 0.635 | 651.8 MB | 4/4 PASS |
| **All `test` (offline)** | **19** | **1,954** | **49.38** | **0.326** | **15.8%** | **13.2%** | **0.640** | **828.2 MB** | **19/19 PASS** |

Total wall time: `7m 59.7s` (`0.25s/p` weighted), `NativeFast% = 95.6%`, `Fig% = 94.7%`, `<table>` = 0 and footnotes = 0 across all 19/19. All 38/38 offline Layer C books (`dev` + `test`, 3,478p) passed EPUBCheck v5.4.0 (`0e/0w`).

| `book_id` | Lang | Pages (NF/Fix/Deg) | Comp/100 | TOC F1 | `toc`/`pl`/exp | Stitch% | HF Leak% | NES | Fig% | `<table>` / FN | EPUB MB | Sec/p | Peak RSS | EC |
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

`*` Display placeholder when `expected_chapters` is empty; excluded from `Book Comp/100` denominator.

---

## Part B — Live VLM Runs (`muse-ember-1.1`, Strictly Separated from Offline)

### B.1 Blind Frozen `test` Live VLM (`2cad6b3`, 5 Hard Books · 176 Pages, `UNSPINE_VISION_CONCURRENCY=1`)

Run configuration: `UNSPINE_VISION_CONCURRENCY=1`, 4s inter-book pacing, fresh `UNSPINE_CACHE_DIR=bench/campaign/raw/layer_c_test_live_cache/` (554 cached files written), `--max-cost-usd 2.00`, `--timeout-s 1200`.

| Aggregate Scope | Books OK | EC v5.4.0 | Book/100 | TOC F1 | Stitch% | HF Leak% | Text NES | Fig% | Wall Time | Sec/Page | Recorded USD (`$/100p`) | NativeFast% |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Strict all 5 (`exit=124` as `0.0`)** | **4/5** | **4/5 PASS** | **49.30** | 0.495 | 10.0% | 0.6% | 0.575 | 80.0% | 60m 01.8s | 20.46s | $0.2870 ($0.163) | 4.5% |
| **4 completed (145p, excl. timeout)** | **4/4** | **4/4 PASS** | **61.63** | 0.619† | 12.5% | **0.7%** | **0.719** | **100.0%** | 40m 01.8s | 16.56s | **$0.2870 ($0.198)** | 5.5% |

`†` Non-vacuous 3-book TOC F1 (excluding `c_zhs_web6_whitepaper` with `exp=0`) = `0.492`.

| `book_id` | Lang | Mode | Pages (NF/VLM/Fix/Deg) | Comp/100 | TOC F1 | `toc`/`pl`/exp | Stitch% | HF Leak% | NES | FN res/tot (`<aside>`) | Img (alt) | `<table>`/exp | EPUB MB | Time (s/p) | Peak RSS | EC v5.4.0 | API USD (`$/100p`) |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|
| `c_ko_phwr_translate` | ko | digital | 31 (timeout) | **0.00** | 0.000 | 0 / 0 / 7 | 0.0% | 0.0% | 0.000 | 0/0 (0) | 0 (0) | 0 / 3 | 0.00 | 1200.0s (38.71s) | — | **FAIL (exit 124)** | $0.0000‡ |
| `c_en_gazemem` | en | digital | 30 (8/22/0/6) | **62.71** | 0.489 | 34 / 19 / 11 | 16.7% | **0.0%** | 0.759 | 0/0 (0) | 25 (25) | **14** / 4 | 2.36 | 1091.1s (36.37s) | 464.7 MB | **PASS (0e/0w)** | $0.0789 ($0.263) |
| `c_ja_soccer_thesis` | ja | digital | 50 (0/45/0/0) | **55.84** | 0.293 | 35 / 37 / 6 | 0.0% | **0.0%** | **0.831** | 0/0 (0) | 14 (14) | **6** / 2 | 1.04 | 487.3s (**9.74s**) | 446.5 MB | **PASS (0e/0w)** | $0.0773 ($0.155) |
| `c_zhs_web6_whitepaper` | zh_hans | digital | 31 (0/31/0/0) | **49.02** | 1.000* | 65 / 21 / 0 | 0.0% | **0.0%** | 0.343 | 0/0 (0) | 9 (9) | **22** / 0 | 3.10 | 430.7s (13.89s) | 476.6 MB | **PASS (0e/0w)** | $0.0745 ($0.240) |
| `c_zht_bureaucracy_scan` | zh_hant | **scan (180 DPI)** | 34 (0/30/1/0) | **78.93** | **0.694** | 30 / 24 / 19 | **33.3%** | 2.9% | **0.942** | 0/0 (0) | 5 (5) | 0 / 0 | **1.51** | 392.7s (11.55s) | **441.8 MB** | **PASS (0e/0w)** | $0.0563 ($0.166) |

`‡` `c_ko_phwr_translate` timed out before writing `report.json`; its partial API spend was not logged in `runs.jsonl` (cached responses remain under `bench/campaign/raw/layer_c_test_live_cache/`). It was **not** re-run in order to preserve single-blind integrity.

**Cost Breakdown (4 completed blind `test` books, 145 pages, `$0.2870`, `$0.198 / 100p`)**:
- Planning (Decisions API): `$0.0233` (8.1%)
- Transcription (VLM): `$0.2418` (84.3%)
- Verification (Tier 1): `$0.0221` (7.7%)
- Escalation: `$0.0000` (0.0%)
- **Degraded pages**: `c_en_gazemem` hit **`vlm_length_exhausted` on 6/30 pages** (`p7, p15, p16, p18, p21, p24`), explaining its `36.37s/p` tail latency and `NES=0.759` vs `0.917` offline; the other 3 completed books had **0 degraded pages**.
- **Blind live highlights vs same 4 books offline (prose reference only)**: mean `Book/100` moved from `44.12` (offline) to **`61.63`** (live, `+17.51` pts on the 4 completed books), driven by **`c_zht_bureaucracy_scan` (`40.00 → 78.93`, `NES 0.000 → 0.942`, `TOC F1 0.000 → 0.694`, EPUB `19.79 → 1.51 MiB` = 13.1× smaller)**, **`c_ja_soccer_thesis` (`28.62 → 55.84`, `NES 0.229 → 0.831`, `tbl 0 → 6`)**, **`c_en_gazemem` (`tbl 0 → 14`)**, and **`c_zhs_web6_whitepaper` (`tbl 0 → 22`, `img 32 → 9`, EPUB `10.69 → 3.10 MiB`)**. Peak RSS stayed flat at **`441.8–476.6 MB`**.

### B.2 Reference: `v0` `dev` Live VLM (5 Books · 155 Pages, `UNSPINE_VISION_CONCURRENCY=2`, C2 `eval-book` Rescore)

| `book_id` | Lang | Mode | Pages (NF/VLM/Fix/Deg) | Comp/100 | TOC F1 | Stitch% | HF Leak% | NES | FN% | Fig% | Time (s/p) | EC v5.4.0 | API USD (`$/100p`) |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|
| `c_en_harness_handbook` | en | digital | 29 (15/14/0/1) | 59.94 | 0.377 | 33.3% | 0.0% | 0.721 | 0.0% | 83.3% | 148.3s (5.11s) | PASS | $0.0432 ($0.149) |
| `c_ja_nanzan_verb_scan` | ja | real_scan | 21 (0/21/0/0) | **78.79** | 0.364 | 100.0%* | 0.0% | 1.000* | **100.0%** | 100.0% | 170.2s (8.11s) | PASS | $0.0535 ($0.255) |
| `c_ko_phwr_measles` | ko | digital | 28 (5/23/0/3) | 60.88 | 0.200 | 0.0% | 0.0% | 0.844 | 0.0% | 100.0% | 218.0s (7.79s) | PASS | $0.0599 ($0.214) |
| `c_zhs_hydroagent_wp` | zh_hans | digital | 39 (2/36/1/3) | 69.26 | 0.400 | 33.3% | 0.0% | 0.730 | 100.0% | 100.0% | 328.8s (8.43s) | PASS | $0.0897 ($0.230) |
| `c_zht_robot_street_ch0` | zh_hant | digital | 38 (9/29/0/0) | 46.47 | 0.176 | 0.0% | 0.0% | 0.950 | 100.0% | 100.0% | 204.2s (5.37s) | PASS | $0.0587 ($0.154) |
| **All `v0 dev` live** | — | — | **155** | **63.07** | **0.303** | **33.3%** | **0.0%** | **0.849** | — | **96.7%** | **17m 49.5s (6.90s)** | **5/5 PASS** | **$0.3050 ($0.197)** |

Note the **identical unit economics** between `v0 dev` live (`$0.197/100p`) and blind `C2 test` live (`$0.198/100p` on 145 completed pages).

---

## Part C — Open Issues & Priorities After Layer C

1. **P0 — `vlm_length_exhausted` retries & single-book latency spikes at `concurrency=1`**: `c_ko_phwr_translate` (31p) timed out at `1,200s` (`exit=124`), and `c_en_gazemem` (30p) spent `1,091s` (`36.37s/p`) with 6/30 `vlm_length_exhausted` pages (plus 6/155 on `v0 dev` live). Raise `max_tokens` selectively on truncation or fast-fail earlier to `NativeFast`.
2. **P0 — H/F wipe-guard over-protection (generalized to blind `test`)**: `8.0%` `dev` / `13.2%` `test` offline (`100.0%` on both PHWR journals and `c_en_forging_obstacles`, `49–50%` on both J-STAGE journals).
3. **P0 — Broken ToUnicode CMap detection**: `c_zhs_cpp_design` (`2,644` `U+6210..U+6280` chars) still silently passes through `NativeFast` with `0` degraded pages.
4. **P1 — Remaining duplicate images, scan PNG bloat, and large-book RSS**: `hydroagent` 34 dup / `ai_mgmt` 12 dup / `policy_wp` 8 dup; `c_en_kybalion_scan` 232p offline EPUB = `50.67 MiB`, max RSS = `828.2 MB` (`c_ja_nspire_manual` 189p).
5. **P1 — `nav[toc]` over-generation, offline `<table>`/footnotes, and `eval-book --split test`**: Support a `--frozen-manifest` flag in `eval-book` instead of hardcoding `FROZEN.sha256`; trim table-header/box-label headings; note `c_en_gazemem` (`exp~64`) and `c_ja_soccer_thesis` (`exp~13`) emitted `0/0` `noteref`/`aside` in live `C2`.
6. **P2 — Clean `dev` latency regression** (`0.26s → 0.70s/p` offline `v0 → C2`) and `c_ko_dna_whitepaper` (`0%` figures on blind `test`).
