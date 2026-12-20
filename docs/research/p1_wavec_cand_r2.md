# Corpus v2 Dev Evaluation — `WAVEC-CAND-R2` (`wavec_cand_r2`)

- **Evaluated UTC:** `2026-12-20T08:57:28Z`
- **Binary Git SHA:** `b759ff6` (`unspine`)
- **Model / Decisions:** `muse-ember-1.1` / `liquid` (`d1.3-ultra`)
- **Concurrency / Timeout / Mode:** `UNSPINE_VISION_CONCURRENCY=2` / `360s` / `live`
- **Ruler:** `eval-ruler-v2.1` (Python SHA-256: `54c74e95a48a13ae5000986fb075c24389e2128521e2e9b75e8a102810054623`, Rust SHA-256: `a806ee9cc09cc1b9e00de21f0c71cc87072c782aaa7ec5053db0a7ebdaaf951f`)
- **Timeout Gate (`timeouts == 0`):** `PASS` (timeouts=`0`, failures=`0`; means exclude incomplete runs — NEVER folded as `0.0`)
- **Dev Split SHA-256:** `4d75fc4c7eeb7ab4596a64e314a3aa6abae626936770a39f4f6fd3e75801e75c` (`corpus/v2/dev_split.json`)
- **EPUBCheck:** `enabled` (pass `29/29`, fail `0`)
- **Total Spend / Latency:** `$0.5510` (`$0.00184/p`, tokens `1,570,353` in / `525,738` out, reasoning `298,808`, cached `1,229,652`) | `1840.9s` total (`6136 ms/p`, book p50 `56.2s`)

## 1. All dev (29 books)

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **All dev** | 29/29 | 0/0 | 300 | **91.14** | 0.790 | 0.751 | 0.842 | 73.7% | 100.0% | 84.7% | 0.6% | 0.948 | 100.0% | 89.5% | 29/29 |

## 2. `dev-A` (19 books — tuning) vs `dev-B` (10 books — GATE-1 holdout)

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `dev-A` (tuning) | 19/19 | 0/0 | 194 | **91.75** | 0.814 | 0.771 | 0.857 | 73.6% | 100.0% | 84.7% | 0.9% | 0.947 | 100.0% | 87.6% | 19/19 |
| `dev-B` (GATE-1 holdout) | 10/10 | 0/0 | 106 | **89.99** | 0.746 | 0.713 | 0.814 | 74.0% | 100.0% | 84.8% | 0.0% | 0.948 | 100.0% | 93.3% | 10/10 |

## 3. Track A (`synthetic_exact`) vs Track B (`real_public`) + Sim-to-Real Gap

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Track A: `synthetic_exact` | 16/16 | 0/0 | 140 | **93.99** | 0.880 | 0.837 | 0.923 | 76.7% | 100.0% | 85.8% | 0.0% | 0.980 | 100.0% | 82.5% | 16/16 |
| Track B: `real_public` | 13/13 | 0/0 | 160 | **87.64** | 0.680 | 0.645 | 0.742 | 69.7% | 100.0% | 83.4% | 1.3% | 0.907 | 100.0% | 98.2% | 13/13 |
| **Sim-to-Real Gap (`Synth - Real`)** | — | — | — | **+6.35** | +0.200 | +0.192 | +0.180 | +6.9%p | +0.0%p | +2.4%p | -1.3%p | +0.073 | +0.0%p | — | — |

