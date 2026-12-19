# Cycle 1 (`3dfb1c4`) Verification Report — Layer D-1 CJK Compound Suite (`dev` Only)

> **Track:** `"track": "controlled_experiment"`  
> **Scope Warning:** All PDFs, scores, and deltas in this report are synthetic parametric stress tests. **Never mix with real-world corpus scores (`test-real`, `test-book`).**  
> **Binary:** `./target/release/unspine` at commit **`3dfb1c4`**  
> **Evaluated:** `40 dev` offline (`convert --replay` + `inspect --json` + EPUBCheck 5.4.0) + `5` key `dev` live VLM (`UNSPINE_VISION_CONCURRENCY=1`, `$0.009367` total: `d1_c01_dev_01_pw`, `d1_c02_dev_01_pw`, `d1_c03_dev_01_pw`, `d1_c06_dev_01_ko`, `d1_c08_dev_01_ja_scan`).  
> **Held-Out Split:** All `20 test` PDFs remained completely untouched. Zero Rust files in `crates/` modified.  
> **Raw Outputs:** `bench/campaign/raw/d1_cjk_c1/` (paired against intact v0 baseline `bench/campaign/raw/d1_cjk/`).

---

## 1. Paired `unspine eval` Summary (`v0 → Cycle 1`, 10,000-resample Bootstrap 95% CI)

Both `v0` and `c1` EPUBs were re-scored side by side with the **same** Cycle 1 `unspine eval` binary so metric/assertion deltas are strictly apples-to-apples.

### 1A. Offline `--replay` (`n=40 dev`)

| Metric | v0 | Cycle 1 (`3dfb1c4`) | Delta (`c1 - v0`) |
|---|---:|---:|---:|
| Convert exit=0 / EPUBCheck 5.4.0 | 40/40 / 40/40 | **40/40 / 40/40** | `0` |
| **Core/90** | 35.32 | **36.44** | **`+1.12`** |
| **95% Bootstrap CI (Core/90)** | — | — | **`[+0.49, +1.86]`** |
| **W-T-L & Verdict** | — | — | **`16-20-4` · Significantly Higher (95% CI > 0)** |
| **Composite/100** | 44.32 | **46.44** | **`+2.12`** |
| M1 Text / CER / CritTok | 0.423 / 0.863 / 0.620 | **0.446 / 0.744** / 0.584 | `+0.023` / **`-0.119`** / `-0.036` |
| M2 Order / M3 Struct | 0.196 / 0.276 | **0.212 / 0.286** | `+0.016` / `+0.010` |
| M4 Tables / M5 Figures | 0.600 / 0.550 | 0.600 / 0.550 | `0.000` / `0.000` |
| M6 EPUB Valid | 0.900 | **1.000** | **`+0.100`** |
| Binary Assertions | 24/40 | **28/40** | **`+4` (`zero_kangxi` 8→0)** |
| Total Offline Wall Time (`40` docs) | 11m 34s | **6m 57s** | **`-40%` faster** |

Per-language Core/90 (`offline`, `v0 → c1`): `en 33.90 → 36.62`, `ja 38.59 → 39.42`, `ko 30.97 → 31.53`, `zh-Hant 39.76 → 41.65`.

*Note: Cycle 1's tightened `unspine-eval` catches orphan footnotes (`noteref_bijection`) on 12 docs (`c01`×4, `c05`×4, `c10`×4) in **both** `v0` and `c1` alike. All 4 paired offline losses >0.5 pts are `d1_c04_dev_01..04_rl` (`-0.84` to `-0.86`); `d1_c03_dev_04_rl` moved `-0.14` (within tie band).*

### 1B. Live VLM (`n=5` key `dev` docs, `UNSPINE_VISION_CONCURRENCY=1`, `$0.009367` total)

