# Corpus v2 `dev-A` + 2 `dev-B` Authentic Scans — `SPARK-v2.1` (`muse-spark-1.3`) vs `BASE-v2.1` (`muse-ember-1.1`)

- **Evaluated UTC:** `2026-12-20T05:50:53Z`
- **Binary Git SHA:** `da0e54c` (`m2/base-v2-1` release `unspine`)
- **Models / Decisions:** `muse-spark-1.3` vs `muse-ember-1.1` / `liquid` (`d1.3-ultra`)
- **Scope:** `21` books (`19` `dev-A` + `2` `dev-B` authentic 0-char scans: `v2d_real_ko_althusius_scan`, `v2d_real_en_genzh_scan`) / `216p`
- **Concurrency / Timeout / Mode:** `UNSPINE_VISION_CONCURRENCY=2` / `480s` / `live`
- **Ruler:** `eval-ruler-v2.1` (Python SHA-256: `54c74e95a48a13ae5000986fb075c24389e2128521e2e9b75e8a102810054623`, Rust SHA-256: `a806ee9cc09cc1b9e00de21f0c71cc87072c782aaa7ec5053db0a7ebdaaf951f`)
- **Timeout Gate (`timeouts == 0`):** `FAIL` (timeouts=`1`, failures=`0`)
- **EPUBCheck:** pass `20/21` (fail `0`)
- **Spend / Latency (`SPARK-v2.1`):** rate-adjusted **`$1.1283`** (`$0.00522/p`, `2.53x` `ember` `$0.4459`; CLI-logged at default `$0.15/$0.60` rate = `$0.5170` — reconciliation note below) | `3275.6s` (`15165 ms/p`, vs `ember` `6496 ms/p`)
- **Peak RSS (`SPARK-v2.1`):** polled `unspine` **`200.19 MiB`** | `RUSAGE_CHILDREN` `516.11 MiB`
- **Paired Per-Page Dataset:** `bench/research/raw/base_v2_1_spark/ember_vs_spark_paired.json` (`21` books, `216` pages, `134` GT-text pages)

## 1. Slice Comparison (`SPARK-v2.1` vs `BASE-v2.1` on Same 21 Books)

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `SPARK` All 21b | 20/21 | 1/0 | 216 | **85.62** | 0.649 | 0.536 | 0.766 | 73.3% | 97.9% | 83.7% | 2.0% | 0.917 | 90.9% | 86.7% | 20/20 |
| `EMBER` All 21b | 21/21 | 0/0 | 216 | **87.71** | 0.689 | 0.587 | 0.755 | 73.5% | 96.0% | 83.0% | 1.9% | 0.917 | 99.7% | 87.5% | 21/21 |
| `SPARK` `dev-A` (19b) | 18/19 | 1/0 | 194 | **86.16** | 0.650 | 0.527 | 0.778 | 74.7% | 99.1% | 85.1% | 2.2% | 0.927 | 89.9% | 85.2% | 18/18 |
| `EMBER` `dev-A` (19b) | 19/19 | 0/0 | 194 | **88.53** | 0.689 | 0.573 | 0.767 | 76.3% | 96.9% | 85.2% | 2.1% | 0.926 | 99.7% | 86.2% | 19/19 |
| `SPARK` `synthetic_exact` (12b) | 12/12 | 0/0 | 108 | **87.98** | 0.692 | 0.545 | 0.830 | 77.7% | 98.6% | 86.2% | 1.2% | 0.947 | 91.7% | 78.4% | 12/12 |
| `EMBER` `synthetic_exact` (12b) | 12/12 | 0/0 | 108 | **90.36** | 0.690 | 0.541 | 0.839 | 84.9% | 97.2% | 90.0% | 1.2% | 0.961 | 100.0% | 82.2% | 12/12 |
| `SPARK` `real_public` (9b) | 8/9 | 1/0 | 108 | **82.07** | 0.584 | 0.522 | 0.671 | 65.1% | 96.9% | 79.9% | 3.1% | 0.873 | 89.8% | 99.2% | 8/8 |
| `EMBER` `real_public` (9b) | 9/9 | 0/0 | 108 | **84.17** | 0.687 | 0.649 | 0.644 | 55.6% | 94.4% | 73.8% | 2.8% | 0.859 | 99.4% | 94.6% | 9/9 |
| `SPARK` 5 Authentic Scans | 5/5 | 0/0 | 56 | **83.74** | 0.751 | 0.756 | 0.730 | 50.0% | 95.0% | 75.5% | 0.0% | 0.879 | 84.8% | 100.0% | 5/5 |
| `EMBER` 5 Authentic Scans | 5/5 | 0/0 | 56 | **85.44** | 0.772 | 0.800 | 0.644 | 41.7% | 95.0% | 72.2% | 0.0% | 0.866 | 100.0% | 91.7% | 5/5 |
| `SPARK` `ko` | 9/10 | 1/0 | 109 | **88.69** | 0.728 | 0.619 | 0.836 | 77.0% | 100.0% | 86.7% | 3.4% | 0.938 | 95.3% | 100.0% | 9/9 |
| `EMBER` `ko` | 10/10 | 0/0 | 109 | **87.90** | 0.711 | 0.610 | 0.779 | 68.6% | 100.0% | 81.6% | 3.1% | 0.924 | 100.0% | 97.5% | 10/10 |
| `SPARK` Non-`ko` | 11/11 | 0/0 | 107 | **83.10** | 0.584 | 0.467 | 0.709 | 70.0% | 96.2% | 81.2% | 0.8% | 0.901 | 87.4% | 75.8% | 11/11 |
| `EMBER` Non-`ko` | 11/11 | 0/0 | 107 | **87.54** | 0.668 | 0.567 | 0.734 | 78.3% | 92.4% | 84.4% | 0.8% | 0.911 | 99.5% | 78.5% | 11/11 |

