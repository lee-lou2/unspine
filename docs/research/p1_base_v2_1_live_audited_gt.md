# Corpus v2 Dev Evaluation — `BASE-v2.1-AUDITED` (`base_v2_1_ember`)

- **Evaluated UTC:** `2026-12-20T05:21:06Z`
- **Binary Git SHA:** `c519b5f` (`unspine`)
- **Model / Decisions:** `muse-ember-1.1` / `liquid` (`d1.3-ultra`)
- **Concurrency / Timeout / Mode:** `UNSPINE_VISION_CONCURRENCY=2` / `360s` / `live`
- **Ruler:** `eval-ruler-v2.1` (Python SHA-256: `54c74e95a48a13ae5000986fb075c24389e2128521e2e9b75e8a102810054623`, Rust SHA-256: `a806ee9cc09cc1b9e00de21f0c71cc87072c782aaa7ec5053db0a7ebdaaf951f`)
- **Timeout Gate (`timeouts == 0`):** `PASS` (timeouts=`0`, failures=`0`; means exclude incomplete runs — NEVER folded as `0.0`)
- **Dev Split SHA-256:** `4d75fc4c7eeb7ab4596a64e314a3aa6abae626936770a39f4f6fd3e75801e75c` (`corpus/v2/dev_split.json`)
- **EPUBCheck:** `enabled` (pass `29/29`, fail `0`)
- **Total Spend / Latency:** `$0.6207` (`$0.00207/p`, tokens `3,315,827` in / `550,533` out, reasoning `307,150`, cached `646,016`) | `1939.8s` total (`6466 ms/p`, book p50 `58.7s`)

## 1. All dev (29 books)

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **All dev** | 29/29 | 0/0 | 300 | **87.00** | 0.678 | 0.591 | 0.749 | 69.3% | 96.0% | 80.2% | 1.4% | 0.912 | 99.8% | 88.7% | 29/29 |

## 2. `dev-A` (19 books — tuning) vs `dev-B` (10 books — GATE-1 holdout)

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `dev-A` (tuning) | 19/19 | 0/0 | 194 | **88.53** | 0.689 | 0.573 | 0.767 | 76.3% | 96.9% | 85.2% | 2.1% | 0.926 | 99.7% | 86.2% | 19/19 |
| `dev-B` (GATE-1 holdout) | 10/10 | 0/0 | 106 | **84.11** | 0.658 | 0.626 | 0.714 | 56.2% | 94.2% | 70.7% | 0.0% | 0.885 | 100.0% | 93.3% | 10/10 |

## 3. Track A (`synthetic_exact`) vs Track B (`real_public`) + Sim-to-Real Gap

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Track A: `synthetic_exact` | 16/16 | 0/0 | 140 | **90.44** | 0.745 | 0.628 | 0.861 | 77.2% | 97.9% | 85.4% | 0.9% | 0.958 | 100.0% | 82.5% | 16/16 |
| Track B: `real_public` | 13/13 | 0/0 | 160 | **82.77** | 0.597 | 0.546 | 0.610 | 58.6% | 93.6% | 73.8% | 1.9% | 0.856 | 99.6% | 96.3% | 13/13 |
| **Sim-to-Real Gap (`Synth - Real`)** | — | — | — | **+7.67** | +0.147 | +0.082 | +0.251 | +18.6%p | +4.3%p | +11.6%p | -1.0%p | +0.102 | +0.4%p | — | — |