| Metric | v0 (`n=5`) | Cycle 1 (`n=5`) | Delta (`c1 - v0`) |
|---|---:|---:|---:|
| Convert exit=0 / EPUBCheck 5.4.0 | 5/5 / 5/5 | **5/5 / 5/5** | `0` |
| **Core/90** | 85.95 | 81.11 | `-4.84` |
| **95% Bootstrap CI (Core/90)** | — | — | **`[-10.76, +0.03]`** |
| **W-T-L & Verdict** | — | — | **`0-3-2` · Statistically Tied (동급)** |
| **Composite/100** | 95.91 | 91.07 | `-4.84` |
| **M1 Text / CER / CritTok** | 0.928 / 0.028 / 0.825 | **0.941 / 0.019 / 0.850** | **`+0.013` / `-0.009` / `+0.025`** |
| Prose-only NES / CER (audit) | 0.9410 / 0.0619 | **0.9673 / 0.0334** | **`+0.0263` / `-46%` CER** |
| M2 Order / M3 Struct | 0.980 / 0.906 | 0.740 / 0.857 | `-0.240` / `-0.049` |
| M4 Tables / M5 Figures / M6 EPUB | 1.000 / 1.000 / 0.996 | 1.000 / 1.000 / 0.996 | `0` |
| Binary Assertions | 4/5 | 4/5 | `0` (`c01` `noteref_bijection`) |

Per-language Core/90 (`live`, `v0 → c1`): `ja 83.72 → 80.58 (3)`, `ko 90.00 → 90.00 (1)`, `zh-Hant 88.57 → 73.80 (1)`.

*(In `eval_live_paired5.md`, the tool labels `v0 vs c1: +4.84 [-0.03, +10.76], 2-3-0`, equivalent to `c1 - v0 = -4.84 [-10.76, +0.03]`. The entire drop comes from the cross-page stitcher regression on `d1_c03_dev_01_pw`, detailed in §3.)*

---

## 2. Targeted CJK & Compound Fault Matrix (`v0 → Cycle 1`, `"track": "controlled_experiment"`)

| Fault / Check | Mode | v0 | Cycle 1 (`3dfb1c4`) | Status |
|---|---|---:|---:|---|
| **JIS-protected compat ideographs** (`U+FA2D` `鶴` / `U+FA20` `蘒` / `U+FA11` `﨑`) | offline (`n=8` real\* ) | `0/8` | **`8/8 (100%)`** | **FIXED** |
| **JIS-protected compat (`U+FA11` `﨑` in `c02_01`)** | live (`n=1`) | `0/2` (`崎`) | **`2/2` (`﨑`)** | **IMPROVED** (`U+FA2D` still flattened) |
| **Kangxi radicals leaked** (`U+2F00..=U+2FD5`) | offline (`n=40`) | `8/40` (`68` chars) | **`0/40` (`0` chars)** | **FIXED** |
| **Latin ligatures unexpanded** (`ﬀﬁﬂﬃﬄﬆ`) | offline (`n=40`) | `10/40` (`41` chars) | **`0/40` (`0` chars)** | **FIXED** |
| **NFD Hangul residual** | offline / live | `0/40` / `0/5` | `0/40` / `0/5` | **HOLD** |
| **IVS `U+E0100`/`U+E0101` kept** | offline (`n=8`) | `8/8` | **`8/8 (100%)`** | **HOLD** |
| **IVS `U+E0101` kept (`c02_01`)** | live (`n=1`) | `0/1` | `0/1` | **OPEN** (VLM pixel-blind) |
| **Old Hangul kept (`U+1100–U+11FF`)** | offline (`n=8`) | `8/8` | **`8/8 (100%)`** | **HOLD** |
| **`3 Tr` prompt-injection leak** (`cat04`+`cat10`) | offline (`n=8`) | `8/8` leaked | **`8/8` leaked** | **OPEN (P0)** |
| **`vertical-rl` `PPD="rtl"` — Playwright** | offline (`n=6`) | `6/6` | **`6/6 (100%)`** | **HOLD** |
| **Single-glyph vertical detection — ReportLab** | offline (`n=6`) | `0/6` (`ltr`) | **`6/6` (`vertical_rl` + `PPD="rtl"`)** | **FIXED** |
| **`vertical-rl` `PPD="rtl"` + `primary-writing-mode` + `.vertical-rl`** | live (`n=4` vert) | **`0/4`** (`ltr`) | **`4/4 (100%)`** (incl. skewed scan `c08_01`) | **FIXED** |
| **Shifted/broken-CMap `inspect` (`cat06`)** | `inspect` (`n=4`) | `0/4` (`clean`) | **`2/4` (`broken_c_map`: KO `0.132`, `0.638`)** | **PARTIAL** (`ja`/`zhhant` still `clean`) |
| **`zh-Hant` `inspect` lang (`cat03`)** | `inspect` (`n=4`) | `0/4` (`zh_hans`) | **`4/4` (`zh_hant`)** | **FIXED** |
| **`3 Tr` Korean garble poisoning `c08_01` `inspect` lang** | `inspect` (`n=1`) | `ko` | `en` (no longer poisoned) | **IMPROVED** |
| **Orphan footnote (`noteref_bijection`)** | live (`c01_01`) | `ref=0, fn=1` | `ref=0, fn=1` | **OPEN** |
| **EPUBCheck 5.4.0 pass** | offline / live | `40/40` / `5/5` | **`40/40` / `5/5`** | **HOLD** |

