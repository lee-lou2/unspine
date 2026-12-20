# Corpus v2 Dev Evaluation — `WAVEB-B1-E2-VLM-FIRST` (`waveb_e2_deva`)

- **Evaluated UTC:** `2026-12-20T06:06:53Z`
- **Binary Git SHA:** `eed0407` (`unspine`)
- **Model / Decisions:** `muse-ember-1.1` / `liquid` (`d1.3-ultra`)
- **Concurrency / Timeout / Mode:** `UNSPINE_VISION_CONCURRENCY=2` / `360s` / `live`
- **Ruler:** `eval-ruler-v2.1` (Python SHA-256: `54c74e95a48a13ae5000986fb075c24389e2128521e2e9b75e8a102810054623`, Rust SHA-256: `a806ee9cc09cc1b9e00de21f0c71cc87072c782aaa7ec5053db0a7ebdaaf951f`)
- **Timeout Gate (`timeouts == 0`):** `PASS` (timeouts=`0`, failures=`0`; means exclude incomplete runs — NEVER folded as `0.0`)
- **Dev Split SHA-256:** `4d75fc4c7eeb7ab4596a64e314a3aa6abae626936770a39f4f6fd3e75801e75c` (`corpus/v2/dev_split.json`)
- **EPUBCheck:** `enabled` (pass `19/19`, fail `0`)
- **Total Spend / Latency:** `$0.3532` (`$0.00182/p`, tokens `954,559` in / `349,972` out, reasoning `203,696`, cached `419,640`) | `1194.1s` total (`6155 ms/p`, book p50 `51.0s`)

## 1. All dev (19 books)

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **All dev** | 19/19 | 0/0 | 194 | **88.51** | 0.720 | 0.635 | 0.824 | 65.5% | 96.9% | 78.9% | 1.3% | 0.942 | 99.7% | 87.6% | 19/19 |

## 2. `dev-A` (19 books — tuning) vs `dev-B` (0 books — GATE-1 holdout)

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `dev-A` (tuning) | 19/19 | 0/0 | 194 | **88.51** | 0.720 | 0.635 | 0.824 | 65.5% | 96.9% | 78.9% | 1.3% | 0.942 | 99.7% | 87.6% | 19/19 |
| `dev-B` (GATE-1 holdout) | 0/0 | 0/0 | 0 | N/A | N/A | N/A | N/A | N/A | N/A | N/A | N/A | N/A | N/A | N/A | 0/0 |

## 3. Track A (`synthetic_exact`) vs Track B (`real_public`) + Sim-to-Real Gap

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Track A: `synthetic_exact` | 12/12 | 0/0 | 108 | **91.54** | 0.808 | 0.699 | 0.918 | 68.2% | 97.2% | 80.1% | 0.0% | 0.978 | 100.0% | 82.2% | 12/12 |
| Track B: `real_public` | 7/7 | 0/0 | 86 | **83.31** | 0.570 | 0.525 | 0.664 | 60.7% | 96.4% | 76.8% | 3.6% | 0.880 | 99.2% | 96.7% | 7/7 |
| **Sim-to-Real Gap (`Synth - Real`)** | — | — | — | **+8.23** | +0.239 | +0.174 | +0.254 | +7.5%p | +0.8%p | +3.2%p | -3.6%p | +0.099 | +0.8%p | — | — |

