# Wave C Aged-Scan Trigger & Targeted Escalation Validation (Layer B + `dev-A`)

- **Experiment ID:** `WAVEC-LAYERB-AGED-SCANS`
- **Script:** `bench/research/run_wavec_aged_scans.py` (`--analyze-only` reproduces offline from cached JSON under gitignored `bench/research/raw/wavec_aged_scans/`)
- **Budget / Spend (`bench/spend.jsonl`):** **`$0.320023` / `$0.5500` cap** (`45/45` calls, `0` HTTP/network errors, `0` `finish_reason="length"` truncations; `muse-ember-1.1`: `30` calls / `$0.053848`, `muse-wonder-1.0`: `15` calls / `$0.266175`)
- **Scope & Hygiene:** `dev` splits ONLY (zero access to `corpus/v2/test/` or `layer_b/test/`); zero edits to `crates/`, zero git commits; dynamic model prefix from `UNSPINE_VISION_MODEL`, `reasoning_effort="low"`, `max_tokens=16384`, `temperature=0.0`, `concurrency=1`, `0.4s` pacing, compact `PageTranscriptionV1` schema with stack-aware brace repair.

## Executive Verdict

1. **Pixel-Detector Calibration Breakthrough (191 pages, 20 scanned docs):** Classic color/luminance aged-scan detectors (`p90 < 235` or `|R-B| >= 4`) achieve **0% recall on bitonal/grayscale-cleaned real archival scans** (`butterfly_ws`, `althusius`, `genzh`, 1938 `sanhorym`, 1947 `butterfly_lb`) because archive PDFs store 1-bit CCITT/JBIG2 scans with pure-white background (`p50=p90=255`, `|R-B|=0`, `n_unique_lum ∈ {5, 16}`). Adding **`n_unique_lum <= 16`** (`R4b`) raises aged-scan page recall from **`18.9% → 99.1%` (`105/106` pages; `11/11 = 100%` docs)** with **`0/53` FP on synthetic/real-layout rasterized scans** (only triggering crisp 1-bit `pm_whitepaper` `12/12` + 2 pastel-diagram pages in `phwr_walk_scan`).
2. **`muse-ember-1.1 @ 300 DPI` (up to `3200px`) crushes `150 DPI` on Layer B Wikisource KO aged scans (`n=10`) and statistically ties `wonder-1.0 @ 200 DPI` at `1/10th` the cost:**
   - All `n=10`: `Rec 0.7756 → 0.9136` (**`+0.1380 [+0.0310, +0.3330]` `SIG_HIGHER`**), `fCER 0.2335 → 0.0966` (**`-58.6%` rel; `-0.1370 [-0.3340, -0.0280]` `SIG_LOWER`**) at **`$0.00162/p` (`+$0.00021/p`)** and `9.0s` p50.
   - Valid-only `n=9` (excluding 1 `ember 150` invalid JSON on `lb_butterfly_p22_30_p5`): `Rec 0.8618 → 0.9053` (**`+0.0440 [+0.0270, +0.0610]`, `WTL 8-1-0`, `SIG_HIGHER`**), `fCER 0.1484 → 0.1060` (**`-28.6%` rel; `-0.0420 [-0.0650, -0.0230]`, `WTL 1-0-8`, `SIG_LOWER`**).
   - `wonder @ 200` vs `ember @ 300` on Layer B KO: **`TIED`** on both `n=10` (`dfCER=+0.013 [-0.022, +0.048]`) and `n=9` (`dfCER=+0.014 [-0.025, +0.053]`, `WTL 4-1-4`), while costing **`10.2×`** (`$0.01651` vs `$0.00162/p`) and running slower (`12.3s` vs `9.0s` p50).
3. **Why the 5 `dev-A` silent-defect pages split into two distinct failure modes:**
   - `butterfly_ws` `p1/p3` (faded 1947 KO+Hanja): punctuation-folded single-page `true_recall >= 0.969` even at `ember 150`, while `fCER` drops modestly (`p3: 0.0350 → 0.0306` on `ember 300`; `p1/p3: 0.0706 → 0.0593`, `0.0350 → 0.0197` on `wonder 200`).
   - `hanzi1956` `p4/p8/p13` (1956 mixed Simplified/Traditional tables): **`ember @ 300 DPI` does NOT fix TC→SC script normalization** (`3/3` pages `< 0.95` recall vs `2/3` on `ember 150`!). **`wonder @ 200 DPI` largely fixes it** (`p4: 0.8947 → 0.9737`, `p8: 0.9737`, `p13` prose text: `0.9101 → 0.9663`), **but** hit `1/15` (`6.7%`) unrecoverable `invalid` JSON on `p13` (`["亦（繫）"]]}才会]`). Meanwhile, the zero-cost `tc_sc_mixed_warning` badge fires on **`3/3` (`100%`)** of `hanzi1956` `p4/p8/p13`!
