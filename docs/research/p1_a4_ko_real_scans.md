# Phase 1 Authentic Korean Scan Matrix (`P1-A4-KO-REAL-SCANS-DPI`)

> **Date:** 2026-12-20  
> **Scope:** `6` authentic **0-native-char** real-world Korean scan pages (`ko_real_scans_manifest.json`, `corpus/v2/dev/` only; zero `corpus/v2/test/` files touched) across 3 books:
> - **2007 Gov Whitepaper flatbed scan (`pm_wp` pp. 1, 4):** crisp modern print, boxed summary, dotted header, shaded footer, speckles.
> - **SNU Library Canon thesis scan (`althusius` pp. 1, 10):** skewed vintage Korean+Hanja+German/French/Latin prose, heavily faded Ch. II heading, 3 & 7 footnotes, bottom SNU ink stamp.
> - **1947 Monograph scan (`butterfly_ws` pp. 1, 5):** severely degraded faded ink & speckles, Korean+Hanja+Latin binomials (Wikisource `q>=3` GT).
> **Matrix:** `3` models (`muse-ember-1.1`, `muse-spark-1.3`, `muse-wonder-1.0`) × `3` DPIs (`150`, `200`, `300`) = `9` conditions × `6` pages = **`54` sequential calls** (`concurrency=1`, `0.5s` pacing).  
> **Config:** Exact `system_prompt_v1()` from `crates/unspine-ai/src/vlm/schema.rs`, `image_only`, `anchor_trust="none"`, `reasoning_effort="low"`, `temperature=0.0`, `response_format={"type":"json_object"}`, **`max_tokens=16384`**, JPEG `q=88` encoded from lossless rendered PNGs at native 150/200/300 DPI (no pre-downscaling).  
> **Exact Spend (`bench/spend.jsonl`, `exp_id="P1-A4-KO-REAL-SCANS-DPI"`):** **`$0.4043` / `$0.80` cap** (`54/54` calls, `0` HTTP/network errors, `0/54` `finish_reason="length"`).

---

## 1. Executive Verdict (`advice-23` A4)

**Earlier `hard-page-bench` (`n=20` clean modern print) showed `ember-1.1 @ 150 DPI` tying `spark`/`wonder` and `220 DPI`. Authentic aged Korean scans break that tie sharply:**

1. **Crisp modern flatbed scans (`pm_wp_2007`, `n=2`) still show ZERO gain above `ember-1.1 @ 150 DPI`** (`0.47%` de-confounded CER vs `0.41%` `wonder 200` / `0.31%` `wonder 300`). That reconciles `hard-page-bench`.
2. **Aged/degraded scans (`althusius` + `butterfly_ws`, `aged4`, `n=4`) strongly benefit from higher DPI — and `muse-ember-1.1 @ 300 DPI` is the runaway ROI winner as Step 1:**
   - Raising `ember-1.1` from `150 → 300 DPI` cuts de-confounded CER **`3.51% → 2.44%` on `n=6`** (`-30.5%` rel, `95% CI [-2.0%, -0.3%]`, **`SIG_LOWER`**) and **`5.03% → 3.47%` on `aged4`** (`-31.0%` rel, `WTL 0-0-4`, `95% CI [-2.6%, -0.8%]`, **`SIG_LOWER`**).
   - **Real critical-digit proof (`ko_real_butterfly_ws_p1`, `第2卷第1號`):** at `150 DPI`, **`0/3` models** read `2` (`ember`: `5`, `spark`: dropped, `wonder`: `5`); at `200 DPI`, **`1/3`** (`wonder` only); at `300 DPI`, **`3/3` models read `第2卷第1號` accurately**.
   - **Cost delta is tiny:** `ember-1.1` `150 → 300 DPI` adds only **`+$0.00020/p` (`+12.9%`: `$0.00155 → $0.00175/p`)** and `+1.8s` p50 (`8.6s → 10.4s`), because provider-side prompt tokens plateau near `~6,023–6,059` for standard A4/B5 pages while sharpening the downsampled raster.
