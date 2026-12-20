# Corpus v2 Dev Evaluation — `WAVEB-B4-E2-E5-AUTO` (`waveb_e2_e5_auto_deva`)

- **Evaluated UTC:** `2026-12-20T06:49:10Z`
- **Binary Git SHA:** `eed0407` (`unspine`)
- **Model / Decisions:** `muse-ember-1.1` / `liquid` (`d1.3-ultra`)
- **Concurrency / Timeout / Mode:** `UNSPINE_VISION_CONCURRENCY=2` / `360s` / `live`
- **Ruler:** `eval-ruler-v2.1` (Python SHA-256: `54c74e95a48a13ae5000986fb075c24389e2128521e2e9b75e8a102810054623`, Rust SHA-256: `a806ee9cc09cc1b9e00de21f0c71cc87072c782aaa7ec5053db0a7ebdaaf951f`)
- **Timeout Gate (`timeouts == 0`):** `PASS` (timeouts=`0`, failures=`0`; means exclude incomplete runs — NEVER folded as `0.0`)
- **Dev Split SHA-256:** `4d75fc4c7eeb7ab4596a64e314a3aa6abae626936770a39f4f6fd3e75801e75c` (`corpus/v2/dev_split.json`)
- **EPUBCheck:** `enabled` (pass `19/19`, fail `0`)
- **Total Spend / Latency:** `$0.1372` (`$0.00071/p`, tokens `992,257` in / `102,672` out, reasoning `59,298`, cached `884,837`) | `621.1s` total (`3202 ms/p`, book p50 `22.7s`)

## 1. All dev (19 books)

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **All dev** | 19/19 | 0/0 | 194 | **88.29** | 0.710 | 0.613 | 0.826 | 65.5% | 96.9% | 78.9% | 1.3% | 0.942 | 99.7% | 87.6% | 19/19 |

## 2. `dev-A` (19 books — tuning) vs `dev-B` (0 books — GATE-1 holdout)

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `dev-A` (tuning) | 19/19 | 0/0 | 194 | **88.29** | 0.710 | 0.613 | 0.826 | 65.5% | 96.9% | 78.9% | 1.3% | 0.942 | 99.7% | 87.6% | 19/19 |
| `dev-B` (GATE-1 holdout) | 0/0 | 0/0 | 0 | N/A | N/A | N/A | N/A | N/A | N/A | N/A | N/A | N/A | N/A | N/A | 0/0 |

## 3. Track A (`synthetic_exact`) vs Track B (`real_public`) + Sim-to-Real Gap

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Track A: `synthetic_exact` | 12/12 | 0/0 | 108 | **91.54** | 0.808 | 0.699 | 0.918 | 68.2% | 97.2% | 80.1% | 0.0% | 0.978 | 100.0% | 82.2% | 12/12 |
| Track B: `real_public` | 7/7 | 0/0 | 86 | **82.73** | 0.541 | 0.464 | 0.668 | 60.7% | 96.4% | 76.8% | 3.6% | 0.879 | 99.2% | 96.7% | 7/7 |
| **Sim-to-Real Gap (`Synth - Real`)** | — | — | — | **+8.81** | +0.267 | +0.235 | +0.250 | +7.5%p | +0.8%p | +3.2%p | -3.6%p | +0.099 | +0.8%p | — | — |

## 4. Korean Subtotal vs Non-Korean, Languages, and Digital vs Scan

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Korean (`ko`)** | 9/9 | 0/0 | 97 | **89.76** | 0.717 | 0.611 | 0.822 | 76.1% | 100.0% | 86.2% | 1.8% | 0.943 | 100.0% | 100.0% | 9/9 |
| Non-Korean (`en/ja/zh`) | 10/10 | 0/0 | 97 | **86.97** | 0.704 | 0.614 | 0.829 | 56.1% | 94.2% | 72.3% | 0.8% | 0.941 | 99.4% | 76.4% | 10/10 |
| Digital native | 11/11 | 0/0 | 117 | **87.89** | 0.640 | 0.505 | 0.812 | 74.2% | 94.7% | 82.9% | 0.8% | 0.943 | 99.5% | 92.8% | 11/11 |
| Scan (incl. 2-up & real_layout) | 8/8 | 0/0 | 77 | **88.84** | 0.806 | 0.760 | 0.845 | 53.1% | 100.0% | 73.3% | 2.1% | 0.939 | 100.0% | 80.4% | 8/8 |
| lang=`ko` | 9/9 | 0/0 | 97 | **89.76** | 0.717 | 0.611 | 0.822 | 76.1% | 100.0% | 86.2% | 1.8% | 0.943 | 100.0% | 100.0% | 9/9 |
| lang=`en` | 3/3 | 0/0 | 25 | **93.01** | 0.666 | 0.463 | 0.870 | 100.0% | 100.0% | 100.0% | 0.0% | 0.990 | 100.0% | 96.5% | 3/3 |
| lang=`ja` | 2/2 | 0/0 | 22 | **84.86** | 0.762 | 0.667 | 0.857 | 62.5% | 87.5% | 71.2% | 0.0% | 0.801 | 100.0% | 96.7% | 2/2 |
| lang=`zh_hans` | 3/3 | 0/0 | 30 | **87.05** | 0.864 | 0.843 | 0.870 | 0.0% | 88.9% | 52.8% | 0.0% | 0.960 | 100.0% | 49.2% | 3/3 |
| lang=`zh_hant` | 2/2 | 0/0 | 20 | **79.93** | 0.461 | 0.445 | 0.678 | 40.0% | 100.0% | 61.0% | 4.2% | 0.978 | 97.1% | 66.7% | 2/2 |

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
| Total spend (USD) | `$0.1372` (`$0.00071/p`) |
| Tokens in / out / reasoning / cached | `992,257` / `102,672` / `59,298` / `884,837` |
| Total / per-page / p50 book time | `621.1s` / `3202 ms/p` / `22.7s` |