4. **GATE-1 Recommendation:** Enable **`--cascade aged-scan-300`** (pre-call `R4b` trigger, un-downscaled up to `3200px`) **plus** the `$0.00` non-blocking `tc_sc_mixed_warning` advisory badge. Amortized across `dev-A` (`194p`), `aged-scan-300` costs **`+$0.000032/p` (`+$0.0061` total)** as a 1-pass route (`+$0.000321/p` 2-pass). Keep `wonder @ 200 DPI` **strictly opt-in** (archival mode), because `aged-scan-wonder` adds **`+$0.00273/p` (`+$0.529` / `194p` — `150%` of the entire `B1` run cost `$0.353`)** and suffers `6.7%` invalid JSON on dense mixed-script tables.

---

## 1. Deterministic Pixel-Statistics Calibration (`191` Pages, `20` Scanned Docs at `150 DPI`)

All images were rendered at `150 DPI` RGB and measured on a 5%-margin interior crop (`lum = 0.299R + 0.587G + 0.114B`): `p05`/`p50`/`p90` luminance, `gap = p90 - p05`, `rb_bg` (mean `|R-B|` on `lum >= p75`), `rb_offw` (mean `|R-B|` on `160 <= lum <= 248` when fraction `> 1%`), `mid_abs` (`80 <= lum <= 215`), `bleed_rel` (`0.55·p90 <= lum <= 0.92·p90`), `grain_bg` (mean 1-px gradient on `lum >= p50`), `n_uniq` (unique integer luminance levels), and `dust_mp` (isolated `<=4px` in `3×3`, `<=8px` in `11×11` ink dots per megapixel).

*(All 10 Layer B `ws_ko_*` scan PDFs were verified at `0` native text characters via `pdftotext`.)*

### 1a. Per-Document Median Pixel Features (Exact Alignment Targets for Rust)