## 2. Paired Bootstrap 95% CI & W-T-L (`SPARK-v2.1` − `BASE-v2.1`)

> 10,000 resamples; tie band `|Δ| < 0.5` Book/100.

| Slice | Paired | Mean Δ | 95% CI | W-T-L | Verdict |
|---|---:|---:|---:|---:|---|
| All 21 books | 20 | -2.59 | [-5.64, +0.21] | 6-4-10 | **Statistically Tied** |
| `dev-A` (19b) | 18 | -2.96 | [-6.18, +0.02] | 5-4-9 | **Statistically Tied** |
| `dev-B` 2 authentic scans | 2 | +0.74 | [-2.47, +3.96] | 1-0-1 | **Statistically Tied** |
| `synthetic_exact` (12b) | 12 | -2.38 | [-6.52, +1.34] | 3-4-5 | **Statistically Tied** |
| `real_public` (9b) | 8 | -2.90 | [-7.46, +0.83] | 3-0-5 | **Statistically Tied** |
| 5 Authentic Scans | 5 | -1.70 | [-4.98, +1.66] | 2-0-3 | **Statistically Tied** |
| `ko` | 9 | -0.33 | [-2.64, +1.83] | 4-2-3 | **Statistically Tied** |
| Non-`ko` | 11 | -4.44 | [-9.10, +0.17] | 2-2-7 | **Statistically Tied** |
| Digital | 10 | -2.46 | [-6.10, +0.35] | 2-3-5 | **Statistically Tied** |
| Scan | 10 | -2.72 | [-7.69, +1.88] | 4-1-5 | **Statistically Tied** |

## 3. `reviews/100p`, Reliability & Cost Comparison (21 Books)

| Metric | `EMBER-v2.1` (21b) | `SPARK-v2.1` (21b) | Delta |
|---|---:|---:|---:|
| `reviews/100p` (All) | 136.57 (295/216p) | 131.5 (263/200p) | -5.07 |
| `reviews/100p` (Digital) | 174.36 | 175.25 | +0.89 |
| `reviews/100p` (Scan) | 91.92 | 86.87 | -5.05 |
| Degraded pages | 8 | 6 | -2 |
| Timeouts / Failures | 0/0 | 1/0 | +1/+0 |
| Total spend — CLI logged (`$0.15/$0.60` default) | $0.4459 | $0.5170 | $+0.0711 |
| Total spend — rate-adjusted (`$0.35/$1.40` spark) | $0.4459 | **$1.1283** | **$+0.6824** |
| Cost/page (rate-adjusted USD) | $0.00206 | $0.00522 | $+0.00316 |
| ms/page | 6496 | 15165 | +8669 |

