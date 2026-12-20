# Corpus v2 Dev Evaluation — `M2-FINAL-R2` (`m2_final_r2`)

- **Evaluated UTC:** `2026-12-20T10:53:01Z`
- **Binary Git SHA:** `9fc2712` (`unspine`)
- **Model / Decisions:** `muse-ember-1.1` / `liquid` (`d1.3-ultra`)
- **Concurrency / Timeout / Mode:** `UNSPINE_VISION_CONCURRENCY=2` / `360s` / `live`
- **Ruler:** `eval-ruler-v2.1` (Python SHA-256: `54c74e95a48a13ae5000986fb075c24389e2128521e2e9b75e8a102810054623`, Rust SHA-256: `a806ee9cc09cc1b9e00de21f0c71cc87072c782aaa7ec5053db0a7ebdaaf951f`)
- **Timeout Gate (`timeouts == 0`):** `PASS` (timeouts=`0`, failures=`0`; means exclude incomplete runs — NEVER folded as `0.0`)
- **Dev Split SHA-256:** `4d75fc4c7eeb7ab4596a64e314a3aa6abae626936770a39f4f6fd3e75801e75c` (`corpus/v2/dev_split.json`)
- **EPUBCheck:** `enabled` (pass `29/29`, fail `0`)
- **Total Spend / Latency:** `$0.5629` (`$0.00188/p`, tokens `1,592,426` in / `540,130` out, reasoning `308,717`, cached `1,057,572`) | `1856.4s` total (`6188 ms/p`, book p50 `57.4s`)

## 1. All dev (29 books)

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **All dev** | 29/29 | 0/0 | 300 | **92.28** | 0.822 | 0.793 | 0.863 | 78.1% | 100.0% | 87.2% | 0.3% | 0.948 | 100.0% | 89.1% | 29/29 |

## 2. `dev-A` (19 books — tuning) vs `dev-B` (10 books — GATE-1 holdout)

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `dev-A` (tuning) | 19/19 | 0/0 | 194 | **93.81** | 0.865 | 0.836 | 0.894 | 82.4% | 100.0% | 89.8% | 0.4% | 0.945 | 100.0% | 86.9% | 19/19 |
| `dev-B` (GATE-1 holdout) | 10/10 | 0/0 | 106 | **89.37** | 0.740 | 0.711 | 0.805 | 70.0% | 100.0% | 82.4% | 0.0% | 0.953 | 100.0% | 93.3% | 10/10 |

## 3. Track A (`synthetic_exact`) vs Track B (`real_public`) + Sim-to-Real Gap

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Track A: `synthetic_exact` | 16/16 | 0/0 | 140 | **95.67** | 0.923 | 0.894 | 0.953 | 85.0% | 100.0% | 90.9% | 0.0% | 0.973 | 100.0% | 82.5% | 16/16 |
| Track B: `real_public` | 13/13 | 0/0 | 160 | **88.11** | 0.697 | 0.668 | 0.753 | 68.8% | 100.0% | 82.8% | 0.6% | 0.917 | 100.0% | 97.2% | 13/13 |
| **Sim-to-Real Gap (`Synth - Real`)** | — | — | — | **+7.56** | +0.227 | +0.226 | +0.200 | +16.2%p | +0.0%p | +8.1%p | -0.6%p | +0.056 | +0.0%p | — | — |

## 4. Korean Subtotal vs Non-Korean, Languages, and Digital vs Scan

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Korean (`ko`)** | 14/14 | 0/0 | 151 | **91.11** | 0.778 | 0.743 | 0.839 | 75.1% | 100.0% | 85.0% | 0.6% | 0.956 | 100.0% | 99.1% | 14/14 |
| Non-Korean (`en/ja/zh`) | 15/15 | 0/0 | 149 | **93.38** | 0.863 | 0.840 | 0.886 | 81.2% | 100.0% | 89.4% | 0.0% | 0.940 | 100.0% | 79.8% | 15/15 |
| Digital native | 16/16 | 0/0 | 171 | **94.97** | 0.868 | 0.826 | 0.910 | 89.1% | 100.0% | 93.4% | 0.0% | 0.953 | 100.0% | 90.8% | 16/16 |
| Scan (incl. 2-up & real_layout) | 13/13 | 0/0 | 129 | **88.98** | 0.765 | 0.752 | 0.806 | 63.1% | 100.0% | 79.7% | 0.6% | 0.941 | 100.0% | 86.9% | 13/13 |
| lang=`ko` | 14/14 | 0/0 | 151 | **91.11** | 0.778 | 0.743 | 0.839 | 75.1% | 100.0% | 85.0% | 0.6% | 0.956 | 100.0% | 99.1% | 14/14 |
| lang=`en` | 5/5 | 0/0 | 47 | **93.93** | 0.775 | 0.750 | 0.801 | 100.0% | 100.0% | 100.0% | 0.0% | 0.960 | 100.0% | 97.9% | 5/5 |
| lang=`ja` | 3/3 | 0/0 | 32 | **86.03** | 0.916 | 0.896 | 0.936 | 41.7% | 100.0% | 62.1% | 0.0% | 0.840 | 100.0% | 97.8% | 3/3 |
| lang=`zh_hans` | 4/4 | 0/0 | 42 | **97.65** | 0.919 | 0.894 | 0.943 | 100.0% | 100.0% | 100.0% | 0.0% | 0.964 | 100.0% | 61.9% | 4/4 |
| lang=`zh_hant` | 3/3 | 0/0 | 28 | **94.11** | 0.881 | 0.859 | 0.903 | 76.7% | 100.0% | 84.8% | 0.0% | 0.976 | 100.0% | 55.5% | 3/3 |

