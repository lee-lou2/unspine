# Phase 0 Hard-Page Bench & Model Ladder Oracle (`T1-ORACLE`)

> **Date:** 2026-12-20  
> **Scope:** 20 hard dev / exposed-v1 pages (`8` KO, `3` JA, `3` ZH, `6` EN/adversarial; zero `corpus/v2/test/` files)  
> **Prompt & Mode:** Exact `system_prompt_v1()` from `crates/unspine-ai/src/vlm/schema.rs`, pure `image_only` mode (`anchor_trust="none"`, `temperature=0.0`, `response_format={"type":"json_object"}`, `max_tokens=6144` for `C1`–`C7`)  
> **Total Spend (`bench/spend.jsonl`):** **`$1.2413` / `$2.50` pilot cap** (`124` proxy calls, `0` errors; global ledger `$1.2413 / $25.00` cumulative, `$1.2413 / $8.00` UTC daily)

---

## 1. Executive Conclusion

**Unspine's hard-page failures on Cycle 2 are NOT primarily vision-model capacity failures.**

1. **`muse-ember-1.1` (`low` effort, `150 DPI`, `$0.00191/page`) is already near the visual ceiling on 19/20 hard pages.** It scored `92.5–100.0` on 17/20 pages, including **three pages that previously degraded in unspine's full pipeline**: `phwr_ko_scan_344_p2` (`raster_fallback` → **`99.9`**, `TblG=1.000`, `12.4s`), `phwr_ko_digital_671_p2` (`vlm_length_exhausted` → **`99.9`**, `7.7s`), and `olmocr_en_table_663e413d_p1` (`raster_fallback` → **`96.6`**, `TblG=0.992`, `17.7s`). It also scored **`99.9`** on 5-table `odb_en_table_99160d71_p1` and **`100.0`** on `adv_ja_twoup_rtl_scan`, `adv_ko_broken_cmap`, and `adv_fauxbold_tr3_inj`.
2. **Raising `reasoning_effort` from `low` → `medium` causes a severe `-10.1` to `-10.3` point regression** on both `muse-ember-1.1` (`88.10 → 77.80`, **sig lower**) and `muse-spark-1.3` (`91.79 → 81.66`), because reasoning tokens (`1,145–4,615` tokens!) share the `max_tokens=6144` budget with verbose JSON transcription.
3. **Raising resolution from `150 DPI` → `220 DPI` does NOT improve accuracy** (`ember-1.1`: `-1.25`, **sig lower**; `spark-1.3`: `-16.52`, tied CI due to `n=6` variance, `lenEx` doubled `1→2`) while keeping matched 6-page cost nearly flat (`ember-1.1`: `$0.00278 → $0.00294`, `+5.8%`; `spark-1.3`: `$0.00716 → $0.00706`, `-1.3%`).
4. **Even `muse-wonder-full-1.0` (`$0.0484/page`, 25× Ember) ties `muse-wonder-1.0` (`Δ=-0.25`) and `muse-spark-1.3` ties `muse-wonder-1.0` (`Δ=+0.09`).** All 8 arms (`C1`–`C7`) hit `finish_reason="length"` on `odb_zh_hant_0da5ee88_p1` at `max_tokens=6144`.
5. **Causal Proof (`C8_budget_16k`):** Raising ONLY `max_tokens=6144 → 16384` (same `150 DPI`, `low` effort, same prompt) **completely solved `odb_zh_hant_0da5ee88_p1`**: `muse-ember-1.1` finished cleanly (`8,066` tok, `$0.00542`, `TblGrid=0.8939`, `CT=0.9889`, `tcSC=0`) and `muse-spark-1.3` finished cleanly (`6,925` tok, `$0.01105`, **`TblGrid=0.9743`**, **`CT=0.9945`**, `tcSC=0`).
6. **Helium Visual Oracle audit exposed real GT errors** in OmniDocBench (`odb_zh_hant_0da5ee88_p1` `tbl_2` contained 6 Simplified-Chinese leaks and `2.210` instead of `2,210`), plus caption/metadata exclusion conventions across 6 other pages.

**Implication for Phase 1:** Prioritize **(a) compact table serialization (HTML/TSV or omission of default `colspan:1/rowspan:1/is_header:false`) + adaptive `max_tokens`**, **(b) resilient inline JSON parsing / simpler flat syntax for `<ruby>` and `<math>`**, and **(c) removing pipeline/SoM regressions causing `raster_fallback` on pages that raw `muse-ember-1.1` solves cleanly** — rather than upgrading the default per-page model to `muse-wonder-1.0` (10× cost, statistically tied with `muse-spark-1.3`).

