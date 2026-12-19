# Layer C Cycle 1 Verification Report (`3dfb1c4` · `dev` Only)

> **Binary**: `./target/release/unspine` built at `3dfb1c4` (includes `c2821ad` Poppler/ObjStm/`eval-book` fixes + `3dfb1c4` H/F wipe guard & RAM eviction).
> **Scope**: `dev` split only (19 books, 1,524 pages), offline `--replay`, **zero API calls**.
> **Frozen Split**: `corpus/campaign/FROZEN_CAMPAIGN_C.sha256` untouched and verified **38/38 OK** (`test` never read or run). **Zero `crates/` edits.**
> **Outputs**: `bench/campaign/outputs/layer_c_dev_c1_offline/{eval_book.md,v0_offline_rescore.md,v0_live_rescore.md,runs.jsonl,diagnostics.json}`.

## 1. Executive Summary

Cycle 1 **fixed the `eval-book` `page-list` scorer bug** (`+0.132` TOC F1 on v0 offline, `+0.119` on v0 live), **fixed duplicate PNG references on `c_en_game_of_life_scan`** (`192 -> 98`, `dup 94 -> 0`), and **trimmed `TOC F1` slightly (`+0.009` on 18 completed books, CI crosses 0)** — **but introduced 3 statistically significant / P0 regressions** on `dev`:

1. **P0 Crash**: `c_ko_medical_ai_guide` (157p, 30.97 MB) regressed `exit=0 (48.6s) -> exit=1 (147.9s)` with `pdftoppm timed out after 25s`.
2. **P1 Prose-Loss Regression**: `Text NES` fell **`0.666 -> 0.631` (`Δ=-0.035`, 95% CI `[-0.073, -0.006]`)** across 18 completed books (ALL 19: `0.680 -> 0.598`, `[-0.196, -0.012]`), dropping 20–22% of extracted characters on `c_ja_fin_exclusion_wp` (`27,969 -> 22,341`) and `c_en_harness_handbook` (`95,788 -> 74,421`).
3. **P1 H/F Wipe-Guard & Perf/RSS Regressions**: Running headers leaked back into `<p>` on **`c_ko_phwr_measles` (`0 -> 28/28` pages)** and **`c_ja_jnlp_jmteb` (`0 -> 26/52` pages, `HF Leak% = 50.0%`)**, peak RSS **rose `+39.74 MB` (`[+22.53, +58.31]`)** on 18 completed books, and `sec/page` rose **`0.25s -> 0.41s` (`[+0.05, +0.30]`)** (5.4–5.7× slower on Korean digital PDFs).

Overall `Mean Book/100` (all 19, crash=`0.0`, both scored by fixed `eval-book`): **`54.86 -> 50.83` (`Δ=-4.03`, 95% CI `[-10.30, -0.39]`, W-T-L `1-10-8`)**. Excluding the crash (18 books): **`54.83 -> 53.66` (`Δ=-1.17`, 95% CI `[-2.45, -0.22]`, W-T-L `1-10-7`)**.

## 2. Evaluator Fix Isolation (`v0` EPUBs: Old `eval-book` → Fixed `eval-book`)

Re-scoring the **exact unchanged v0 EPUBs** isolates the `c2821ad` evaluator changes (`adapter.rs` restricting TOC to `nav[epub:type="toc"]`, `book.rs` excluding vacuous `1.0` weights and re-normalizing, adding `is_unspine_tool` → `Native EPUB3` badge, and exposing per-book `NES` and `FN%`):