### Review Kind Breakdown (`events.jsonl`)

| `review_kind` | Count |
|---|---:|
| `length_exhausted` | 7 |

### Failed Page Check Breakdown (`report.json` proxy)

| Check Name | Count |
|---|---:|
| `slot_accounting_bijection` | 77 |
| `crit_tok_f1` | 57 |
| `footnote_bijection` | 21 |
| `tc_sc_drift` | 1 |

## 6. Paired Bootstrap 95% CI & W-T-L vs `WAVEB-B1-E2-VLM-FIRST`

> 10,000 resamples; tie band `|Δ| < 0.5` Book/100.

| Slice | Paired | Mean Δ | 95% CI | W-T-L | Verdict |
|---|---:|---:|---:|---:|---|
| All dev | 19 | -0.22 | [-0.69, +0.05] | 0-18-1 | **Statistically Tied** |
| `dev-A` | 19 | -0.22 | [-0.69, +0.05] | 0-18-1 | **Statistically Tied** |
| `dev-B` (holdout) | 0 | +0.00 | [+0.00, +0.00] | 0-0-0 | **No paired books** |
| `synthetic_exact` | 12 | -0.00 | [-0.01, +0.01] | 0-12-0 | **Statistically Tied** |
| `real_public` | 7 | -0.58 | [-1.87, +0.12] | 0-6-1 | **Statistically Tied** |
| `ko` | 9 | -0.44 | [-1.45, +0.11] | 0-8-1 | **Statistically Tied** |
| Non-`ko` | 10 | -0.01 | [-0.03, +0.00] | 0-10-0 | **Statistically Tied** |
| Digital | 11 | -0.39 | [-1.18, +0.01] | 0-10-1 | **Statistically Tied** |
| Scan | 8 | +0.03 | [-0.04, +0.13] | 0-8-0 | **Statistically Tied** |

## 7. Per-Book Scores & Telemetry