3. **Skip `muse-spark-1.3` as an aged-scan escalation target:** `spark-1.3 @ 300 DPI` ties `ember-1.1 @ 300 DPI` on `aged4` (`3.13%` vs `3.47%`, `dCER=-0.0030 [-0.0180, +0.0100]`, `WTL 2-0-2`, `TIED`) while costing **`2.49×`** (`$0.00436` vs `$0.00175/p`) and running **`2.21×` slower** (`23.0s` vs `10.4s` p50).
4. **If an archival/high-accuracy escalation tier is offered, jump straight to `muse-wonder-1.0 @ 200 DPI` (not `300`):**
   - Untouched manifest GT (`n=6`): **`CER 4.36%` (`SIG_LOWER`, `dCER=-0.018 [-0.031, -0.005]`)**, **`Comp 95.62` (`SIG_HIGHER`, `+2.24 [+0.55, +3.98]`)**.
   - De-confounded visual GT: **`1.54%` CER on `n=6`** and **`2.11%` CER on `aged4`** (`-58%` rel vs `ember 150`, and **`-1.40%` `[-2.40%, -0.60%]`, `WTL 0-0-4`, `SIG_LOWER` vs `ember 300`**; `althusius_p10` drops to **`0.55%` CER**).
   - Fast (`10.0s` p50 — faster than `spark`), but **`9.6×` the cost of `ember 300`** (`$0.01682` vs `$0.00175/p`).
5. **Free routing signal discovered:** `ember-1.1 @ 150 DPI` self-reported `uncertainty_flags: ["illegible_scan"]` on **`4/4` (`100%`) aged pages** and **`0/2` (`0%`) crisp 2007 pages**.
6. **JSON reliability & hygiene (`54/54`):** **`53/54` (`98.1%`) strict raw JSON**; the sole raw failure (`ember-1_1_200dpi / ko_real_butterfly_ws_p5`) was a spurious extra `}` before `],"slot_accounting":`, cleanly fixed by stack-aware repair (**`54/54 = 100.0%` repaired**). `0` Kangxi, `0` NFD Jamo, `0` PUA/FFFD, `0` `U+FF0D` fullwidth dash, and **`0/54` running header/footer or SNU library stamp leaks**.

---

## 2. Primary Results — Official Untouched `ko_real_scans_manifest.json` GT (`n=6`)

*Footnotes on `althusius` pp. 1 & 10 are excluded from prose CER/NES/CritTok scoring because `oracle_blocks` contains body prose only (all 9 conditions emitted exact footnote counts: `3/3` on p. 1, `7/7` on p. 10). Prose composite formula: `50*NES + 20*CritTok + 20*ROw + 10*struct_ok`.*