| Unchanged v0 Run | Metric | Old `eval-book` | Fixed `eval-book` | Paired Δ (95% Bootstrap CI, 10k resamples) | Why It Changed |
|---|---|---:|---:|---:|---|
| `v0_offline` (19 books) | **Book Comp/100** | 59.964 | **54.858** | **-5.105** `[-8.510, -1.936]` | Vacuous `1.0` terms removed & re-normalized (e.g. `c_ja_nanzan_verb_scan` `65.00→41.67`, `c_ko_phwr_korglass_scan` `74.75→57.92`) |
| `v0_offline` (19 books) | **TOC F1** | 0.242 | **0.374** | **+0.132** `[+0.083, +0.185]` | `<nav epub:type="page-list">` anchors no longer counted as false-positive chapters |
| `v0_live` (5 books) | **Book Comp/100** | 67.074 | **63.392** | **-3.682** `[-9.062, +1.148]` | Same re-normalization (`c_zht_robot_street_ch0` `60.88→46.47`, `c_ja_nanzan_verb_scan` `83.81→78.79`) |
| `v0_live` (5 books) | **TOC F1** | 0.184 | **0.303** | **+0.119** `[+0.089, +0.152]` | `page-list` excluded (`c_zhs_hydroagent_wp` `0.253→0.400`, `c_ja_nanzan_verb_scan` `0.190→0.364`) |

> **Subtle remaining `eval-book` bug**: `book.rs` `looks_like_regex()` checks `\d`/`\s`/`\w`/`^`/`$`/`|`/`[`/`(?:`/`.*`/`.+`, so `www\.phwr\.org` is treated as a **literal** string containing backslashes. Consequently, `eval-book` reported **`HF Leak% = 0.0%` on `c_ko_phwr_measles` in Cycle 1 even though `www.phwr.org` actually leaked into 28/28 pages!**

## 3. Engine Delta: Cycle 1 (`3dfb1c4`) vs `v0` Offline (Both Scored by Fixed `eval-book`)

Paired bootstrap 95% CI (10,000 deterministic resamples, seed `4242`).

### 3.1 All 19 `dev` Books (Crash Scored as `0.0`)

| Metric | `v0` Offline (rescore) | Cycle 1 Offline | Paired Δ (95% CI) | W–T–L | Verdict |
|---|---:|---:|---:|---:|---|
| **Book Comp/100** | 54.858 | **50.833** | **-4.026** `[-10.302, -0.385]` | 1–10–8 | **Significantly Lower** |
| **TOC F1** | 0.374 | 0.378 | +0.004 `[-0.013, +0.024]` | 4–11–4 | Statistically Tied |
| **Stitch%** | 30.7% | 30.7% | +0.0% `[+0.0, +0.0]` | 0–19–0 | Tied |
| **HF Leak%** (lower better) | 0.0% | **2.6%** | +2.6% `[+0.0, +7.9]` | 1–18–0* | Regressed on 2 books (1 masked by `looks_like_regex`) |
| **Text NES** | 0.680 | **0.598** | **-0.083** `[-0.196, -0.012]` | 2–8–9 | **Significantly Lower** |
| **Fig%** | 100.0% | 94.7% | -5.3% `[-15.8, +0.0]` | 0–18–1 | Crash penalty only (`c_ko_medical_ai_guide`) |
| **EPUBCheck v5.4.0** | **19/19 PASS** | **18/19 PASS** | -1 (crash) | — | 18/18 built EPUBs `0e/0w`; 1 missing (`exit=1`) |
| **Peak RSS (MB)** | 513.31 | 533.43 | +20.13 `[-26.89, +52.75]` | — | Tied (skewed by crash exiting early at 363.6 MB) |
| **Sec/Page** | 0.26s | **0.44s** | **+0.18s** `[+0.07, +0.33]` | — | **Significantly Slower** (total wall `5m59s → 9m29s`) |

`*` Note: script tallied numeric `c1 > v0` as `W=1` for `hf_leak_pct`; directionally higher `HF Leak%` is a **loss** (regression).

### 3.2 18 Completed Books (Excluding `c_ko_medical_ai_guide` Crash)