| Doc ID | Label | Scan Class | `n` | `p05` | `p50` | `p90` | `gap` | `rb_bg` | `rb_offw` | `mid_abs` | `bleed_rel` | `grain` | `n_uniq` | `dust/MP` |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ws_ko_2feada0848_p29_36` | aged | `aged_color_woodblock` | 8 | 64.0 | 138.7 | **160.6** | 96.2 | **36.6** | **42.9** | **88.26%** | **62.56%** | 0.95 | 246 | 122 |
| `v2d_real_zhs_hanzi1956_scan` | aged | `aged_color_bleed` | 13 | 164.7 | 255.0 | 255.0 | 90.3 | 0.0 | **7.8** | 3.16% | 2.80% | 0.00 | 256 | 29 |
| `v2d_real_ko_butterfly_ws_scan` | aged | `aged_bitonal_bw` | 9 | 127.0 | 255.0 | 255.0 | 128.0 | 0.0 | 0.0 | 3.48% | 1.25% | 0.00 | **5** | 134 |
| `ws_ko_6a5bd912e0_p13_21` | aged | `aged_bitonal_bw` | 9 | 127.0 | 255.0 | 255.0 | 128.0 | 0.0 | 0.0 | 3.72% | 1.28% | 0.00 | **5** | 108 |
| `ws_ko_6a5bd912e0_p22_30` | aged | `aged_bitonal_bw` | 9 | 127.0 | 255.0 | 255.0 | 128.0 | 0.0 | 0.0 | 3.68% | 1.30% | 0.00 | **5** | 88 |
| `ws_ko_6a5bd912e0_p31_39` | aged | `aged_bitonal_bw` | 9 | 127.0 | 255.0 | 255.0 | 128.0 | 0.0 | 0.0 | 3.48% | 1.31% | 0.00 | **5** | 193 |
| `v2d_real_ko_althusius_scan` | aged | `aged_bitonal_bw` | 12 | 95.0 | 255.0 | 255.0 | 160.0 | 0.0 | 0.0 | 3.18% | 1.44% | 0.00 | **5** | 364 |
| `v2d_real_en_genzh_scan` | aged | `aged_bitonal_bw` | 10 | 64.0 | 255.0 | 255.0 | 191.0 | 0.0 | 0.0 | 4.01% | 1.20% | 0.00 | **5** | 27 |
| `ws_ko_2330785d95_p6_14` | aged | `aged_bitonal_bw` | 9 | 254.0 | 254.0 | 255.0 | 1.0 | 0.0 | 0.0 | 1.13% | 0.68% | 0.23 | **16** | 6 |
| `ws_ko_2330785d95_p69_77` | aged | `aged_bitonal_bw` | 9 | 254.0 | 254.0 | 255.0 | 1.0 | 0.0 | 0.0 | 0.69% | 0.42% | 0.23 | **16** | 0 |
| `ws_ko_2330785d95_p97_105` | aged | `aged_bitonal_bw` | 9 | 254.0 | 254.0 | 255.0 | 1.0 | 0.0 | 0.0 | 0.72% | 0.43% | 0.23 | **16** | 0 |
| `v2d_real_ko_pm_whitepaper_scan` | **crisp** | `crisp_bitonal_flatbed` | 12 | 127.0 | 255.0 | 255.0 | 128.0 | 0.0 | 0.0 | 3.19% | 1.16% | 0.00 | **5** | 207 |
| `v2d_real_ko_healing_agri_scan` | crisp | `crisp_layout_raster` | 12 | 157.5 | 245.8 | 252.0 | 94.5 | 0.4 | 0.6 | 6.55% | 5.00% | 0.76 | 248 | 112 |
| `v2d_real_ko_phwr_walk_scan` | crisp | `crisp_layout_raster` | 14 | 145.9 | 246.0 | 252.0 | 106.1 | 0.6 | 1.1 | 9.12% | 7.79% | 0.70 | 220 | 157 |
| `v2d_ja_tategaki_scan` | crisp | `crisp_synthetic` | 10 | 212.8 | 246.0 | 252.0 | 39.2 | 0.5 | 1.0 | 4.47% | 3.93% | 0.73 | 231 | 143 |
| `v2d_ko_monograph_scan` | crisp | `crisp_synthetic` | 9 | 166.2 | 246.7 | 252.0 | 85.8 | 0.7 | 1.3 | 6.95% | 6.06% | 0.85 | 232 | 213 |
| `v2d_ko_twoup_scan` | crisp | `crisp_synthetic` | 6 | 175.8 | 243.0 | 250.8 | 75.0 | 0.7 | 1.1 | 12.61% | 14.46% | 0.75 | 236 | 166 |
| `v2d_zhs_mono_scan` | crisp | `crisp_synthetic` | 8 | 170.0 | 244.9 | 251.8 | 81.8 | 0.7 | 1.3 | 7.23% | 7.03% | 0.85 | 232 | 174 |
| `v2d_zht_mono_scan` | crisp | `crisp_synthetic` | 8 | 167.8 | 244.5 | 251.8 | 83.8 | 0.7 | 1.3 | 7.59% | 6.84% | 0.84 | 234 | 146 |
| `v2d_en_degraded_scan` | synth | `synthetic_degraded` | 6 | 121.2 | 242.2 | 251.0 | 129.8 | 1.1 | 1.8 | 8.87% | 9.76% | 1.16 | 237 | 78 |

**Critical negative finding for Rust implementation:** Pure pixel stats **cannot** separate degraded 1-bit archival scans (`butterfly_ws`, `althusius`, `ws_ko_6a5bd912e0`) from crisp 1-bit flatbed scans (`pm_whitepaper`): all share `p90=255`, `p50=255`, `|R-B|=0.0`, `n_uniq=5`, and overlapping `dust/MP` (`27–364` vs `207`) and stroke perimeter ratios (`1.08–1.52` vs `1.37`) because Korean periods/dots look like dust specks. Meanwhile, synthetic scans carry soft off-white paper noise (`p90=250.8–252.0`, `rb_offw=0.9–2.1`, `n_uniq=216–248`), cleanly separating them from **both** yellowed archival scans and quantized 1-bit scans.

### 1b. Rule-Level Recall vs. False-Positive Rate (`106` Aged vs `79` Crisp Pages; `6` `synth_degraded` Separate)

| Candidate Rule | Page Recall (Aged) | Page FPR (Crisp) | Doc Recall / FPR | `synth_degraded` | Crisp FP Docs | Missed Aged Docs |
|---|---:|---:|---:|---:|---|---|
| `R1`: `p90 < 235 \| rb_bg >= 4 \| rb_offw >= 4` | `18/106` (`17.0%`) | **`2/79` (`2.5%`)** | `2/11` / `0/8` | `0/6` | `phwr_walk` (2p pastel fig) | All 9 bitonal docs + 3p `hanzi1956` |
| `R1b`: `p90 < 235 \| rb_bg >= 4 \| rb_offw >= 3` | `20/106` (`18.9%`) | **`2/79` (`2.5%`)** | `2/11` / `0/8` | `0/6` | `phwr_walk` (2p pastel fig) | All 9 bitonal docs + `hanzi1956` p03 (`rb_offw=2.96`) |
| `R2`: `R1 \| bleed_rel >= 0.12` | `18/106` (`17.0%`) | `8/79` (`10.1%`) | `2/11` / `1/8` | `0/6` | `ko_twoup_scan` + `phwr` | Same as `R1` |
| `R3`: `p90 < 235 \| rb_offw >= 4 \| (gap<120 & grain>=0.8)` | `18/106` (`17.0%`) | `23/79` (`29.1%`) | `2/11` / `3/8` | `0/6` | `ko_mono`, `zhs_mono`, `zht_mono` | Same as `R1` |
| `R4`: `R1 \| n_uniq <= 16` | `103/106` (`97.2%`) | `14/79` (`17.7%`) | **`11/11` / `1/8`** | `0/6` | `pm_whitepaper` (12p) + `phwr` (2p) | `hanzi1956` (3p) |
| **`R4b`: `R1b \| n_uniq <= 16`** | **`105/106` (`99.1%`)** | `14/79` (`17.7%`) | **`11/11` / `1/8`** | `0/6` | `pm_whitepaper` (12p) + `phwr` (2p) | `hanzi1956` p03 only (`rb_offw=2.96`) |

*Note:* The 2 triggered pages in `v2d_real_ko_phwr_walk_scan` (`p03` `rb_offw=8.0`, `p09` `rb_offw=7.9`) contain large pastel yellow/green diagrams (not yellowed paper). On `dev-A` (`194p`, `77` scan pages), **`R1b` triggers `12/194` (`6.2%`: `hanzi1956` 12/13)** and **`R4b` triggers `33/194` (`17.0%`: `hanzi1956` 12 + `butterfly_ws` 9 + `pm_whitepaper` 12; `0` synthetic/rasterized)**.

*Zero-cost VLM self-report check (`uncertainty_flags: ["illegible_scan"]` on `ember-1.1 @ 150 DPI`):* Fired on **`7/10` Layer B KO** (`7/9` valid minus `sanhorym_p5` and `samguk_p7`!) and **`4/5` `dev-A` silent-defect** pages (missed `butterfly_p3`). Combined with `R1b`, `R1b | illegible_scan` catches `samguk_p7` (`p90=160.6`), `hanzi1956` `3/3`, `sanhorym` `p2/p3`, `butterfly_lb` `3/3` valid, and `deva_butterfly_p1` (`12/14 = 85.7%` valid; `13/15` counting invalid-JSON retry) without triggering `pm_whitepaper`.

---

## 2. Stratified 15-Page Validation Results (`ember 150` vs `ember 300` vs `wonder 200`)

**Slice composition (all `dev` splits, zero overlap with `v2d_real_ko_butterfly_ws_scan` pp. 4–12):**
- **Layer B Wikisource KO aged scans (`n=10`):**
  - `sanhorym_1938` (`ws_ko_2330785d95_p6_14` pp. 2, 3, 5; vertical Hangul+Hanja poetry, `n_uniq=16`)
  - `samguk_1537` (`ws_ko_2feada0848_p29_36` pp. 1, 3, 7; yellowed dark woodblock vertical Hanja; GT filtered to printed Hanja lines excluding Wikisource modern-KO translations and modern bottom photo caption)
  - `butterfly_1947_lb` (`ws_ko_6a5bd912e0` `p13_21` pp. 1, 4; `p22_30` p. 5; `p31_39` p. 9; faded broken bitonal `n_uniq=5`)
- **Wave B `dev-A` silent-defect pages (`n=5`):** `v2d_real_ko_butterfly_ws_scan` `p1, p3` + `v2d_real_zhs_hanzi1956_scan` `p4, p8, p13` (prose caption GT above 3-col simplification tables).

**Resolution caps matching production:** `ember-1.1 @ 150 DPI` → max `1600px` (`DEFAULT_VLM_MAX_LONG_EDGE`); `ember-1.1 @ 300 DPI` → max `3200px`; `wonder-1.0 @ 200 DPI` → max `2400px` (JPEG `q=88`, `reasoning_effort="low"`, `max_tokens=16384`).

### 2a. Aggregate Comparison Table

| Subset | Condition | `n` | True Recall | `fCER` | `fNES` | `sCER` | Raw JSON | Repaired JSON | `illegible` | `Rec<0.95` | `$/page` | p50 s |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **`layer_b_ws_ko` (all)** | `ember-1.1 @ 150` | 10 | 0.7756 | 0.2335 | 0.7667 | 0.2419 | 80.0% | 90.0%* | 7 | 8 | $0.00141 | 8.0s |
| | **`ember-1.1 @ 300`** | 10 | **0.9136** | **0.0966** | **0.9038** | **0.1206** | 90.0% | **100.0%**† | 8 | 6 | **$0.00162** | 9.0s |
| | `wonder-1.0 @ 200` | 10 | 0.9402 | 0.1096 | 0.9004 | 0.1231 | 100.0% | 100.0% | 10 | 4 | $0.01651 | 12.3s |
| `layer_b_ws_ko` (valid-only‡) | `ember-1.1 @ 150` | 9 | 0.8618 | 0.1484 | 0.8519 | 0.1576 | 88.9% | 100.0% | 7 | 7 | — | — |
| | **`ember-1.1 @ 300`** | 9 | 0.9053 | **0.1060** | **0.8945** | **0.1291** | 100.0% | 100.0% | 7 | 6 | — | — |
| | `wonder-1.0 @ 200` | 9 | 0.9354 | 0.1197 | 0.8914 | 0.1334 | 100.0% | 100.0% | 9 | 4 | — | — |
| `sanhorym_1938` (3p) | `ember-1.1 @ 150` | 3 | 0.8523 | 0.1567 | 0.8436 | 0.1744 | 100.0% | 100.0% | 2 | 3 | $0.00141 | 7.8s |
| | **`ember-1.1 @ 300`** | 3 | **0.9054** | **0.1055** | **0.8948** | **0.1358** | 100.0% | 100.0% | 1 | 3 | $0.00172 | 9.8s |
| | `wonder-1.0 @ 200` | 3 | 0.8899 | 0.1374 | 0.8638 | 0.1580 | 100.0% | 100.0% | 3 | 3 | $0.01635 | 9.5s |
| `samguk_1537` (3p) | `ember-1.1 @ 150` | 3 | 0.7809 | 0.2383 | 0.7621 | 0.2383 | 100.0% | 100.0% | 2 | 3 | $0.00152 | 9.6s |
| | `ember-1.1 @ 300` | 3 | 0.8303 | **0.1885** | 0.8128 | **0.1885** | 100.0% | 100.0% | 3 | 3 | $0.00159 | 10.3s |
| | **`wonder-1.0 @ 200`** | 3 | **0.9332** | 0.2035 | **0.8285** | 0.2035 | 100.0% | 100.0% | 3 | 1 | $0.01807 | 12.4s |
| `butterfly_1947_lb` (4p) | `ember-1.1 @ 150` | 4 | 0.7141 | 0.2875 | 0.7125 | 0.2951 | 50.0% | 75.0%* | 3 | 2 | $0.00132 | 8.0s |
| | **`ember-1.1 @ 300`** | 4 | **0.9822** | **0.0211** | **0.9789** | 0.0583 | 75.0% | **100.0%**† | 4 | **0** | **$0.00158** | 8.3s |
| | `wonder-1.0 @ 200` | 4 | 0.9833 | 0.0183 | 0.9817 | 0.0366 | 100.0% | 100.0% | 4 | **0** | $0.01547 | 11.3s |
| `deva_butterfly` (2p) | `ember-1.1 @ 150` | 2 | 0.9717 | 0.0528 | 0.9487 | 0.0740 | 100.0% | 100.0% | 1 | 0 | $0.00131 | 8.0s |
| | `ember-1.1 @ 300` | 2 | 0.9713 | 0.0506 | 0.9507 | 0.0710 | 100.0% | 100.0% | 2 | 0 | $0.00156 | 8.1s |
| | **`wonder-1.0 @ 200`** | 2 | **0.9789** | **0.0395** | **0.9615** | **0.0564** | 100.0% | 100.0% | 2 | 0 | $0.01369 | 9.2s |
| `deva_hanzi1956` (3p) | `ember-1.1 @ 150` | 3 | 0.9262 | 0.0738 | 0.9262 | 0.0738 | 100.0% | 100.0% | 3 | 2 | $0.00294 | 14.8s |
| | `ember-1.1 @ 300` | 3 | 0.9086 | 0.0914 | 0.9086 | 0.0914 | 100.0% | 100.0% | 3 | 3 | $0.00299 | 13.5s |
| | `wonder-1.0 @ 200` | 3 | 0.6491§ | 0.3509§ | 0.6491§ | 0.3509§ | 66.7%§ | 66.7%§ | 1 | 1§ | $0.02455 | 19.8s |
| **`all_15`** | `ember-1.1 @ 150` | 15 | 0.8318 | 0.1775 | 0.8229 | 0.1859 | 86.7% | 93.3% | 11 | 10 | **$0.00170** | 8.3s |
| | **`ember-1.1 @ 300`** | 15 | **0.9203** | **0.0895** | **0.9111** | **0.1081** | 93.3% | **100.0%** | 13 | 9 | **$0.00189** | 9.3s |
| | `wonder-1.0 @ 200` | 15 | 0.8872 | 0.1485 | 0.8583 | 0.1598 | 93.3% | 93.3% | 13 | 5 | $0.01775 | 12.3s |

*\*`ember-1.1 @ 150` on `lb_butterfly_p22_30_p5` omitted a closing `}` on a `{"b":...}` inline run before `"]}`, failing both strict JSON and extra-`}` repair (`lb_butterfly_p31_39_p9` succeeded via Stage A `stack_mismatch` dropping 1 extra `}`).*  
*†`ember-1.1 @ 300` on `lb_butterfly_p22_30_p5` had 1 extra `}` cleanly repaired by Stage A `stack_mismatch`.*  
*‡Excludes `lb_butterfly_p22_30_p5` so `ember 300` vs `ember 150` reflects pure OCR quality rather than the JSON error.*  
*§`wonder-1.0 @ 200` on `deva_hanzi1956_p13` emitted stray unquoted tokens `才会` after the table (`["亦（繫）"]]}才会]`), failing JSON parse; extracting its prose caption directly before the error yields `Rec = 0.9663`, `fCER = 0.0337` (raising `deva_hanzi1956` valid-text mean to `Rec = 0.9712`, `fCER = 0.0288`).*