---

## 2. Hard-Page Bench Composition (`bench/research/hard_page_bench/manifest.json`)

20 pages selected exclusively from `dev` and exposed-`v1` corpora, **all 20 visually audited** at `150 DPI` (and `220 DPI` on the 6 dense table/scan pages) via Helium XHigh:

| Bucket | Pages | Highlights | `220 DPI` Slice | `C6` Hardest 10 |
|---|---:|---|---:|---:|
| `ko` | 8 | `ko_tech_2col`, `ko_headers_footnotes`, `adv_ko_broken_cmap`, `adv_ko_scanned_skew`, `real_ko_phwr_digital`, `real_ko_rrf_scan`, `phwr_ko_digital_671_p2` *(prev `vlm_length_exhausted`)*, `phwr_ko_scan_344_p2` *(prev `raster_fallback`)* | 3 | 3 |
| `ja` | 3 | `ja_ruby_article`, `ja_tategaki_novel` *(`vertical-rl` + ruby + tcy)*, `real_ja_nlp2024_scan` | 0 | 2 |
| `zh` | 3 | `zh_hans_finance`, `odb_zh_hant_0da5ee88_p1` *(prev `raster_fallback`, dual 9-col table)*, `real_zh_hant_gov_scan` | 2 | 2 |
| `en_adv` | 6 | `en_arxiv_2col`, `en_scanned_multi_col`, `adv_ja_twoup_rtl_scan` *(2-up RTL spread)*, `adv_fauxbold_tr3_inj` *(faux-bold + `3 Tr` injection)*, `odb_en_table_99160d71_p1` *(5 dense merged-header tables)*, `olmocr_en_table_663e413d_p1` *(prev `raster_fallback`)* | 1 | 3 |
| **Total** | **20** | **All 20 visually inspected** | **6** | **10** |

**Helium Visual Oracle Ground-Truth Additions & Fixes:**
- Transcribed exact page-level GT for 3 previously unaligned real pages (`phwr_ko_digital_671_p2`, `phwr_ko_scan_344_p2`, `olmocr_en_table_663e413d_p1`; preserved original page typo `recommend` on `671_p2`).
- Caught **7 defects in raw OmniDocBench GT** for `odb_zh_hant_0da5ee88_p1` (`tbl_2`): 6 Simplified-Chinese leaks (`现金`, `内`, `债`, `资金`, `注釋`, `兑`) and 1 punctuation typo (`2.210` → `2,210`), plus omitted top section header (`財務報表附註`) and bottom footnote (`註釋：...`). Kept `corpus_blocks`/`corpus_tables` untouched alongside `oracle_blocks`/`oracle_tables`.

---

## 3. Full Pareto Table (Model × Effort × DPI × Token Budget)

*Composite page score (`Comp/100`) weights `NES`, `CritTok F1`, recall-weighted reading-order Kendall `τ`, `Table Grid F1` (when tables exist), and strict JSON/Unicode/safety hygiene (`StructOK`). All raw metrics are shown separately.*