## 4. `advice-20` Condition 3 — Per-Page Ember-vs-Spark Gap Distribution & Router Signal AUROC

| Distribution (`SPARK − EMBER`) | `n` | Mean | Std | p5 | p10 | p25 | p50 | p75 | p90 | p95 | `>=+5` | `>=+2` | `>=+1` | Tie | `<=-1` | `<=-2` | `<=-5` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Book/100 (`21b`) | 20 | -2.59 | 6.62 | -16.06 | -14.95 | -5.05 | -1.10 | +1.59 | +3.33 | +4.22 | 1 | 5 | 6 | 4 | 10 | 9 | 5 |
| GT Page NES×100 | 134 | +0.21 | 1.40 | -0.77 | -0.40 | +0.00 | +0.00 | +0.33 | +1.03 | +1.92 | 2 | 6 | 14 | 115 | 5 | 3 | 2 |
| Proxy Score (`0..100`) | 200 | -0.82 | 5.92 | -6.99 | -4.78 | -0.53 | +0.00 | +0.17 | +1.67 | +4.87 | 10 | 17 | 27 | 134 | 39 | 30 | 20 |
| 1−NES(Ember, Spark)×100 | 208 | +3.01 | 8.89 | +0.00 | +0.00 | +0.00 | +0.33 | +2.30 | +6.82 | +10.04 | 31 | 54 | 78 | 130 | 0 | 0 | 0 |

### Single-Signal AUROC (Ember signals predicting `SPARK` materially beats `EMBER`)

| Ember Signal (higher → escalate) | `GT Δ>=+2` (`n=134, pos=6`) | `GT Δ>=+5` (`n=134, pos=2`) | `Proxy Δ>=+5` (`n=200, pos=10`) |
|---|---:|---:|---:|
| `inv_dec:overall_fidelity` | 0.6193 | 0.6708 | 0.7851 |
| `inv_dec:transcription_complete` | 0.5280 | 0.5521 | 0.8052 |
| `inv_dec:reading_order_correct` | 0.5833 | 0.5854 | 0.7049 |
| `inv_dec:needs_human_review` | 0.7141 | 0.7708 | 0.7931 |
| `inv_dec:header_footer_leaked` | 0.5819 | 0.6583 | 0.7908 |
| `inv_dec:any_unboxed_visual` | 0.5323 | 0.5708 | 0.7379 |
| `inv_proxy_100` | 0.6120 | 0.5114 | 0.6455 |
| `inv_crit_tok_f1` | N/A | N/A | 0.1336 |
| `inv_slot_bijection` | 0.4570 | 0.2879 | 0.3687 |
| `retry_rung` | 0.5000 | 0.5000 | 0.5000 |
| `degraded` | 0.5000 | 0.5000 | 0.5474 |
| `review_count` | 0.4805 | 0.7159 | 0.6253 |
| `is_scan` | 0.3802 | 0.2992 | 0.5026 |
| `table_count` | 0.5039 | 0.4205 | 0.4834 |
| `cross_model_disagreement` | 0.9297 | 0.9583 | 0.7458 |

## 5. Per-Book Paired Comparison (`21` Books)