## 5. Routing, Reliability & Cost Telemetry

| Metric | Value |
|---|---:|
| NativeFast pages | 0 |
| VLM pages | 305 |
| FixedRaster pages | 0 |
| Skipped blank pages | 1 |
| Degraded pages | 0 |
| Timeouts / Failures (excluded from means) | `0` / `0` (gate `timeouts==0`: `PASS`) |
| Pending HITL reviews (All / completed pages) | 0 / 300p (**0.00** / 100p) |
| `reviews_per_100p` — Digital | 0 / 171p (**0.00** / 100p) |
| `reviews_per_100p` — Scan | 0 / 129p (**0.00** / 100p) |
| Tier-A valid EPUBs | 29/29 |
| EPUBCheck passed / failed | 29 / 0 |
| `slot_ledger_ok` | 11/29 |
| Total spend (USD) | `$0.5629` (`$0.00188/p`) |
| Tokens in / out / reasoning / cached | `1,592,426` / `540,130` / `308,717` / `1,057,572` |
| Total / per-page / p50 book time | `1856.4s` / `6188 ms/p` / `57.4s` |

### Failed Page Check Breakdown (`report.json` proxy)

| Check Name | Count |
|---|---:|
| `slot_accounting_bijection` | 97 |
| `crit_tok_f1` | 72 |
| `footnote_bijection` | 33 |
| `tc_sc_drift` | 1 |
| `unicode_nfc_and_mojibake` | 1 |

## 6. Paired Bootstrap 95% CI & W-T-L vs `BASE-V2.1-R2`

> 10,000 resamples; tie band `|Δ| < 0.5` Book/100.

| Slice | Paired | Mean Δ | 95% CI | W-T-L | Verdict |
|---|---:|---:|---:|---:|---|
| All dev | 29 | +4.65 | [+2.86, +6.40] | 21-4-4 | **Significantly Higher (95% CI > 0)** |
| `dev-A` | 19 | +5.13 | [+3.01, +7.31] | 14-3-2 | **Significantly Higher (95% CI > 0)** |
| `dev-B` (holdout) | 10 | +3.73 | [+0.81, +6.68] | 7-1-2 | **Significantly Higher (95% CI > 0)** |
| `synthetic_exact` | 16 | +4.16 | [+1.78, +6.67] | 11-3-2 | **Significantly Higher (95% CI > 0)** |
| `real_public` | 13 | +5.25 | [+2.66, +7.65] | 10-1-2 | **Significantly Higher (95% CI > 0)** |
| `ko` | 14 | +3.45 | [+1.05, +5.84] | 10-1-3 | **Significantly Higher (95% CI > 0)** |
| Non-`ko` | 15 | +5.77 | [+3.33, +8.24] | 11-3-1 | **Significantly Higher (95% CI > 0)** |
| Digital | 16 | +6.57 | [+4.17, +8.86] | 14-1-1 | **Significantly Higher (95% CI > 0)** |
| Scan | 13 | +2.28 | [+0.23, +4.21] | 7-3-3 | **Significantly Higher (95% CI > 0)** |

## 7. Per-Book Scores & Telemetry