## 4. Korean Subtotal vs Non-Korean, Languages, and Digital vs Scan

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Korean (`ko`)** | 14/14 | 0/0 | 151 | **90.31** | 0.727 | 0.678 | 0.803 | 75.9% | 100.0% | 85.5% | 1.2% | 0.963 | 100.0% | 100.0% | 14/14 |
| Non-Korean (`en/ja/zh`) | 15/15 | 0/0 | 149 | **91.92** | 0.849 | 0.820 | 0.878 | 71.5% | 100.0% | 84.0% | 0.0% | 0.933 | 100.0% | 79.8% | 15/15 |
| Digital native | 16/16 | 0/0 | 171 | **93.03** | 0.818 | 0.759 | 0.877 | 81.5% | 100.0% | 88.7% | 0.0% | 0.953 | 100.0% | 90.8% | 16/16 |
| Scan (incl. 2-up & real_layout) | 13/13 | 0/0 | 129 | **88.83** | 0.756 | 0.742 | 0.799 | 63.1% | 100.0% | 79.7% | 1.3% | 0.941 | 100.0% | 87.9% | 13/13 |
| lang=`ko` | 14/14 | 0/0 | 151 | **90.31** | 0.727 | 0.678 | 0.803 | 75.9% | 100.0% | 85.5% | 1.2% | 0.963 | 100.0% | 100.0% | 14/14 |
| lang=`en` | 5/5 | 0/0 | 47 | **94.06** | 0.787 | 0.756 | 0.819 | 100.0% | 100.0% | 100.0% | 0.0% | 0.954 | 100.0% | 97.9% | 5/5 |
| lang=`ja` | 3/3 | 0/0 | 32 | **86.47** | 0.882 | 0.842 | 0.921 | 50.0% | 100.0% | 67.5% | 0.0% | 0.833 | 100.0% | 97.8% | 3/3 |
| lang=`zh_hans` | 4/4 | 0/0 | 42 | **93.41** | 0.878 | 0.854 | 0.903 | 66.7% | 100.0% | 83.8% | 0.0% | 0.955 | 100.0% | 61.9% | 4/4 |
| lang=`zh_hant` | 3/3 | 0/0 | 28 | **91.83** | 0.881 | 0.859 | 0.903 | 60.0% | 100.0% | 74.0% | 0.0% | 0.970 | 100.0% | 55.5% | 3/3 |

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
| `slot_ledger_ok` | 10/29 |
| Total spend (USD) | `$0.5510` (`$0.00184/p`) |
| Tokens in / out / reasoning / cached | `1,570,353` / `525,738` / `298,808` / `1,229,652` |
| Total / per-page / p50 book time | `1840.9s` / `6136 ms/p` / `56.2s` |

### Failed Page Check Breakdown (`report.json` proxy)

| Check Name | Count |
|---|---:|
| `slot_accounting_bijection` | 93 |
| `crit_tok_f1` | 74 |
| `footnote_bijection` | 31 |
| `tc_sc_drift` | 1 |
| `unicode_nfc_and_mojibake` | 1 |

## 6. Paired Bootstrap 95% CI & W-T-L vs `BASE-v2.1-AUDITED`

> 10,000 resamples; tie band `|Δ| < 0.5` Book/100.

| Slice | Paired | Mean Δ | 95% CI | W-T-L | Verdict |
|---|---:|---:|---:|---:|---|
| All dev | 29 | +4.14 | [+2.26, +6.10] | 22-3-4 | **Significantly Higher (95% CI > 0)** |
| `dev-A` | 19 | +3.23 | [+1.07, +5.52] | 14-2-3 | **Significantly Higher (95% CI > 0)** |
| `dev-B` (holdout) | 10 | +5.88 | [+2.38, +9.25] | 8-1-1 | **Significantly Higher (95% CI > 0)** |
| `synthetic_exact` | 16 | +3.55 | [+0.72, +6.58] | 11-2-3 | **Significantly Higher (95% CI > 0)** |
| `real_public` | 13 | +4.87 | [+2.48, +7.22] | 11-1-1 | **Significantly Higher (95% CI > 0)** |
| `ko` | 14 | +4.28 | [+1.77, +6.93] | 11-1-2 | **Significantly Higher (95% CI > 0)** |
| Non-`ko` | 15 | +4.02 | [+1.25, +6.90] | 11-2-2 | **Significantly Higher (95% CI > 0)** |
| Digital | 16 | +5.64 | [+2.73, +8.40] | 12-2-2 | **Significantly Higher (95% CI > 0)** |
| Scan | 13 | +2.30 | [+0.26, +4.49] | 10-1-2 | **Significantly Higher (95% CI > 0)** |

## 7. Per-Book Scores & Telemetry