## 4. Korean Subtotal vs Non-Korean, Languages, and Digital vs Scan

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Korean (`ko`)** | 9/9 | 0/0 | 97 | **90.20** | 0.739 | 0.659 | 0.819 | 76.1% | 100.0% | 86.2% | 1.8% | 0.943 | 100.0% | 100.0% | 9/9 |
| Non-Korean (`en/ja/zh`) | 10/10 | 0/0 | 97 | **86.98** | 0.704 | 0.614 | 0.829 | 56.1% | 94.2% | 72.3% | 0.8% | 0.941 | 99.4% | 76.4% | 10/10 |
| Digital native | 11/11 | 0/0 | 117 | **88.29** | 0.660 | 0.544 | 0.813 | 74.2% | 94.7% | 82.9% | 0.8% | 0.943 | 99.5% | 92.8% | 11/11 |
| Scan (incl. 2-up & real_layout) | 8/8 | 0/0 | 77 | **88.81** | 0.803 | 0.760 | 0.840 | 53.1% | 100.0% | 73.3% | 2.1% | 0.940 | 100.0% | 80.4% | 8/8 |
| lang=`ko` | 9/9 | 0/0 | 97 | **90.20** | 0.739 | 0.659 | 0.819 | 76.1% | 100.0% | 86.2% | 1.8% | 0.943 | 100.0% | 100.0% | 9/9 |
| lang=`en` | 3/3 | 0/0 | 25 | **93.01** | 0.666 | 0.463 | 0.870 | 100.0% | 100.0% | 100.0% | 0.0% | 0.990 | 100.0% | 96.5% | 3/3 |
| lang=`ja` | 2/2 | 0/0 | 22 | **84.86** | 0.762 | 0.667 | 0.857 | 62.5% | 87.5% | 71.2% | 0.0% | 0.801 | 100.0% | 96.7% | 2/2 |
| lang=`zh_hans` | 3/3 | 0/0 | 30 | **87.08** | 0.864 | 0.843 | 0.870 | 0.0% | 88.9% | 52.8% | 0.0% | 0.962 | 100.0% | 49.2% | 3/3 |
| lang=`zh_hant` | 2/2 | 0/0 | 20 | **79.92** | 0.461 | 0.445 | 0.678 | 40.0% | 100.0% | 61.0% | 4.2% | 0.978 | 97.1% | 66.7% | 2/2 |

## 5. Routing, Reliability & Cost Telemetry

| Metric | Value |
|---|---:|
| NativeFast pages | 7 |
| VLM pages | 186 |
| FixedRaster pages | 0 |
| Skipped blank pages | 1 |
| Degraded pages | 7 |
| Timeouts / Failures (excluded from means) | `0` / `0` (gate `timeouts==0`: `PASS`) |
| Pending HITL reviews (All / completed pages) | 7 / 194p (**3.61** / 100p) |
| `reviews_per_100p` — Digital | 7 / 117p (**5.98** / 100p) |
| `reviews_per_100p` — Scan | 0 / 77p (**0.00** / 100p) |
| Tier-A valid EPUBs | 19/19 |
| EPUBCheck passed / failed | 19 / 0 |
| `slot_ledger_ok` | 7/19 |
| Total spend (USD) | `$0.3532` (`$0.00182/p`) |
| Tokens in / out / reasoning / cached | `954,559` / `349,972` / `203,696` / `419,640` |
| Total / per-page / p50 book time | `1194.1s` / `6155 ms/p` / `51.0s` |

### Review Kind Breakdown (`events.jsonl`)

| `review_kind` | Count |
|---|---:|
| `length_exhausted` | 7 |

### Failed Page Check Breakdown (`report.json` proxy)

| Check Name | Count |
|---|---:|
| `slot_accounting_bijection` | 77 |
| `crit_tok_f1` | 56 |
| `footnote_bijection` | 23 |
| `tc_sc_drift` | 1 |

## 6. Paired Bootstrap 95% CI & W-T-L vs `BASE-v2.1-AUDITED`

> 10,000 resamples; tie band `|Δ| < 0.5` Book/100.