| Metric | `v0` Offline | Cycle 1 Offline | Paired Δ (95% CI) | W–T–L | Verdict |
|---|---:|---:|---:|---:|---|
| **Book Comp/100** | 54.831 | **53.657** | **-1.174** `[-2.453, -0.222]` | 1–10–7 | **Significantly Lower** |
| **TOC F1** | 0.390 | 0.399 | +0.009 `[-0.005, +0.029]` | 4–11–3 | Statistically Tied |
| **Stitch%** | 32.4% | 32.4% | +0.0% `[+0.0, +0.0]` | 0–18–0 | Tied |
| **HF Leak%** (lower better) | 0.0% | 2.8% | +2.8% `[+0.0, +8.3]` | 1–17–0* | Regressed (`jmteb` 50%, `measles` masked 28/28) |
| **Text NES** | 0.666 | **0.631** | **-0.035** `[-0.073, -0.006]` | 2–8–8 | **Significantly Lower** |
| **Peak RSS (MB)** | 503.12 | **542.87** | **+39.74** `[+22.53, +58.31]` | — | **Significantly Higher** (RAM eviction did not reduce RSS) |
| **Sec/Page** | 0.25s | **0.41s** | **+0.16s** `[+0.05, +0.30]` | — | **Significantly Slower** |

## 4. Targeted Regression & Fix Checklist

| Target | `v0` Offline | Cycle 1 Offline (`3dfb1c4`) | Status |
|---|---|---|---|
| **`c_en_game_of_life_scan` duplicate PNGs** | `192` `<img>` tags (`98` unique, **`dup=94`**), `p=0`, `20.78 MiB` | **`98` `<img>` tags (`98` unique, `dup=0`)**, `p=0`, `20.78 MiB`, `rss 406.5→431.7 MB` | **Fixed dup refs** (`p=0` full-page raster & 4.39× bloat remain) |
| **Other duplicate `<img>` books** | `hydroagent` dup=31 · `ai_mgmt` dup=12 · `policy_wp` dup=8 | `hydroagent` dup=31 · `ai_mgmt` dup=12 · `policy_wp` dup=8 | **Unchanged** |
| **`c_zhs_cpp_design` broken ToUnicode CMap** | `21/21` `NativeFast`, `0` deg, **`2,636`** `U+6210..U+6280` chars | `21/21` `NativeFast`, `0` deg, **`2,644`** `U+6210..U+6280` chars | **Unfixed** (still silently accepted) |
| **`c_ko_medical_ai_guide` (157p, 30.97 MB)** | `exit=0`, `48.6s`, `0.31s/p`, `EC=PASS`, `comp=55.35` | **`exit=1`, `147.9s`, `pdftoppm timed out after 25s`** | **New P0 Regression** (`c2821ad` 25s Poppler cap) |
| **`c_ko_phwr_measles` H/F & latency** | `hf=0`, `0.23s/p`, `toc=8`, `p=361` | **`hf=28/28` (`www.phwr.org Vol 19 , No 45 , 2026 1933 ...`)**, **`1.30s/p` (5.7×)**, `toc=9`, `p=374` | **New P1 Regression** |
| **`c_ja_jnlp_jmteb` H/F** | `hf=0`, `0.18s/p`, `toc=22`, `p=658` | **`hf=26/52` (`Vol. 33 No. 4 December 2026`)**, `0.24s/p`, `toc=23`, `p=692` | **New P1 Regression** (`comp 49.66→40.43`) |
| **`c_en_harness_handbook` TOC vs NES** | `toc=47`, `p=641` (`95,788` chars), `NES=0.868` | `toc=30` (`TOC F1 0.351→0.500`), **`p=379` (`74,421` chars, -22.3%)**, **`NES=0.667`** | Mixed (TOC cleaner, prose lost!) |
| **`c_ja_fin_exclusion_wp` TOC vs NES** | `toc=30`, `p=346` (`27,969` chars), `NES=0.953` | `toc=27` (`TOC F1 0.500→0.537`), **`p=213` (`22,341` chars, -20.1%)**, **`NES=0.689`** | Mixed (TOC cleaner, prose lost!) |
| **Long-book Peak RSS (`117–287p`)** | `rough_set` 698.2 · `stats_1886` 554.2 · `citespace` 642.1 · `ai_mgmt` 725.7 MB | `rough_set` **765.7** · `stats_1886` **694.8** · `citespace` **673.6** · `ai_mgmt` **712.0** MB | **Regressed** (+39.7 MB mean across 18 books) |
| **Offline `<table>` & footnotes** | `0` tables, `0` footnotes (19/19) | `0` tables, `0` footnotes (19/19) | **Unchanged** |
| **EPUBCheck v5.4.0** | 19/19 PASS (`0e/0w`) | 18/18 built PASS (`0e/0w`), 1 missing (`exit=1`) | Clean on built EPUBs |

