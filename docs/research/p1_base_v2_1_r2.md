# Corpus v2 Dev Evaluation — `BASE-V2.1-R2` (`base_v2_1_r2`)

- **Evaluated UTC:** `2026-12-20T09:32:46Z`
- **Binary Git SHA:** `b759ff6` (`unspine`)
- **Model / Decisions:** `muse-ember-1.1` / `liquid` (`d1.3-ultra`)
- **Concurrency / Timeout / Mode:** `UNSPINE_VISION_CONCURRENCY=2` / `360s` / `live`
- **Ruler:** `eval-ruler-v2.1` (Python SHA-256: `54c74e95a48a13ae5000986fb075c24389e2128521e2e9b75e8a102810054623`, Rust SHA-256: `a806ee9cc09cc1b9e00de21f0c71cc87072c782aaa7ec5053db0a7ebdaaf951f`)
- **Timeout Gate (`timeouts == 0`):** `PASS` (timeouts=`0`, failures=`0`; means exclude incomplete runs — NEVER folded as `0.0`)
- **Dev Split SHA-256:** `4d75fc4c7eeb7ab4596a64e314a3aa6abae626936770a39f4f6fd3e75801e75c` (`corpus/v2/dev_split.json`)
- **EPUBCheck:** `enabled` (pass `29/29`, fail `0`)
- **Total Spend / Latency:** `$0.6124` (`$0.00204/p`, tokens `3,315,742` in / `537,968` out, reasoning `295,405`, cached `1,354,632`) | `1981.4s` total (`6605 ms/p`, book p50 `58.7s`)

## 1. All dev (29 books)

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **All dev** | 29/29 | 0/0 | 300 | **87.63** | 0.669 | 0.578 | 0.756 | 75.2% | 98.0% | 84.3% | 1.4% | 0.925 | 98.3% | 89.1% | 29/29 |

## 2. `dev-A` (19 books — tuning) vs `dev-B` (10 books — GATE-1 holdout)

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `dev-A` (tuning) | 19/19 | 0/0 | 194 | **88.68** | 0.682 | 0.564 | 0.787 | 79.3% | 98.2% | 87.4% | 2.1% | 0.936 | 97.5% | 87.6% | 19/19 |
| `dev-B` (GATE-1 holdout) | 10/10 | 0/0 | 106 | **85.64** | 0.643 | 0.605 | 0.695 | 67.6% | 97.5% | 78.5% | 0.0% | 0.903 | 100.0% | 92.1% | 10/10 |

## 3. Track A (`synthetic_exact`) vs Track B (`real_public`) + Sim-to-Real Gap

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Track A: `synthetic_exact` | 16/16 | 0/0 | 140 | **91.52** | 0.761 | 0.649 | 0.873 | 81.7% | 97.9% | 88.1% | 0.9% | 0.970 | 100.0% | 82.5% | 16/16 |
| Track B: `real_public` | 13/13 | 0/0 | 160 | **82.86** | 0.554 | 0.490 | 0.611 | 66.5% | 98.1% | 79.6% | 1.9% | 0.868 | 96.3% | 97.2% | 13/13 |
| **Sim-to-Real Gap (`Synth - Real`)** | — | — | — | **+8.66** | +0.207 | +0.159 | +0.263 | +15.2%p | -0.2%p | +8.5%p | -1.0%p | +0.102 | +3.7%p | — | — |

