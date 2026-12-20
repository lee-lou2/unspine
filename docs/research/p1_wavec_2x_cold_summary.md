# Wave C 2×-Cold Full-Dev Evaluation Summary (`017d24d` vs `BASE-v2.1` `da0e54c`)

- **Candidate Binary:** `m2/candidate` `017d24d` (`--vlm-first --book-editor same --digital-fusion --cascade aged-scan-300`, Row B adds `--titlepage-landmark`)
- **Baseline Binary:** `BASE-v2.1` `da0e54c` (default pipeline: `ember-1.1` + `d1.3-ultra`, zero Wave B/C flags; Run 1 reused from `base_v2_1_ember`, Run 2 fresh cold run `base_v2_1_r2`)
- **Corpus & Ruler:** ALL `29` `corpus/v2/dev` books (`dev-A` 19b / 194p + `dev-B` 10b / 106p = `300p`), locked `eval-ruler-v2.1` (`54c74e95...`), `dev_split_sha256` `4d75fc4c...`
- **Runtime Settings:** `UNSPINE_VISION_CONCURRENCY=2`, `--timeout-s 360`, W3C EPUBCheck ON, `muse-ember-1.1` (`reasoning_effort=low`)
- **New Live Spend (this worker):** `C1=$0.5558` + `C1-TP=$0.0208` (25/29 exact cache hits, 4 partial misses) + `C2=$0.5510` + `B-R2=$0.6124` + `travel_scan=$0.0076` = **`$1.7477`** (cap `$1.90`; reused `B-R1=$0.6207`)
- **Reporting Hygiene (`advice-32` #1 & #2):** Row A (`WAVEC-CAND`, **without** `#2 --titlepage-landmark`) is the primary accuracy comparison so convention-only titlepage separation is never conflated with core accuracy. Row B (`WAVEC-CAND + #2`) isolates the opt-in EPUB 3.3 `titlepage` landmark delta (`25/29` exact `$0.00` cache hits + `4/29` partial cache misses totaling `$0.0208`; see Section 2.2).
- **Binary SHA Note:** Per-run Markdown reports written by `run_v2_dev_eval.py` stamp the evaluator repo's `main` HEAD (`b82d7f2` / `b759ff6`), while the actual binaries executed were **`017d24d`** (`m2/candidate` release `unspine`) for `C1`, `C1-TP`, `C2`, and `travel_scan`, and **`da0e54c`** (detached temp worktree, removed after completion) for `B-R2` (matching `B-R1`).
- **Peak RSS Note:** `C1` RSS poller attached after book 1 (`v2d_en_acad_2col`, `28/29` books measured; that book peaked at `118.1 MiB` in `B-R1`, far below `C1`'s `277.4 MiB` peak on `v2d_real_ko_althusius_scan`). `C2` and `B-R2` polled `29/29` books.

## 1. Two-Row Headline Table (`BASE-v2.1` 2-Run vs `WAVEC-CAND` 2-Run Row A vs Row B `+#2`)

| Slice | System | OK/Tot (TO) | **Mean ± SD** (R1 / R2) | TOC F1 (`H1`/`Full`) | Pos% / Neg% / Stitch% | HF Leak% | Text NES | Media% | `rev/100p` (Dig/Scn) | EC | $/book ($/p) | p50 s | Peak RSS |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| All dev (29b, 300p) | BASE-v2.1 (2×) | 29+29/58 (0) | **87.32 ± 0.45** (87.00/87.63) | 0.673 (0.585/0.752) | 72.3%/97.0%/82.2% | 1.4% | 0.918 | 99.1% | 133.0 (165.8/89.5) | 29+29/58 | $0.0213 ($0.00206) | 58.7s | 204.3/196.8 MiB |
| All dev (29b, 300p) | **WAVEC Row A (no #2, 2×)** | 29+29/58 (0) | **91.27 ± 0.18** (91.40/91.15) | 0.796 (0.759/0.845) | 74.2%/100.0%/85.0% | 0.6% | 0.947 | 100.0% | 0.0 (0.0/0.0) | 29+29/58 | $0.0191 ($0.00184) | 59.1s | 277.4/231.1 MiB |
| All dev (29b, 300p) | WAVEC Row B (+#2 TP, R1) | 29/29 (0) | 92.55 (R1-TP) | 0.862 (0.849/0.884) | 74.7%/100.0%/85.3% | 0.6% | 0.943 | 100.0% | 0.0 (0.0/0.0) | 29/29 | $0.0007 ($0.00007)* | 5.3s | — |
| `dev-A` (19b, 194p — tuning) | BASE-v2.1 (2×) | 19+19/38 (0) | **88.60 ± 0.11** (88.53/88.68) | 0.685 (0.569/0.777) | 77.8%/97.6%/86.2% | 2.1% | 0.931 | 98.6% | 145.6 (178.6/95.5) | 19+19/38 | $0.0208 ($0.00204) | 56.2s | — |
| `dev-A` (19b, 194p — tuning) | **WAVEC Row A (no #2, 2×)** | 19+19/38 (0) | **92.20 ± 0.63** (92.65/91.75) | 0.824 (0.783/0.863) | 75.8%/100.0%/85.9% | 0.9% | 0.948 | 100.0% | 0.0 (0.0/0.0) | 19+19/38 | $0.0180 ($0.00176) | 52.2s | — |
| `dev-A` (19b, 194p — tuning) | WAVEC Row B (+#2 TP, R1) | 19/19 (0) | 94.22 (R1-TP) | 0.911 (0.900/0.917) | 78.0%/100.0%/87.2% | 0.9% | 0.948 | 100.0% | 0.0 (0.0/0.0) | 19/19 | $0.0000 (hit) | 3.6s | — |
| `dev-B` (10b, 106p — holdout) | BASE-v2.1 (2×) | 10+10/20 (0) | **84.87 ± 1.08** (84.11/85.64) | 0.651 (0.615/0.705) | 61.9%/95.8%/74.6% | 0.0% | 0.894 | 100.0% | 109.9 (138.0/80.8) | 10+10/20 | $0.0221 ($0.00208) | 65.7s | — |
| `dev-B` (10b, 106p — holdout) | **WAVEC Row A (no #2, 2×)** | 10+10/20 (0) | **89.51 ± 0.68** (89.02/89.99) | 0.744 (0.713/0.811) | 71.2%/100.0%/83.1% | 0.0% | 0.945 | 100.0% | 0.0 (0.0/0.0) | 10+10/20 | $0.0212 ($0.00200) | 72.9s | — |
| `dev-B` (10b, 106p — holdout) | WAVEC Row B (+#2 TP, R1) | 10/10 (0) | 89.39 (R1-TP) | 0.769 (0.751/0.823) | 68.4%/100.0%/81.5% | 0.0% | 0.934 | 100.0% | 0.0 (0.0/0.0) | 10/10 | $0.0000 (hit) | 11.1s | — |
| `synthetic_exact` (16b, 140p) | BASE-v2.1 (2×) | 16+16/32 (0) | **90.98 ± 0.76** (90.44/91.52) | 0.753 (0.639/0.867) | 79.4%/97.9%/86.7% | 0.9% | 0.964 | 100.0% | 170.4 (205.4/101.1) | 16+16/32 | $0.0148 ($0.00170) | 48.7s | — |
| `synthetic_exact` (16b, 140p) | **WAVEC Row A (no #2, 2×)** | 16+16/32 (0) | **94.55 ± 0.80** (95.12/93.99) | 0.902 (0.866/0.938) | 78.3%/100.0%/86.8% | 0.0% | 0.979 | 100.0% | 0.0 (0.0/0.0) | 16+16/32 | $0.0142 ($0.00163) | 47.7s | — |
| `synthetic_exact` (16b, 140p) | WAVEC Row B (+#2 TP, R1) | 16/16 (0) | 96.27 (R1-TP) | 0.984 (0.981/0.987) | 80.0%/100.0%/87.8% | 0.0% | 0.972 | 100.0% | 0.0 (0.0/0.0) | 16/16 | $0.0000 (hit) | 3.0s | — |
| `real_public` (13b, 160p) | BASE-v2.1 (2×) | 13+13/26 (0) | **82.81 ± 0.06** (82.77/82.86) | 0.576 (0.518/0.611) | 62.5%/95.8%/76.7% | 1.9% | 0.862 | 97.9% | 100.3 (118.6/82.9) | 13+13/26 | $0.0292 ($0.00237) | 78.8s | — |
| `real_public` (13b, 160p) | **WAVEC Row A (no #2, 2×)** | 13+13/26 (0) | **87.23 ± 0.58** (86.82/87.64) | 0.667 (0.628/0.730) | 68.6%/100.0%/82.7% | 1.3% | 0.907 | 100.0% | 0.0 (0.0/0.0) | 13+13/26 | $0.0251 ($0.00204) | 77.9s | — |
| `real_public` (13b, 160p) | WAVEC Row B (+#2 TP, R1) | 13/13 (0) | 87.98 (R1-TP) | 0.711 (0.686/0.758) | 67.5%/100.0%/82.1% | 1.3% | 0.907 | 100.0% | 0.0 (0.0/0.0) | 13/13 | $0.0000 (hit) | 6.7s | — |
| 5 Authentic Real Scans (5b, 56p) | BASE-v2.1 (2×) | 5+5/10 (0) | **84.59 ± 1.20** (85.44/83.74) | 0.745 (0.767/0.657) | 45.0%/95.0%/73.5% | 0.0% | 0.870 | 95.8% | 69.6 (—/69.6) | 5+5/10 | $0.0227 ($0.00203) | 75.1s | — |
| 5 Authentic Real Scans (5b, 56p) | **WAVEC Row A (no #2, 2×)** | 5+5/10 (0) | **85.88 ± 0.88** (85.26/86.50) | 0.702 (0.709/0.687) | 45.8%/100.0%/78.9% | 0.8% | 0.888 | 100.0% | 0.0 (—/0.0) | 5+5/10 | $0.0231 ($0.00206) | 79.2s | — |
| 5 Authentic Real Scans (5b, 56p) | WAVEC Row B (+#2 TP, R1) | 5/5 (0) | 85.32 (R1-TP) | 0.697 (0.707/0.670) | 41.7%/100.0%/77.2% | 1.7% | 0.890 | 100.0% | 0.0 (—/0.0) | 5/5 | $0.0000 (hit) | 6.7s | — |
| `ko` (14b, 151p) | BASE-v2.1 (2×) | 14+14/28 (0) | **86.85 ± 1.15** (86.03/87.66) | 0.682 (0.608/0.757) | 67.3%/98.8%/79.8% | 2.2% | 0.915 | 98.5% | 147.0 (192.2/100.0) | 14+14/28 | $0.0244 ($0.00226) | 61.5s | — |
| `ko` (14b, 151p) | **WAVEC Row A (no #2, 2×)** | 14+14/28 (0) | **90.47 ± 0.22** (90.62/90.31) | 0.743 (0.696/0.816) | 75.0%/100.0%/84.9% | 1.2% | 0.962 | 100.0% | 0.0 (0.0/0.0) | 14+14/28 | $0.0207 ($0.00191) | 69.9s | — |
| `ko` (14b, 151p) | WAVEC Row B (+#2 TP, R1) | 14/14 (0) | 91.94 (R1-TP) | 0.822 (0.804/0.865) | 74.0%/100.0%/84.3% | 1.2% | 0.961 | 100.0% | 0.0 (0.0/0.0) | 14/14 | $0.0000 (hit) | 5.2s | — |
| `non-ko` (15b, 149p) | BASE-v2.1 (2×) | 15+15/30 (0) | **87.76 ± 0.21** (87.91/87.61) | 0.665 (0.562/0.747) | 77.3%/95.3%/84.5% | 0.6% | 0.922 | 99.6% | 118.8 (144.1/75.5) | 15+15/30 | $0.0183 ($0.00185) | 52.7s | — |
| `non-ko` (15b, 149p) | **WAVEC Row A (no #2, 2×)** | 15+15/30 (0) | **92.02 ± 0.14** (92.12/91.92) | 0.846 (0.818/0.872) | 73.5%/100.0%/85.0% | 0.0% | 0.933 | 100.0% | 0.0 (0.0/0.0) | 15+15/30 | $0.0176 ($0.00177) | 53.3s | — |
| `non-ko` (15b, 149p) | WAVEC Row B (+#2 TP, R1) | 15/15 (0) | 93.13 (R1-TP) | 0.899 (0.890/0.902) | 75.4%/100.0%/86.1% | 0.0% | 0.927 | 100.0% | 0.0 (0.0/0.0) | 15/15 | $0.0000 (hit) | 5.3s | — |
| Digital (16b, 171p) | BASE-v2.1 (2×) | 16+16/32 (0) | **87.89 ± 0.71** (87.38/88.39) | 0.626 (0.492/0.752) | 80.8%/96.1%/87.0% | 1.4% | 0.929 | 99.6% | 165.8 (165.8/—) | 16+16/32 | $0.0213 ($0.00199) | 50.8s | — |
| Digital (16b, 171p) | **WAVEC Row A (no #2, 2×)** | 16+16/32 (0) | **93.36 ± 0.48** (93.70/93.03) | 0.840 (0.787/0.892) | 80.7%/100.0%/88.2% | 0.0% | 0.954 | 100.0% | 0.0 (0.0/—) | 16+16/32 | $0.0193 ($0.00180) | 53.5s | — |
| Digital (16b, 171p) | WAVEC Row B (+#2 TP, R1) | 16/16 (0) | 95.40 (R1-TP) | 0.945 (0.930/0.959) | 79.9%/100.0%/87.7% | 0.0% | 0.955 | 100.0% | 0.0 (0.0/—) | 16/16 | $0.0000 (hit) | 3.0s | — |
| Scan (13b, 129p) | BASE-v2.1 (2×) | 13+13/26 (0) | **86.62 ± 0.12** (86.53/86.70) | 0.731 (0.699/0.752) | 60.6%/98.1%/76.4% | 1.3% | 0.906 | 98.4% | 89.5 (—/89.5) | 13+13/26 | $0.0213 ($0.00214) | 66.3s | — |
| Scan (13b, 129p) | **WAVEC Row A (no #2, 2×)** | 13+13/26 (0) | **88.70 ± 0.19** (88.56/88.83) | 0.743 (0.724/0.787) | 65.4%/100.0%/81.0% | 1.3% | 0.938 | 100.0% | 0.0 (—/0.0) | 13+13/26 | $0.0189 ($0.00190) | 74.7s | — |
| Scan (13b, 129p) | WAVEC Row B (+#2 TP, R1) | 13/13 (0) | 89.05 (R1-TP) | 0.760 (0.749/0.792) | 67.7%/100.0%/82.2% | 1.3% | 0.929 | 100.0% | 0.0 (—/0.0) | 13/13 | $0.0000 (hit) | 11.1s | — |

### 1.1 Wave C Runtime Telemetry & Stability (`all_dev`, 29b / 300p)

| Metric | `BASE-v2.1` R1 | `BASE-v2.1` R2 | `WAVEC Row A` R1 | `WAVEC Row A` R2 | `WAVEC Row B (+#2)` R1 |
|---|---:|---:|---:|---:|---:|
| Within-book Run SD (`Book/100`) | — | 2.78 | — | 2.82 | — |
| Total wall/elapsed time | 1939.8s | 1981.4s | 1845.9s | 1840.9s | 286.0s |
| Latency `ms/page` | 6466 | 6605 | 6153 | 6136 | 953 |
| Total cost (`$/p`) | $0.6207 ($0.00207) | $0.6124 ($0.00204) | $0.5558 ($0.00185) | $0.5510 ($0.00184) | $0.0208 ($0.00007) |
| Total HITL reviews (`rev/100p`) | 398 (132.7) | 400 (133.3) | 0 (0.0) | 0 (0.0) | 0 (0.0) |
| `degraded_pages` | 13 | 9 | 0 | 0 | 0 |
| `text_layer_fallback_pages` | 0 | 0 | 0 | 0 | 0 |
| `cascade_dpi300_retries` | 0 | 0 | 58 | 58 | 58 |
| `cascade_spark_escalations` | 0 | 0 | 0 | 0 | 0 |
| `cascade_wonder_escalations` | 0 | 0 | 0 | 0 | 0 |
| `cascade_accepted` | 0 | 0 | 58 | 58 | 58 |
| `fusion_pages_applied` | 0 | 0 | 69 | 69 | 69 |
| `fusion_char_edits` | 0 | 0 | 13 | 10 | 10 |
| `fusion_pages_rejected_untrusted` | 0 | 0 | 224 | 224 | 224 |

## 2. Paired Bootstrap 95% CIs (10,000 Resamples, Incorporating Run-to-Run Variance)

### 2.1 Book-Averaged 2×2 Paired Bootstrap & Hierarchical Cluster Bootstrap (`WAVEC Row A − BASE-v2.1`)

| Slice | n | Mean Δ `Book/100` | Book-Avg 95% CI | **Hierarchical (Book+Run) 95% CI** | W-T-L | Verdict (Hier) | Δ TOC F1 (Hier CI) | Δ H1 F1 (Hier CI) | Δ Stitch (Hier CI) | Δ NES (Hier CI) | Run SD (Cand/Base) |
|---|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|
| All dev (29b, 300p) | 29 | **+3.95** | [+2.16, +5.73] | **[+2.02, +5.91]** | 22-1-6 | **SIG_HIGHER** | +0.123 ([+0.044, +0.205]) | +0.174 ([+0.062, +0.292]) | +2.7pp ([-3.4, +9.0]) | +0.028 ([+0.009, +0.052]) | 2.82 / 2.78 |
| `dev-A` (19b, 194p — tuning) | 19 | **+3.59** | [+1.34, +5.93] | **[+1.23, +6.09]** | 15-0-4 | **SIG_HIGHER** | +0.138 ([+0.040, +0.244]) | +0.214 ([+0.074, +0.366]) | -0.3pp ([-8.0, +6.8]) | +0.016 ([+0.000, +0.036]) | 3.34 / 2.24 |
| `dev-B` (10b, 106p — holdout) | 10 | **+4.63** | [+1.68, +7.34] | **[+1.57, +7.64]** | 7-1-2 | **SIG_HIGHER** | +0.093 ([-0.020, +0.224]) | +0.098 ([-0.053, +0.274]) | +8.5pp ([-0.9, +19.2]) | +0.051 ([+0.009, +0.105]) | 1.37 / 3.58 |
| `real_public` (13b, 160p) | 13 | **+4.42** | [+2.07, +6.63] | **[+1.92, +6.82]** | 11-0-2 | **SIG_HIGHER** | +0.091 ([-0.032, +0.219]) | +0.109 ([-0.051, +0.281]) | +6.0pp ([+0.8, +11.8]) | +0.045 ([+0.007, +0.091]) | 1.15 / 3.00 |
| `synthetic_exact` (16b, 140p) | 16 | **+3.58** | [+0.95, +6.31] | **[+0.82, +6.46]** | 11-1-4 | **SIG_HIGHER** | +0.149 ([+0.056, +0.257]) | +0.227 ([+0.088, +0.387]) | +0.1pp ([-10.0, +10.2]) | +0.015 ([+0.001, +0.030]) | 3.65 / 2.58 |
| `ko` (14b, 151p) | 14 | **+3.62** | [+1.73, +5.39] | **[+1.42, +5.89]** | 12-0-2 | **SIG_HIGHER** | +0.061 ([-0.014, +0.135]) | +0.087 ([-0.021, +0.205]) | +5.1pp ([-1.4, +13.3]) | +0.047 ([+0.013, +0.089]) | 2.89 / 3.68 |
| 5 Authentic Real Scans (5b, 56p) | 5 | **+1.29** | [-1.85, +3.97] | **[-2.00, +4.50]** | 3-0-2 | **TIED** | -0.043 ([-0.146, +0.070]) | -0.058 ([-0.196, +0.095]) | +5.3pp ([-3.9, +15.3]) | +0.018 ([-0.001, +0.041]) | 1.34 / 3.46 |

### 2.2 Per-Run Paired Deltas & `#2 --titlepage-landmark` Convention-Only Isolation (`Book/100`)

| Slice | `C1 − B1` | `C2 − B2` | `C1 − B2` | `C2 − B1` | `C1+TP − B1` (Row B) | **`C1+TP − C1` (#2 only)** | Δ TOC (`C1+TP − C1`) |
|---|---:|---:|---:|---:|---:|---:|---:|
| All dev (29b, 300p) | +4.39 [+2.12,+6.67] (SIG) | +3.51 [+1.62,+5.44] (SIG) | +3.76 [+1.60,+5.87] (SIG) | +4.14 [+2.26,+6.09] (SIG) | +5.55 [+3.11,+7.91] (SIG) | **+1.16 [+0.59,+1.92] (SIG)** | +0.059 [+0.033,+0.096] (SIG) |
| `dev-A` (19b, 194p — tuning) | +4.12 [+1.40,+6.98] (SIG) | +3.07 [+0.58,+5.58] (SIG) | +3.96 [+1.07,+6.89] (SIG) | +3.23 [+1.09,+5.52] (SIG) | +5.70 [+2.75,+8.74] (SIG) | **+1.57 [+0.83,+2.58] (SIG)** | +0.077 [+0.040,+0.127] (SIG) |
| `dev-B` (10b, 106p — holdout) | +4.91 [+1.03,+8.71] (SIG) | +4.35 [+1.51,+7.07] (SIG) | +3.38 [+0.57,+6.08] (SIG) | +5.88 [+2.38,+9.18] (SIG) | +5.28 [+1.30,+9.11] (SIG) | **+0.36 [-0.28,+0.94] (TIE)** | +0.026 [+0.008,+0.047] (SIG) |
| `real_public` (13b, 160p) | +4.05 [+1.42,+6.66] (SIG) | +4.79 [+2.05,+7.29] (SIG) | +3.96 [+1.19,+6.52] (SIG) | +4.87 [+2.46,+7.24] (SIG) | +5.21 [+2.32,+7.99] (SIG) | **+1.16 [+0.11,+2.73] (SIG)** | +0.058 [+0.005,+0.136] (SIG) |
| `synthetic_exact` (16b, 140p) | +4.68 [+1.19,+8.18] (SIG) | +2.47 [-0.04,+5.17] (TIE) | +3.60 [+0.51,+6.79] (SIG) | +3.55 [+0.80,+6.52] (SIG) | +5.83 [+2.16,+9.46] (SIG) | **+1.16 [+0.62,+1.56] (SIG)** | +0.060 [+0.045,+0.074] (SIG) |
| `ko` (14b, 151p) | +4.59 [+1.92,+7.30] (SIG) | +2.65 [+0.35,+4.89] (SIG) | +2.96 [+0.59,+5.28] (SIG) | +4.28 [+1.72,+6.89] (SIG) | +5.90 [+3.13,+8.65] (SIG) | **+1.31 [+0.43,+2.65] (SIG)** | +0.063 [+0.020,+0.128] (SIG) |
| 5 Authentic Real Scans (5b, 56p) | -0.18 [-2.70,+1.98] (TIE) | +2.76 [-2.12,+7.65] (TIE) | +1.52 [-2.57,+5.61] (TIE) | +1.06 [-1.36,+3.25] (TIE) | -0.12 [-2.71,+2.16] (TIE) | **+0.06 [-0.01,+0.18] (TIE)** | +0.003 [+0.000,+0.008] (TIE) |

> **Exact-Cache-Hit `#2 --titlepage-landmark` Isolation (`*$0.0208` row B disclosure):** `25/29` books hit `ai_cache` at **`$0.0000`**, yielding pure `#2` gain **`+1.014` pts / `+0.0485` TOC F1** across those `25` books (`+0.874` pts / `+0.0418` TOC F1 amortized across all `29`). The remaining `4/29` books had partial cache misses (`$0.02084` total): `v2d_real_ko_phwr_workforce` (`$0.00738`, `+8.93` pts / `+0.447` TOC), `v2d_ja_tategaki_scan` (`$0.00280`, `-1.85` pts / `-0.079` NES), `v2d_real_ko_althusius_scan` (`$0.00743`, `-0.01` pts), and `v2d_real_zhs_pubchoice` (`$0.00323`, `+1.14` pts / `+0.058` TOC). Thus, raw `C1+TP − C1` (`+1.16` pts) comprises **`+0.87` pts pure `#2` convention gain** plus `+0.29` pts from those 4 partial cache misses.

## 3. `dev-B` Holdout Generalization Check (`advice-32` #2 — 10 Untouched Books)

| `book_id` | Lang / Type | Pages | BASE (`R1/R2` Mean) | WAVEC Row A (`R1/R2` Mean) | Δ `Book/100` | Δ TOC (`H1`) | Δ Stitch (`Pos/Neg`) | Δ NES | `rev` (Base→Cand mean) | R1-TP (`+#2`) |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `v2d_ja_tategaki_scan` | ja/scn | 10 | 80.63 (81.7/79.6) | 79.95 (77.6/82.3) | **-0.68** | -0.086 (-0.089) | +0.0pp (+0.0/+0.0) | +0.057 | 6.5→0.0 | 75.77 (-1.85) |
| `v2d_ko_tables_report` | ko/dig | 8 | 91.04 (84.4/97.7) | 98.41 (98.4/98.4) | **+7.37** | +0.038 (+0.000) | +32.5pp (+50.0/+0.0) | +0.005 | 23.0→0.0 | 98.43 (+0.00) |
| `v2d_ko_twoup_scan` | ko/scn | 6 | 98.18 (98.2/98.2) | 94.24 (94.2/94.3) | **-3.95** | +0.000 (+0.000) | -16.2pp (-25.0/+0.0) | -0.005 | 7.0→0.0 | 95.99 (+1.78) |
| `v2d_real_en_genzh_scan` | en/scn* | 10 | 74.15 (73.5/74.8) | 76.84 (76.7/77.0) | **+2.68** | -0.159 (-0.263) | +25.0pp (—/+25.0) | +0.023 | 3.5→0.0 | 77.01 (+0.30) |
| `v2d_real_en_sae_annot` | en/dig | 12 | 88.96 (88.0/89.9) | 98.32 (98.3/98.3) | **+9.36** | +0.418 (+0.541) | +0.0pp (+0.0/+0.0) | +0.050 | 9.5→0.0 | 99.00 (+0.69) |
| `v2d_real_ko_althusius_scan` | ko/scn* | 12 | 83.56 (86.4/80.7) | 88.57 (86.6/90.5) | **+5.01** | +0.125 (+0.167) | +8.1pp (+12.5/+0.0) | +0.007 | 11.5→0.0 | 86.60 (-0.01) |
| `v2d_real_ko_local_creators` | ko/dig | 14 | 78.45 (78.3/78.6) | 87.17 (86.9/87.4) | **+8.72** | +0.111 (+0.000) | +15.1pp (+14.3/+16.7) | +0.174 | 12.5→0.0 | 86.93 (+0.00) |
| `v2d_real_ko_phwr_walk_scan` | ko/scn | 14 | 67.72 (64.6/70.8) | 76.20 (76.2/76.2) | **+8.48** | +0.000 (+0.000) | +20.7pp (+31.8/+0.0) | +0.217 | 13.5→0.0 | 76.17 (+0.00) |
| `v2d_real_zhs_pubchoice` | zh_hans/dig | 12 | 87.64 (87.6/87.7) | 96.99 (96.8/97.1) | **+9.35** | +0.486 (+0.623) | +0.0pp (+0.0/+0.0) | -0.019 | 6.5→0.0 | 97.97 (+1.14) |
| `v2d_zht_book_digital` | zh_hant/dig | 8 | 98.40 (98.4/98.4) | 98.40 (98.4/98.4) | **+0.00** | +0.000 (+0.000) | +0.0pp (+0.0/+0.0) | +0.000 | 23.0→0.0 | 99.99 (+1.59) |

*Asterisk (`*`) denotes an authentic 0-char real-world scan.*

**Holdout Verdict:** `dev-A` root-cause gains reproduce strongly — and even more cleanly — on untouched `dev-B` (10 books, 106p): **`+4.63` pts (`84.87 → 89.51`, Hierarchical 95% CI `[+1.57, +7.64]` `SIG_HIGHER`, `W-T-L 7-1-2`, run SD `1.37` vs `BASE 3.58`)**, exceeding `dev-A` (`+3.59` pts). Major `dev-B` wins:
- `v2d_real_en_sae_annot`: **`+9.36`** (`TOC +0.418`, `H1 +0.541`, `NES +0.050`)
- `v2d_real_zhs_pubchoice`: **`+9.35`** (`TOC +0.486`, `H1 +0.623`)
- `v2d_real_ko_local_creators`: **`+8.72`** (`TOC +0.111`, `Stitch +15.1pp`, `NES +0.174`)
- `v2d_real_ko_phwr_walk_scan`: **`+8.48`** (`Stitch +20.7pp`, `NES +0.217`; `TOC` remains `0.000` — still an open gap)
- `v2d_ko_tables_report`: **`+7.37`** (`Stitch +32.5pp`, `Pos +50.0pp`)
- `v2d_real_ko_althusius_scan`: **`+5.01`** (`TOC +0.125 → 1.000`, `Stitch +8.1pp`)
- Remaining `dev-B` regressions/gaps: `v2d_ko_twoup_scan` (`-3.95`, `Pos -25.0pp`), `v2d_ja_tategaki_scan` (`-0.68`, `TOC -0.086`), and `v2d_real_en_genzh_scan` (`+2.68` overall via `Neg +25.0pp`/`NES +0.023`, despite `TOC -0.159`). Also note `5 Authentic Real Scans` (across A+B) is **`+1.29` `[-2.00, +4.50]` `TIED`** (only `5` books; `althusius +5.01`, `pm_whitepaper +3.57`, `genzh +2.68`, `butterfly_ws -0.79`, `hanzi1956 -4.01`).

## 4. Zero-Review Silent-Defect Rate & 4-Badge Precision/Recall (`all_dev`, `n=143` Ref Pages / `300` Total Pages)

### 4.1 Silent-Defect Rate Across Reference Pages (`dev-A` + `dev-B`)

| Run | Defect Criterion | Defective / `143` | HITL-Flagged (Recall) | **HITL-Silent Rate** | Badge-Flagged (Recall) | HITL∪Badge (Recall) | **Fully Silent** | Non-Aged Badge∪HITL Silent |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| `BASE-v2.1` R1 | `eval_NES < 0.95` | 47/143 | 35/47 (74.5%) | **12/47 (25.5%)** | N/A (no badges) | N/A (no badges) | N/A (no badges) | N/A (no badges) |
| `BASE-v2.1` R1 | `true_recall < 0.95` | 10/143 | 9/10 (90.0%) | **1/10 (10.0%)** | N/A (no badges) | N/A (no badges) | N/A (no badges) | N/A (no badges) |
| `BASE-v2.1` R2 | `eval_NES < 0.95` | 42/143 | 28/42 (66.7%) | **14/42 (33.3%)** | N/A (no badges) | N/A (no badges) | N/A (no badges) | N/A (no badges) |
| `BASE-v2.1` R2 | `true_recall < 0.95` | 7/143 | 6/7 (85.7%) | **1/7 (14.3%)** | N/A (no badges) | N/A (no badges) | N/A (no badges) | N/A (no badges) |
| `WAVEC Row A` R1 | `eval_NES < 0.95` | 38/143 | 0/38 (0.0%) | **38/38 (100.0%)** | 18/38 (47.4%) | 18/38 (47.4%) | **20/38 (52.6%)** | 32/38 (84.2%) |
| `WAVEC Row A` R1 | `true_recall < 0.95` | 5/143 | 0/5 (0.0%) | **5/5 (100.0%)** | 5/5 (100.0%) | 5/5 (100.0%) | **0/5 (0.0%)** | 0/5 (0.0%) |
| `WAVEC Row A` R2 | `eval_NES < 0.95` | 38/143 | 0/38 (0.0%) | **38/38 (100.0%)** | 18/38 (47.4%) | 18/38 (47.4%) | **20/38 (52.6%)** | 33/38 (86.8%) |
| `WAVEC Row A` R2 | `true_recall < 0.95` | 3/143 | 0/3 (0.0%) | **3/3 (100.0%)** | 3/3 (100.0%) | 3/3 (100.0%) | **0/3 (0.0%)** | 0/3 (0.0%) |

### 4.2 Per-Badge Precision, Recall & False-Positive Rate (`WAVEC Row A` R1 & R2)

| Badge | Run | Triggered Pages / `300` (A/B, Dig/Scn, RealScn) | vs `eval_NES<0.95` TP/FP/FN/TN (Rec / Prec / FPR) | vs `true_recall<0.95` TP/FP/FN/TN (Rec / Prec / FPR) |
|---|---|---:|---:|---:|
| `aged_scan_low_contrast` | R1 | 58/300 (33/25, 0/58, 55) | 16/8/22/97 (42.1% / 66.7% / 7.6%) | 4/20/1/118 (80.0% / 16.7% / 14.5%) |
| `aged_scan_low_contrast` | R2 | 58/300 (33/25, 0/58, 55) | 16/8/22/97 (42.1% / 66.7% / 7.6%) | 3/21/0/119 (100.0% / 12.5% / 15.0%) |
| `tc_sc_mixed_warning` | R1 | 20/300 (20/0, 9/11, 11) | 6/3/32/102 (15.8% / 66.7% / 2.9%) | 5/4/0/134 (100.0% / 55.6% / 2.9%) |
| `tc_sc_mixed_warning` | R2 | 20/300 (20/0, 9/11, 11) | 5/4/33/101 (13.2% / 55.6% / 3.8%) | 3/6/0/134 (100.0% / 33.3% / 4.3%) |
| `repetition_loop_fallback` | R1 | 0/300 (0/0, 0/0, 0) | 0/0/38/105 (0.0% / N/A / 0.0%) | 0/0/5/138 (0.0% / N/A / 0.0%) |
| `repetition_loop_fallback` | R2 | 0/300 (0/0, 0/0, 0) | 0/0/38/105 (0.0% / N/A / 0.0%) | 0/0/3/140 (0.0% / N/A / 0.0%) |
| `low_text_coverage` | R1 | 0/300 (0/0, 0/0, 0) | 0/0/38/105 (0.0% / N/A / 0.0%) | 0/0/5/138 (0.0% / N/A / 0.0%) |
| `low_text_coverage` | R2 | 0/300 (0/0, 0/0, 0) | 0/0/38/105 (0.0% / N/A / 0.0%) | 0/0/3/140 (0.0% / N/A / 0.0%) |
| `any_badge` | R1 | 67/300 (42/25, 9/58, 55) | 18/11/20/94 (47.4% / 62.1% / 10.5%) | 5/24/0/114 (100.0% / 17.2% / 17.4%) |
| `any_badge` | R2 | 67/300 (42/25, 9/58, 55) | 18/11/20/94 (47.4% / 62.1% / 10.5%) | 3/26/0/114 (100.0% / 10.3% / 18.6%) |
| `any_non_aged_badge` | R1 | 20/300 (20/0, 9/11, 11) | 6/3/32/102 (15.8% / 66.7% / 2.9%) | 5/4/0/134 (100.0% / 55.6% / 2.9%) |
| `any_non_aged_badge` | R2 | 20/300 (20/0, 9/11, 11) | 5/4/33/101 (13.2% / 55.6% / 3.8%) | 3/6/0/134 (100.0% / 33.3% / 4.3%) |

- **Badge Key Takeaway:** All 4 badges are **100% deterministic / identical page-for-page across R1 and R2**. `aged_scan_low_contrast` flags `55/56` authentic real-scan pages (`100%` of docs; only `hanzi1956` p2 skipped) plus `3` pastel-diagram pages on `phwr_walk_scan` (`0` FP on digital or synthetic scans). `tc_sc_mixed_warning` captures **`100%` (`5/5` R1, `3/3` R2)** of genuine `true_recall < 0.95` defective pages at only **`2.9%–4.3%` FPR** (`20/300` pages total), driving **`0/5` (R1) and `0/3` (R2) fully silent `true_recall < 0.95` defects** — whereas VLM-first HITL emits `0` reviews (`100%` HITL-silent) and `eval_NES < 0.95` (largely punctuation/whitespace/parser mismatches) remains `20/38 (52.6%)` silent. `repetition_loop_fallback` and `low_text_coverage` fired `0/300` pages because `0` fallback/degraded pages occurred in either run.

### 4.3 All `true_recall < 0.95` Reference Pages (`WAVEC Row A` R1 & R2)

**R1 (`5` pages):**
| `book_id` | Split | Page | `eval_NES` | `true_recall` | HITL Flagged | Badges |
|---|---|---:|---:|---:|---|---|
| `v2d_real_zht_steel_asean` | dev-A | p5 | 0.8215 | 0.8371 | **NO** | tc_sc_mixed_warning |
| `v2d_real_zhs_hanzi1956_scan` | dev-A | p4 | 0.8947 | 0.8947 | **NO** | aged_scan_low_contrast, tc_sc_mixed_warning |
| `v2d_real_zhs_hanzi1956_scan` | dev-A | p8 | 0.8947 | 0.8947 | **NO** | aged_scan_low_contrast, tc_sc_mixed_warning |
| `v2d_real_zhs_hanzi1956_scan` | dev-A | p13 | 0.9000 | 0.9101 | **NO** | aged_scan_low_contrast, tc_sc_mixed_warning |
| `v2d_real_zhs_hanzi1956_scan` | dev-A | p3 | 0.9319 | 0.9319 | **NO** | aged_scan_low_contrast, tc_sc_mixed_warning |

**R2 (`3` pages):**
| `book_id` | Split | Page | `eval_NES` | `true_recall` | HITL Flagged | Badges |
|---|---|---:|---:|---:|---|---|
| `v2d_real_zhs_hanzi1956_scan` | dev-A | p8 | 0.8684 | 0.8684 | **NO** | aged_scan_low_contrast, tc_sc_mixed_warning |
| `v2d_real_zhs_hanzi1956_scan` | dev-A | p4 | 0.9211 | 0.9211 | **NO** | aged_scan_low_contrast, tc_sc_mixed_warning |
| `v2d_real_zhs_hanzi1956_scan` | dev-A | p13 | 0.8556 | 0.9213 | **NO** | aged_scan_low_contrast, tc_sc_mixed_warning |

## 5. `book_ko_phwr_travel_scan.pdf` Pages 1–3 Check (`advice-31`)

- **Command flags:** `--vlm-first --book-editor same --digital-fusion --cascade aged-scan-300` (pages 1–3 subset; `017d24d`)
- **Spend / Latency / EPUBCheck:** `$0.00762` | `34.3s` | `passed` (`0` errors, `0` fatals)
- **HITL Reviews:** **`0`** (vs `14` on `d4affe8` in `p1_scan_review_audit.md`) — eliminated all `12/14` false-alarm/arbitrable cards, **at the cost of also silencing the remaining genuine defect below**
- **Case #01 (`*Corresponding author` footer drop):** **FIXED / KEPT** — preserved as `<aside id="fn-p0001_fn_1" class="footnote" epub:type="footnote" role="doc-footnote"><p><span>*</span> <strong>*Corresponding author: </strong>오홍상, Tel: +82-2-870-3240, E-mail: elvis5@snu.ac.kr</p></aside>` (previously swallowed into `running_footer`; minor cosmetic duplicate `*`).
- **Case #05 (`p1` orphan `*` footnote `noteref`):** **STILL UNLINKED** — `0` `<a epub:type="noteref">` linking `오홍상<sup>1,2*</sup>` to `#fn-p0001_fn_1`. **Additional defect discovered in XHTML dump:** the bottom-left line `<strong>Received </strong>August 11, 2025 <strong>Revised </strong>August 22, 2025 <strong>Accepted </strong>August 25, 2025` was **spliced mid-word** between `p0001_b012` (`...말라리`) and `p0001_b013` (`...아, 뱅기열...`; also note typo `뎅기열→뱅기열`).
- **Badges fired:** none (`aged_scan_low_contrast=[]`, `tc_sc_mixed_warning=[]`, `repetition_loop_fallback=[]`, `low_text_coverage=[]`) — so the mid-word splice and missing `noteref` on p1 are **silent** under `--vlm-first` (`0` reviews, `0` badges).

## Appendix A: All 29 Dev Books (`BASE-v2.1` 2-Run vs `WAVEC Row A` 2-Run vs `R1-TP`)

| `book_id` | Split | Lang/Type | P | BASE R1/R2 (Mean) | WAVEC R1/R2 (Mean) | Δ Mean | BASE TOC→WAVEC TOC | WAVEC+TP (Δ#2) | `rev` B→C | Cost B→C |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `v2d_en_acad_2col` | dev-A | en/dig | 7 | 87.4/88.0 (87.69) | 98.5/98.5 (98.49) | +10.80 | 0.392→0.924 | 100.00 (+1.51) | 18→0 | $0.0150→$0.0128 |
| `v2d_en_book_1col` | dev-A | en/dig | 12 | 82.0/82.0 (81.96) | 97.8/97.8 (97.82) | +15.86 | 0.250→0.923 | 99.64 (+1.82) | 22→0 | $0.0073→$0.0140 |
| `v2d_en_degraded_scan` | dev-A | en/scn | 6 | 93.5/93.5 (93.52) | 98.7/98.7 (98.72) | +5.20 | 0.676→0.936 | 100.00 (+1.28) | 10→0 | $0.0113→$0.0104 |
| `v2d_ja_tategaki_digital` | dev-A | ja/dig | 10 | 91.3/87.6 (89.45) | 86.8/91.4 (89.10) | -0.35 | 1.000→1.000 | 86.84 (+0.00) | 10→0 | $0.0181→$0.0161 |
| `v2d_ja_tategaki_scan` | dev-B | ja/scn | 10 | 81.7/79.6 (80.63) | 77.6/82.3 (79.95) | -0.68 | 0.903→0.817 | 75.77 (-1.85) | 6→0 | $0.0176→$0.0155 |
| `v2d_ko_essay_1col` | dev-A | ko/dig | 14 | 92.0/92.0 (92.00) | 98.2/96.7 (97.46) | +5.46 | 0.776→0.924 | 99.99 (+1.78) | 30→0 | $0.0194→$0.0197 |
| `v2d_ko_journal_mixed` | dev-A | ko/dig | 6 | 87.7/87.7 (87.70) | 98.7/84.8 (91.72) | +4.02 | 0.389→0.588 | 99.96 (+1.28) | 10→0 | $0.0138→$0.0129 |
| `v2d_ko_law_statute` | dev-A | ko/dig | 12 | 90.5/93.5 (92.01) | 97.7/97.3 (97.53) | +5.52 | 0.750→0.923 | 99.25 (+1.55) | 19→0 | $0.0181→$0.0175 |
| `v2d_ko_monograph_scan` | dev-A | ko/scn | 9 | 96.2/96.2 (96.20) | 96.0/98.1 (97.05) | +0.85 | 0.923→0.923 | 97.80 (+1.82) | 14→0 | $0.0151→$0.0131 |
| `v2d_ko_tables_report` | dev-B | ko/dig | 8 | 84.4/97.7 (91.04) | 98.4/98.4 (98.41) | +7.37 | 0.884→0.923 | 98.43 (+0.00) | 23→0 | $0.0144→$0.0137 |
| `v2d_ko_tech_2col` | dev-A | ko/dig | 7 | 93.3/94.6 (93.97) | 98.6/98.6 (98.56) | +4.59 | 0.727→0.936 | 99.83 (+1.28) | 12→0 | $0.0157→$0.0144 |
| `v2d_ko_twoup_scan` | dev-B | ko/scn | 6 | 98.2/98.2 (98.18) | 94.2/94.3 (94.24) | -3.95 | 0.924→0.924 | 95.99 (+1.78) | 7→0 | $0.0184→$0.0183 |
| `v2d_real_en_genzh_scan` | dev-B | en/scn* | 10 | 73.5/74.8 (74.15) | 76.7/77.0 (76.84) | +2.68 | 0.368→0.209 | 77.01 (+0.30) | 4→0 | $0.0220→$0.0232 |
| `v2d_real_en_sae_annot` | dev-B | en/dig | 12 | 88.0/89.9 (88.96) | 98.3/98.3 (98.32) | +9.36 | 0.510→0.928 | 99.00 (+0.69) | 10→0 | $0.0280→$0.0256 |
| `v2d_real_ja_vqa_gaze` | dev-A | ja/dig | 12 | 78.1/76.5 (77.31) | 86.0/85.8 (85.87) | +8.56 | 0.433→0.829 | 85.98 (+0.00) | 9→0 | $0.0303→$0.0244 |
| `v2d_real_ko_althusius_scan` | dev-B | ko/scn* | 12 | 86.4/80.7 (83.56) | 86.6/90.5 (88.57) | +5.01 | 0.875→1.000 | 86.60 (-0.01) | 12→0 | $0.0255→$0.0268 |
| `v2d_real_ko_butterfly_ws_scan` | dev-A | ko/scn* | 9 | 81.1/85.3 (83.16) | 82.5/82.2 (82.38) | -0.79 | 1.000→1.000 | 82.50 (+0.00) | 7→0 | $0.0157→$0.0159 |
| `v2d_real_ko_healing_agri_scan` | dev-A | ko/scn | 12 | 83.9/87.6 (85.74) | 85.5/89.5 (87.51) | +1.77 | 0.587→0.706 | 85.51 (+0.00) | 16→0 | $0.0246→$0.0227 |
| `v2d_real_ko_local_creators` | dev-B | ko/dig | 14 | 78.3/78.6 (78.45) | 86.9/87.4 (87.17) | +8.72 | 0.667→0.778 | 86.93 (+0.00) | 12→0 | $0.0128→$0.0263 |
| `v2d_real_ko_phwr_walk_scan` | dev-B | ko/scn | 14 | 64.6/70.8 (67.72) | 76.2/76.2 (76.20) | +8.48 | 0.000→0.000 | 76.17 (+0.00) | 14→0 | $0.0511→$0.0270 |
| `v2d_real_ko_phwr_workforce` | dev-A | ko/dig | 16 | 77.8/82.5 (80.14) | 80.2/80.2 (80.21) | +0.07 | 0.458→0.173 | 89.14 (+8.93) | 41→0 | $0.0725→$0.0381 |
| `v2d_real_ko_pm_whitepaper_scan` | dev-A | ko/scn* | 12 | 90.1/81.9 (85.99) | 89.0/90.1 (89.55) | +3.57 | 0.592→0.605 | 89.03 (+0.00) | 6→0 | $0.0245→$0.0227 |
| `v2d_real_zhs_hanzi1956_scan` | dev-A | zh_hans/scn* | 13 | 96.1/96.1 (96.07) | 91.4/92.7 (92.06) | -4.01 | 0.889→0.697 | 91.44 (+0.00) | 11→0 | $0.0258→$0.0268 |
| `v2d_real_zhs_pubchoice` | dev-B | zh_hans/dig | 12 | 87.6/87.7 (87.64) | 96.8/97.1 (96.99) | +9.35 | 0.456→0.942 | 97.97 (+1.14) | 6→0 | $0.0188→$0.0227 |
| `v2d_real_zht_steel_asean` | dev-A | zh_hant/dig | 12 | 90.5/84.8 (87.68) | 92.4/92.3 (92.35) | +4.67 | 0.650→0.800 | 96.43 (+4.00) | 14→0 | $0.0276→$0.0234 |
| `v2d_zhs_book_digital` | dev-A | zh_hans/dig | 9 | 90.7/92.9 (91.79) | 85.4/85.4 (85.41) | -6.38 | 0.762→0.921 | 87.00 (+1.59) | 24→0 | $0.0163→$0.0138 |
| `v2d_zhs_mono_scan` | dev-A | zh_hans/scn | 8 | 97.0/98.0 (97.49) | 98.4/98.4 (98.42) | +0.93 | 0.890→0.923 | 99.98 (+1.55) | 4→0 | $0.0128→$0.0114 |
| `v2d_zht_book_digital` | dev-B | zh_hant/dig | 8 | 98.4/98.4 (98.40) | 98.4/98.4 (98.40) | +0.00 | 0.921→0.921 | 99.99 (+1.59) | 23→0 | $0.0120→$0.0127 |
| `v2d_zht_mono_scan` | dev-A | zh_hant/scn | 8 | 82.7/84.5 (83.61) | 98.3/84.8 (91.58) | +7.97 | 0.880→0.923 | 99.89 (+1.55) | 6→0 | $0.0120→$0.0114 |

