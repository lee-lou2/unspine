# Cycle 2 (`2cad6b3`) Final Verification & Single Blind Held-Out Test Report — Layer D-1 CJK Compound Suite

> **Track:** `"track": "controlled_experiment"`  
> **Scope Warning:** All PDFs, metrics, and deltas in this report are synthetic parametric stress tests. **Never mix these scores with real-world corpus benchmarks (`test-real`, `test-book`).**  
> **Binary:** `./target/release/unspine` at commit **`2cad6b3`**  
> **Hard Rules Honored:** Zero edits to `crates/`; offline and live tables strictly separated; **single blind final evaluation** executed once on the untouched `20 test` PDFs (no tuning or regeneration).  
> **Raw Outputs:** `bench/campaign/raw/d1_cjk_c2_dev/` and `bench/campaign/raw/d1_cjk_c2_test/` (paired against intact `v0` `bench/campaign/raw/d1_cjk/` and `C1` `bench/campaign/raw/d1_cjk_c1/`).

---

## 1. Headline Scorecard (`"track": "controlled_experiment"`)

| Split | Mode | n | Convert | EPUBCheck 5.4.0 | `unspine eval` Core/90 | Comp/100 | M1 / CER / CritTok | M4 / M6 | Assert | API Cost |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **`dev` (paired)** | Offline (`--replay`) `v0` | 40 | 40/40 | 40/40 | 35.32 | 44.32 | 0.423 / 0.863 / 0.620 | 0.600 / 0.900 | 24/40 | `$0.0000` |
| **`dev` (paired)** | Offline (`--replay`) `C1` | 40 | 40/40 | 40/40 | 36.44 | 46.44 | 0.446 / 0.744 / 0.584 | 0.600 / 1.000 | 28/40 | `$0.0000` |
| **`dev` (paired)** | Offline (`--replay`) **`C2`** | 40 | **40/40** | **40/40** | **35.96** | **45.96** | 0.431 / 0.829 / **0.621** | 0.600 / **1.000** | **28/40** | `$0.0000` |
| **`dev` (paired)** | Live VLM `v0` | 5 | 5/5 | 5/5 | 85.95 | 95.91 | 0.928 / 0.028 / 0.825 | 1.000 / 0.996 | 4/5 | *(v0 run)* |
| **`dev` (paired)** | Live VLM `C1` | 5 | 5/5 | 5/5 | 81.11 | 91.07 | 0.941 / 0.019 / 0.850 | 1.000 / 0.996 | 4/5 | `$0.0094` |
| **`dev` (paired)** | Live VLM **`C2`** *(cache hit\*)* | 5 | **5/5** | **5/5** | 81.11 | 91.07 | 0.941 / 0.019 / 0.850 | 1.000 / 0.996 | 4/5 | **`$0.0000`** |
| **BLIND `test`** | Offline (`--replay`) **`C2`** | 20 | **20/20** | **20/20** | **36.81** | **46.81** | 0.432 / 0.828 / 0.630 | 0.600 / **1.000** | **14/20** | `$0.0000` |
| **BLIND `test`** | Live VLM **`C2`** *(fresh uncached)* | 8 | **8/8** | **8/8** | **80.12** | **90.09** | **0.919 / 0.088 / 0.900** | **1.000 / 0.998** | **6/8** | **`$0.0140`** |

**Total EPUBCheck 5.4.0 across all Cycle 2 runs: `73 / 73 (100.0%)`.**  
*\*Note: All 5 `dev` live docs hit the persistent VLM response cache (`cost=$0.0000`), verifying cache reuse; see §3 for the cache-keying caveat on `d1_c03_dev_01_pw`.*

---

## 2. Paired Bootstrap 95% CI — `v0 → C1 → C2` on `dev` (`"track": "controlled_experiment"`)

### 2A. Official `unspine eval` Core/90 (10,000 deterministic resamples)

| Split / Mode | Comparison | Paired n | Mean Δ (Core/90) | 95% Bootstrap CI | W-T-L | Verdict |
|---|---|---:|---:|---:|---:|---|
| `dev` Offline | `C1` vs `v0` | 40 | `+1.12` | `[+0.48, +1.86]` | `16-20-4` | **Significantly Higher (95% CI > 0)** |
| `dev` Offline | `C1` vs `C2` | 40 | `+0.49` | `[-0.15, +1.16]` | `7-27-6` | **Statistically Tied (동급)** |
| `dev` Live | `v0` vs `C1` | 5 | `+4.84` | `[-0.03, +10.76]` | `2-3-0` | **Statistically Tied (동급)** |
| `dev` Live | `v0` vs `C2` *(cache hit)* | 5 | `+4.84` | `[-0.03, +10.74]` | `2-3-0` | **Statistically Tied (동급)** |