| Condition | CER | mCER | NES | CritTok | ROw | Comp/100 | Raw JSON | Repaired | `lenEx` | JPG KB | Prompt tok | Out (rsn) | p50 / p95 (s) | **$/page** |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ember-1.1 @ 150` | 0.0613 | 0.0591 | 0.9394 | 0.8202 | 1.0000 | 93.38 | 100.0% | 100.0% | 0 | 245.3 | 3,894 | 1,610 (864) | **8.6 / 10.2** | **$0.00155** |
| `ember-1.1 @ 200` | 0.0643 | 0.0739 | 0.9366 | 0.8258 | 1.0000 | 92.51 | 83.3%† | 100.0% | 0 | 389.5 | 5,157 | 1,608 (865) | 8.8 / 11.6 | $0.00174 |
| **`ember-1.1 @ 300`** | 0.0538 | 0.0612 | 0.9470 | 0.8908 | 1.0000 | 95.17 | 100.0% | 100.0% | 0 | 663.9 | 5,840 | 1,460 (733) | 10.4 / 19.5 | **$0.00175** |
| `spark-1.3 @ 150` | 0.0615 | 0.0650 | 0.9391 | 0.8406 | 1.0000 | 93.77 | 100.0% | 100.0% | 0 | 245.3 | 3,908 | 1,613 (869) | 19.0 / 24.9 | $0.00363 |
| `spark-1.3 @ 200` | 0.0515 | 0.0512 | 0.9491 | 0.8698 | 1.0000 | 94.85 | 100.0% | 100.0% | 0 | 389.5 | 5,171 | 1,711 (960) | 20.9 / 22.5 | $0.00421 |
| `spark-1.3 @ 300` | 0.0581 | 0.0628 | 0.9425 | 0.8883 | 0.9524‡ | 93.94 | 100.0% | 100.0% | 0 | 663.9 | 5,854 | 1,651 (905) | 23.0 / 27.0 | $0.00436 |
| `wonder-1.0 @ 150` | 0.0591 | 0.0637 | 0.9415 | 0.8550 | 1.0000 | 94.17 | 100.0% | 100.0% | 0 | 245.3 | 3,908 | 1,698 (943) | 9.6 / 13.7 | $0.01605 |
| **`wonder-1.0 @ 200`** | **0.0436** | **0.0407** | **0.9571** | 0.8883 | 1.0000 | 95.62 | 100.0% | 100.0% | 0 | 389.5 | 5,171 | 1,511 (776) | 10.0 / 10.9 | $0.01682 |
| `wonder-1.0 @ 300` | 0.0469 | 0.0410 | 0.9538 | **0.9369**\* | 1.0000 | **96.43** | 100.0% | 100.0% | 0 | 663.9 | 5,854 | 1,418 (692) | 10.2 / 12.9 | $0.01729 |

*†`ember-1.1 @ 200` on `ko_real_butterfly_ws_p5` had 1 spurious extra `}` before `],"slot_accounting":` (repaired cleanly by Stage A stack-aware brace repair; `struct_ok=0.5`). ‡`spark-1.3 @ 300` merged the 3 boxed summary paragraphs on `ko_real_pm_wp_p1` into 1 `paragraph` block (`5` vs `7` blocks, `ROw=0.714`; zero dropped sentences). \*Raw `CritTok` jumps on `wonder @ 300` are largely inflated because it emitted plain-text `(45)`..`(51)` rather than `{"ref":"fn_45","label":"45"}` on `althusius_p10`, and `run_t1_bakeoff.py`'s `flatten_runs()` skips `ref` labels (see §4).*

### Paired Bootstrap 95% CIs vs `ember-1.1 @ 150 DPI` (Official GT, 10,000 resamples, seed `42`)

| Condition | Δ `CER` (95% CI) | Verdict | Δ `NES` (95% CI) | Verdict | Δ `CritTok` | Δ `Comp/100` (95% CI) | Verdict |
|---|---|---|---|---|---|---|---|
| `ember-1.1 @ 200` | `+0.0030 [-0.0070, +0.0150]` | `TIED` | `-0.0030 [-0.0150, +0.0070]` | `TIED` | `+0.0060` | `-0.86 [-3.20, +0.58]` | `TIED` |
| `ember-1.1 @ 300` | `-0.0080 [-0.0220, +0.0060]` | `TIED` | `+0.0080 [-0.0060, +0.0220]` | `TIED` | `+0.0710` | `+1.79 [-0.19, +3.87]` | `TIED` |
| `spark-1.3 @ 150` | `+0.0000 [-0.0140, +0.0100]` | `TIED` | `-0.0000 [-0.0100, +0.0130]` | `TIED` | `+0.0200` | `+0.39 [-0.46, +1.64]` | `TIED` |
| `spark-1.3 @ 200` | `-0.0100 [-0.0250, +0.0010]` | `TIED` | `+0.0100 [-0.0010, +0.0240]` | `TIED` | `+0.0500` | **`+1.48 [+0.11, +2.84]`** | **`SIG_HIGHER`** |
| `spark-1.3 @ 300` | `-0.0030 [-0.0240, +0.0170]` | `TIED` | `+0.0030 [-0.0170, +0.0240]` | `TIED` | `+0.0680` | `+0.56 [-2.68, +3.67]` | `TIED` |
| `wonder-1.0 @ 150` | `-0.0020 [-0.0090, +0.0050]` | `TIED` | `+0.0020 [-0.0050, +0.0090]` | `TIED` | `+0.0350` | `+0.80 [-0.23, +2.19]` | `TIED` |
| **`wonder-1.0 @ 200`** | **`-0.0180 [-0.0310, -0.0050]`** | **`SIG_LOWER`** | **`+0.0180 [+0.0050, +0.0310]`** | **`SIG_HIGHER`** | `+0.0680` | **`+2.24 [+0.55, +3.98]`** | **`SIG_HIGHER`** |
| `wonder-1.0 @ 300` | `-0.0140 [-0.0410, +0.0120]` | `TIED` | `+0.0140 [-0.0110, +0.0410]` | `TIED` | `+0.1170` | `+3.05 [-0.56, +7.49]` | `TIED` |

*(Selected within-model official GT contrasts: `ember 300 vs 200`: `dCER=-0.0110 [-0.0180, -0.0030]` `SIG_LOWER`, `dComp=+2.66` `SIG_HIGHER`; `spark 200 vs 150`: `dCER=-0.0100 [-0.0140, -0.0050]` `SIG_LOWER`; `wonder 200 vs 150`: `dCER=-0.0160 [-0.0250, -0.0050]` `SIG_LOWER`.)*

---

## 3. De-Confounded Visual-GT Sensitivity Analysis (True Aged-Scan OCR Signal)

During the 300 DPI Helium visual audit (§5), we uncovered **three evaluator/GT confounders** distorting the raw manifest scores:
1. **Inline `{"ref":"fn_N","label":"N"}` skipping:** `run_t1_bakeoff.py`'s `flatten_runs()` drops `ref` labels, penalizing well-structured JSON by `CT -0.47` on `althusius_p10` relative to plain-text `(45)`..`(51)`.
2. **Printed fullwidth punctuation vs Wikisource ASCII GT:** On `butterfly_ws` pp. 1 & 5, the 1947 scan literally prints hollow circles `。` and fullwidth parens `（）`. At `300 DPI`, all three models switched `.` → `。` and `()` → `（）` (more visually faithful!), yet incurred `+0.03–0.05` CER penalty against Wikisource ASCII punctuation.
3. **Four verified manifest GT omissions/typos** confirmed directly on `300 DPI` PNG crops:
   - `ko_real_pm_wp_p4`: bottom line `가. 근거 : ... (대통령훈령 제138호) ⇒ [부록 1]` missing from `oracle_blocks`; stray `)` in `2~3) 급 1명`.
   - `ko_real_althusius_p1`: heading reads `I. 문제의 提起` (not `제기`), title reads `法體系學史` (missing `學`), date reads `1880,1929` (no space).
   - `ko_real_butterfly_ws_p1`: author line `石宙明` missing from `oracle_blocks`; body reads `通俗的으로` (not `通用的으로`); `mehaguru` has no spaces.
   - `ko_real_butterfly_ws_p5`: `anadiomene` has no spaces.

Folding punctuation (`‘’“”`↔`'"`, `。`↔`.`, `（）`↔`()`, `～∼`↔`~`, `―─`↔`—`, `ㆍ`↔`·`, `－−–`↔`-`), preserving normalized `ref` labels `(N)`, and applying only those 4 visual-crop-verified GT fixes exposes the **true OCR accuracy curve** (computed offline, `$0.00` extra spend):