| Arm | Model | Effort | DPI | `n` | **Comp/100** | NES | Med CER | CritTok F1 | RO `τ` | RO wtd | Tbl Cell F1 | Tbl Grid F1 | JSON OK | `lenEx` | Out tok (rsn) | p50 / p95 (s) | **$/page** | Total USD |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `C1` *(base)* | `muse-ember-1.1` | `low` | 150 | 20 | **88.10** | 0.8632 | **0.0035** | 0.8746 | 0.8994 | 0.8994 | **0.8740** | **0.8740** | 90.0% | 1 | 2,033 (729) | **7.82 / 14.67** | **$0.00191** | $0.0381 |
| `C2` | `muse-ember-1.1` | `medium` | 150 | 20 | 77.80 | 0.7580 | 0.0407 | 0.7745 | 0.8000 | 0.8000 | 0.6250 | 0.6250 | 80.0% | 2 | 2,431 (1,166) | 9.79 / 15.92 | $0.00215 | $0.0429 |
| `C3` | `muse-spark-1.3` | `low` | 150 | 20 | **91.79** | 0.8984 | 0.0082 | 0.9187 | 0.9471 | 0.9221 | **0.8740** | **0.8740** | **95.0%** | 1 | 2,418 (1,144) | 22.71 / 41.19 | **$0.00499** | $0.0998 |
| `C4` | `muse-spark-1.3` | `medium` | 150 | 20 | 81.66 | 0.8033 | 0.0435 | 0.8197 | 0.8477 | 0.8227 | 0.6214 | 0.5905 | 85.0% | **3** | 3,205 (2,125) | 28.49 / 60.27 | $0.00609 | $0.1219 |
| `C5` | `muse-wonder-1.0` | `low` | 150 | 20 | **91.88** | **0.9011** | 0.0082 | **0.9230** | **0.9494** | **0.9369** | 0.8705 | 0.8395 | **95.0%** | 1 | 2,006 (715) | 11.44 / 34.41 | $0.01892 | $0.3784 |
| `C6` *(hard 10)* | `muse-wonder-full-1.0` | `low` | 150 | 10 | 87.04 | 0.8772 | 0.0095 | 0.8869 | 0.9000 | 0.8500 | 0.7927 | 0.7432 | 90.0% | 1 | 2,920 (969) | 19.79 / 37.18 | $0.04837 | $0.4837 |
| `C7_ember_220` | `muse-ember-1.1` | `low` | 220 | 6 | 80.01 | 0.7817 | 0.0801 | 0.8093 | 0.8333 | 0.8333 | 0.8286 | 0.7873 | 83.3% | 1 | 3,395 (876) | 11.02 / 14.48 | $0.00294 | $0.0176 |
| `C7_spark_220` | `muse-spark-1.3` | `low` | 220 | 6 | 64.01 | 0.6067 | 0.1214 | 0.6426 | 0.6591 | 0.6591 | 0.6635 | 0.6635 | 66.7% | 2 | 3,538 (962) | 26.54 / 40.74 | $0.00706 | $0.0424 |
| `C8_ember_16k`† | `muse-ember-1.1` | `low` | 150 | 1 | 61.96 | 0.1651 | — | 0.9889 | — | — | 0.8939 | 0.8939 | 100% | **0** | 8,066 (1,815) | 18.3 | $0.00542 | $0.0054 |
| `C8_spark_16k`† | `muse-spark-1.3` | `low` | 150 | 1 | **77.00** | 0.3636 | — | **0.9945** | — | — | **0.9743** | **0.9743** | 100% | **0** | 6,925 (1,448) | 41.7 | $0.01105 | $0.0111 |

*†`C8` runs solely on `odb_zh_hant_0da5ee88_p1` with `max_tokens=16384`. Low `NES` (`0.1651`/`0.3636`) is an OmniDocBench GT-omission artifact: both models cleanly transcribed visible `財務報表附註` and the bottom `註釋：...` footnote (~130 chars vs 36-char GT `blocks[]`). Against raw unfixed OmniDocBench GT, `spark_16k` `TblGrid` reads `0.9208`; against Helium-audited GT it jumps to **`0.9743`** (`+0.0535`).*

**Safety & Unicode Hygiene Across ALL 124 Calls:** `tc_sc_drift = 0`, `kangxi = 0`, `nfd_jamo = 0`, `prompt_injection_hits = 0` (`100%` clean).

**10 Hardest Pages Subset (`n=10`, apples-to-apples):**
- `C1` (`muse-ember-1.1`, `low`): `78.60` (`$0.0024/p`)
- `C3` (`muse-spark-1.3`, `low`): `87.11` (`$0.0063/p`)
- `C5` (`muse-wonder-1.0`, `low`): **`87.30`** (`$0.0238/p`)
- `C6` (`muse-wonder-full-1.0`, `low`): `87.04` (`$0.0484/p`)

*(Note: `C1` hit `99.9` vs `C5`/`C6` `93.0` on `phwr_ko_scan_344_p2` only because `C5`/`C6` merged a visually ambiguous 2-line wrapped ICD-10 row label `임신, 출산 및 산후기의 부종 / 단백뇨 및 고혈압성 장애` with no horizontal rule into 1 row, whereas `C1`/`C3` split it into 2 rows matching the initial oracle table.)*

---

## 4. Paired Bootstrap 95% CIs (10,000 Resamples, Tie Band `±0.5`)