| Book ID | Split | Track | Lang | Mode | P | Status | **Book/100** | TOC | H1 | Full | Pos% | Neg% | Stitch | HF% | NES | Media | CritNum | NF/VLM/FR | Deg | Rev | Cost | Sec | EC |
|---|---|---|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---|
| `v2d_en_acad_2col` | `dev-A` | synth | `en` | digital | 7 | OK | **98.49** | 0.924 | 0.889 | 0.960 | 100.0% | 100.0% | 100.0% | 0.0% | 1.000 | 100.0% | 100.0% | 0/7/0 | 0 | 0 | $0.0124 | 43.0 | `passed` |
| `v2d_en_book_1col` | `dev-A` | synth | `en` | digital | 12 | OK | **97.82** | 0.923 | 0.889 | 0.957 | 100.0% | 100.0% | 100.0% | 0.0% | 0.985 | 100.0% | 89.5% | 0/12/0 | 0 | 0 | $0.0140 | 50.4 | `passed` |
| `v2d_en_degraded_scan` | `dev-A` | synth | `en` | scan | 6 | OK | **98.72** | 0.936 | 0.909 | 0.963 | 100.0% | 100.0% | 100.0% | 0.0% | 1.000 | 100.0% | 100.0% | 0/6/0 | 0 | 0 | $0.0104 | 44.4 | `passed` |
| `v2d_ja_tategaki_digital` | `dev-A` | synth | `ja` | digital | 10 | OK | **91.36** | 1.000 | 1.000 | 1.000 | 50.0% | 100.0% | 67.5% | 0.0% | 0.958 | 100.0% | 100.0% | 0/10/0 | 0 | 0 | $0.0164 | 47.6 | `passed` |
| `v2d_ja_tategaki_scan` | `dev-B` | synth | `ja` | scan | 10 | OK | **82.27** | 0.817 | 0.800 | 0.833 | 25.0% | 100.0% | 51.2% | 0.0% | 0.917 | 100.0% | 100.0% | 0/10/0 | 0 | 0 | $0.0144 | 56.2 | `passed` |
| `v2d_ko_essay_1col` | `dev-A` | synth | `ko` | digital | 14 | OK | **96.71** | 0.924 | 0.889 | 0.960 | 100.0% | 100.0% | 100.0% | 0.0% | 0.936 | 100.0% | 100.0% | 0/14/0 | 0 | 0 | $0.0197 | 56.5 | `passed` |
| `v2d_ko_journal_mixed` | `dev-A` | synth | `ko` | digital | 6 | OK | **84.76** | 0.241 | 0.000 | 0.481 | N/A | 100.0% | 100.0% | 0.0% | 0.997 | 100.0% | 100.0% | 0/6/0 | 0 | 0 | $0.0127 | 36.1 | `passed` |
| `v2d_ko_law_statute` | `dev-A` | synth | `ko` | digital | 12 | OK | **97.35** | 0.923 | 0.889 | 0.957 | 100.0% | 100.0% | 100.0% | 0.0% | 0.945 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0176 | 53.6 | `passed` |
| `v2d_ko_monograph_scan` | `dev-A` | synth | `ko` | scan | 9 | OK | **98.11** | 0.923 | 0.889 | 0.957 | 100.0% | 100.0% | 100.0% | 0.0% | 0.997 | 100.0% | 100.0% | 0/9/0 | 0 | 0 | $0.0128 | 45.5 | `passed` |
| `v2d_ko_tables_report` | `dev-B` | synth | `ko` | digital | 8 | OK | **98.40** | 0.923 | 0.889 | 0.957 | 100.0% | 100.0% | 100.0% | 0.0% | 0.997 | 100.0% | 100.0% | 0/8/0 | 0 | 0 | $0.0135 | 40.9 | `passed` |
| `v2d_ko_tech_2col` | `dev-A` | synth | `ko` | digital | 7 | OK | **98.56** | 0.936 | 0.909 | 0.963 | 100.0% | 100.0% | 100.0% | 0.0% | 0.992 | 100.0% | 100.0% | 0/7/0 | 0 | 0 | $0.0142 | 51.1 | `passed` |
| `v2d_ko_twoup_scan` | `dev-B` | synth | `ko` | 2up-scan | 6 | OK | **94.25** | 0.924 | 0.889 | 0.960 | 75.0% | 100.0% | 83.8% | 0.0% | 0.994 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0183 | 75.4 | `passed` |
| `v2d_real_en_genzh_scan` | `dev-B` | real | `en` | scan | 10 | OK | **76.96** | 0.224 | 0.182 | 0.267 | N/A | 100.0% | 100.0% | 0.0% | 0.797 | 100.0% | 100.0% | 0/10/0 | 0 | 0 | $0.0239 | 79.0 | `passed` |
| `v2d_real_en_sae_annot` | `dev-B` | real | `en` | digital | 12 | OK | **98.32** | 0.928 | 0.909 | 0.947 | 100.0% | 100.0% | 100.0% | 0.0% | 0.988 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0257 | 66.2 | `passed` |
| `v2d_real_ja_vqa_gaze` | `dev-A` | real | `ja` | digital | 12 | OK | **85.77** | 0.829 | 0.727 | 0.930 | 75.0% | 100.0% | 83.8% | 0.0% | 0.622 | 100.0% | 93.3% | 0/12/0 | 0 | 0 | $0.0252 | 73.6 | `passed` |
| `v2d_real_ko_althusius_scan` | `dev-B` | real | `ko` | scan | 12 | OK | **90.52** | 1.000 | 1.000 | 1.000 | 50.0% | 100.0% | 67.5% | 0.0% | 0.922 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0245 | 85.3 | `passed` |
| `v2d_real_ko_butterfly_ws_scan` | `dev-A` | real | `ko` | scan | 9 | OK | **82.25** | 1.000 | 1.000 | 1.000 | 0.0% | 100.0% | 35.0% | 0.0% | 0.896 | 100.0% | 100.0% | 0/9/0 | 0 | 0 | $0.0166 | 53.9 | `passed` |
| `v2d_real_ko_healing_agri_scan` | `dev-A` | real | `ko` | scan | 12 | OK | **89.51** | 0.838 | 0.800 | 0.875 | 71.4% | 100.0% | 81.4% | 16.7% | 0.949 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0229 | 90.3 | `passed` |
| `v2d_real_ko_local_creators` | `dev-B` | real | `ko` | digital | 14 | OK | **87.41** | 0.778 | 0.667 | 0.889 | 42.9% | 100.0% | 62.9% | 0.0% | 0.964 | 100.0% | 100.0% | 0/14/0 | 0 | 0 | $0.0265 | 87.0 | `passed` |
| `v2d_real_ko_phwr_walk_scan` | `dev-B` | real | `ko` | scan | 14 | OK | **76.22** | 0.000 | 0.000 | 0.360 | 72.7% | 100.0% | 82.3% | 0.0% | 0.988 | 100.0% | 100.0% | 0/14/0 | 0 | 0 | $0.0273 | 108.1 | `passed` |
| `v2d_real_ko_phwr_workforce` | `dev-A` | real | `ko` | digital | 16 | OK | **80.22** | 0.173 | 0.000 | 0.347 | 75.0% | 100.0% | 83.8% | 0.0% | 1.000 | 100.0% | 100.0% | 0/16/0 | 0 | 0 | $0.0355 | 96.9 | `passed` |
| `v2d_real_ko_pm_whitepaper_scan` | `dev-A` | real | `ko` | scan | 12 | OK | **90.08** | 0.600 | 0.667 | 0.533 | 100.0% | 100.0% | 100.0% | 0.0% | 0.904 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0230 | 76.6 | `passed` |
| `v2d_real_zhs_hanzi1956_scan` | `dev-A` | real | `zh_hans` | scan | 13 | OK | **92.68** | 0.727 | 0.727 | 0.727 | N/A | 100.0% | 100.0% | 0.0% | 0.907 | 100.0% | 83.3% | 0/12/0 | 0 | 0 | $0.0272 | 105.1 | `passed` |
| `v2d_real_zhs_pubchoice` | `dev-B` | real | `zh_hans` | digital | 12 | OK | **97.15** | 0.942 | 0.909 | 0.976 | 100.0% | 100.0% | 100.0% | 0.0% | 0.915 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0224 | 71.8 | `passed` |
| `v2d_real_zht_steel_asean` | `dev-A` | real | `zh_hant` | digital | 12 | OK | **92.28** | 0.800 | 0.800 | 0.800 | 80.0% | 100.0% | 87.0% | 0.0% | 0.944 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0240 | 60.8 | `passed` |
| `v2d_zhs_book_digital` | `dev-A` | synth | `zh_hans` | digital | 9 | OK | **85.41** | 0.921 | 0.889 | 0.952 | 0.0% | 100.0% | 35.0% | 0.0% | 1.000 | 100.0% | 37.5% | 0/9/0 | 0 | 0 | $0.0143 | 50.6 | `passed` |
| `v2d_zhs_mono_scan` | `dev-A` | synth | `zh_hans` | scan | 8 | OK | **98.41** | 0.923 | 0.889 | 0.957 | 100.0% | 100.0% | 100.0% | 0.0% | 0.998 | 100.0% | 26.7% | 0/8/0 | 0 | 0 | $0.0115 | 48.8 | `passed` |
| `v2d_zht_book_digital` | `dev-B` | synth | `zh_hant` | digital | 8 | OK | **98.40** | 0.921 | 0.889 | 0.952 | 100.0% | 100.0% | 100.0% | 0.0% | 0.999 | 100.0% | 33.3% | 0/8/0 | 0 | 0 | $0.0129 | 43.1 | `passed` |
| `v2d_zht_mono_scan` | `dev-A` | synth | `zh_hant` | scan | 8 | OK | **84.81** | 0.923 | 0.889 | 0.957 | 0.0% | 100.0% | 35.0% | 0.0% | 0.968 | 100.0% | 33.3% | 0/8/0 | 0 | 0 | $0.0113 | 43.3 | `passed` |