| Condition | `n=6` CER | mCER | NES | `CritTok` | `pm_wp` (2p) | `althusius` (2p) | `butterfly` (2p) | **`aged4` (4p)** | `dCER` vs `ember 150` (`n=6`, tie `0.002`) | `dCER` vs `ember 150` (`aged4`) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---|
| `ember-1.1 @ 150` | 0.0351 | 0.0365 | 0.9652 | 0.9594 | 0.0047 | 0.0373 | 0.0633 | 0.0503 | baseline | baseline |
| `ember-1.1 @ 200` | 0.0327 | 0.0303 | 0.9677 | 0.9667 | 0.0046 | 0.0303 | 0.0631 | 0.0467 | `-0.0020 [-0.0070, +0.0030]` `TIED` | `-0.0040 [-0.0090, +0.0040]` `TIED` |
| **`ember-1.1 @ 300`** | **0.0244** | 0.0257 | **0.9759** | **1.0000** | 0.0036 | **0.0259** | **0.0436** | **0.0347** | **`-0.0110 [-0.0200, -0.0030]` `SIG_LOWER`** | **`-0.0160 [-0.0260, -0.0080]` `SIG_LOWER`** |
| `spark-1.3 @ 150` | 0.0275 | 0.0331 | 0.9728 | 0.9815 | 0.0047 | 0.0379 | 0.0398 | 0.0389 | `-0.0080 [-0.0220, +0.0010]` `TIED` | `-0.0110 [-0.0320, +0.0010]` `TIED` |
| `spark-1.3 @ 200` | 0.0246 | 0.0268 | 0.9755 | 0.9577 | 0.0045 | 0.0268 | 0.0425 | 0.0347 | **`-0.0100 [-0.0240, -0.0010]` `SIG_LOWER`** | **`-0.0160 [-0.0330, -0.0030]` `SIG_LOWER`** |
| `spark-1.3 @ 300` | 0.0226 | 0.0247 | 0.9775 | 0.9762 | 0.0052 | 0.0247 | 0.0380 | 0.0313 | `-0.0120 [-0.0320, +0.0010]` `TIED` | `-0.0190 [-0.0460, +0.0010]` `TIED` |
| `wonder-1.0 @ 150` | 0.0309 | 0.0302 | 0.9693 | 0.9429 | 0.0041 | 0.0302 | 0.0583 | 0.0442 | `-0.0040 [-0.0120, +0.0030]` `TIED` | `-0.0060 [-0.0170, +0.0060]` `TIED` |
| **`wonder-1.0 @ 200`** | **0.0154** | **0.0100** | **0.9846** | 0.9762 | 0.0041 | **0.0100** | 0.0322 | **0.0211** | **`-0.0200 [-0.0340, -0.0060]` `SIG_LOWER`** | **`-0.0290 [-0.0420, -0.0170]` `SIG_LOWER`** |
| `wonder-1.0 @ 300` | 0.0188 | 0.0184 | 0.9813 | **1.0000** | 0.0031 | 0.0224 | 0.0309 | 0.0267 | **`-0.0160 [-0.0370, -0.0030]` `SIG_LOWER`** | **`-0.0240 [-0.0520, -0.0040]` `SIG_LOWER`** |