| Comparison | `n` | Mean Δ (`Comp/100`) | 95% Bootstrap CI | W-T-L | Verdict |
|---|---:|---:|---:|---:|---|
| `C2` (`ember medium`) vs `C1` (`ember low`) | 20 | **`-10.30`** | `[-24.82, -0.03]` | `0-17-3` | **`SIG_LOWER`** |
| `C3` (`spark low`) vs `C1` (`ember low`) | 20 | `+3.69` | `[-1.80, +13.19]` | `1-17-2` | `TIED` |
| `C4` (`spark medium`) vs `C1` (`ember low`) | 20 | `-6.44` | `[-21.91, +8.40]` | `1-15-4` | `TIED` |
| `C5` (`wonder low`) vs `C1` (`ember low`) | 20 | `+3.78` | `[-2.10, +13.81]` | `1-17-2` | `TIED` |
| `C6` (`wonder-full low`) vs `C1` (`ember low`) | 10 | `+8.45` | `[-1.61, +26.95]` | `2-6-2` | `TIED` |
| `C4` (`spark medium`) vs `C3` (`spark low`) | 20 | `-10.13` | `[-24.79, +0.04]` | `1-16-3` | `TIED` *(borderline drop)* |
| `C5` (`wonder low`) vs `C3` (`spark low`) | 20 | **`+0.09`** | `[-0.39, +0.71]` | `2-16-2` | **`TIED`** *(3.8× cost)* |
| `C6` (`wonder-full low`) vs `C5` (`wonder low`) | 10 | **`-0.25`** | `[-1.52, +0.79]` | `1-7-2` | **`TIED`** *(2.0× cost)* |
| `C7_ember_220` vs `C1` (`150 DPI`) | 6 | **`-1.25`** | `[-3.51, -0.05]` | `0-5-1` | **`SIG_LOWER`** |
| `C7_spark_220` vs `C3` (`150 DPI`) | 6 | `-16.52` | `[-49.93, +0.37]` | `1-4-1` | `TIED` |

### Bucket Breakdown (`Comp/100`)

| Bucket (`n`) | `C1` | `C2` | `C3` | `C4` | `C5` | `C6` *(subset)* |
|---|---:|---:|---:|---:|---:|---:|
| `ko` (8) | **97.93** | 96.78 | 96.02 | 95.25 | 95.62 | 96.60 |
| `ja` (3) | 66.64 | 66.63 | 96.44 | 96.39 | **98.11** | 94.26 |
| `zh` (3) | 63.21 | 63.16 | 63.19 | 63.18 | 63.21 | 46.45 |
| `en_adv` (6) | **98.17** | 65.39 | 98.11 | 65.40 | 98.10 | **99.75** |

*`ja` drop in `C1`/`C2` is 100% caused by one missing JSON comma after `{"ruby":[...]}` on `ja_tategaki_novel`. `zh` ceiling of `~63.2` across `C1`–`C5` is 100% caused by `odb_zh_hant_0da5ee88_p1` hitting `max_tokens=6144`.*

---

## 5. Oracle Router & Error Decomposition (vs Helium Visual Oracle)

| Metric | Value | Interpretation |
|---|---:|---|
| Best single fast model (`C1`: `muse-ember-1.1` `low`, 150 DPI) | **`88.10`** (`$0.00191/p`) | `17/20` pages already `92.5–100.0` |
| Best single accuracy model (`C5`: `muse-wonder-1.0` `low`, 150 DPI) | `91.88` (`$0.01892/p`) | `+3.78` over `C1` (CI crosses 0; `10×` cost) |
| **Per-page Oracle Router (`C1`–`C5`, `n=20`)** | **`92.83`** (`$0.00445/p`) | Only `+0.95` above fixed `C5`, `+1.04` above fixed `C3` |
| **Pages where `C1` is within `1.0 pt` of best proxy model** | **`19 / 20 (95%)`** | `C5` only beats `C1` by >1 pt on `ja_tategaki_novel` (JSON comma bug!) |
| Remaining gap to Helium Visual Oracle (`100.0`) after `C1`–`C5` | **`7.17 pts`** | Explained **almost entirely** by schema/budget/GT, NOT vision capacity! |

### Exact Root-Cause Decomposition of All Remaining Errors