| Book ID | Split | Track | Lang | Mode | P | `Ember` | `Spark` | **Δ** | `Ember` NES | `Spark` NES | `Ember` Rev | `Spark` Rev | `Ember` $ | `Spark` $ | `Ember` s | `Spark` s | EC(S) |
|---|---|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `v2d_zht_mono_scan` | `dev-A` | synth | `zh_hant` | scan | 8 | 82.74 | 91.92 | **+9.18** | 0.950 | 0.998 | 6 | 5 | $0.0121 | $0.0149 | 49.2 | 100.1 | `passed` |
| `v2d_real_ko_althusius_scan` | `dev-B` | real | `ko` | auth-scan | 12 | 86.42 | 90.38 | **+3.96** | 0.910 | 0.916 | 11 | 11 | $0.0254 | $0.0281 | 69.8 | 160.9 | `passed` |
| `v2d_zhs_book_digital` | `dev-A` | synth | `zh_hans` | digital | 9 | 90.68 | 93.94 | **+3.27** | 0.889 | 0.930 | 22 | 25 | $0.0162 | $0.0203 | 47.9 | 123.4 | `passed` |
| `v2d_real_ko_healing_agri_scan` | `dev-A` | real | `ko` | scan | 12 | 83.85 | 87.10 | **+3.25** | 0.928 | 0.998 | 15 | 14 | $0.0244 | $0.0263 | 92.0 | 161.2 | `passed` |
| `v2d_ko_law_statute` | `dev-A` | synth | `ko` | digital | 12 | 90.52 | 93.20 | **+2.68** | 0.884 | 0.910 | 19 | 22 | $0.0193 | $0.0170 | 65.2 | 102.2 | `passed` |
| `v2d_real_ko_butterfly_ws_scan` | `dev-A` | real | `ko` | auth-scan | 9 | 81.07 | 82.31 | **+1.23** | 0.846 | 0.898 | 7 | 7 | $0.0158 | $0.0158 | 55.9 | 118.1 | `passed` |
| `v2d_en_acad_2col` | `dev-A` | synth | `en` | digital | 7 | 87.38 | 87.86 | **+0.48** | 0.985 | 0.993 | 18 | 19 | $0.0155 | $0.0158 | 46.0 | 94.0 | `passed` |
| `v2d_ko_monograph_scan` | `dev-A` | synth | `ko` | scan | 9 | 96.18 | 96.27 | **+0.09** | 0.915 | 0.919 | 14 | 15 | $0.0142 | $0.0151 | 56.9 | 100.8 | `passed` |
| `v2d_en_book_1col` | `dev-A` | synth | `en` | digital | 12 | 81.96 | 81.96 | **+0.00** | 0.983 | 0.983 | 21 | 22 | $0.0072 | $0.0080 | 26.9 | 47.7 | `passed` |
| `v2d_ko_journal_mixed` | `dev-A` | synth | `ko` | digital | 6 | 87.71 | 87.44 | **-0.27** | 0.997 | 0.997 | 10 | 9 | $0.0140 | $0.0179 | 47.1 | 105.9 | `passed` |
| `v2d_real_ja_vqa_gaze` | `dev-A` | real | `ja` | digital | 12 | 78.15 | 76.22 | **-1.93** | 0.633 | 0.632 | 9 | 13 | $0.0296 | $0.0427 | 92.8 | 257.2 | `passed` |
| `v2d_real_en_genzh_scan` | `dev-B` | real | `en` | auth-scan | 10 | 73.52 | 71.05 | **-2.47** | 0.757 | 0.752 | 5 | 6 | $0.0219 | $0.0232 | 62.6 | 141.6 | `passed` |
| `v2d_ko_tech_2col` | `dev-A` | synth | `ko` | digital | 7 | 93.34 | 90.83 | **-2.52** | 0.991 | 0.991 | 12 | 9 | $0.0154 | $0.0250 | 41.8 | 154.6 | `passed` |
| `v2d_real_zhs_hanzi1956_scan` | `dev-A` | real | `zh_hans` | auth-scan | 13 | 96.08 | 91.26 | **-4.82** | 0.915 | 0.924 | 12 | 10 | $0.0270 | $0.0256 | 91.6 | 178.9 | `passed` |
| `v2d_ko_essay_1col` | `dev-A` | synth | `ko` | digital | 14 | 92.00 | 87.02 | **-4.99** | 0.992 | 0.910 | 30 | 32 | $0.0197 | $0.0218 | 58.7 | 129.8 | `passed` |
| `v2d_ja_tategaki_digital` | `dev-A` | synth | `ja` | digital | 10 | 91.34 | 86.09 | **-5.25** | 0.957 | 0.896 | 10 | 13 | $0.0191 | $0.0227 | 60.0 | 153.9 | `passed` |
| `v2d_real_ko_pm_whitepaper_scan` | `dev-A` | real | `ko` | auth-scan | 12 | 90.11 | 83.71 | **-6.39** | 0.904 | 0.903 | 6 | 6 | $0.0246 | $0.0314 | 78.5 | 198.0 | `passed` |
| `v2d_zhs_mono_scan` | `dev-A` | synth | `zh_hans` | scan | 8 | 97.00 | 82.18 | **-14.82** | 0.994 | 0.980 | 5 | 3 | $0.0128 | $0.0180 | 50.5 | 126.0 | `passed` |
| `v2d_real_zht_steel_asean` | `dev-A` | real | `zh_hant` | digital | 12 | 90.55 | 74.50 | **-16.04** | 0.964 | 0.962 | 13 | 13 | $0.0268 | $0.0370 | 76.5 | 215.4 | `passed` |
| `v2d_en_degraded_scan` | `dev-A` | synth | `en` | scan | 6 | 93.52 | 77.10 | **-16.42** | 1.000 | 0.855 | 10 | 9 | $0.0105 | $0.0172 | 42.7 | 125.8 | `passed` |
| `v2d_real_ko_phwr_workforce` | `dev-A` | real | `ko` | digital | 16 | 77.80 | EXCL | N/A | 0.874 | 0.000 | 40 | 0 | $0.0744 | $0.0735 | 190.6 | 480.0 | `missing_or_failed` |

