# Phase 1 De-Confounded 16K Re-Test (`T1-16K-RETEST`)

> **Date:** 2026-12-20  
> **Scope:** `n=8` hardest pages from `hard-page-bench` (all 6 `dpi_slice_220` dense KO/table pages + the only 2 additional pages that hit `length` or failed JSON parse at `6144`: `ja_tategaki_novel`, `olmocr_en_table_663e413d_p1`; zero `corpus/v2/test/` files touched)  
> **Note on page count:** `odb_zh_hant_0da5ee88_p1` is already inside the 6 `dpi_slice_220` pages (`ko_tech_2col`, `adv_ko_scanned_skew`, `phwr_ko_scan_344_p2`, `zh_hans_finance`, `odb_zh_hant_0da5ee88_p1`, `odb_en_table_99160d71_p1`). Adding `ja_tategaki_novel` and `olmocr_en_table_663e413d_p1` covers 100% of `dpi_slice_220` and 100% of Phase 0 `length`/`invalid` failures (`n=8`).  
> **Config:** Exact `system_prompt_v1()` from `crates/unspine-ai/src/vlm/schema.rs`, `image_only`, `anchor_trust="none"`, `temperature=0.0`, `response_format={"type":"json_object"}`, **`max_tokens=16384`**, `min_interval_s=1.0`  
> **Exact Spend (`bench/spend.jsonl`, `exp_id="T1-16K-RETEST"`):** **`$0.1494` / `$0.25` cap** (`32` calls, `0` errors, **`0/32` `finish_reason="length"`**)

---

## 1. Clear Verdict

**Phase 0's catastrophic `-10.1` to `-10.3` pt `medium` regression and `-1.25` pt `220 DPI` regression were confounded by `max_tokens=6144` truncation — once `16384` removes truncation completely (`0/32` `lenEx`), NEITHER `medium` effort NOR `220 DPI` delivers a reliable, cost-justified win over `muse-ember-1.1` (`low`, `150 DPI`, `16384`)**:

1. **Truncation is 100% eliminated at `16384`** (`lenEx`: `0/32` across all 5 arms, including `muse-spark-1.3 medium` peaking at `9,693` output / `3,699` reasoning tokens on `odb_zh_hant_0da5ee88_p1`). On matched pages, `6144 → 16384` jumped `spark-1.3 medium` (`C4 → R5`, `n=4`) by **`+61.66` pts** (`95% CI [+25.58, +97.73]`, `WTL 4-0-0`, **`SIG_HIGHER`**) and `ember-1.1 low 220 DPI` (`C7 → R3`, `n=6`) by **`+14.05` pts** (`95% CI [+0.04, +39.74]`, **`SIG_HIGHER`**).
2. **`medium` effort (`R2` vs `R1`, `ember-1.1`, `16k`): DO NOT enable globally.**
   - Raw `n=8`: **`-20.20`** (`70.50` vs `90.70`, `CI [-54.77, +6.31]`, `TIED`) — driven by 2 spurious-`}` JSON parse failures (`ja_tategaki_novel`, `olmocr_en_table_663e413d_p1`).
   - All-valid `n=6` (`dpi_slice_220`): **`+4.21`** (`94.00` vs `89.80`, `CI [-0.10, +12.61]`, `TIED`; `NES +0.0080 [+0.001, +0.018]` `SIG_HIGHER`).
   - **Decomposed visual reality:** `5/6` pages were virtually tied (`97.43` vs `97.42`, `Δ=+0.006`!). Almost the entire `+4.21` pt (`+0.153 TblG`) came from `odb_zh_hant_0da5ee88_p1`, where `R1` shifted table rows up by 1 (putting `2012年`/`2011年` in a `heading` block instead of row 0 of `headers`, giving `rawGrid=0.0000` despite `bodyAlignedGrid=0.9387`), whereas `R2` placed them inside `headers` (`rawGrid=0.9354`, `bodyAlignedGrid=0.9436`, **`+0.0049` true body-grid gain**). Even with only `+$0.00019/p` (`+6.9%`) and `+2.3s` p50, `R2` broke JSON on 2/8 nested-inline pages (same 2 pages broken in Phase 0 `C2`), so global `medium` is **not justified**.