## 5. Per-Book Comparison (`v0` Rescored → Cycle 1 Offline)

| `book_id` | Comp (`v0→C1`, Δ) | TOC F1 (`v0→C1`) | Stitch% | HF% (`v0→C1`) | NES (`v0→C1`) | RSS MB (`v0→C1`) | Sec/p (`v0→C1`) | EPUBCheck |
|---|---:|---:|---:|---:|---:|---:|---:|---|
| `c_en_game_of_life_scan` | 33.69 → 33.69 (+0.00) | 0.182 → 0.182 | 0.0 → 0.0 | 0.0 → 0.0 | 0.000 → 0.000 | 406.5 → 431.7 | 0.67 → 0.84 | PASS (0e/0w) |
| `c_en_harness_handbook` | 59.76 → 58.54 (-1.22) | 0.351 → 0.500 | 33.3 → 33.3 | 0.0 → 0.0 | 0.868 → 0.667 | 446.4 → 463.3 | 0.22 → 0.31 | PASS (0e/0w) |
| `c_en_llm_sem` | 85.80 → 85.52 (-0.28) | 0.833 → 0.833 | 83.3 → 83.3 | 0.0 → 0.0 | 0.992 → 0.981 | 444.0 → 509.5 | 0.14 → 0.20 | PASS (0e/0w) |
| `c_en_rough_set_handbook` | 48.14 → 48.17 (+0.03) | 0.151 → 0.152 | 16.7 → 16.7 | 0.0 → 0.0 | 0.840 → 0.840 | 698.2 → 765.7 | 0.15 → 0.18 | PASS (0e/0w) |
| `c_ja_fin_exclusion_wp` | 60.55 → 54.07 (-6.48) | 0.500 → 0.537 | 16.7 → 16.7 | 0.0 → 0.0 | 0.953 → 0.689 | 432.3 → 453.2 | 0.18 → 0.26 | PASS (0e/0w) |
| `c_ja_jnlp_jmteb` | 49.66 → 40.43 (-9.23) | 1.000 → 1.000 | 0.0 → 0.0 | 0.0 → **50.0** | 0.249 → 0.255 | 440.7 → 502.8 | 0.18 → 0.24 | PASS (0e/0w) |
| `c_ja_nanzan_verb_scan` | 41.67 → 41.67 (+0.00) | 0.000 → 0.000 | 100.0 → 100.0 | 0.0 → 0.0 | 1.000 → 1.000 | 437.8 → 517.3 | 0.26 → 0.34 | PASS (0e/0w) |
| `c_ja_statistics_1886` | 26.16 → 26.42 (+0.26) | 0.000 → 0.000 | 0.0 → 0.0 | 0.0 → 0.0 | 0.124 → 0.135 | 554.2 → 694.8 | 0.20 → 0.23 | PASS (0e/0w) |
| `c_ko_medical_ai_guide` | 55.35 → **0.00 (-55.35)** | 0.083 → 0.000 | 0.0 → 0.0 | 0.0 → 0.0 | 0.947 → 0.000 | 696.6 → 363.6 | 0.31 → 0.94 | **FAIL (exit 1)** |
| `c_ko_phwr_korglass_scan` | 57.92 → 57.92 (+0.00) | 1.000 → 1.000 | 100.0 → 100.0 | 0.0 → 0.0 | 0.000 → 0.000 | 471.4 → 516.3 | 0.44 → 0.63 | PASS (0e/0w) |
| `c_ko_phwr_measles` | 56.89 → 56.63 (-0.26) | 0.267 → 0.250 | 0.0 → 0.0 | 0.0 → 0.0\* | 0.840 → 0.844 | 463.4 → 479.5 | 0.23 → **1.30** | PASS (0e/0w) |
| `c_ko_prospect_thesis` | 64.95 → 63.60 (-1.35) | 0.500 → 0.500 | 33.3 → 33.3 | 0.0 → 0.0 | 0.940 → 0.882 | 438.2 → 515.4 | 0.17 → **0.91** | PASS (0e/0w) |
| `c_zhs_citespace_guide` | 79.16 → 78.80 (-0.36) | 0.333 → 0.339 | 100.0 → 100.0 | 0.0 → 0.0 | 0.989 → 0.972 | 642.1 → 673.6 | 0.16 → 0.18 | PASS (0e/0w) |
| `c_zhs_cpp_design` | 78.41 → 78.41 (+0.00) | 0.514 → 0.514 | 100.0 → 100.0 | 0.0 → 0.0 | 1.000 → 1.000 | 460.5 → 464.0 | 0.18 → 0.23 | PASS (0e/0w) |
| `c_zhs_hydroagent_wp` | 49.96 → 48.99 (-0.97) | 0.392 → 0.351 | 0.0 → 0.0 | 0.0 → 0.0 | 0.368 → 0.361 | 438.2 → 460.5 | 0.24 → 0.26 | PASS (0e/0w) |
| `c_zhs_nmt_manual_scan` | 29.41 → 29.41 (+0.00) | 0.000 → 0.000 | 0.0 → 0.0 | 0.0 → 0.0 | 0.000 → 0.000 | 573.9 → 628.6 | 0.59 → 0.63 | PASS (0e/0w) |
| `c_zht_ai_mgmt_book` | 56.40 → 55.64 (-0.76) | 0.156 → 0.145 | 0.0 → 0.0 | 0.0 → 0.0 | 0.927 → 0.900 | 725.7 → 712.0 | 0.17 → 0.17 | PASS (0e/0w) |
| `c_zht_policy_wp` | 56.12 → 54.65 (-1.47) | 0.410 → 0.410 | 0.0 → 0.0 | 0.0 → 0.0 | 0.988 → 0.925 | 538.9 → 508.0 | 0.13 → 0.14 | PASS (0e/0w) |
| `c_zht_robot_street_ch0` | 52.31 → 53.26 (+0.95) | 0.429 → 0.462 | 0.0 → 0.0 | 0.0 → 0.0 | 0.902 → 0.902 | 443.8 → 475.4 | 0.27 → 0.29 | PASS (0e/0w) |