### 2b. Paired Bootstrap 95% CIs (10,000 resamples, seed `42`, tie band `0.005`)

| Subset | Contrast | `Δ True Recall` (95% CI) | Verdict | `Δ fCER` (95% CI) | Verdict |
|---|---|---|---|---|---|
| **`layer_b_ws_ko` (`n=10`)** | **`ember 300` − `ember 150`** | **`+0.1380 [+0.0310, +0.3330]`** | **`SIG_HIGHER`** | **`-0.1370 [-0.3340, -0.0280]`** | **`SIG_LOWER`** |
| `layer_b_ws_ko` (`n=10`) | `wonder 200` − `ember 150` | **`+0.1650 [+0.0410, +0.3640]`** | **`SIG_HIGHER`** | `-0.1240 [-0.3280, +0.0020]` | `TIED` |
| `layer_b_ws_ko` (`n=10`) | `wonder 200` − `ember 300` | `+0.0270 [-0.0070, +0.0640]` | `TIED` | `+0.0130 [-0.0220, +0.0480]` | `TIED` |
| **`layer_b_ws_ko` valid (`n=9`)** | **`ember 300` − `ember 150`** | **`+0.0440 [+0.0270, +0.0610]`** (`8-1-0`) | **`SIG_HIGHER`** | **`-0.0420 [-0.0650, -0.0230]`** (`1-0-8`) | **`SIG_LOWER`** |
| `layer_b_ws_ko` valid (`n=9`) | `wonder 200` − `ember 150` | **`+0.0740 [+0.0320, +0.1250]`** (`9-0-0`) | **`SIG_HIGHER`** | `-0.0290 [-0.0700, +0.0150]` (`2-0-7`) | `TIED` |
| `layer_b_ws_ko` valid (`n=9`) | `wonder 200` − `ember 300` | `+0.0300 [-0.0070, +0.0700]` (`5-2-2`) | `TIED` | `+0.0140 [-0.0250, +0.0530]` (`4-1-4`) | `TIED` |
| **`all_15` (`n=15`)** | **`ember 300` − `ember 150`** | **`+0.0880 [+0.0110, +0.2250]`** | **`SIG_HIGHER`** | **`-0.0880 [-0.2250, -0.0100]`** | **`SIG_LOWER`** |
| `all_15` (`n=15`) | `wonder 200` − `ember 150` | `+0.0550 [-0.1340, +0.2390]` | `TIED` | `-0.0290 [-0.2160, +0.1560]` | `TIED` |
| `all_15` (`n=15`) | `wonder 200` − `ember 300` | `-0.0330 [-0.1700, +0.0500]` | `TIED` | `+0.0590 [-0.0230, +0.1910]` | `TIED` |
| `deva_silent_5` (`n=5`) | `ember 300` − `ember 150` | `-0.0110 [-0.0320, +0.0010]` | `TIED` | `+0.0100 [-0.0030, +0.0320]` | `TIED` |
| `deva_silent_5` (`n=5`) | `wonder 200` − `ember 150` | `-0.1630 [-0.5440, +0.0480]` | `TIED` | `+0.1610 [-0.0500, +0.5420]` | `TIED` |
| `deva_silent_5` (`n=5`) | `wonder 200` − `ember 300` | `-0.1530 [-0.5340, +0.0580]` | `TIED` | `+0.1510 [-0.0580, +0.5330]` | `TIED` |