| Slice | Paired | Mean Δ | 95% CI | W-T-L | Verdict |
|---|---:|---:|---:|---:|---|
| All dev | 19 | -0.02 | [-2.99, +2.85] | 8-7-4 | **Statistically Tied** |
| `dev-A` | 19 | -0.02 | [-3.02, +2.92] | 8-7-4 | **Statistically Tied** |
| `dev-B` (holdout) | 0 | +0.00 | [+0.00, +0.00] | 0-0-0 | **No paired books** |
| `synthetic_exact` | 12 | +1.18 | [-2.61, +5.02] | 5-5-2 | **Statistically Tied** |
| `real_public` | 7 | -2.06 | [-6.90, +1.00] | 3-2-2 | **Statistically Tied** |
| `ko` | 9 | +2.13 | [+0.60, +3.96] | 6-3-0 | **Significantly Higher (95% CI > 0)** |
| Non-`ko` | 10 | -1.95 | [-6.96, +3.29] | 2-4-4 | **Statistically Tied** |
| Digital | 11 | +0.88 | [-3.71, +5.30] | 5-4-2 | **Statistically Tied** |
| Scan | 8 | -1.25 | [-4.70, +1.13] | 3-3-2 | **Statistically Tied** |

## 7. Per-Book Scores & Telemetry