## 4. Korean Subtotal vs Non-Korean, Languages, and Digital vs Scan

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Korean (`ko`)** | 14/14 | 0/0 | 151 | **86.03** | 0.685 | 0.610 | 0.752 | 59.5% | 97.6% | 74.7% | 2.2% | 0.911 | 100.0% | 98.2% | 14/14 |
| Non-Korean (`en/ja/zh`) | 15/15 | 0/0 | 149 | **87.91** | 0.672 | 0.574 | 0.745 | 79.2% | 94.4% | 85.3% | 0.6% | 0.913 | 99.6% | 79.8% | 15/15 |
| Digital native | 16/16 | 0/0 | 171 | **87.38** | 0.633 | 0.499 | 0.752 | 77.0% | 94.3% | 84.0% | 1.4% | 0.927 | 99.6% | 90.8% | 16/16 |
| Scan (incl. 2-up & real_layout) | 13/13 | 0/0 | 129 | **86.53** | 0.735 | 0.705 | 0.745 | 59.0% | 98.1% | 75.5% | 1.3% | 0.894 | 100.0% | 86.0% | 13/13 |
| lang=`ko` | 14/14 | 0/0 | 151 | **86.03** | 0.685 | 0.610 | 0.752 | 59.5% | 97.6% | 74.7% | 2.2% | 0.911 | 100.0% | 98.2% | 14/14 |
| lang=`en` | 5/5 | 0/0 | 47 | **84.88** | 0.428 | 0.250 | 0.606 | 100.0% | 95.0% | 95.0% | 0.0% | 0.933 | 100.0% | 97.9% | 5/5 |
| lang=`ja` | 3/3 | 0/0 | 32 | **83.72** | 0.809 | 0.741 | 0.877 | 50.0% | 91.7% | 64.6% | 0.0% | 0.799 | 100.0% | 97.8% | 3/3 |
| lang=`zh_hans` | 4/4 | 0/0 | 42 | **92.84** | 0.740 | 0.660 | 0.780 | 100.0% | 91.7% | 97.1% | 0.0% | 0.931 | 100.0% | 61.9% | 4/4 |
| lang=`zh_hant` | 3/3 | 0/0 | 28 | **90.56** | 0.853 | 0.830 | 0.800 | 60.0% | 100.0% | 74.0% | 2.8% | 0.971 | 98.1% | 55.5% | 3/3 |

## 5. Routing, Reliability & Cost Telemetry

| Metric | Value |
|---|---:|
| NativeFast pages | 39 |
| VLM pages | 261 |
| FixedRaster pages | 5 |
| Skipped blank pages | 1 |
| Degraded pages | 13 |
| Timeouts / Failures (excluded from means) | `0` / `0` (gate `timeouts==0`: `PASS`) |
| Pending HITL reviews (All / completed pages) | 398 / 300p (**132.67** / 100p) |
| `reviews_per_100p` — Digital | 280 / 171p (**163.74** / 100p) |
| `reviews_per_100p` — Scan | 118 / 129p (**91.47** / 100p) |
| Tier-A valid EPUBs | 29/29 |
| EPUBCheck passed / failed | 29 / 0 |
| `slot_ledger_ok` | 9/29 |
| Total spend (USD) | `$0.6207` (`$0.00207/p`) |
| Tokens in / out / reasoning / cached | `3,315,827` / `550,533` / `307,150` / `646,016` |
| Total / per-page / p50 book time | `1939.8s` / `6466 ms/p` / `58.7s` |

### Review Kind Breakdown (`events.jsonl`)

| `review_kind` | Count |
|---|---:|
| `tier0_mismatch` | 216 |
| `damaged_scan` | 128 |
| `reading_order` | 38 |
| `length_exhausted` | 8 |
| `figure_crop` | 6 |
| `low_conf_cjk` | 2 |

### Failed Page Check Breakdown (`report.json` proxy)

| Check Name | Count |
|---|---:|
| `transcription_complete` | 159 |
| `overall_fidelity` | 148 |
| `reading_order_correct` | 114 |
| `slot_accounting_bijection` | 103 |
| `crit_tok_f1` | 100 |
| `needs_human_review` | 66 |
| `footnote_bijection` | 13 |
| `crop_includes_body_or_caption` | 8 |
| `any_unboxed_visual` | 5 |
| `header_footer_leaked` | 3 |
| `crop_clips_content` | 2 |
| `script_preservation` | 1 |
| `tc_sc_drift` | 1 |

## 6. Paired Bootstrap 95% CI & W-T-L vs `BASE-v2-LIVE`

> 10,000 resamples; tie band `|Δ| < 0.5` Book/100.