**Key head-to-head `aged4` contrasts (de-confounded):**
- `ember 300 vs ember 200`: **`-0.0120 [-0.0200, -0.0030]`** (`WTL 0-1-3`, **`SIG_LOWER`**).
- `spark 300 vs ember 300`: `-0.0030 [-0.0180, +0.0100]` (`WTL 2-0-2`, **`TIED`** — `spark 300` is `2.49×` cost, `2.21×` slower).
- `wonder 200 vs ember 300`: **`-0.0140 [-0.0240, -0.0060]`** (`WTL 0-0-4`, **`SIG_LOWER`** — `wonder 200` is `9.6×` cost).
- `wonder 200 vs spark 300`: `-0.0100 [-0.0220, +0.0040]` (`WTL 1-0-3`, `TIED`, yet `2.3×` faster than `spark 300`!).

### De-Confounded Per-Page CER Matrix

| Condition | `pm_wp_p1` | `pm_wp_p4` | `althusius_p1` | `althusius_p10` | `butterfly_p1` | `butterfly_p5` |
|---|---:|---:|---:|---:|---:|---:|
| `ember-1.1 @ 150` | 0.0075 | 0.0019 | 0.0320 | 0.0426 | 0.0856 | 0.0410 |
| `ember-1.1 @ 200` | 0.0064 | 0.0028 | 0.0276 | 0.0330 | 0.0764 | 0.0499 |
| `ember-1.1 @ 300` | 0.0053 | 0.0019 | 0.0174 | 0.0343 | 0.0532 | 0.0339 |
| `spark-1.3 @ 150` | 0.0075 | 0.0019 | 0.0305 | 0.0453 | 0.0440 | 0.0357 |
| `spark-1.3 @ 200` | 0.0043 | 0.0047 | 0.0262 | 0.0275 | 0.0440 | 0.0410 |
| `spark-1.3 @ 300` | 0.0085 | 0.0019 | 0.0233 | 0.0261 | 0.0278 | 0.0481 |
| `wonder-1.0 @ 150` | 0.0064 | 0.0019 | 0.0233 | 0.0371 | 0.0648 | 0.0517 |
| `wonder-1.0 @ 200` | 0.0053 | 0.0028 | 0.0145 | **0.0055** | 0.0394 | **0.0250** |
| `wonder-1.0 @ 300` | 0.0053 | 0.0009 | 0.0160 | 0.0288 | **0.0208** | 0.0410 |

---

## 4. Provider Vision-Token Plateau Observation

| Page (source size) | `150 DPI` px → `pt` | `200 DPI` px → `pt` | `300 DPI` px → `pt` | Behavior |
|---|---:|---:|---:|---|
| `pm_wp_p1` (2007 A4-ish) | `1105×1538` → `4,101` | `1473×2050` → `5,917` | `2209×3075` → `6,045` | Plateaus ~`6k` tokens (`200→300`: `+2%` `pt`) |
| `althusius_p1` (B5/A4 scan) | `1238×1753` → `4,723` | `1650×2337` → `6,023` | `2475×3505` → `6,023` | Hard ceiling at `6,023` (`200→300`: **`0%` extra tokens!**) |
| `butterfly_ws_p1` (small 1947 book) | `677×1017` → `2,859` | `903×1356` → `3,531` | `1354×2033` → `5,451` | Scales linearly until hitting ~`6k` ceiling |