## 6. Top 20 Pages Where `SPARK` Most Outperformed `EMBER` (GT Text NES×100)

| Book ID | p | Lang | Mode | `Ember` | `Spark` | **Δ** | `Ember` Proxy | `Ember` Retry | `Ember` Rev | `Ember` `overall_fid` | `Ember` `tx_comp` |
|---|---:|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `v2d_ja_tategaki_digital` | 1 | `ja` | dig | 75.12 | 82.98 | **+7.87** | 84.971 | 1 | 2 | 0.755 | 0.795 |
| `v2d_ja_tategaki_digital` | 4 | `ja` | dig | 76.03 | 81.56 | **+5.53** | 86.405 | 1 | 2 | 0.779 | 0.816 |
| `v2d_real_ko_butterfly_ws_scan` | 8 | `ko` | auth | 90.05 | 95.03 | **+4.97** | 86.978 | 1 | 1 | 0.639 | 0.664 |
| `v2d_ja_tategaki_digital` | 2 | `ja` | dig | 95.92 | 100.00 | **+4.08** | 75.0 | 1 | 1 | 0.851 | 0.946 |
| `v2d_ko_law_statute` | 11 | `ko` | dig | 58.44 | 62.09 | **+3.65** | 79.002 | 1 | 1 | 0.584 | 0.321 |
| `v2d_ja_tategaki_digital` | 9 | `ja` | dig | 92.36 | 95.25 | **+2.90** | 75.0 | 1 | 1 | 0.862 | 0.962 |
| `v2d_real_ko_butterfly_ws_scan` | 3 | `ko` | auth | 94.03 | 96.02 | **+1.99** | 87.475 | 1 | 1 | 0.666 | 0.641 |
| `v2d_ja_tategaki_digital` | 8 | `ja` | dig | 97.91 | 99.79 | **+1.88** | 75.0 | 1 | 1 | 0.866 | 0.947 |
| `v2d_ja_tategaki_digital` | 5 | `ja` | dig | 98.18 | 100.00 | **+1.82** | 75.0 | 1 | 1 | 0.866 | 0.951 |
| `v2d_zht_mono_scan` | 5 | `zh_hant` | scan | 98.34 | 100.00 | **+1.66** | 92.389 | 1 | 1 | 0.804 | 0.732 |
| `v2d_ja_tategaki_digital` | 3 | `ja` | dig | 95.08 | 96.67 | **+1.58** | 95.968 | 1 | 0 | 0.849 | 0.952 |
| `v2d_zhs_mono_scan` | 8 | `zh_hans` | scan | 86.25 | 87.50 | **+1.25** | 95.552 | 1 | 0 | 0.831 | 0.953 |
| `v2d_ja_tategaki_digital` | 7 | `ja` | dig | 79.42 | 80.59 | **+1.17** | 88.679 | 1 | 1 | 0.758 | 0.682 |
| `v2d_real_ko_butterfly_ws_scan` | 5 | `ko` | auth | 95.03 | 96.09 | **+1.06** | 89.962 | 1 | 1 | 0.695 | 0.769 |
| `v2d_real_zhs_hanzi1956_scan` | 3 | `zh_hans` | auth | 86.32 | 87.26 | **+0.94** | 94.2 | 1 | 0 | 0.827 | 0.933 |
| `v2d_ja_tategaki_digital` | 6 | `ja` | dig | 97.22 | 98.12 | **+0.90** | 75.0 | 1 | 1 | 0.840 | 0.958 |
| `v2d_real_ko_althusius_scan` | 1 | `ko` | auth | 54.70 | 55.51 | **+0.80** | 91.615 | 1 | 0 | 0.776 | 0.863 |
| `v2d_real_zht_steel_asean` | 6 | `zh_hant` | dig | 68.66 | 69.46 | **+0.80** | 96.497 | 1 | 0 | 0.857 | 0.921 |
| `v2d_zht_mono_scan` | 3 | `zh_hant` | scan | 49.05 | 49.74 | **+0.69** | 84.578 | 1 | 1 | 0.683 | 0.376 |
| `v2d_real_ko_althusius_scan` | 10 | `ko` | auth | 54.53 | 55.18 | **+0.65** | 87.615 | 1 | 1 | 0.680 | 0.737 |