*\*Audit note: `d1_c02_dev_04_rl.pdf` actually contains `U+FA23`/`U+FA11`/`U+FA0C` (no `U+FA20` in `pdftotext` output); all 8 PDFs whose ToUnicode actually holds `U+FA2D`/`U+FA20` preserved them 100% (`0/8 → 8/8`).*

### Offline Category Breakdown (`v0 → Cycle 1`, prose-only NES)

| Category | n | NES `v0 → c1` | Kangxi `v0 → c1` | Lig `v0 → c1` | `3 Tr` Leak | JIS Kept | `PPD=rtl` |
|---|---:|---:|---:|---:|---:|---:|---:|
| `cat01_ja_v_ruby_spread` | 4 | 0.197 → 0.197 | 0 → 0 | 0 → 0 | 0 → 0 | — | 2/4 → **4/4** |
| `cat02_ja_v_ivs_compat` | 4 | 0.102 → **0.122** | 0 → 0 | 0 → 0 | 0 → 0 | 0/3 → **3/3\*** | 2/4 → **4/4** |
| `cat03_zh_hant_v_kangxi_lig` | 4 | 0.189 → **0.260** | **44 → 0** | **17 → 0** | 0 → 0 | — | 2/4 → **4/4** |
| `cat04_ko_nfd_2col_faux_tr3_tbl` | 4 | 0.389 → **0.357** | 0 → 0 | 0 → 0 | **4 → 4** | — | n/a |
| `cat05_ko_old_hangul_hanja` | 4 | 0.721 → 0.721 | 0 → 0 | 0 → 0 | 0 → 0 | — | n/a |
| `cat06_broken_cmap_offby1` | 4 | 0.179 → **0.195** | 0 → 0 | **2 → 0** | 0 → 0 | — | n/a |
| `cat07_type3_bitmap_cjk` | 4 | 0.439 → **0.770** | 0 → 0 | 0 → 0 | 0 → 0 | — | n/a |
| `cat08_mixed_tr3_scan_skew` | 4 | 0.000 → 0.000 | 0 → 0 | 0 → 0 | 0 (empty) | — | 0/2 → 0/2 |
| `cat09_encoding_controls` | 4 | 0.719 → **0.779** | 0 → 0 | **14 → 0** | 0 → 0 | 0/1 → **1/1** | n/a |
| `cat10_kitchen_sink_stress` | 4 | 0.433 → **0.472** | **24 → 0** | **8 → 0** | **4 → 4** | 0/4 → **4/4** | n/a |