## 4. Korean Subtotal vs Non-Korean, Languages, and Digital vs Scan

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Korean (`ko`)** | 14/14 | 0/0 | 151 | **87.66** | 0.680 | 0.607 | 0.762 | 75.1% | 100.0% | 85.0% | 2.2% | 0.918 | 97.0% | 99.1% | 14/14 |
| Non-Korean (`en/ja/zh`) | 15/15 | 0/0 | 149 | **87.61** | 0.658 | 0.551 | 0.749 | 75.4% | 96.1% | 83.7% | 0.6% | 0.931 | 99.6% | 79.8% | 15/15 |
| Digital native | 16/16 | 0/0 | 171 | **88.39** | 0.620 | 0.485 | 0.752 | 84.7% | 97.9% | 90.0% | 1.4% | 0.931 | 99.6% | 90.8% | 16/16 |
| Scan (incl. 2-up & real_layout) | 13/13 | 0/0 | 129 | **86.70** | 0.728 | 0.693 | 0.760 | 62.3% | 98.1% | 77.3% | 1.3% | 0.917 | 96.7% | 87.0% | 13/13 |
| lang=`ko` | 14/14 | 0/0 | 151 | **87.66** | 0.680 | 0.607 | 0.762 | 75.1% | 100.0% | 85.0% | 2.2% | 0.918 | 97.0% | 99.1% | 14/14 |
| lang=`en` | 5/5 | 0/0 | 47 | **85.63** | 0.450 | 0.275 | 0.626 | 100.0% | 95.0% | 95.0% | 0.0% | 0.946 | 100.0% | 97.9% | 5/5 |
| lang=`ja` | 3/3 | 0/0 | 32 | **81.21** | 0.748 | 0.630 | 0.867 | 33.3% | 100.0% | 56.7% | 0.0% | 0.828 | 100.0% | 97.8% | 3/3 |
| lang=`zh_hans` | 4/4 | 0/0 | 42 | **93.66** | 0.758 | 0.682 | 0.793 | 100.0% | 91.7% | 97.1% | 0.0% | 0.954 | 100.0% | 61.9% | 4/4 |
| lang=`zh_hant` | 3/3 | 0/0 | 28 | **89.23** | 0.781 | 0.759 | 0.779 | 60.0% | 100.0% | 74.0% | 2.8% | 0.976 | 98.1% | 55.5% | 3/3 |

## 5. Routing, Reliability & Cost Telemetry

| Metric | Value |
|---|---:|
| NativeFast pages | 38 |
| VLM pages | 265 |
| FixedRaster pages | 2 |
| Skipped blank pages | 1 |
| Degraded pages | 9 |
| Timeouts / Failures (excluded from means) | `0` / `0` (gate `timeouts==0`: `PASS`) |
| Pending HITL reviews (All / completed pages) | 400 / 300p (**133.33** / 100p) |
| `reviews_per_100p` — Digital | 287 / 171p (**167.84** / 100p) |
| `reviews_per_100p` — Scan | 113 / 129p (**87.60** / 100p) |
| Tier-A valid EPUBs | 29/29 |
| EPUBCheck passed / failed | 29 / 0 |
| `slot_ledger_ok` | 12/29 |
| Total spend (USD) | `$0.6124` (`$0.00204/p`) |
| Tokens in / out / reasoning / cached | `3,315,742` / `537,968` / `295,405` / `1,354,632` |
| Total / per-page / p50 book time | `1981.4s` / `6605 ms/p` / `58.7s` |

### Review Kind Breakdown (`events.jsonl`)

| `review_kind` | Count |
|---|---:|
| `tier0_mismatch` | 219 |
| `damaged_scan` | 123 |
| `reading_order` | 41 |
| `figure_crop` | 8 |
| `length_exhausted` | 7 |
| `low_conf_cjk` | 2 |

### Failed Page Check Breakdown (`report.json` proxy)

| Check Name | Count |
|---|---:|
| `transcription_complete` | 157 |
| `overall_fidelity` | 147 |
| `reading_order_correct` | 114 |
| `crit_tok_f1` | 100 |
| `slot_accounting_bijection` | 99 |
| `needs_human_review` | 58 |
| `footnote_bijection` | 20 |
| `crop_includes_body_or_caption` | 8 |
| `any_unboxed_visual` | 3 |
| `crop_clips_content` | 2 |
| `header_footer_leaked` | 1 |
| `script_preservation` | 1 |
| `tc_sc_drift` | 1 |

## 6. Paired Bootstrap 95% CI & W-T-L vs `BASE-v2.1-AUDITED`

> 10,000 resamples; tie band `|Δ| < 0.5` Book/100.