`\*` Masked in `eval-book` by `looks_like_regex()` not treating `\.` as regex; actual HTML contains `www.phwr.org` on **28/28** pages (`0` in `v0`).

## 6. Recommended Fixes Before Next Cycle

1. **Fix `pdftoppm` 25s timeout on heavy/multi-page books** (`c_ko_medical_ai_guide` crashed at 147.9s; `c_ko_phwr_measles` & `c_ko_prospect_thesis` slowed 5.4–5.7×).
2. **Investigate the 20–22% prose drop** on `c_ja_fin_exclusion_wp` (`27,969 → 22,341` chars) and `c_en_harness_handbook` (`95,788 → 74,421` chars), and **rebalance the H/F wipe guard** so `www.phwr.org` (`28/28`) and `Vol. 33 No. 4` (`26/52`) are still stripped.
3. **Fix `book.rs` `looks_like_regex()`** to recognize `\.` (and run `re.I` consistently) so `www\.phwr\.org` is caught by `eval-book`.
4. **Still open from W3**: `c_zhs_cpp_design` shifted-CMap gate (`2,644` `U+6210..U+6280` chars), remaining duplicate `<img>` refs (`hydroagent` 31, `ai_mgmt` 12, `policy_wp` 8), true `nav[toc]` bloat (`226/23`), offline `<table>`/footnotes, and peak RSS scaling (`+39.7 MB` in Cycle 1).