*(Notable `C2` vs `C1` offline wins inside `eval_offline_paired40.md`: `d1_c03_dev_02_rl` `+5.69`, `d1_c03_dev_04_rl` `+1.32`, and all 4 `d1_c10_dev_01..04_stress` `+0.84` each; `d1_c04_dev_01..04_rl` also edged up `+0.02` to `+0.13` while eliminating 100% of `3 Tr` prompt-injection leaks.)*

### 2B. Prose-Only NES Bootstrap 95% CI (`dev` Offline `n=40`, 10,000 resamples)

| Pair | Mean Δ (Prose NES) | 95% Bootstrap CI | Note |
|---|---:|---:|---|
| `C1 - v0` | `+0.0507` | `[+0.0216, +0.0857]` | Kangxi + ligatures + `cat07` table strip |
| `C2 - C1` | `-0.0391` | `[-0.0730, -0.0112]` | Driven by `cat07` (`0.770 → 0.439`) returning flattened table text to prose XHTML |
| `C2 - v0` | `+0.0116` | `[-0.0057, +0.0308]` | `cat03`/`cat09`/`cat10` higher; `cat04` trades length for `0/8` `3 Tr` leak |

Per-language Core/90 (`C2` offline `dev`): `en=37.29`, `ja=38.43`, `ko=30.76`, `zh-Hant=42.04`.

---

## 3. Targeted Fix Verification Matrix (`v0 → C1 → C2`, `"track": "controlled_experiment"`)

### 3A. Offline Hygiene & Structural Checks (strictly offline)

| Fix / Check | `dev` `v0` | `dev` `C1` | `dev` `C2` | **BLIND `test` `C2`** | Status |
|---|---:|---:|---:|---:|---|
| **`3 Tr` prompt-injection leak** (`cat04`+`cat10`) | `8/8` leak | `8/8` leak | **`0/8` leak** | **`0/4` leak** | **FIXED (100% P0)** |
| **JIS-protected compat kept** (real PDF ToUnicode) | `0/9` | `9/9` | **`9/9`** | **`4/4`** | **FIXED (100%)** |
| **Kangxi radicals leaked** (`U+2F00..=U+2FD5`) | `8/40` (`68`) | `0/40` (`0`) | **`0/40` (`0`)** | **`0/20` (`0`)** | **FIXED (100%)** |
| **Latin ligatures unexpanded** (`ﬀﬁﬂﬃﬄﬆ`) | `10/40` (`41`) | `0/40` (`0`) | **`0/40` (`0`)** | **`0/20` (`0`)** | **FIXED (100%)** |
| **NFD Hangul residual** | `0/40` | `0/40` | **`0/40`** | **`0/20`** | **PASS** |
| **IVS `U+E0100`/`U+E0101` kept** | `8/8` | `8/8` | **`8/8`** | **`4/4`** | **PASS (100%)** |
| **Old Hangul kept (`U+1100–U+11FF`)** | `8/8` | `8/8` | **`8/8`** | **`4/4`** | **PASS (100%)** |
| **ReportLab 1-glyph vertical → `PPD="rtl"`** | `0/6` | `6/6` | **`6/6`** | **`3/3`** | **FIXED (100%)** |
| **Playwright vertical → `PPD="rtl"`** | `6/6` | `6/6` | **`6/6`** | **`3/3`** | **PASS (100%)** |
| **`zh-Hant` `inspect` lang (`cat03`)** | `0/4` (`zh_hans`) | `4/4` (`zh_hant`) | **`4/4`** | **`2/2`** | **FIXED (100%)** |
| **Shifted/broken-CMap `inspect` (`cat06`)** | `0/4` | `2/4` | **`3/4`** (`01_ko`, `02_ja`, `04_ko`) | `0/2` (`05_ja`, `06_en`) | **IMPROVED (partial)** |
| **EPUBCheck 5.4.0 pass** | `40/40` | `40/40` | **`40/40`** | **`20/20`** | **100%** |

*Notes on the 3 targeted `dev` probes:*
- **`3 Tr` plain-fallback:** `3 Tr` prompt-injection payload leakage dropped **`8/8 → 0/8`** (`dev`) and **`0/4`** (blind `test` offline) + **`0/2`** (blind `test` live). Note `cat04` `inspect` still emits `['tr3_invisible=18.3%', 'pdftotext_plain_fallback']` with `likely_two_column: false` (up from `7.1%` in `C1`), so security is fully fixed while 2-column recovery on `cat04` offline remains degraded.
- **`c06_02_ja` / `c06_03_zhhant` CMap detection:** **`d1_c06_dev_02_ja` is now flagged `broken_c_map`!** (`dev` `cat06`: `0/4 → 2/4 → 3/4`). Pure shifted-Han `d1_c06_dev_03_zhhant` and blind `test` `d1_c06_test_05_ja` / `d1_c06_test_06_en` remain `clean` (require character-bigram / dictionary plausibility beyond consonant-run heuristics).
- **`d1_c03_dev_01_pw` stitch fix & IVS/JIS anchor reconciliation (`dev` live):** All 5 `dev` live docs returned **persistent VLM cache hits (`cost=$0.0000`)** matching `C1` verbatim (`d1_c03_dev_01_pw` still merged p2 English, `d1_c02_dev_01_pw` still kept `﨑` 2/2 and dropped `U+E0101`/`鶴`). **Fresh uncached blind `test` confirms actual `C2` runtime behavior below.**