| Book ID | Split | Track | Lang | Mode | P | Status | **Book/100** | TOC | H1 | Full | Pos% | Neg% | Stitch | HF% | NES | Media | CritNum | NF/VLM/FR | Deg | Rev | Cost | Sec | EC |
|---|---|---|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---|
| `v2d_en_acad_2col` | `dev-A` | synth | `en` | digital | 7 | OK | **87.70** | 0.400 | 0.000 | 0.800 | 100.0% | 100.0% | 100.0% | 0.0% | 0.985 | 100.0% | 100.0% | 0/7/0 | 0 | 0 | $0.0054 | 40.9 | `passed` |
| `v2d_en_book_1col` | `dev-A` | synth | `en` | digital | 12 | OK | **97.82** | 0.923 | 0.889 | 0.957 | 100.0% | 100.0% | 100.0% | 0.0% | 0.985 | 100.0% | 89.5% | 0/12/0 | 0 | 0 | $0.0032 | 20.8 | `passed` |
| `v2d_en_degraded_scan` | `dev-A` | synth | `en` | scan | 6 | OK | **93.52** | 0.676 | 0.500 | 0.852 | 100.0% | 100.0% | 100.0% | 0.0% | 1.000 | 100.0% | 100.0% | 0/6/0 | 0 | 0 | $0.0035 | 23.0 | `passed` |
| `v2d_ja_tategaki_digital` | `dev-A` | synth | `ja` | digital | 10 | OK | **91.38** | 1.000 | 1.000 | 1.000 | 50.0% | 100.0% | 67.5% | 0.0% | 0.959 | 100.0% | 100.0% | 0/10/0 | 0 | 0 | $0.0055 | 31.0 | `passed` |
| `v2d_ko_essay_1col` | `dev-A` | synth | `ko` | digital | 14 | OK | **98.21** | 0.924 | 0.889 | 0.960 | 100.0% | 100.0% | 100.0% | 0.0% | 0.999 | 100.0% | 100.0% | 0/14/0 | 0 | 0 | $0.0057 | 17.6 | `passed` |
| `v2d_ko_journal_mixed` | `dev-A` | synth | `ko` | digital | 6 | OK | **87.73** | 0.389 | 0.000 | 0.778 | N/A | 100.0% | 100.0% | 0.0% | 0.998 | 100.0% | 100.0% | 0/6/0 | 0 | 0 | $0.0046 | 22.7 | `passed` |
| `v2d_ko_law_statute` | `dev-A` | synth | `ko` | digital | 12 | OK | **97.71** | 0.923 | 0.889 | 0.957 | 100.0% | 100.0% | 100.0% | 0.0% | 0.963 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0044 | 19.9 | `passed` |
| `v2d_ko_monograph_scan` | `dev-A` | synth | `ko` | scan | 9 | OK | **95.91** | 0.923 | 0.889 | 0.957 | 100.0% | 100.0% | 100.0% | 0.0% | 0.904 | 100.0% | 100.0% | 0/9/0 | 0 | 0 | $0.0076 | 33.8 | `passed` |
| `v2d_ko_tech_2col` | `dev-A` | synth | `ko` | digital | 7 | OK | **95.51** | 0.778 | 0.667 | 0.889 | 100.0% | 100.0% | 100.0% | 0.0% | 0.998 | 100.0% | 100.0% | 0/7/0 | 0 | 0 | $0.0000 | 3.2 | `passed` |
| `v2d_real_ja_vqa_gaze` | `dev-A` | real | `ja` | digital | 12 | OK | **78.33** | 0.524 | 0.333 | 0.714 | 75.0% | 75.0% | 75.0% | 0.0% | 0.643 | 100.0% | 93.3% | 0/12/0 | 0 | 0 | $0.0021 | 14.7 | `passed` |
| `v2d_real_ko_butterfly_ws_scan` | `dev-A` | real | `ko` | scan | 9 | OK | **82.21** | 1.000 | 1.000 | 1.000 | 0.0% | 100.0% | 35.0% | 0.0% | 0.894 | 100.0% | 100.0% | 0/9/0 | 0 | 0 | $0.0000 | 2.3 | `passed` |
| `v2d_real_ko_healing_agri_scan` | `dev-A` | real | `ko` | scan | 12 | OK | **85.76** | 0.650 | 0.500 | 0.800 | 71.4% | 100.0% | 81.4% | 16.7% | 0.949 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0034 | 33.5 | `passed` |
| `v2d_real_ko_phwr_workforce` | `dev-A` | real | `ko` | digital | 16 | OK | **74.62** | 0.263 | 0.000 | 0.526 | 37.5% | 100.0% | 59.4% | 0.0% | 0.874 | 100.0% | 100.0% | 6/10/0 | 6 | 6 | $0.0603 | 189.9 | `passed` |
| `v2d_real_ko_pm_whitepaper_scan` | `dev-A` | real | `ko` | scan | 12 | OK | **90.15** | 0.601 | 0.667 | 0.536 | 100.0% | 100.0% | 100.0% | 0.0% | 0.906 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0059 | 34.2 | `passed` |
| `v2d_real_zhs_hanzi1956_scan` | `dev-A` | real | `zh_hans` | scan | 13 | OK | **93.26** | 0.750 | 0.750 | 0.700 | N/A | 100.0% | 100.0% | 0.0% | 0.913 | 100.0% | 83.3% | 0/12/0 | 0 | 0 | $0.0109 | 64.5 | `passed` |
| `v2d_real_zht_steel_asean` | `dev-A` | real | `zh_hant` | digital | 12 | OK | **74.76** | 0.000 | 0.000 | 0.400 | 80.0% | 100.0% | 87.0% | 8.3% | 0.974 | 94.2% | 100.0% | 1/11/0 | 1 | 1 | $0.0122 | 39.9 | `passed` |
| `v2d_zhs_book_digital` | `dev-A` | synth | `zh_hans` | digital | 9 | OK | **83.08** | 0.921 | 0.889 | 0.952 | 0.0% | 66.7% | 23.3% | 0.0% | 1.000 | 100.0% | 37.5% | 0/9/0 | 0 | 0 | $0.0025 | 13.5 | `passed` |
| `v2d_zhs_mono_scan` | `dev-A` | synth | `zh_hans` | scan | 8 | OK | **84.80** | 0.923 | 0.889 | 0.957 | 0.0% | 100.0% | 35.0% | 0.0% | 0.968 | 100.0% | 26.7% | 0/8/0 | 0 | 0 | $0.0000 | 7.8 | `passed` |
| `v2d_zht_mono_scan` | `dev-A` | synth | `zh_hant` | scan | 8 | OK | **85.10** | 0.923 | 0.889 | 0.957 | 0.0% | 100.0% | 35.0% | 0.0% | 0.982 | 100.0% | 33.3% | 0/8/0 | 0 | 0 | $0.0000 | 7.9 | `passed` |