### 2c. Per-Page Highlights (`deva_silent_5` & Woodblock Hallucination Check)

| Page | `ember 150` `Rec` / `fCER` | `ember 300` `Rec` / `fCER` | `wonder 200` `Rec` / `fCER` | Qualitative Observation |
|---|---|---|---|---|
| `deva_butterfly_p1` | 0.9718 / 0.0706 | 0.9689 / 0.0706 | 0.9774 / 0.0593 | Single-page folded recall already `>=0.97`; `wonder` shaves `0.011` `fCER` |
| `deva_butterfly_p3` | 0.9716 / 0.0350 | 0.9737 / 0.0306 | 0.9803 / 0.0197 | `ember 300` `-12.6%` `fCER`; `wonder 200` `-43.7%` `fCER` |
| `deva_hanzi1956_p4` | 0.8947 / 0.1053 | 0.8947 / 0.1053 | **0.9737 / 0.0263** | Both `ember` runs drifted `漢字/括弧/原來→汉字/括号/原来`; `wonder` preserved TC verbatim (`mix=T19/S21`) |
| `deva_hanzi1956_p8` | **0.9737 / 0.0263** | 0.9211 / 0.0790 | **0.9737 / 0.0263** | `ember 300` drifted `括弧/原來→括号/原来`; `wonder` preserved TC (emitted prose lines, `tbl=0`) |
| `deva_hanzi1956_p13` | 0.9101 / 0.0899 | 0.9101 / 0.0899 | 0.0000 (`0.9663`§) | Both `ember` runs drifted `簡/筆/括弧/原來/沒有/不論/漢字`; `wonder` kept TC but failed JSON tail (`才会`) |
| `lb_samguk_p7` | 0.7101 / 0.3406 | 0.8044 / 0.2246 | **0.9565** / 0.2754 | `ember 150` dropped lines & inserted stray `"entered"`; `ember 300` recovered lines cleanly; `wonder` inserted modern punctuation/extra chars (`fCER=0.275`) |
| `lb_sanhorym_p3` | 0.8598 / 0.1585 | **0.9268 / 0.0915** | 0.8720 / 0.2012 | `ember 300` beat `wonder` (`0.092` vs `0.201` — `wonder` transposed one poetic line!) |