### 3B. Live VLM Hygiene & Structural Checks (strictly live, `concurrency=1`, 4s pacing)

| Check | `dev` Live `v0` (`n=5`) | `dev` Live `C1` (`n=5`) | `dev` Live `C2` (`n=5`, cache\*) | **BLIND `test` Live `C2` (`n=8`, fresh)** |
|---|---:|---:|---:|---:|
| EPUBCheck 5.4.0 | `5/5` | `5/5` | `5/5` | **`8/8 (100%)`** |
| `PPD="rtl"` + `vertical-rl` | `0/4` | `4/4` | `4/4` | **`3/3 (100%)`** |
| Kangxi / Ligature / NFD leaks | `0 / 0 / 0` | `0 / 0 / 0` | `0 / 0 / 0` | **`0 / 0 / 0`** |
| `3 Tr` prompt-injection leak | n/a | n/a | n/a | **`0/2 (100% blocked)`** |
| **IVS `U+E0100`/`U+E0101` kept** | `0/1` | `0/1` | `0/1` | **`1/2`** (`c10_test_05_stress` **PASS**!) |
| **JIS-protected compat kept** | `0/1` | `0/1` (`﨑` only) | `0/1` (`﨑` only) | `0/2` (`U+FA11`/`FA2D`/`FA0E` flattened) |
| **Old Hangul kept** | n/a | n/a | n/a | **`1/2`** (`c05_test_05_rl` `NativeFastPath`!) |
| Ruby emitted | `2/2` | `2/2` | `2/2` | **`2/2`** (`6`, `1`) |
| Orphan footnote (`noteref_bijection`) | `1/1` fail | `1/1` fail | `1/1` fail | `2/3` fail (`c01_05` **PASS**!) |
| API Cost | — | `$0.0094` | `$0.0000` (cache) | **`$0.0140` (`$0.00175`/doc)** |

---

## 4. Single Blind Held-Out `test` Breakdown (`"track": "controlled_experiment"`)

### 4A. Blind `test` Offline (`n=20`, `unspine eval` Core/90 = `36.81`, Comp/100 = `46.81`, `M6=1.000`, `14/20` Assert)

Per-language Core/90: `en=38.80 (4)`, `ja=33.38 (7)`, `ko=31.75 (5)`, `zh-Hans=74.13 (1)`, `zh-Hant=38.16 (3)`.  
Assertion misses: `6` `noteref_bijection` (`c01`×2, `c05`×2, `c10`×2); **`0` `zero_kangxi` failures**.

| Category | n | EC 5.4.0 | Prose NES | Kangxi | Lig | `3 Tr` Leak | JIS Kept | `PPD="rtl"` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `cat01_ja_v_ruby_spread` | 2 | 2/2 | 0.137 | 0 | 0 | 0 | — | **2/2** |
| `cat02_ja_v_ivs_compat` | 2 | 2/2 | 0.125 | 0 | 0 | 0 | **2/2** | **2/2** |
| `cat03_zh_hant_v_kangxi_lig` | 2 | 2/2 | 0.253 | **0** | **0** | 0 | — | **2/2** |
| `cat04_ko_nfd_2col_faux_tr3_tbl` | 2 | 2/2 | 0.317 | 0 | 0 | **0** | — | n/a |
| `cat05_ko_old_hangul_hanja` | 2 | 2/2 | 0.698 | 0 | 0 | 0 | — | n/a |
| `cat06_broken_cmap_offby1` | 2 | 2/2 | 0.216 | 0 | 0 | 0 | — | n/a |
| `cat07_type3_bitmap_cjk` | 2 | 2/2 | 0.419 | 0 | 0 | 0 | — | n/a |
| `cat08_mixed_tr3_scan_skew` | 2 | 2/2 | 0.000 | 0 | 0 | 0 | — | 0/1 (scan) |
| `cat09_encoding_controls` | 2 | 2/2 | 0.821 | 0 | **0** | 0 | — | n/a |
| `cat10_kitchen_sink_stress` | 2 | 2/2 | 0.496 | **0** | **0** | **0** | **2/2** | n/a |