| Slice | Paired | Mean Δ | 95% CI | W-T-L | Verdict |
|---|---:|---:|---:|---:|---|
| All dev | 23 | -0.94 | [-2.53, +0.52] | 6-7-10 | **Statistically Tied** |
| `dev-A` | 15 | -0.36 | [-2.09, +1.38] | 4-5-6 | **Statistically Tied** |
| `dev-B` (holdout) | 8 | -2.01 | [-5.04, +0.07] | 2-2-4 | **Statistically Tied** |
| `synthetic_exact` | 16 | -1.49 | [-3.46, +0.04] | 4-5-7 | **Statistically Tied** |
| `real_public` | 7 | +0.33 | [-1.92, +3.36] | 2-2-3 | **Statistically Tied** |
| `ko` | 10 | -2.09 | [-4.62, -0.27] | 2-2-6 | **Significantly Lower (95% CI < 0)** |
| Non-`ko` | 13 | -0.05 | [-2.01, +1.84] | 4-5-4 | **Statistically Tied** |
| Digital | 15 | -0.35 | [-2.49, +1.52] | 6-4-5 | **Statistically Tied** |
| Scan | 8 | -2.04 | [-4.26, -0.40] | 0-3-5 | **Significantly Lower (95% CI < 0)** |

## 7. Per-Book Scores & Telemetry