| Book ID | Split | Track | Lang | Mode | P | Status | **Book/100** | TOC | H1 | Full | Pos% | Neg% | Stitch | HF% | NES | Media | CritNum | NF/VLM/FR | Deg | Rev | Cost | Sec | EC |
|---|---|---|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---|
| `v2d_en_acad_2col` | `dev-A` | synth | `en` | digital | 7 | OK | **98.49** | 0.924 | 0.889 | 0.960 | 100.0% | 100.0% | 100.0% | 0.0% | 1.000 | 100.0% | 100.0% | 0/7/0 | 0 | 0 | $0.0127 | 48.9 | `passed` |
| `v2d_en_book_1col` | `dev-A` | synth | `en` | digital | 12 | OK | **97.82** | 0.923 | 0.889 | 0.957 | 100.0% | 100.0% | 100.0% | 0.0% | 0.985 | 100.0% | 89.5% | 0/12/0 | 0 | 0 | $0.0140 | 43.8 | `passed` |
| `v2d_en_degraded_scan` | `dev-A` | synth | `en` | scan | 6 | OK | **98.72** | 0.936 | 0.909 | 0.963 | 100.0% | 100.0% | 100.0% | 0.0% | 1.000 | 100.0% | 100.0% | 0/6/0 | 0 | 0 | $0.0101 | 40.6 | `passed` |
| `v2d_ja_tategaki_digital` | `dev-A` | synth | `ja` | digital | 10 | OK | **91.36** | 1.000 | 1.000 | 1.000 | 50.0% | 100.0% | 67.5% | 0.0% | 0.958 | 100.0% | 100.0% | 0/10/0 | 0 | 0 | $0.0168 | 47.3 | `passed` |
| `v2d_ja_tategaki_scan` | `dev-B` | synth | `ja` | scan | 10 | OK | **78.42** | 0.817 | 0.800 | 0.833 | 0.0% | 100.0% | 35.0% | 0.0% | 0.916 | 100.0% | 100.0% | 0/10/0 | 0 | 0 | $0.0155 | 57.4 | `passed` |
| `v2d_ko_essay_1col` | `dev-A` | synth | `ko` | digital | 14 | OK | **96.69** | 0.924 | 0.889 | 0.960 | 100.0% | 100.0% | 100.0% | 0.0% | 0.935 | 100.0% | 100.0% | 0/14/0 | 0 | 0 | $0.0204 | 60.0 | `passed` |
| `v2d_ko_journal_mixed` | `dev-A` | synth | `ko` | digital | 6 | OK | **98.66** | 0.936 | 0.909 | 0.963 | N/A | 100.0% | 100.0% | 0.0% | 0.997 | 100.0% | 100.0% | 0/6/0 | 0 | 0 | $0.0132 | 34.7 | `passed` |
| `v2d_ko_law_statute` | `dev-A` | synth | `ko` | digital | 12 | OK | **97.28** | 0.923 | 0.889 | 0.957 | 100.0% | 100.0% | 100.0% | 0.0% | 0.941 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0174 | 52.7 | `passed` |
| `v2d_ko_monograph_scan` | `dev-A` | synth | `ko` | scan | 9 | OK | **96.25** | 0.923 | 0.889 | 0.957 | 100.0% | 100.0% | 100.0% | 0.0% | 0.918 | 100.0% | 100.0% | 0/9/0 | 0 | 0 | $0.0129 | 49.7 | `passed` |
| `v2d_ko_tables_report` | `dev-B` | synth | `ko` | digital | 8 | OK | **98.41** | 0.923 | 0.889 | 0.957 | 100.0% | 100.0% | 100.0% | 0.0% | 0.998 | 100.0% | 100.0% | 0/8/0 | 0 | 0 | $0.0144 | 42.9 | `passed` |
| `v2d_ko_tech_2col` | `dev-A` | synth | `ko` | digital | 7 | OK | **97.61** | 0.936 | 0.909 | 0.963 | 100.0% | 100.0% | 100.0% | 0.0% | 0.945 | 100.0% | 100.0% | 0/7/0 | 0 | 0 | $0.0166 | 52.9 | `passed` |
| `v2d_ko_twoup_scan` | `dev-B` | synth | `ko` | 2up-scan | 6 | OK | **94.18** | 0.924 | 0.889 | 0.960 | 75.0% | 100.0% | 83.8% | 0.0% | 0.991 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0191 | 77.0 | `passed` |
| `v2d_real_en_genzh_scan` | `dev-B` | real | `en` | scan | 10 | OK | **76.18** | 0.165 | 0.154 | 0.176 | N/A | 100.0% | 100.0% | 0.0% | 0.823 | 100.0% | 100.0% | 0/10/0 | 0 | 0 | $0.0309 | 118.2 | `passed` |
| `v2d_real_en_sae_annot` | `dev-B` | real | `en` | digital | 12 | OK | **98.43** | 0.928 | 0.909 | 0.947 | 100.0% | 100.0% | 100.0% | 0.0% | 0.993 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0262 | 66.2 | `passed` |
| `v2d_real_ja_vqa_gaze` | `dev-A` | real | `ja` | digital | 12 | OK | **88.30** | 0.932 | 0.889 | 0.976 | 75.0% | 100.0% | 83.8% | 0.0% | 0.645 | 100.0% | 93.3% | 0/12/0 | 0 | 0 | $0.0239 | 68.8 | `passed` |
| `v2d_real_ko_althusius_scan` | `dev-B` | real | `ko` | scan | 12 | OK | **86.50** | 1.000 | 1.000 | 1.000 | 25.0% | 100.0% | 51.2% | 0.0% | 0.914 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0245 | 78.2 | `passed` |
| `v2d_real_ko_butterfly_ws_scan` | `dev-A` | real | `ko` | scan | 9 | OK | **82.22** | 1.000 | 1.000 | 1.000 | 0.0% | 100.0% | 35.0% | 0.0% | 0.894 | 100.0% | 100.0% | 0/9/0 | 0 | 0 | $0.0175 | 53.5 | `passed` |
| `v2d_real_ko_healing_agri_scan` | `dev-A` | real | `ko` | scan | 12 | OK | **93.21** | 0.867 | 0.800 | 0.933 | 71.4% | 100.0% | 81.4% | 0.0% | 0.980 | 100.0% | 86.7% | 0/12/0 | 0 | 0 | $0.0222 | 77.5 | `passed` |
| `v2d_real_ko_local_creators` | `dev-B` | real | `ko` | digital | 14 | OK | **89.67** | 0.778 | 0.667 | 0.889 | 57.1% | 100.0% | 72.1% | 0.0% | 0.985 | 100.0% | 100.0% | 0/14/0 | 0 | 0 | $0.0261 | 76.8 | `passed` |
| `v2d_real_ko_phwr_walk_scan` | `dev-B` | real | `ko` | scan | 14 | OK | **76.11** | 0.000 | 0.000 | 0.360 | 72.7% | 100.0% | 82.3% | 0.0% | 0.983 | 100.0% | 100.0% | 0/14/0 | 0 | 0 | $0.0280 | 103.0 | `passed` |
| `v2d_real_ko_phwr_workforce` | `dev-A` | real | `ko` | digital | 16 | OK | **80.22** | 0.173 | 0.000 | 0.347 | 75.0% | 100.0% | 83.8% | 0.0% | 1.000 | 100.0% | 100.0% | 0/16/0 | 0 | 0 | $0.0356 | 98.9 | `passed` |
| `v2d_real_ko_pm_whitepaper_scan` | `dev-A` | real | `ko` | scan | 12 | OK | **88.51** | 0.583 | 0.667 | 0.500 | 100.0% | 100.0% | 100.0% | 8.3% | 0.905 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0220 | 81.5 | `passed` |
| `v2d_real_zhs_hanzi1956_scan` | `dev-A` | real | `zh_hans` | scan | 13 | OK | **96.38** | 0.889 | 0.889 | 0.889 | N/A | 100.0% | 100.0% | 0.0% | 0.930 | 100.0% | 83.3% | 0/12/0 | 0 | 0 | $0.0277 | 110.0 | `passed` |
| `v2d_real_zhs_pubchoice` | `dev-B` | real | `zh_hans` | digital | 12 | OK | **97.40** | 0.942 | 0.909 | 0.976 | 100.0% | 100.0% | 100.0% | 0.0% | 0.928 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0223 | 64.5 | `passed` |
| `v2d_real_zht_steel_asean` | `dev-A` | real | `zh_hant` | digital | 12 | OK | **92.27** | 0.800 | 0.800 | 0.800 | 80.0% | 100.0% | 87.0% | 0.0% | 0.944 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0234 | 61.4 | `passed` |
| `v2d_zhs_book_digital` | `dev-A` | synth | `zh_hans` | digital | 9 | OK | **98.41** | 0.921 | 0.889 | 0.952 | 100.0% | 100.0% | 100.0% | 0.0% | 1.000 | 100.0% | 37.5% | 0/9/0 | 0 | 0 | $0.0136 | 56.4 | `passed` |
| `v2d_zhs_mono_scan` | `dev-A` | synth | `zh_hans` | scan | 8 | OK | **98.40** | 0.923 | 0.889 | 0.957 | 100.0% | 100.0% | 100.0% | 0.0% | 0.997 | 100.0% | 26.7% | 0/8/0 | 0 | 0 | $0.0108 | 45.7 | `passed` |
| `v2d_zht_book_digital` | `dev-B` | synth | `zh_hant` | digital | 8 | OK | **98.41** | 0.921 | 0.889 | 0.952 | 100.0% | 100.0% | 100.0% | 0.0% | 1.000 | 100.0% | 33.3% | 0/8/0 | 0 | 0 | $0.0133 | 40.6 | `passed` |
| `v2d_zht_mono_scan` | `dev-A` | synth | `zh_hant` | scan | 8 | OK | **91.64** | 0.923 | 0.889 | 0.957 | 50.0% | 100.0% | 67.5% | 0.0% | 0.984 | 100.0% | 33.3% | 0/8/0 | 0 | 0 | $0.0117 | 47.4 | `passed` |