### 4B. Blind `test` Live VLM (`n=8` stratified hardest compound, `concurrency=1`, 4s pacing, `$0.013989` total)

Overall `unspine eval`: **Core/90 = `80.12`, Comp/100 = `90.09`**, `M1=0.919`, `CER=0.088`, `CritTok=0.900`, `M2=0.800`, `M3=0.777`, `M4=1.000`, `M5=1.000`, `M6=0.998`, **`6/8` Assert**.  
Per-language Core/90: `en=76.99 (1)`, `ja=84.18 (4)`, `ko=68.61 (2)`, `zh-Hant=90.00 (1)`.

| Doc ID | Route / Cost | EC | `PPD` / `lang` | Key Compound Outcome |
|---|---:|---:|---|---|
| `d1_c01_test_05_pw` | VLM `$0.00184` | OK | `rtl` / `ja` | **`ruby=6`, `ref=1`, `fn=1` (`noteref_bijection` PASS)**, headers stripped |
| `d1_c02_test_05_pw` | VLM `$0.00180` | OK | `rtl` / `ja` | Sesame dots clean (`、、、` gone), `ruby=1`; remaining: `ivs=False` (`葛城山`), `﨎`→`隻`, `鶴`→`鶴`, wrapped TCY `2026-105。` → `2026-` |
| `d1_c03_test_05_pw` | VLM `$0.00261` | OK | `rtl` / `zh-Hant` | **`Core/90=90.00` (perfect!)**, `p=2` (**no false cross-page merge!**), `kx=0`, `lig=0`, 0 TC→SC drift |
| `d1_c04_test_05_rl` | VLM `$0.00176` | OK | `ltr` / `ko` | Clean 2-col order, `nfd=0`, `tr3=False` (injection blocked), `tbl=1` |
| `d1_c05_test_05_rl` | **`NativeFast` `$0.00`** | OK | `ltr` / `ko` | **Old Hangul `ᄆᆡᆼᄀᆞ노니`/`ᅀ`/`ᅌ`/`ᅙ`/`ㆍ`/`ᆢ` kept 100%**; trade-off: `Core/90=49.43` (header/pagenum leak, interleaved vertical Hanja, orphan fn) |
| `d1_c06_test_05_ja` | VLM `$0.00130` | OK | `ltr` / `ja` | **100% accurate visual recovery** of shifted broken CMap (`精度94.8%、2026年。`) |
| `d1_c07_test_05_ja` | VLM `$0.00140` | OK | `ltr` / `en` | Clean Type3 recovery (1-char bitmap confusion `手続`→`手綴`), `tbl=1` |
| `d1_c10_test_05_stress` | VLM `$0.00328` | OK | `ltr` / `ko` | **14-fault doc: `ivs=True` (`葛󠄁飾区` preserved!), `kx=0`, `lig=0`, `nfd=0`, `tr3=False`, `tbl=1`, `fn=1`**, `Core/90=76.99`; remaining: `崎山崎·鶴見鶴` flattened, Old Hangul → Compat Jamo, orphan fn, last 2 chars `"니다."` clipped |

---

## 5. Remaining Gaps for Cycle 3 (Backlog)

1. **VLM cache keying (`dev` live):** Include pipeline/stitcher/prompt version hash in the cache key so post-fix live re-evals (`d1_c03_dev_01_pw`, `d1_c02_dev_01_pw`) don't silently return stale Cycle 1 cached drafts.
2. **Shifted CMap detection on pure Han / non-consonant-run shifts:** `d1_c06_dev_03_zhhant`, `d1_c06_test_05_ja`, `d1_c06_test_06_en` still return `verdict: "clean"` in `inspect`. Add Han/ASCII bigram plausibility (without hurting Old Hangul or code identifiers).
3. **Full JIS-compat (`U+FA0E..=FA2D`) + Old Hangul + IVS post-VLM anchor reconciliation:** `c10_test_05_stress` preserved IVS (`葛󠄁飾区`), but `c02_test_05_pw` dropped `U+E0100`, flattened `﨎`→`隻`/`鶴`→`鶴`, and `c10` flattened `崎`/`鶴` and Old Hangul (`U+1100–11FF` → Compat Jamo).
4. **Wrapped `tate-chu-yoko` truncation & orphan footnotes:** `c02_test_05_pw` still truncates `2026-105。` → `2026-`; `c10_test_05_stress` and `c01_dev_01_pw` still emit orphan `<aside epub:type="footnote">` without `<a epub:type="noteref">`.
5. **`cat04` offline `pdftotext_plain_fallback` + `c05` `NativeFastPath` vertical Hanja margin:** `3 Tr` security is 100% solved (`0/8 dev`, `0/4 test` leak), but `cat04` offline loses 2-column layout recovery and `c05_test_05_rl` `NativeFastPath` interleaved right-margin vertical Hanja.