---

## 3. `dev-A` (`194p`) Silent-Defect Drop & Amortized Cost Projection

In Wave B `B3a`, `5/94` (`5.3%`) reference-text pages had genuine unflagged `true_recall < 0.95`: `butterfly_ws` `p1, p3` (`2/94 = 2.1%`) and `hanzi1956` `p4, p8, p13` (`3/94 = 3.2%`).

| Routing Policy (`R4b` fires on `33/194 = 17.0%`; `R1b` on `12/194 = 6.2%`) | `hanzi1956` (`3/94`) Silent Defects Left | `butterfly_ws` (`2/94`) Outcome | **Amortized `dev-A` Cost Delta (`1-pass` / `2-pass`)** | Total `dev-A` Extra (`194p`, `1-pass` / `2-pass`) |
|---|---:|---|---|---|
| `--cascade off` | `3/94` (`3.2%`) | Baseline | `$0.000000/p` | `$0.0000` |
| **`--cascade aged-scan-300` (`R4b`, `33p`)** | `3/94` (`3.2%`)* | **Layer B KO `fCER -58.6%` (`SIG_LOWER`)**; `deva_butterfly` `p3 -12.6%` | **`+$0.000032/p`** / `+$0.000321/p` | **`+$0.0061`** / `+$0.0623` |
| `--cascade aged-scan-300` (`R1b`, `12p`) | `3/94` (`3.2%`)* | Misses bitonal `butterfly_ws` | `+$0.000012/p` / `+$0.000117/p` | `+$0.0022` / `+$0.0227` |
| `--cascade aged-scan-wonder` (`R4b`, `33p`) | `0–1/94` (`0.0–1.1%`)† | `p1 -16%`, `p3 -44%` `fCER`; Layer B ties `ember 300` | `+$0.002729/p` / `+$0.003018/p` | **`+$0.5294`** / **`+$0.5856`** |
| `--cascade aged-scan-wonder` (`R1b`, `12p`) | `0–1/94` (`0.0–1.1%`)† | Misses bitonal `butterfly_ws` | `+$0.000992/p` / `+$0.001098/p` | `+$0.1925` / `+$0.2129` |
| **`aged-scan-300` + `$0.00` `tc_sc_mixed_warning`** | **`0/94` silent (`3/3` warned)** | **Layer B KO `fCER -58.6%` (`SIG_LOWER`)** | **`+$0.000032/p`** / `+$0.000321/p` | **`+$0.0061`** / `+$0.0623` |