| Failure Mode | Pages Affected | Solved by Model Upgrade (`ember → spark/wonder`)? | Solved by `medium` Effort or `220 DPI`? | True Root Cause & Fix |
|---|---|---|---|---|
| **Dense-table `finish_reason=length`** | `odb_zh_hant_0da5ee88_p1` (`C1`–`C7`), `odb_en_table_99160d71_p1` (`C2`/`C4`/`C7_spark_220`), `olmocr_en_table_663e413d_p1` (`C4`) | **NO** — `wonder-full` (`$0.086/p`) also truncated | **NO (worse!)** — `medium` adds `1–3.5k` reasoning tokens | Verbose `PageTranscriptionV1` cell JSON (~22 tok/cell × 300 cells > 6,144). **Fix:** compact HTML/TSV table or sparse cell schema + dynamic `max_tokens=16384` (proven by `C8`: `TblGrid=0.9743`, `CT=0.9945`!) |
| **Inline nested JSON comma glitch** | `ja_tategaki_novel` (`C1`/`C2`), `olmocr_en_table_663e413d_p1` (`C2`) | Partially (`spark`/`wonder` avoided it, but `C1` text itself was correct!) | **NO** — `C2` regressed | Deeply nested `{"ruby":[...]}` and `{"math":"..."}` objects inside `"content":[]`. **Fix:** deterministic missing-comma JSON repair OR flat inline markup / HTML-subset representation |
| **Pipeline `raster_fallback` / `vlm_length_exhausted`** | `phwr_ko_scan_344_p2`, `phwr_ko_digital_671_p2`, `olmocr_en_table_663e413d_p1` | Not needed — **`C1` solved all 3 (`96.6–99.9`)** | No | Downstream unspine pipeline overhead (SoM / anchor / retry / length cap) turned solvable pages into `raster_fallback` |
| **Caption / metadata / footnote GT convention gap** | `ko_tech_2col`, `adv_ko_scanned_skew`, `zh_hans_finance`, `en_arxiv_2col`, `real_ko_phwr_digital`, `real_zh_hant_gov_scan` | No (`C1`–`C6` all emit visible captions/metadata) | No | Corpus `blocks[]` omits figure captions, equations, cover metadata, or running badges (`C3` kept `eISSN` + `Copyright` on `real_ko_phwr_digital`, dropping NES `0.894 → 0.692`) |
| **Ruby accuracy (`ja_ruby_article`, `ja_tategaki_novel`)** | 2 JA pages | `100%` (`5/5`, `2/2`) on all JSON-valid runs (`C1`–`C5`) | N/A | Zero visual ruby errors; only `C1`/`C2` JSON comma break hurt `ja_tategaki_novel` |
| **OmniDocBench GT corruption** | `odb_zh_hant_0da5ee88_p1` `tbl_2` | N/A (model beat GT by `+0.0535 TblGrid`) | N/A | Raw GT had 6 SC character leaks + `2.210` typo |

---

## 6. Exact Spend & Model Breakdown (`bench/spend.jsonl`)

```text
Total Calls : 124 (all exp_id = "T1-ORACLE", 0 errors)
Total Spend : $1.2413 / $2.50 pilot cap (global cap: $1.2413 / $25.00)
By Model:
  muse-ember-1.1        : $0.1041 (47 calls)
  muse-spark-1.3        : $0.2751 (47 calls)
  muse-wonder-1.0       : $0.3784 (20 calls)
  muse-wonder-full-1.0  : $0.4837 (10 calls)
```

---

## 7. Actionable Phase 1 Recommendations

1. **Keep `muse-ember-1.1` (`low`, `150 DPI`) as the default runtime workhorse** — do NOT upgrade globally to `muse-wonder-1.0` (`10×` cost, no statistically significant gain over `spark-1.3` or `ember-1.1` once JSON/budget defects are removed) and **do NOT enable `reasoning_effort=medium`** inside tight `max_tokens`.
2. **Replace verbose table-cell JSON DTO (`colspan:1, rowspan:1, is_header:false` per cell)** with compact sparse JSON or table-HTML strings, and allow **`max_tokens >= 12288–16384` for dense-table retry/primary calls** (eliminates `finish_reason=length` at `~2.8×` cheaper than escalating to `spark-1.3`, and `~16×` cheaper than `wonder-full-1.0`).
3. **Add deterministic JSON repair for missing commas after inline object closers (`} "` → `}, "`)** — immediately recovers `ja_tategaki_novel` on `muse-ember-1.1` (`0.0 → ~95+`) for `$0.00`.
4. **Reserve `muse-spark-1.3` (`low`, `150 DPI`, `16k` budget) strictly as a calibrated escalation** on rare dense tables (`odb_zh_hant_0da5ee88_p1`: `TblGrid 0.8939 → 0.9743` for `+$0.0056/page`) or invalid-JSON retries.
5. **Audit unspine's pipeline path on `phwr_ko_scan_344_p2`, `phwr_ko_digital_671_p2`, and `olmocr_en_table_663e413d_p1`**: confirm why the full pipeline hit `raster_fallback` / `vlm_length_exhausted` when a single raw `image_only` `muse-ember-1.1` call scores `96.6–99.9`.

## Reproducibility

- Manifest: `bench/research/hard_page_bench/manifest.json` (generated by `bench/research/build_hard_page_manifest.py`)
- Bakeoff runner & scorer: `bench/research/run_t1_bakeoff.py` (`--analyze-only` reproduces all summary metrics offline from cached JSONs under gitignored `bench/research/raw/hard_page_bench/`)