| Slice | Paired | Mean Δ | 95% CI | W-T-L | Verdict |
|---|---:|---:|---:|---:|---|
| All dev | 29 | +0.63 | [-0.74, +2.11] | 13-10-6 | **Statistically Tied** |
| `dev-A` | 19 | +0.16 | [-1.35, +1.51] | 9-6-4 | **Statistically Tied** |
| `dev-B` (holdout) | 10 | +1.53 | [-1.09, +4.78] | 4-4-2 | **Statistically Tied** |
| `synthetic_exact` | 16 | +1.08 | [-0.34, +3.08] | 7-7-2 | **Statistically Tied** |
| `real_public` | 13 | +0.09 | [-2.28, +2.31] | 6-3-4 | **Statistically Tied** |
| `ko` | 14 | +1.62 | [-0.91, +4.25] | 7-5-2 | **Statistically Tied** |
| Non-`ko` | 15 | -0.30 | [-1.43, +0.69] | 6-5-4 | **Statistically Tied** |
| Digital | 16 | +1.01 | [-0.78, +3.11] | 7-6-3 | **Statistically Tied** |
| Scan | 13 | +0.17 | [-1.94, +2.06] | 6-4-3 | **Statistically Tied** |

## 7. Per-Book Scores & Telemetry

| Book ID | Split | Track | Lang | Mode | P | Status | **Book/100** | TOC | H1 | Full | Pos% | Neg% | Stitch | HF% | NES | Media | CritNum | NF/VLM/FR | Deg | Rev | Cost | Sec | EC |
|---|---|---|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---|
| `v2d_en_acad_2col` | `dev-A` | synth | `en` | digital | 7 | OK | **88.00** | 0.400 | 0.000 | 0.800 | 100.0% | 100.0% | 100.0% | 0.0% | 1.000 | 100.0% | 100.0% | 0/7/0 | 0 | 18 | $0.0145 | 43.4 | `passed` |
| `v2d_en_book_1col` | `dev-A` | synth | `en` | digital | 12 | OK | **81.96** | 0.250 | 0.000 | 0.500 | 100.0% | 100.0% | 100.0% | 0.0% | 0.983 | 100.0% | 89.5% | 7/5/0 | 0 | 22 | $0.0074 | 28.7 | `passed` |
| `v2d_en_degraded_scan` | `dev-A` | synth | `en` | scan | 6 | OK | **93.52** | 0.676 | 0.500 | 0.852 | 100.0% | 100.0% | 100.0% | 0.0% | 1.000 | 100.0% | 100.0% | 0/6/0 | 0 | 11 | $0.0122 | 48.7 | `passed` |
| `v2d_ja_tategaki_digital` | `dev-A` | synth | `ja` | digital | 10 | OK | **87.56** | 1.000 | 1.000 | 1.000 | 25.0% | 100.0% | 51.2% | 0.0% | 0.959 | 100.0% | 100.0% | 0/10/0 | 0 | 10 | $0.0171 | 52.2 | `passed` |
| `v2d_ja_tategaki_scan` | `dev-B` | synth | `ja` | scan | 10 | OK | **79.59** | 0.903 | 0.889 | 0.917 | 0.0% | 100.0% | 35.0% | 0.0% | 0.880 | 100.0% | 100.0% | 0/10/0 | 0 | 5 | $0.0178 | 67.5 | `passed` |
| `v2d_ko_essay_1col` | `dev-A` | synth | `ko` | digital | 14 | OK | **92.00** | 0.776 | 0.667 | 0.885 | 100.0% | 100.0% | 100.0% | 14.3% | 0.992 | 100.0% | 100.0% | 2/12/0 | 0 | 31 | $0.0192 | 55.5 | `passed` |
| `v2d_ko_journal_mixed` | `dev-A` | synth | `ko` | digital | 6 | OK | **87.69** | 0.389 | 0.000 | 0.778 | N/A | 100.0% | 100.0% | 0.0% | 0.996 | 100.0% | 100.0% | 0/6/0 | 0 | 10 | $0.0137 | 39.0 | `passed` |
| `v2d_ko_law_statute` | `dev-A` | synth | `ko` | digital | 12 | OK | **93.49** | 0.750 | 0.667 | 0.833 | 100.0% | 100.0% | 100.0% | 0.0% | 0.925 | 100.0% | 100.0% | 3/9/0 | 0 | 19 | $0.0168 | 63.2 | `passed` |
| `v2d_ko_monograph_scan` | `dev-A` | synth | `ko` | scan | 9 | OK | **96.22** | 0.923 | 0.889 | 0.957 | 100.0% | 100.0% | 100.0% | 0.0% | 0.916 | 100.0% | 100.0% | 0/9/0 | 0 | 13 | $0.0161 | 58.7 | `passed` |
| `v2d_ko_tables_report` | `dev-B` | synth | `ko` | digital | 8 | OK | **97.66** | 0.884 | 0.889 | 0.880 | 100.0% | 100.0% | 100.0% | 0.0% | 0.999 | 100.0% | 100.0% | 1/7/0 | 0 | 23 | $0.0144 | 46.6 | `passed` |
| `v2d_ko_tech_2col` | `dev-A` | synth | `ko` | digital | 7 | OK | **94.59** | 0.778 | 0.667 | 0.889 | 100.0% | 100.0% | 100.0% | 0.0% | 0.952 | 100.0% | 100.0% | 0/7/0 | 0 | 12 | $0.0159 | 43.4 | `passed` |
| `v2d_ko_twoup_scan` | `dev-B` | synth | `ko` | 2up-scan | 6 | OK | **98.19** | 0.924 | 0.889 | 0.960 | 100.0% | 100.0% | 100.0% | 0.0% | 0.999 | 100.0% | 100.0% | 0/12/0 | 0 | 7 | $0.0187 | 77.9 | `passed` |
| `v2d_real_en_genzh_scan` | `dev-B` | real | `en` | scan | 10 | OK | **74.79** | 0.368 | 0.444 | 0.292 | N/A | 75.0% | 75.0% | 0.0% | 0.810 | 100.0% | 100.0% | 0/10/0 | 0 | 2 | $0.0222 | 69.3 | `passed` |
| `v2d_real_en_sae_annot` | `dev-B` | real | `en` | digital | 12 | OK | **89.90** | 0.557 | 0.429 | 0.686 | 100.0% | 100.0% | 100.0% | 0.0% | 0.938 | 100.0% | 100.0% | 4/8/0 | 0 | 8 | $0.0308 | 77.4 | `passed` |
| `v2d_real_ja_vqa_gaze` | `dev-A` | real | `ja` | digital | 12 | OK | **76.48** | 0.342 | 0.000 | 0.683 | 75.0% | 100.0% | 83.8% | 0.0% | 0.645 | 100.0% | 93.3% | 0/12/0 | 0 | 9 | $0.0309 | 105.4 | `passed` |
| `v2d_real_ko_althusius_scan` | `dev-B` | real | `ko` | scan | 12 | OK | **80.70** | 0.750 | 0.667 | 0.833 | 25.0% | 100.0% | 51.2% | 0.0% | 0.917 | 100.0% | 87.5% | 0/12/0 | 0 | 12 | $0.0255 | 82.6 | `passed` |
| `v2d_real_ko_butterfly_ws_scan` | `dev-A` | real | `ko` | scan | 9 | OK | **85.26** | 1.000 | 1.000 | 1.000 | 20.0% | 100.0% | 48.0% | 0.0% | 0.893 | 100.0% | 100.0% | 0/9/0 | 0 | 7 | $0.0155 | 55.5 | `passed` |
| `v2d_real_ko_healing_agri_scan` | `dev-A` | real | `ko` | scan | 12 | OK | **87.62** | 0.600 | 0.400 | 0.800 | 85.7% | 100.0% | 90.7% | 16.7% | 0.999 | 100.0% | 100.0% | 0/12/0 | 0 | 16 | $0.0247 | 88.9 | `passed` |
| `v2d_real_ko_local_creators` | `dev-B` | real | `ko` | digital | 14 | OK | **78.61** | 0.667 | 0.667 | 0.667 | 28.6% | 100.0% | 53.6% | 0.0% | 0.728 | 100.0% | 100.0% | 8/6/0 | 0 | 12 | $0.0128 | 48.9 | `passed` |
| `v2d_real_ko_phwr_walk_scan` | `dev-B` | real | `ko` | scan | 14 | OK | **70.84** | 0.000 | 0.000 | 0.133 | 54.5% | 100.0% | 70.5% | 0.0% | 0.838 | 100.0% | 100.0% | 0/12/2 | 2 | 15 | $0.0472 | 147.2 | `passed` |
| `v2d_real_ko_phwr_workforce` | `dev-A` | real | `ko` | digital | 16 | OK | **82.48** | 0.493 | 0.429 | 0.558 | 62.5% | 100.0% | 75.6% | 0.0% | 0.874 | 100.0% | 100.0% | 6/10/0 | 6 | 42 | $0.0706 | 188.0 | `passed` |
| `v2d_real_ko_pm_whitepaper_scan` | `dev-A` | real | `ko` | scan | 12 | OK | **81.87** | 0.583 | 0.667 | 0.500 | 100.0% | 100.0% | 100.0% | 0.0% | 0.829 | 57.5% | 100.0% | 0/12/0 | 0 | 6 | $0.0244 | 85.5 | `passed` |
| `v2d_real_zhs_hanzi1956_scan` | `dev-A` | real | `zh_hans` | scan | 13 | OK | **96.07** | 0.889 | 0.889 | 0.727 | N/A | 100.0% | 100.0% | 0.0% | 0.914 | 100.0% | 83.3% | 0/12/0 | 0 | 10 | $0.0246 | 80.3 | `passed` |
| `v2d_real_zhs_pubchoice` | `dev-B` | real | `zh_hans` | digital | 12 | OK | **87.70** | 0.459 | 0.286 | 0.632 | 100.0% | 100.0% | 100.0% | 0.0% | 0.926 | 100.0% | 100.0% | 3/9/0 | 0 | 7 | $0.0177 | 61.0 | `passed` |
| `v2d_real_zht_steel_asean` | `dev-A` | real | `zh_hant` | digital | 12 | OK | **84.82** | 0.500 | 0.500 | 0.429 | 80.0% | 100.0% | 87.0% | 8.3% | 0.977 | 94.2% | 100.0% | 2/10/0 | 1 | 15 | $0.0285 | 81.1 | `passed` |
| `v2d_zhs_book_digital` | `dev-A` | synth | `zh_hans` | digital | 9 | OK | **92.90** | 0.762 | 0.667 | 0.857 | 100.0% | 66.7% | 88.3% | 0.0% | 1.000 | 100.0% | 37.5% | 1/8/0 | 0 | 26 | $0.0165 | 50.2 | `passed` |
| `v2d_zhs_mono_scan` | `dev-A` | synth | `zh_hans` | scan | 8 | OK | **97.98** | 0.923 | 0.889 | 0.957 | 100.0% | 100.0% | 100.0% | 0.0% | 0.977 | 100.0% | 26.7% | 0/8/0 | 0 | 3 | $0.0128 | 48.9 | `passed` |
| `v2d_zht_book_digital` | `dev-B` | synth | `zh_hant` | digital | 8 | OK | **98.40** | 0.921 | 0.889 | 0.952 | 100.0% | 100.0% | 100.0% | 0.0% | 0.999 | 100.0% | 33.3% | 1/7/0 | 0 | 23 | $0.0119 | 39.6 | `passed` |
| `v2d_zht_mono_scan` | `dev-A` | synth | `zh_hant` | scan | 8 | OK | **84.48** | 0.923 | 0.889 | 0.957 | 0.0% | 100.0% | 35.0% | 0.0% | 0.951 | 100.0% | 33.3% | 0/8/0 | 0 | 6 | $0.0120 | 46.8 | `passed` |