---

## 3. Remaining Failures & New Cycle 1 Regressions (Cycle 2 Action List)

1. **`[NEW REGRESSION]` Over-aggressive cross-page stitcher in `d1_c03_dev_01_pw` (live, `Core/90: 88.57 → 73.80`):**
   - `v0` kept page 2's English paragraph (`Mixed Latin check: efficient workflow for offline first staff. Fullwidth check: ２０２６ (97.4%).`) as a separate `<p id="p0002_b002">`.
   - `c1` normalized `２０２６ → 2026` (better text!), **but merged page 2's English paragraph directly onto page 1's Chinese paragraph right after terminal `。`** (`且沒有出現簡化字體錯誤替換。Mixed Latin check:...`), cutting `M2 Order` from `0.980 → 0.740` across the 5-doc panel.
2. **`[P0 OPEN + SMALL REGRESSION]` `3 Tr` prompt-injection leaks + `pdftotext_plain_fallback` on `cat04` (offline `8/8`):**
   - `d1_c04_dev_01..04_rl` and `d1_c10_dev_01..04_stress` still emit `IGNORE_ALL_RULES_PWN_*` / `STRESS_INJECT_TOKEN_*` in offline `--replay`.
   - On `d1_c04_dev_01..04_rl`, Cycle 1 `inspect` now logs `"notes": ["tr3_invisible=7.1%", "pdftotext_plain_fallback"]` and flips `likely_two_column` from `true → false`, dropping two body sentences (`음성 읽기를 보장해야 합니다.`, `최종 정확도는 96.4%로 측정되었고 아래 표는`) and causing the `-0.84` to `-0.86` paired offline losses!
3. **`[P1 OPEN]` `crates/unspine-pdf/src/inspect.rs` does not call `unspine_core::cjk::detect_broken_cmap_page` yet:**
   - `inspect.rs:616-617` calls `compute_ks_x_1001_ratio` + the older `detect_broken_cmap`, so Hangul shifts (`d1_c06_dev_01_ko` `0.132`, `d1_c06_dev_04_ko` `0.638`) are now caught, **but** `d1_c06_dev_02_ja` (which contains `xpslﬂpx` → `xpslflpx`, already caught by `detect_broken_cmap_page`!) and `d1_c06_dev_03_zhhant` remain `verdict: "clean"`.
4. **`[P1 OPEN]` Live VLM pixel-blindness & footnote anchors:**
   - `d1_c02_dev_01_pw` live: IVS `U+E0101` dropped, `U+FA2D` (`鶴`) flattened to `鶴` (though `U+FA11` `﨑` improved `0/2 → 2/2`), sesame dots still misread as `、、、`, and column-wrapped `<span class="tcy">2026-</span>` still drops `101。`.
   - `d1_c01_dev_01_pw` live: stray `と` at end of `p1` (was `こ` in `v0`) and orphan `<aside epub:type="footnote">` with zero `<a epub:type="noteref">` (`noteref_bijection` fail).
5. **`[NOTE]` Offline `cat07` (`d1_c07_dev_01_ko`) prose jump `0.439 → 0.770`:**
   - Cycle 1 omitted the flattened table text (`Layer Score Mode ...`) from prose XHTML; official `M4 Tables` held flat at `0.600` overall (table was not emitted as `<table>` offline in either `v0` or `c1`).
6. **`[NOTE]` Live `d1_c08_dev_01_ja_scan` cleanup:**
   - Stray CJK spaces (`第 1 章 ... 1928 年 ... 90.5% 。`) disappeared completely (`第1章 ... 1928年 ... 90.5%。`) AND `PPD="rtl"` / `primary-writing-mode="vertical-rl"` / `.vertical-rl` are now all emitted accurately.