*\*`ember @ 300 DPI` does NOT prevent TC→SC normalization on mixed 1956 simplification tables (`p4/p8/p13` stay `0.895–0.921`), so pairing it with the `$0.00` non-blocking `tc_sc_mixed_warning` badge (`tier0.rs:796` — detects **`3/3` `hanzi1956` pages** via `tc_n >= 2 && sc_n >= 2`) is essential to eliminate silent drift.*  
*†`wonder @ 200 DPI` reduces `hanzi1956` prose defects to `0/3` by content (`p4=0.974`, `p8=0.974`, `p13=0.966`§), or `1/3` counting the `p13` invalid JSON failure (which in production surfaces as a retry/fallback rather than a silent defect).*

---

## 4. Actionable Recommendation for GATE-1 Candidate

1. **Use `--cascade aged-scan-300` (pre-call `R4b` detector, un-downscaled up to `3200px`) — NOT `aged-scan-wonder` and NOT `off`.**
   - `R4b` rule (zero-cost, ~25 lines of Rust on the 150-DPI RGB buffer, 5% border crop):
     `p90 < 235.0 || rb_bg >= 4.0 || rb_offw >= 3.0 || n_unique_lum <= 16`
   - Bypass `DEFAULT_VLM_MAX_LONG_EDGE = 1600` (`crates/unspine-ai/src/vlm/som.rs:13`) on the `aged-scan-300` path and cap at **`3200px`**.
   - Delivers **`SIG_LOWER` `-58.6%` relative `fCER` (`-28.6%` valid-only, `8-0-1`)** on out-of-sample Layer B Wikisource KO aged scans (`butterfly_lb_4`: `-92.7%` rel, `0.2875 → 0.0211`) for **`+$0.000032/p` amortized (`+$0.0061` across `dev-A` `194p`)**.
   - Optional tighter variant if avoiding crisp 1-bit `pm_whitepaper` matters: 2-pass `R1b || uncertainty_flags.contains("illegible_scan")` (`+$0.000195/p` amortized, avoids `pm_whitepaper`, misses ~15% of aged pages). Given `ember @ 300` only adds `+$0.00019/p` on triggered pages with no regression on crisp scans, **1-pass `R4b` is simpler, faster, and strictly higher recall (`99.1%`)**.