That explains why `ember-1.1 @ 300 DPI` costs only `+12.9%` over `150 DPI` while gaining a sharper antialiased raster on standard scans and nearly doubling true pixel budget on small vintage books.

---

## 5. Helium Visual Error Audit (300 DPI Crops vs Model Outputs)

All 6 pages were inspected as rendered PNGs; the 4 hardest regions (`althusius_p1` top, `althusius_p10` faded heading, `butterfly_ws_p1` mid, `butterfly_ws_p5` body) were additionally cropped at `300 DPI` and compared character-by-character against `ember`, `spark`, and `wonder`:

| Error Category | Page & Exact Visual Truth | `ember-1.1` (`150 → 300`) | `spark-1.3` (`150 → 300`) | `wonder-1.0` (`150 → 300`) |
|---|---|---|---|---|
| **Faded digit / `CritTok` failure** | `butterfly_ws_p1`: **`第2卷第1號`** | `150`: `第5卷`, `200`: `第3卷`, **`300`: `第2卷` ✅** | `150`: `第卷` (drop!), `200`: `第三卷`, **`300`: `第2卷` ✅** | `150`: `第5卷`, **`200`: `第2卷` ✅**, **`300`: `第2卷` ✅** |
| **Heavily faded heading** | `althusius_p10`: **`II. 근대 국가론과 법이론의 배경`** | `150`: **`11. 국내 ...` ❌**, `200/300`: `II. 근대 ...` ✅ | `150/200/300`: `II. 근대 ...` ✅ | `150/200/300`: `II. 근대 ...` ✅ |
| **Faded Hangul stroke/jongseong confusion** | `butterfly_ws_p1`: `밀고`, `가락지장사`; `althusius_p10`: `서구 근대의`, `세속화`, `태`/`대`, `머`/`미` | `밀고` → `믿고`/`떴고`/`있고`; `장사` → `상사`/`광사`; `150`: `휴미니즘`, `태`→`대`, `탈`→`단`; `300` fixes `머` | `밀고` → `밭고`/`있고` (fixed at `300`!); `꽃` → `翌` (`200`), `관모산` → `판모산` (`150/200`) | `밀고` → `맡고`/`밑고`/`싣고`; `200`: `althusius_p10` only 3 real edits (`의`→`초`, `의`→`적`, `립`→`림`*) |
| **Hanja mixed-script & variant drift** | `butterfly_ws_p5`: `圓紋`, `豊産`; `althusius_p10`: `敎權`; `butterfly_ws_p1`: `排`/`揀`/`採`, `薄弱` | `150`: `圓紋`→`圖敥`, `200`: `圖紋`, `300`: `圓紋` ✅; `敎`→`教` | `150`: `圓紋`→`圖紋`, `300`: `圓紋` ✅; `300`: `排`→`採`, `薄`→`濃`; `敎`→`教` | `150`: `圓紋`→`圖紋`, `200/300`: `圓紋` ✅; `200`: `豊`→`豐`; preserves traditional `敎` |
| **Latin / German / French smudge** | `butterfly_ws_p5`: `asterie`; `althusius_p10` FN `(45)`–`(51)` | `p10` FN `(45)`–`(51)` all 7 extracted; `300` stuttered `Privat... Privatrechtsgeschichte` | `150`: `asterie`→`asteric`; `300` extracted all 7 FNs cleanly | `150`: `asterie`→`asteric`; `200` nailed FN `(48)` ditto `― 〃 ―` (others emitted `___`) |
| **Modernizing archaic Hangul / print typos** | `butterfly_ws_p5`: `잘 않 맞는`; `althusius_p1`: `공훈` (printed typo for `공헌`) | `않 맞는` → `알 맞는` across `150/200/300`; `공훈` → `공헌` | `않 맞는` preserved; `공훈` → `공헌` | `않 맞는` preserved; `200`: `公훈`, `150/300`: `공헌` |
| **Running H/F, folio & SNU stamp noise** | `- 3 -`, `-12-`, `서울대학교`, `활동 백서`, `제 1장 개 요` | **`0/18` leaks** (properly in `dropped_elements`) | **`0/18` leaks** | **`0/18` leaks** |
| **Minor hallucination / stutter** | `althusius_p10` (`ember 300`), `butterfly_ws_p1` (`ember 150`) | `ember 300` FN `(45)` `Privat...` repeat; `ember 150` `당은`→`도 그는` (`300`) | None in body (only `1` spurious `t` insert on `p10`) | None observed |