| Book ID | Split | Track | Lang | Mode | P | Status | **Book/100** | TOC | H1 | Full | Pos% | Neg% | Stitch | HF% | NES | Media | CritNum | NF/VLM/FR | Deg | Rev | Cost | Sec | EC |
|---|---|---|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---|
| `v2d_en_acad_2col` | `dev-A` | synth | `en` | digital | 7 | OK | **87.38** | 0.385 | 0.000 | 0.769 | 100.0% | 100.0% | 100.0% | 0.0% | 0.985 | 100.0% | 100.0% | 0/7/0 | 0 | 18 | $0.0155 | 46.0 | `passed` |
| `v2d_en_book_1col` | `dev-A` | synth | `en` | digital | 12 | OK | **81.96** | 0.250 | 0.000 | 0.500 | 100.0% | 100.0% | 100.0% | 0.0% | 0.983 | 100.0% | 89.5% | 7/5/0 | 0 | 21 | $0.0072 | 26.9 | `passed` |
| `v2d_en_degraded_scan` | `dev-A` | synth | `en` | scan | 6 | OK | **93.52** | 0.676 | 0.500 | 0.852 | 100.0% | 100.0% | 100.0% | 0.0% | 1.000 | 100.0% | 100.0% | 0/6/0 | 0 | 10 | $0.0105 | 42.7 | `passed` |
| `v2d_ja_tategaki_digital` | `dev-A` | synth | `ja` | digital | 10 | OK | **91.34** | 1.000 | 1.000 | 1.000 | 50.0% | 100.0% | 67.5% | 0.0% | 0.957 | 100.0% | 100.0% | 0/10/0 | 0 | 10 | $0.0191 | 60.0 | `passed` |
| `v2d_ja_tategaki_scan` | `dev-B` | synth | `ja` | scan | 10 | OK | **81.66** | 0.903 | 0.889 | 0.917 | 25.0% | 100.0% | 51.2% | 0.0% | 0.805 | 100.0% | 100.0% | 0/10/0 | 0 | 8 | $0.0174 | 63.2 | `passed` |
| `v2d_ko_essay_1col` | `dev-A` | synth | `ko` | digital | 14 | OK | **92.00** | 0.776 | 0.667 | 0.885 | 100.0% | 100.0% | 100.0% | 14.3% | 0.992 | 100.0% | 100.0% | 2/12/0 | 0 | 30 | $0.0197 | 58.7 | `passed` |
| `v2d_ko_journal_mixed` | `dev-A` | synth | `ko` | digital | 6 | OK | **87.71** | 0.389 | 0.000 | 0.778 | N/A | 100.0% | 100.0% | 0.0% | 0.997 | 100.0% | 100.0% | 0/6/0 | 0 | 10 | $0.0140 | 47.1 | `passed` |
| `v2d_ko_law_statute` | `dev-A` | synth | `ko` | digital | 12 | OK | **90.52** | 0.750 | 0.667 | 0.833 | 83.3% | 100.0% | 89.2% | 0.0% | 0.884 | 100.0% | 100.0% | 3/9/0 | 0 | 19 | $0.0193 | 65.2 | `passed` |
| `v2d_ko_monograph_scan` | `dev-A` | synth | `ko` | scan | 9 | OK | **96.18** | 0.923 | 0.889 | 0.957 | 100.0% | 100.0% | 100.0% | 0.0% | 0.915 | 100.0% | 100.0% | 0/9/0 | 0 | 14 | $0.0142 | 56.9 | `passed` |
| `v2d_ko_tables_report` | `dev-B` | synth | `ko` | digital | 8 | OK | **84.42** | 0.884 | 0.889 | 0.880 | 0.0% | 100.0% | 35.0% | 0.0% | 0.987 | 100.0% | 100.0% | 1/7/0 | 0 | 23 | $0.0144 | 47.3 | `passed` |
| `v2d_ko_tech_2col` | `dev-A` | synth | `ko` | digital | 7 | OK | **93.34** | 0.676 | 0.500 | 0.852 | 100.0% | 100.0% | 100.0% | 0.0% | 0.991 | 100.0% | 100.0% | 0/7/0 | 0 | 12 | $0.0154 | 41.8 | `passed` |
| `v2d_ko_twoup_scan` | `dev-B` | synth | `ko` | 2up-scan | 6 | OK | **98.18** | 0.924 | 0.889 | 0.960 | 100.0% | 100.0% | 100.0% | 0.0% | 0.998 | 100.0% | 100.0% | 0/12/0 | 0 | 7 | $0.0181 | 77.9 | `passed` |
| `v2d_real_en_genzh_scan` | `dev-B` | real | `en` | scan | 10 | OK | **73.52** | 0.368 | 0.444 | 0.292 | N/A | 75.0% | 75.0% | 0.0% | 0.757 | 100.0% | 100.0% | 0/10/0 | 0 | 5 | $0.0219 | 62.6 | `passed` |
| `v2d_real_en_sae_annot` | `dev-B` | real | `en` | digital | 12 | OK | **88.03** | 0.463 | 0.308 | 0.618 | 100.0% | 100.0% | 100.0% | 0.0% | 0.939 | 100.0% | 100.0% | 5/7/0 | 1 | 11 | $0.0252 | 64.3 | `passed` |
| `v2d_real_ja_vqa_gaze` | `dev-A` | real | `ja` | digital | 12 | OK | **78.15** | 0.524 | 0.333 | 0.714 | 75.0% | 75.0% | 75.0% | 0.0% | 0.633 | 100.0% | 93.3% | 0/12/0 | 0 | 9 | $0.0296 | 92.8 | `passed` |
| `v2d_real_ko_althusius_scan` | `dev-B` | real | `ko` | scan | 12 | OK | **86.42** | 1.000 | 1.000 | 1.000 | 25.0% | 100.0% | 51.2% | 0.0% | 0.910 | 100.0% | 100.0% | 0/12/0 | 0 | 11 | $0.0254 | 69.8 | `passed` |
| `v2d_real_ko_butterfly_ws_scan` | `dev-A` | real | `ko` | scan | 9 | OK | **81.07** | 1.000 | 1.000 | 0.667 | 0.0% | 100.0% | 35.0% | 0.0% | 0.846 | 100.0% | 75.0% | 0/9/0 | 0 | 7 | $0.0158 | 55.9 | `passed` |
| `v2d_real_ko_healing_agri_scan` | `dev-A` | real | `ko` | scan | 12 | OK | **83.85** | 0.575 | 0.400 | 0.750 | 71.4% | 100.0% | 81.4% | 16.7% | 0.928 | 100.0% | 100.0% | 0/12/0 | 0 | 15 | $0.0244 | 92.0 | `passed` |
| `v2d_real_ko_local_creators` | `dev-B` | real | `ko` | digital | 14 | OK | **78.28** | 0.667 | 0.667 | 0.667 | 28.6% | 66.7% | 41.9% | 0.0% | 0.828 | 100.0% | 100.0% | 8/6/0 | 0 | 13 | $0.0128 | 36.2 | `passed` |
| `v2d_real_ko_phwr_walk_scan` | `dev-B` | real | `ko` | scan | 14 | OK | **64.60** | 0.000 | 0.000 | 0.235 | 27.3% | 100.0% | 52.7% | 0.0% | 0.703 | 100.0% | 100.0% | 0/10/4 | 4 | 12 | $0.0550 | 157.7 | `passed` |
| `v2d_real_ko_phwr_workforce` | `dev-A` | real | `ko` | digital | 16 | OK | **77.80** | 0.422 | 0.308 | 0.537 | 37.5% | 100.0% | 59.4% | 0.0% | 0.874 | 100.0% | 100.0% | 6/10/0 | 6 | 40 | $0.0744 | 190.6 | `passed` |
| `v2d_real_ko_pm_whitepaper_scan` | `dev-A` | real | `ko` | scan | 12 | OK | **90.11** | 0.601 | 0.667 | 0.536 | 100.0% | 100.0% | 100.0% | 0.0% | 0.904 | 100.0% | 100.0% | 0/11/1 | 1 | 6 | $0.0246 | 78.5 | `passed` |
| `v2d_real_zhs_hanzi1956_scan` | `dev-A` | real | `zh_hans` | scan | 13 | OK | **96.08** | 0.889 | 0.889 | 0.727 | N/A | 100.0% | 100.0% | 0.0% | 0.915 | 100.0% | 83.3% | 0/12/0 | 0 | 12 | $0.0270 | 91.6 | `passed` |
| `v2d_real_zhs_pubchoice` | `dev-B` | real | `zh_hans` | digital | 12 | OK | **87.58** | 0.454 | 0.286 | 0.622 | 100.0% | 100.0% | 100.0% | 0.0% | 0.926 | 100.0% | 100.0% | 3/9/0 | 0 | 6 | $0.0199 | 53.1 | `passed` |
| `v2d_real_zht_steel_asean` | `dev-A` | real | `zh_hant` | digital | 12 | OK | **90.55** | 0.800 | 0.800 | 0.571 | 80.0% | 100.0% | 87.0% | 8.3% | 0.964 | 94.2% | 100.0% | 2/10/0 | 1 | 13 | $0.0268 | 76.5 | `passed` |
| `v2d_zhs_book_digital` | `dev-A` | synth | `zh_hans` | digital | 9 | OK | **90.68** | 0.762 | 0.667 | 0.857 | 100.0% | 66.7% | 88.3% | 0.0% | 0.889 | 100.0% | 37.5% | 1/8/0 | 0 | 22 | $0.0162 | 47.9 | `passed` |
| `v2d_zhs_mono_scan` | `dev-A` | synth | `zh_hans` | scan | 8 | OK | **97.00** | 0.857 | 0.800 | 0.913 | 100.0% | 100.0% | 100.0% | 0.0% | 0.994 | 100.0% | 26.7% | 0/8/0 | 0 | 5 | $0.0128 | 50.5 | `passed` |
| `v2d_zht_book_digital` | `dev-B` | synth | `zh_hant` | digital | 8 | OK | **98.40** | 0.921 | 0.889 | 0.952 | 100.0% | 100.0% | 100.0% | 0.0% | 0.999 | 100.0% | 33.3% | 1/7/0 | 0 | 23 | $0.0120 | 37.0 | `passed` |
| `v2d_zht_mono_scan` | `dev-A` | synth | `zh_hant` | scan | 8 | OK | **82.74** | 0.838 | 0.800 | 0.875 | 0.0% | 100.0% | 35.0% | 0.0% | 0.950 | 100.0% | 33.3% | 0/8/0 | 0 | 6 | $0.0121 | 49.2 | `passed` |