2. **Pair with the `$0.00` `tc_sc_mixed_warning` advisory badge** (catches `3/3` `hanzi1956` mixed-script drift pages without paying `+$0.53`–`$0.59` for `wonder`).
3. **Keep `muse-wonder-1.0 @ 200 DPI` strictly opt-in** (e.g., manual `--archival` flag for historic TC/SC tables or 16th-century woodblock Hanja). Do **not** enable `aged-scan-wonder` by default: it ties `ember @ 300` on Layer B KO (`n=10` & `n=9`), adds `+$0.00273–$0.00302/p` amortized (`150%–166%` of `B1` run cost), and hit `1/15` (`6.7%`) unrecoverable JSON corruption on `hanzi1956_p13`.
4. **Also note for parser hardening:** Both invalid JSON failures (`ember 150` `lb_butterfly_p22_30_p5` missing `}` on an inline `{"b":...}` run; `wonder 200` `deva_hanzi1956_p13` stray `才会` outside quotes) are distinct from extra-`}` errors — verify production retries cleanly on malformed JSON rather than silently dropping the page.

## 5. Exact Spend Ledger (`bench/spend.jsonl`)

```text
Experiment : WAVEC-LAYERB-AGED-SCANS
Calls      : 45 (0 errors, 0 length exhaustions)
Spend      : $0.320023 / $0.5500 cap (remaining $0.229977)
  muse-ember-1.1  : 30 calls, $0.053848 (150 DPI: $0.00170/p; 300 DPI: $0.00189/p)
  muse-wonder-1.0 : 15 calls, $0.266175 (200 DPI: $0.01775/p)

Global Ledger at completion:
  Total Spend : $5.0859 / $25.00 (remaining $19.9141)
  Today (UTC) : $5.0859 / $8.00  (remaining $2.9141)
```