*\*Note: `군립` vs `군림` on `althusius_p10` was emitted as `군림` by all 9/9 conditions (likely original-text typo in GT, not re-cropped; excluded from the 4 visual-GT edits).*

---

## 6. Actionable Routing Recommendation for `E5`

1. **Keep `muse-ember-1.1 @ 150 DPI` (`low`, `max_tokens=16384`) as the default first pass.** On crisp modern scans (`pm_wp`), it matches `wonder-1.0 @ 200/300` at **`$0.00155/p`** and **`8.6s` p50** (`0.47%` de-confounded CER).
2. **Use `uncertainty_flags` containing `"illegible_scan"` as a ZERO-COST aged-scan detector.** On `ember-1.1 @ 150 DPI`, it fired on **`4/4` aged/degraded pages (`100%` recall)** and **`0/2` crisp 2007 pages (`0%` false positive)**.
3. **Tier-1 Aged-Scan Retry (`+$0.00020/p`, `+1.8s` p50): re-render & retry `muse-ember-1.1 @ 300 DPI` (`low`, `16384`).**
   - Cuts aged-scan CER **`-31%` (`5.03% → 3.47%`, `WTL 0-0-4`, `SIG_LOWER`)**, fixes `第2卷` (`0/3 → 3/3`), and fixes faded `II. 근대 ...` headings at only **`+12.9%` cost** (`$0.00175/p`).
   - **Check `DEFAULT_VLM_MAX_LONG_EDGE` in `unspine-ai`:** ensure the `300 DPI` retry path does not pre-downscale back down to `150 DPI` dimensions before upload.
4. **Tier-2 Opt-In Archival Mode (skip `spark-1.3`!): escalate directly to `muse-wonder-1.0 @ 200 DPI` (`low`, `16384`).**
   - Reaches **`2.11%` `aged4` CER** (`0.55%` on faded `althusius_p10`!), beats `ember 300` significantly (`-1.40%`, `WTL 0-0-4`), and runs faster (`10.0s` vs `23.0s`) and more accurately than `spark-1.3 @ 300 DPI` (`3.13%`), at **`$0.01682/p` (`9.6×` `ember 300`)** — therefore opt-in only, not automatic default.
5. **Evaluator & JSON-repair carryover:**
   - Port the **stack-aware extra-`}` repair** (handles `}` inside `[` and premature `}, "key":`) — it fixed the sole `1/54` raw JSON error (`ember 200 / butterfly_ws_p5`) with zero truncation masking.
   - Update `eval` / `run_t1_bakeoff.py` `flatten_runs()` to retain normalized `ref` labels `(N)` for `CritTok` parity, and fold `。`/`（）`/`‘’“”`/`～`/`―`/`U+FF0D` in aged-scan text audits.
   - Queue the 4 visually verified manifest GT fixes (`pm_wp_p4`, `althusius_p1`, `butterfly_ws_p1`, `butterfly_ws_p5`) for a `v2.2` manifest refresh.

---

## 7. Exact Spend Ledger (`bench/spend.jsonl`)

```text
Experiment : P1-A4-KO-REAL-SCANS-DPI
Calls      : 54 (0 errors, 0 length exhaustions)
Spend      : $0.4043 / $0.80 cap (remaining $0.3957)
  muse-ember-1.1  : 18 calls, $0.0302 ($0.00155 / $0.00174 / $0.00175 per page @ 150/200/300 DPI)
  muse-spark-1.3  : 18 calls, $0.0731 ($0.00363 / $0.00421 / $0.00436 per page @ 150/200/300 DPI)
  muse-wonder-1.0 : 18 calls, $0.3009 ($0.01605 / $0.01682 / $0.01729 per page @ 150/200/300 DPI)

Global Ledger at completion:
  Total Spend : $2.5320 / $25.00 (remaining $22.4680)
  Today (UTC) : $2.5320 / $8.00  (remaining $5.4680)
```

## Reproducibility

- Script: `bench/research/run_a4_ko_scans.py` (`--analyze-only` reproduces all primary tables and paired bootstrap CIs offline from cached raw JSON responses in gitignored `bench/research/raw/a4_ko_scans/results/`).
- Manifest: `bench/research/hard_page_bench/ko_real_scans_manifest.json` (unchanged).