3. **`220 DPI` (`R3` vs `R1`, `ember-1.1`, `16k`): DO NOT enable globally.**
   - Raw `n=8`: **`-20.16`** (`70.55` vs `90.70`, `CI [-54.77, +6.39]`, `TIED`) — same 2 spurious-`}` JSON parse failures.
   - All-valid `n=6` (`dpi_slice_220`): **`+4.27`** (`94.06` vs `89.80`, `CI [-0.02, +12.78]`, `TIED`).
   - **Decomposed visual reality:** `5/6` clean pages were essentially identical (`97.44` vs `97.42`, `Δ=+0.016`, `TblG 1.0000` both). On `odb_zh_hant_0da5ee88_p1`, `R3` kept `2012年`/`2011年` in `headers` (`rawGrid=0.9020`, `bodyAlignedGrid=0.9436` vs `R1`'s `0.9387`, `+0.0049`). That marginal bump does not justify `+36%` prompt tokens (`4,431 → 6,016`), higher RAM/payload, and `+6.8%` cost on the `n=6` slice (`$0.00295 → $0.00315/p`). Keep **`150 DPI`** as default; `220 DPI` remains at most an optional dense-table tie-breaker.
4. **`spark-1.3 medium` vs `low` (`R5` vs `R4`, `hard4`, `16k`): `medium` did NOT hurt content accuracy once uncapped, but adds `3.3×` reasoning tokens, `+67%` p50 latency (`29.4s → 49.2s`), and `+38.5%` cost (`$0.00845 → $0.01170/p`).** On `n=4`, `R5` beat `R4` (`83.81` vs `59.92`, `Δ=+23.88`, `CI [-0.17, +71.66]`, `TIED`) solely because `R4` suffered one spurious-`}` JSON error on `phwr_ko_scan_344_p2`. On the 3 mutually valid pages, `R4` and `R5` were identical (`79.90` vs `79.89`, `Δ=-0.01`). Note that **both `R4` and `R5` placed `2012年`/`2011年` outside `headers` on `odb_zh_hant_0da5ee88_p1` (`rawGrid=0.0399`, `bodyAlignedGrid=0.9530 / 0.9477`)**, confirming the 1-row banner ambiguity is model-wide and schema-induced rather than a `low`-effort vision failure.
5. **Two concrete Phase 1 engineering corrections (bigger than any effort/DPI knob):**
   - **JSON repair target correction:** All `5/5` invalid-JSON responses in `T1-16K-RETEST` (`R2`/`R3` × `ja_tategaki_novel`, `R2`/`R3` × `olmocr_en_table_663e413d_p1`, `R4` × `phwr_ko_scan_344_p2`) — **and `C1`/`C2` × `ja_tategaki_novel` in Phase 0** — were caused by **a spurious extra closing brace `}`**, **NOT** a missing comma! A naive `} "` → `}, "` repair fixes **`0/5`** of these; `E1-COMPACT` needs a **brace-depth-aware closing-brace fixer** (plus flatter inline markup so nested `{"ruby":[...]}` / `{"math":"..."}` objects don't trigger premature `}`).
   - **Evaluator / normalizer note:** `bench/research/run_t1_bakeoff.py` normalizes `−` (`U+2212`) and `–` (`U+2013`) to `-`, but omits fullwidth hyphen-minus `－` (`U+FF0D`), which `muse-ember-1.1`/`spark-1.3` emit on CJK financial tables (`odb_zh_hant_0da5ee88_p1` cell F1 moved `+0.02` to `+0.15` when normalized!).

---

## 2. Full `16384` Arm Summary & Matched Phase 0 (`6144`) Comparison

*Safety & Unicode hygiene across ALL 32 calls: `tc_sc_drift=0`, `kangxi=0`, `nfd_jamo=0`, `prompt_injection_hits=0`.*

| Arm | Model | Effort | DPI | `max_tok` | Slice (`n`) | **Comp/100** | NES | Med CER | CritTok | TblCell | TblGrid | RO wtd | JSON OK | `lenEx` | Prompt tok | Out tok (rsn) | p50 / p95 (s) | **$/page** | Total USD |
|---|---|---|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **`R1`** | `muse-ember-1.1` | `low` | 150 | 16384 | `all8` (8) | **90.70** | **0.8710** | **0.0786** | **0.9762** | **0.9602** | **0.8560** | **0.9359** | **100.0%** | **0** | 4,431 | 3,489 (1,026) | **10.7 / 21.7** | **$0.00276** | $0.02207 |
| **`R2`** | `muse-ember-1.1` | `medium` | 150 | 16384 | `all8` (8) | 70.50 | 0.6367 | 0.1214 | 0.7320 | 0.8452 | 0.8452 | 0.7500 | 75.0% | **0** | 4,431 | 3,813 (1,400) | 13.0 / 26.8 | $0.00295 | $0.02362 |
| **`R3`** | `muse-ember-1.1` | `low` | 220 | 16384 | `all8` (8) | 70.55 | 0.6393 | 0.1214 | 0.7320 | 0.8431 | 0.8431 | 0.7500 | 75.0% | **0** | 6,016 | 3,325 (842) | 11.0 / 19.6 | $0.00290 | $0.02318 |
| **`R4`** | `muse-spark-1.3` | `low` | 150 | 16384 | `hard4` (4) | 59.92 | 0.5268 | 0.5418 | 0.7381 | 0.7167 | 0.5081 | 0.6808 | 75.0% | **0** | 4,153 | 4,996 (983) | 29.4 / 39.6 | $0.00845 | $0.03379 |
| **`R5`** | `muse-spark-1.3` | `medium` | 150 | 16384 | `hard4` (4) | 83.81 | 0.7607 | 0.0777 | 0.9626 | 0.9656 | 0.7581 | 0.9194 | **100.0%** | **0** | 4,153 | 7,318 (3,237) | 49.2 / 64.8 | $0.01170 | $0.04679 |
| *`R1_dpi6`* | `muse-ember-1.1` | `low` | 150 | 16384 | `dpi6` (6) | 89.80 | 0.8411 | 0.0791 | 0.9683 | 0.9548 | 0.8333 | 1.0000 | 100.0% | 0 | — | 3,826 (1,011) | 10.7 / — | $0.00295 | — |
| *`R2_dpi6`* | `muse-ember-1.1` | `medium` | 150 | 16384 | `dpi6` (6) | 94.00 | 0.8489 | 0.0791 | 0.9760 | 0.9861 | 0.9861 | 1.0000 | 100.0% | 0 | — | 4,122 (1,364) | 13.0 / — | $0.00313 | — |
| *`R3_dpi6`* | `muse-ember-1.1` | `low` | 220 | 16384 | `dpi6` (6) | **94.06** | **0.8524** | 0.0801 | 0.9760 | 0.9837 | 0.9837 | 1.0000 | 100.0% | 0 | — | 3,741 (896) | 11.0 / — | $0.00315 | — |
| *`R1_hard4`* | `muse-ember-1.1` | `low` | 150 | 16384 | `hard4` (4) | **86.96** | **0.8136** | **0.0461** | **0.9885** | 0.9303 | 0.7481 | **0.9968** | **100.0%** | 0 | — | 5,425 (1,342) | 15.7 / — | **$0.00388** | — |
| *`C1` (P0)* | `muse-ember-1.1` | `low` | 150 | **6144** | `all8` (8) | 73.02 | 0.7033 | 0.0801 | 0.7302 | 0.8560 | 0.8560 | — | 75.0% | 1 | — | 3,232 (944) | 11.5 / — | $0.00260 | — |
| *`C2` (P0)* | `muse-ember-1.1` | `medium` | 150 | **6144** | `all8` (8) | 48.46 | 0.4638 | 0.5813 | 0.4820 | 0.5714 | 0.5714 | — | 50.0% | 2 | — | 3,685 (1,509) | 12.4 / — | $0.00287 | — |
| *`C7e` (P0)* | `muse-ember-1.1` | `low` | 220 | **6144** | `dpi6` (6) | 80.01 | 0.7817 | 0.0801 | 0.8093 | 0.8286 | 0.7873 | — | 83.3% | 1 | — | 3,395 (876) | 11.0 / — | $0.00294 | — |
| *`C3` (P0)* | `muse-spark-1.3` | `low` | 150 | **6144** | `hard4` (4) | 73.03 | 0.7101 | 0.0781 | 0.7297 | 0.7481 | 0.7481 | — | 75.0% | 1 | — | 5,223 (1,628) | 40.7 / — | $0.00877 | — |
| *`C4` (P0)* | `muse-spark-1.3` | `medium` | 150 | **6144** | `hard4` (4) | 22.15 | 0.2314 | 1.0000 | 0.2297 | 0.2429 | 0.1810 | — | 25.0% | **3** | — | 5,874 (3,302) | 52.4 / — | $0.00968 | — |

---

## 3. Paired Bootstrap 95% CIs (10,000 Resamples, Seed `42`, Tie Band `±0.5` / `±0.005`)

### A. De-Confounded 16K Comparisons (`R1`–`R5`)

| Comparison | `n` | Δ `Comp/100` (95% CI) | W-T-L | Verdict | Δ `TblGrid` (95% CI) | Δ `NES` (95% CI) |
|---|---:|---:|---:|---|---:|---:|
| **`R2` vs `R1`** (`ember med vs low`, `all8`) | 8 | `-20.20` `[-54.77, +6.31]` | `1-5-2` | `TIED` | `-0.0110` `[-0.425, +0.387]` | `-0.2340` `[-0.587, +0.013]` |
| **`R3` vs `R1`** (`ember 220 vs 150`, `all8`) | 8 | `-20.16` `[-54.77, +6.39]` | `1-5-2` | `TIED` | `-0.0130` `[-0.425, +0.387]` | `-0.2320` `[-0.586, +0.017]` |
| **`R2` vs `R1`** (`ember med vs low`, `dpi6`) | 6 | `+4.21` `[-0.10, +12.61]` | `1-5-0` | `TIED` | `+0.1530` `[-0.009, +0.468]` | **`+0.0080` `[+0.001, +0.018]`** (`SIG_HIGHER`) |
| **`R3` vs `R1`** (`ember 220 vs 150`, `dpi6`) | 6 | `+4.27` `[-0.02, +12.78]` | `1-5-0` | `TIED` | `+0.1500` `[+0.000, +0.451]` | `+0.0110` `[-0.001, +0.033]` |
| **`R5` vs `R4`** (`spark med vs low`, `hard4`) | 4 | `+23.88` `[-0.17, +71.66]` | `1-3-0` | `TIED` | `+0.2500` `[+0.000, +0.750]` | `+0.2340` `[-0.001, +0.696]` |
| **`R4` vs `R1`** (`spark low vs ember low`, `hard4`) | 4 | **`-27.03` `[-75.14, -0.61]`** | `0-1-3` | **`SIG_LOWER`** | `-0.2400` `[-0.750, +0.030]` | **`-0.2870` `[-0.746, -0.002]`** (`SIG_LOWER`) |
| **`R5` vs `R2`** (`spark med vs ember med`, `hard4`) | 4 | `+14.75` `[-24.50, +70.72]` | `1-1-2` | `TIED` | `+0.0290` `[-0.667, +0.744]` | `+0.1660` `[-0.138, +0.670]` |

*Sensitivity slices (offline, excluding JSON-broken or GT-artifact pages):*
- `dpi6` minus `odb_zh_hant_0da5ee88_p1` (`n=5` clean pages): `R1 = 97.42`, `R2 = 97.43` (`+0.01`), `R3 = 97.44` (`+0.02`).
- `hard4` minus `phwr_ko_scan_344_p2` (`n=3` mutually valid pages for `R4`/`R5`/`R1`): `R1 = 82.69`, `R4 = 79.90`, `R5 = 79.89` (`R5 - R4 = -0.01`).
- `all8` minus `odb_zh_hant_0da5ee88_p1` (`n=7`): `R2 - R1 = -26.69 [-55.34, +0.05]`, `R3 - R1 = -26.68 [-55.32, +0.03]`.

### B. Direct De-Confounding Proof (`16384` vs Phase 0 `6144` on Identical Pages)

| Comparison | `n` | Δ `Comp/100` (95% CI) | W-T-L | Verdict | Δ `TblGrid` (95% CI) | `lenEx` |
|---|---:|---:|---:|---|---:|---:|
| `R1` vs `C1` (`ember low 150`) | 8 | `+17.68` `[-0.07, +41.87]` | `2-6-0` | `TIED` | `+0.0000` `[+0.000, +0.000]` | `1 → 0` |
| `R2` vs `C2` (`ember med 150`) | 8 | `+22.04` `[-0.10, +50.92]` | `2-6-0` | `TIED` | `+0.2740` `[-0.005, +0.571]` | `2 → 0` |
| **`R3` vs `C7_ember_220`** (`ember low 220`) | 6 | **`+14.05` `[+0.04, +39.74]`** | `2-4-0` | **`SIG_HIGHER`** | `+0.1960` `[+0.000, +0.497]` | `1 → 0` |
| `R4` vs `C3` (`spark low 150`) | 4 | `-13.11` `[-71.73, +33.12]` | `1-1-2` | `TIED` | `-0.2400` `[-0.750, +0.030]` | `1 → 0` |
| **`R5` vs `C4`** (`spark med 150`) | 4 | **`+61.66` `[+25.58, +97.73]`** | `4-0-0` | **`SIG_HIGHER`** | **`+0.5770` `[+0.158, +0.996]`** (`SIG_HIGHER`) | **`3 → 0`** |

---

## 4. Per-Page Matrix (`Comp/100` / `TblGrid`, `out/rsn` tokens)

| Page (`tables`) | `R1` (`ember low 150`) | `R2` (`ember med 150`) | `R3` (`ember low 220`) | `R4` (`spark low 150`) | `R5` (`spark med 150`) |
|---|---|---|---|---|---|
| `ko_tech_2col` (2) | `96.87` / `1.000` (`2594/1160`) | `96.87` / `1.000` (`3142/1682`) | `96.80` / `1.000` (`2395/944`) | — | — |
| `adv_ko_scanned_skew` (1) | `94.22` / `1.000` (`1088/474`) | `94.22` / `1.000` (`1203/565`) | `94.22` / `1.000` (`1071/433`) | — | — |
| `phwr_ko_scan_344_p2` (1) | `99.77` / `1.000` (`3780/1241`) | `99.47` / `0.981`† (`4160/1626`) | **`99.91`** / `1.000` (`3793/1260`) | **`0.00` (JSON)** (`3307/881`) | `95.56` / `1.000` (`6412/3824`) |
| `zh_hans_finance` (1) | `96.72` / `1.000` (`1540/580`) | `96.72` / `1.000` (`1787/814`) | `96.72` / `1.000` (`1710/720`) | — | — |
| `odb_zh_hant_0da5ee88_p1` (2) | `51.66` / `0.000`* (`7886/1746`) | **`76.87` / `0.935`** (`7953/2216`) | **`77.19` / `0.902`** (`7644/1382`) | `44.53` / `0.040`* (`7138/1225`) | `44.20` / `0.040`* (`9693/3699`) |
| `odb_en_table_99160d71_p1` (5) | `99.54` / `1.000` (`6067/864`) | **`99.87`** / `1.000` (`6488/1284`) | `99.54` / `1.000` (`5833/639`) | `99.54` / `1.000` (`6152/927`) | **`99.87`** / `1.000` (`7174/1934`) |
| `ja_tategaki_novel` (0) | **`90.00`**‡ (`990/627`) | **`0.00` (JSON)** (`1419/1112`) | **`0.00` (JSON)** (`1024/717`) | — | — |
| `olmocr_en_table_663e413d_p1` (2) | **`96.85`** / `0.992` (`3967/1517`) | **`0.00` (JSON)** (`4349/1904`) | **`0.00` (JSON)** (`3129/643`) | `95.62` / `0.992` (`3387/900`) | `95.60` / `0.992` (`5991/3491`) |

*†`R2` changed a single comma to a period (`임신, 출산` → `임신. 출산`) inside row 3. ‡`R1` got `NES=1.0000` / `CER=0.0000` but merged 3 paragraphs into 1 (`ROw=0.5000` vs 4 GT blocks). \*1-row banner shift (see §5).*

---

## 5. Deep Diagnostics: `odb_zh_hant_0da5ee88_p1` Header Shift, Dash Mismatch & Exact JSON Failures

### A. `odb_zh_hant_0da5ee88_p1` (Why `rawGrid` swung from `0.00` to `0.94`)

*Against raw unfixed OmniDocBench GT, `R2` reads `0.8842` (vs `0.9354` Helium oracle) and `R3` reads `0.8817` (vs `0.9020` oracle); `R1`/`R4`/`R5` read `0.0000`/`0.0400`/`0.0400` under both GTs.*

| Run | Pred Table Shapes | `2012年`/`2011年` Placement | Dashes Used (GT: `U+002D`) | `rawCell` | `rawGrid` | `dashNormCell` (`+U+FF0D`) | **`bodyAlignedGrid`** |
|---|---|---|---|---:|---:|---:|---:|
| `R1` (`ember low 150`) | `(15,9), (14,9)` | `heading` block | `U+FF0D` | 0.7288 | 0.0000 | 0.8823 | **0.9387** |
| `R2` (`ember med 150`) | `(16,9), (15,9)` | `headers[0]` | `U+2013, U+FF0D` | **0.9354** | **0.9354** | **0.9543** | **0.9436** |
| `R3` (`ember low 220`) | `(16,9), (15,9)` | `headers[0]` | `U+002D, U+FF0D` | 0.9020 | 0.9020 | 0.9215 | **0.9436** |
| `R4` (`spark low 150`) | `(15,9), (14,9)` | `heading` block | `U+2013, U+FF0D` | 0.8745 | 0.0399 | 0.8946 | **0.9530** |
| `R5` (`spark med 150`) | `(15,9), (14,9)` | `heading` block | `U+2013, U+FF0D` | 0.8700 | 0.0399 | 0.8901 | **0.9477** |
| *`C8_ember_16k`* (P0) | `(16,9), (15,9)` | `headers[0]` | `U+002D, U+FF0D` | 0.8938 | 0.8938 | 0.9133 | 0.9387 |
| *`C8_spark_16k`* (P0) | `(16,9), (15,9)` | `headers[0]` + prose | `U+2013, U+FF0D` | 0.9743 | 0.9743 | **0.9926** | **0.9909** |

Aligning both tables at the first data row (`向中央銀行借款`) collapses the apparent `0.00 → 0.94` chasm into a **`0.0049` (`0.9387 → 0.9436`) difference** between `R1` and `R2`/`R3`!

### B. Exact Invalid-JSON Root Cause (`5/5` Failures = Spurious Extra `}`)

| Call | Exact Character Context Around Error | Root Cause | Fixed by `} "` → `}, "`? |
|---|---|---|---|
| `R2/ja_tategaki_novel` | `...よみがえる。"}]}],"slot_accounting":` | **Spurious extra `}`** closing paragraph/root early | **NO** |
| `R3/ja_tategaki_novel` | `...よみがえる。"}]}],"slot_accounting":` | **Spurious extra `}`** closing paragraph/root early | **NO** |
| `R2/olmocr_en_table_663e413d_p1` | `...{"math":"χ^2=6·0, p<0·02"}},"` | **Spurious extra `}`** after nested `math` inline object | **NO** |
| `R3/olmocr_en_table_663e413d_p1` | `...{"math":"χ²=6·0, p<0·02"}},{"".Replace("Replace","")}," ` | **Spurious extra `}`** + brief token stutter | **NO** |
| `R4/phwr_ko_scan_344_p2` | `...is_header":true}]}]},"rows":` | **Spurious extra `}`** closing `table` before `"rows"` | **NO** |

*(Phase 0's `C1/ja_tategaki_novel` and `C2/ja_tategaki_novel` showed the exact same `...よみがえる。"}]}],"slot_accounting":` spurious-`}` pattern, not a missing comma.)*

---

## 6. Exact Spend Ledger (`bench/spend.jsonl`)

```text
Experiment : T1-16K-RETEST
Calls      : 32 (0 errors, 0 length exhaustions)
Spend      : $0.1494 / $0.25 cap (remaining $0.1006)
  muse-ember-1.1 : 24 calls, $0.0689
  muse-spark-1.3 :  8 calls, $0.0806

Global Ledger:
  Total Spend : $1.3908 / $25.00 (remaining $23.6092)
  Today (UTC) : $1.3908 / $8.00  (remaining $6.6092)
```

---

## 7. Recommendations for Phase 1

1. **Keep `muse-ember-1.1` (`low`, `150 DPI`) + `max_tokens >= 16384` (or compact table serialization)** as the default runtime path. Raising `max_tokens` to `16384` eliminates 100% of truncation failures (`0/32`).
2. **Do NOT switch default to `reasoning_effort=medium` or `220 DPI`.** Once truncation and 1-row banner-header placement are separated, both give `< +0.005` true body-grid delta on `odb_zh_hant` and `~0.01` pt delta on the other 5 dense pages while increasing latency (`medium`), prompt tokens (`+36%` for `220 DPI`), and cost.
3. **Prioritize brace-depth-aware JSON repair + flatter table/inline schema (`E1-COMPACT`)** over model/effort/DPI escalation — all 5/32 failures were spurious extra `}` characters inside deeply nested `PageTranscriptionV1` JSON, and `U+FF0D` fullwidth dash should be folded in evaluation normalization alongside `U+2212`/`U+2013`.
4. **Reserve `muse-spark-1.3` (`low`, `150 DPI`, `16k`) strictly for targeted escalation** (avoid `spark medium` on default paths: `49.2s` p50 and `3.3×` reasoning tokens with no gain over `spark low` on mutually valid pages).

## Reproducibility

- Script: `bench/research/run_t1_16k_retest.py` (`--analyze-only` reproduces all summaries and bootstrap CIs offline from cached JSONs in gitignored `bench/research/raw/hard_page_bench/results_16k/`).