## 7. Interpretive Notes: Cost Reconciliation, Timeout Cause & E5 Router Implications

- **Ruler parity:** Both `base_v2_1_ember/scores.json` (rescored `2026-12-20T05:21:06Z` against audited dev GT `18cf484`, see `p1_base_v2_1_live_audited_gt.md`) and `base_v2_1_spark/scores.json` use identical `python_ruler_sha256` (`54c74e95...`) and `rust_ruler_sha256` (`a806ee9c...`). Original pre-audit Run 1 (`153947ac...`) is preserved in `p1_base_v2_1_live.md`.
- **Pricing reconciliation (`config.rs:85-86`):** `unspine-core` defaults VLM token rates to `$0.15/$0.60` per 1M tokens for all models, so CLI-logged `SPARK-v2.1` spend was **`$0.5170`**. Recomputing `muse-spark-1.3` tokens from `events.jsonl` `usage_updated` at `$0.35/$1.40` per 1M plus actual `liquid` `d1.3-ultra` USD gives **`$1.1283`** (`+$0.6113` delta). A single idempotent `rate_reconciliation` adjustment row (`+$0.611254`, `0` tokens) was appended to `bench/spend.jsonl` so the shared ledger reflects true conservative spend (**combined Worker 3 total: `$0.6207 + $1.1283 = $1.7490 <= $2.00`**).
- **`v2d_real_ko_phwr_workforce` timeout (`480.0s`):** Unlike `BASE-v2.1` ember (`190.6s` OK), `SPARK-v2.1` hit the `480s` cap (`$0.0735` CLI-logged partial spend) due to repeated `vlm_primary` + `vlm_tile` retries spending `1,500–2,934` `reasoning_tokens` per call.
- **Why `SPARK` trails overall despite real-KO wins:** `SPARK` improved **real Korean books** (`althusius` `+3.96`, `healing_agri` `+3.25`, `law_statute` `+2.68`, `butterfly_ws` `+1.23`), plus `zht_mono_scan` (`+9.18`) and `zhs_book_digital` (`+3.27`), but regressed sharply when falling back to `FixedLayoutRaster` / losing media or chapters (`en_degraded_scan` `-16.42`, `zht_steel_asean` `-16.04`, `zhs_mono_scan` `-14.82`, `pm_whitepaper_scan` `-6.39`, `hanzi1956_scan` `-4.82`).
- **`advice-20` Condition 3 / E5 Uncertainty Router takeaway:**
  - Across `134` GT-text pages, **`115/134` (`85.8%`) are within `±1.0` pt**; `SPARK` beats `EMBER` by `>= +2.0` pt on only **`6/134` (`4.5%`)** and `>= +5.0` pt on **`2/134` (`1.5%`, vertical JA p1/p4)**, while `EMBER` beats `SPARK` by `>= 2.0` pt on `3/134` (`2.2%`).
  - Best **single-pass Ember-only** routing signal is **`inv_dec:needs_human_review`** (`AUROC 0.7141` for `GT Δ>=+2`, **`0.7708`** for `GT Δ>=+5`, **`0.7931`** for `Proxy Δ>=+5`), followed by `inv_dec:transcription_complete` (`0.8052` on `Proxy Δ>=+5`) and `review_count` (`0.7159` on `GT Δ>=+5`).
  - Note: `cross_model_disagreement` (`0.9297` / `0.9583`) is an oracle two-model signal (requires both outputs), not a single-pass Ember router feature. Global switching to `spark-1.3` is **strongly rejected** (`2.53×` cost, `2.33×` latency, `-2.59` mean Δ, `1` timeout); targeted escalation on high-uncertainty pages remains the right E5 direction.