| Book ID | Split | Track | Lang | Mode | P | Status | **Book/100** | TOC | H1 | Full | Pos% | Neg% | Stitch | HF% | NES | Media | CritNum | NF/VLM/FR | Deg | Rev | Cost | Sec | EC |
|---|---|---|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---|
| `v2d_en_acad_2col` | `dev-A` | synth | `en` | digital | 7 | OK | **87.70** | 0.400 | 0.000 | 0.800 | 100.0% | 100.0% | 100.0% | 0.0% | 0.985 | 100.0% | 100.0% | 0/7/0 | 0 | 0 | $0.0121 | 39.7 | `passed` |
| `v2d_en_book_1col` | `dev-A` | synth | `en` | digital | 12 | OK | **97.82** | 0.923 | 0.889 | 0.957 | 100.0% | 100.0% | 100.0% | 0.0% | 0.985 | 100.0% | 89.5% | 0/12/0 | 0 | 0 | $0.0127 | 39.7 | `passed` |
| `v2d_en_degraded_scan` | `dev-A` | synth | `en` | scan | 6 | OK | **93.52** | 0.676 | 0.500 | 0.852 | 100.0% | 100.0% | 100.0% | 0.0% | 1.000 | 100.0% | 100.0% | 0/6/0 | 0 | 0 | $0.0088 | 35.8 | `passed` |
| `v2d_ja_tategaki_digital` | `dev-A` | synth | `ja` | digital | 10 | OK | **91.38** | 1.000 | 1.000 | 1.000 | 50.0% | 100.0% | 67.5% | 0.0% | 0.959 | 100.0% | 100.0% | 0/10/0 | 0 | 0 | $0.0166 | 51.0 | `passed` |
| `v2d_ko_essay_1col` | `dev-A` | synth | `ko` | digital | 14 | OK | **98.21** | 0.924 | 0.889 | 0.960 | 100.0% | 100.0% | 100.0% | 0.0% | 0.999 | 100.0% | 100.0% | 0/14/0 | 0 | 0 | $0.0182 | 51.9 | `passed` |
| `v2d_ko_journal_mixed` | `dev-A` | synth | `ko` | digital | 6 | OK | **87.73** | 0.389 | 0.000 | 0.778 | N/A | 100.0% | 100.0% | 0.0% | 0.998 | 100.0% | 100.0% | 0/6/0 | 0 | 0 | $0.0113 | 41.7 | `passed` |
| `v2d_ko_law_statute` | `dev-A` | synth | `ko` | digital | 12 | OK | **97.68** | 0.923 | 0.889 | 0.957 | 100.0% | 100.0% | 100.0% | 0.0% | 0.962 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0178 | 52.6 | `passed` |
| `v2d_ko_monograph_scan` | `dev-A` | synth | `ko` | scan | 9 | OK | **95.96** | 0.923 | 0.889 | 0.957 | 100.0% | 100.0% | 100.0% | 0.0% | 0.905 | 100.0% | 100.0% | 0/9/0 | 0 | 0 | $0.0135 | 54.5 | `passed` |
| `v2d_ko_tech_2col` | `dev-A` | synth | `ko` | digital | 7 | OK | **95.51** | 0.778 | 0.667 | 0.889 | 100.0% | 100.0% | 100.0% | 0.0% | 0.998 | 100.0% | 100.0% | 0/7/0 | 0 | 0 | $0.0139 | 45.1 | `passed` |
| `v2d_real_ja_vqa_gaze` | `dev-A` | real | `ja` | digital | 12 | OK | **78.33** | 0.524 | 0.333 | 0.714 | 75.0% | 75.0% | 75.0% | 0.0% | 0.643 | 100.0% | 93.3% | 0/12/0 | 0 | 0 | $0.0246 | 75.6 | `passed` |
| `v2d_real_ko_butterfly_ws_scan` | `dev-A` | real | `ko` | scan | 9 | OK | **82.21** | 1.000 | 1.000 | 1.000 | 0.0% | 100.0% | 35.0% | 0.0% | 0.894 | 100.0% | 100.0% | 0/9/0 | 0 | 0 | $0.0131 | 45.3 | `passed` |
| `v2d_real_ko_healing_agri_scan` | `dev-A` | real | `ko` | scan | 12 | OK | **85.76** | 0.650 | 0.500 | 0.800 | 71.4% | 100.0% | 81.4% | 16.7% | 0.949 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0218 | 75.2 | `passed` |
| `v2d_real_ko_phwr_workforce` | `dev-A` | real | `ko` | digital | 16 | OK | **78.96** | 0.480 | 0.429 | 0.532 | 37.5% | 100.0% | 59.4% | 0.0% | 0.874 | 100.0% | 100.0% | 6/10/0 | 6 | 6 | $0.0609 | 181.2 | `passed` |
| `v2d_real_ko_pm_whitepaper_scan` | `dev-A` | real | `ko` | scan | 12 | OK | **89.79** | 0.583 | 0.667 | 0.500 | 100.0% | 100.0% | 100.0% | 0.0% | 0.906 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0176 | 53.7 | `passed` |
| `v2d_real_zhs_hanzi1956_scan` | `dev-A` | real | `zh_hans` | scan | 13 | OK | **93.37** | 0.750 | 0.750 | 0.700 | N/A | 100.0% | 100.0% | 0.0% | 0.918 | 100.0% | 83.3% | 0/12/0 | 0 | 0 | $0.0263 | 145.3 | `passed` |
| `v2d_real_zht_steel_asean` | `dev-A` | real | `zh_hant` | digital | 12 | OK | **74.75** | 0.000 | 0.000 | 0.400 | 80.0% | 100.0% | 87.0% | 8.3% | 0.974 | 94.2% | 100.0% | 1/11/0 | 1 | 1 | $0.0306 | 100.0 | `passed` |
| `v2d_zhs_book_digital` | `dev-A` | synth | `zh_hans` | digital | 9 | OK | **83.08** | 0.921 | 0.889 | 0.952 | 0.0% | 66.7% | 23.3% | 0.0% | 1.000 | 100.0% | 37.5% | 0/9/0 | 0 | 0 | $0.0122 | 35.2 | `passed` |
| `v2d_zhs_mono_scan` | `dev-A` | synth | `zh_hans` | scan | 8 | OK | **84.80** | 0.923 | 0.889 | 0.957 | 0.0% | 100.0% | 35.0% | 0.0% | 0.968 | 100.0% | 26.7% | 0/8/0 | 0 | 0 | $0.0108 | 35.3 | `passed` |
| `v2d_zht_mono_scan` | `dev-A` | synth | `zh_hant` | scan | 8 | OK | **85.10** | 0.923 | 0.889 | 0.957 | 0.0% | 100.0% | 35.0% | 0.0% | 0.982 | 100.0% | 33.3% | 0/8/0 | 0 | 0 | $0.0103 | 35.3 | `passed` |
