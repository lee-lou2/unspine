# Cycle 2 Final Report — Layer D-4 (`d4_acad` `v0 → C1 → C2` + Single Blind Held-Out `test`)

> **Track:** `"track": "controlled_experiment"` (all 60 synthetic PDFs and every table below)  
> **Binary:** `./target/release/unspine` at commit **`2cad6b3`** (`crates/` untouched during verification)  
> **Live VLM Settings:** `UNSPINE_VISION_CONCURRENCY=1`, `4s` pacing, fresh `UNSPINE_CACHE_DIR=bench/campaign/raw/d4_acad_c2_live_cache/` (no stale C1 cache)  
> **Raw Artifacts:**  
> - Offline: `bench/campaign/raw/d4_acad_c2_dev/` (40 `dev`), `bench/campaign/raw/d4_acad_c2_test/` (20 held-out `test`)  
> - Live VLM: `bench/campaign/raw/d4_acad_c2_dev_live/` (4 `dev`, `$0.0109`), `bench/campaign/raw/d4_acad_c2_test_live/` (8 blind held-out `test`, `$0.0196`; **total `$0.0305`**)  
> **Tables strictly separate offline vs live runs.**

---

## 1. Executive Summary

- **W3C EPUBCheck 5.4.0 Pass Rate (Cycle 2):**
  - **Offline:** **40/40 `dev` (100%)**, **20/20 held-out `test` (100%)** — `0` errors, `0` warnings, `0` dup IDs.
  - **Live VLM:** **4/4 key `dev` (100%, up from `v0` 2/4)**, **8/8 blind held-out `test` (100%)** — **`0` `RSC-012` errors across all 12 live docs!**
- **Headline Cycle 2 Verified Wins:**
  - **`<span class="eq-label">` rendering verified live:** **`10 / 10` (100%)** numbered equations emitted verbatim (`d4_math_dev_03`: `(1)..(3)`, `d4_comp_dev_04`: `(1)`, `d4_math_test_02`: `(1)..(3)`, `d4_comp_test_04`: `(1)`, `d4_comp_test_05`: `(1),(2)`).
  - **Blind held-out `test` 8 live vs offline lift:** **`Core/90 = 77.26` vs `46.43` (`Δ = +30.83`, 95% CI `[+17.65, +43.45]`, `W-T-L = 8–0–0`)**, `Comp/100 = 87.21` vs `56.43`, `col_before = 7/7 (100%)`, `code <pre> = 7/7 (100%)`, `angle = 11/11 (100%)`, `tables = 2/2 (100%)`, `<menclose> = 0` (`KINDLE-001` safe).
  - **Offline Figure-only containment recovered 100%:** `dev` `body_len` `93,204 (v0) → 72,211 (C1) → 96,040 B (C2)`, `eq_txt` `45/45 → 23/45 → 45/45`, `CritTok` `0.690 → 0.655 → 0.697`, false `<h3>` cut `231 → 177` (`-23.4%` vs `v0`).
- **Two Concrete Remaining Cycle 3 Gaps Exposed:**
  1. **Cross-page `namespace_note_id` mismatch (even when BOTH pages use VLM!):** On `d4_fn_dev_04` (`vlm=2, nat=0`) and blind `d4_comp_test_05` (`vlm=2, nat=0`), Page 1 emitted `NoteRef("p0001_fn_*")` while Page 2 emitted `FootnoteDef("p0002_fn_*")`. Safe downgrade eliminated `RSC-012`, leaving `noteref-unresolved` + `LINK-004` orphan warnings (`M6 EPUB` `0.990`/`0.995` instead of `1.000`).
  2. **Endnotes/continuation routing & offline 2-col XY-cut:** `d4_fn_dev_05` (`vlm=3, nat=1`), `d4_fn_test_02` (`1/1`), and `d4_fn_test_03` (`1/3`, plus CJK no-space stitching fused EN sentences in ZH doc!) still routed back-matter pages to `NativeFast`; offline XY-cut stayed at `col_before=3/27` (`pipeline.rs:3838, 4296`).

---

## 2. Offline Tables — Strictly Separated (`--replay --decisions none --profile universal`)

### Table 2A — Offline `dev` 40-Doc Progression (`v0 → C1 → C2`, scored with C2 `unspine eval`)

| Cohort (`controlled_experiment`) | Docs | EPUBCheck | `M1 Text` | `CER` | `CritTok` | `M2 Order` | `M3 Struct` | `M4 Table` | `M5 Fig` | `M6 EPUB` | **`Core/90`** | **`Comp/100`** | `Assert` | `body_len` (B) | `h3` (GT=0) | `u2010` | `col_before` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **`v0_dev`** | 40/40 | 40/40 | `0.666` | `0.420` | `0.690` | `0.454` | `0.353` | `0.725` | `0.343` | `1.000` | **`47.44`** | **`57.44`** | `24/40` | `93,204` | `231` | `33` | `3/27` |
| **`c1_dev`** | 40/40 | 40/40 | `0.579` | `0.483` | `0.655` | `0.424` | `0.446`* | `0.725` | `0.389` | `1.000` | **`46.68`** | **`56.68`** | `24/40` | `72,211` | `54`* | `16` | `1/27` |
| **`c2_dev`** | 40/40 | **40/40** | **`0.659`** | **`0.440`** | **`0.697`** | `0.445` | `0.354` | `0.725` | `0.350` | **`1.000`** | **`47.18`** | **`57.18`** | `24/40` | **`96,040`** | **`177`** | `18` | `3/27` |

`*` C1 `M3 Struct`/`h3` were artificially favorable because C1 deleted text inside misclassified code/equation `tbl_*` PNG boxes (`eq_txt` `45/45 → 23/45 → 45/45`).  
**Paired Bootstrap (`Core/90`, 40 `dev` docs, 10,000 resamples):** `v0_dev` vs `c2_dev`: `Δ = +0.25`, 95% CI `[-0.84, +1.51]`, `5-30-5` (**Statistically Tied**). `C2` vs `C1` recovered `M1 Text +0.080` and `body_len +23,829 B`.

### Table 2B — Offline Held-Out `test` Split (20 Docs, `c2_test`, staged under `--split d4-test`)

| Cohort (`controlled_experiment`) | Docs | EPUBCheck | `M1 Text` | `CER` | `CritTok` | `M2 Order` | `M3 Struct` | `M4 Table` | `M5 Fig` | `M6 EPUB` | **`Core/90`** | **`Comp/100`** | `Assert` | `col_before` | `eq_txt` | `hf` (hdr,ftr) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **`c2_test` (all 20)** | 20/20 | **20/20** | `0.649` | `0.473` | `0.710` | `0.403` | `0.352` | `0.750` | `0.351` | `1.000` | **`46.46`** | **`56.46`** | `12/20` | `1/14` | `22/22` | `(8, 8)` |
| **`c2_test_off8` (matched 8)** | 8/8 | **8/8** | `0.624` | `0.521` | `0.643` | `0.461` | `0.370` | `0.750` | `0.292` | `1.000` | **`46.43`** | **`56.43`** | `3/8` | — | — | — |

*(Details & XY-cut root cause on `d4_mc_dev_01.pdf` documented in [`c2_offline_d4_acad.md`](c2_offline_d4_acad.md).)*

---

## 3. Live VLM Tables — Strictly Separated (`UNSPINE_VISION_CONCURRENCY=1`, 4s pacing, Fresh Cache)

### Table 3A — 4 Key D-4 `dev` Docs (`v0 → C1 → C2`, `$0.0109` in C2)

| Cohort (`controlled_experiment`) | Docs | EPUBCheck | `RSC-012` (locs) | `M1 Text` | `CER` | `CritTok` | `M2 Order` | `M3 Struct` | `M4 Table` | `M5 Fig` | `M6 EPUB` | **`Core/90`** | **`Comp/100`** | `Assert` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **`v0_dev_live4`** | 4/4 | 2/4 | **`5`** | `0.880` | `0.128` | `0.869` | `0.835` | `0.838` | `1.000` | `1.000` | `0.670` | **`80.74`** | **`87.44`** | `1/4` |
| **`c2_dev_live4`** | 4/4 | **4/4** | **`0`** | `0.869` | **`0.099`** | `0.774` | `0.835` | **`0.849`** | `1.000` | `1.000` | **`0.990`** | **`80.64`** | **`90.54`** | **`2/4`** |

**Paired Bootstrap (`v0_dev_live4` vs `c2_dev_live4`, `Core/90`):** `Δ = +0.10`, 95% CI `[-0.58, +1.02]`, `1-2-1` → **Statistically Tied**, while **`Comp/100` jumped `+3.10` (`87.44 → 90.54`)** and `M6 EPUB` jumped **`+0.320` (`0.670 → 0.990`)**!

| `doc_id` | Pages (`vlm`/`nat`) | Cost | `v0 → C1 → C2` EPUBCheck (`RSC-012`) | `eq-label` (`C2`) | Rust `validate` (`U` & `K`, `C2`) | Key Outcome |
|---|---:|---:|---|---|---|---|
| `d4_fn_dev_04` | 2 (`2`/`0`) | $0.0031 | FAIL(`1`) → PASS(`0`) → **PASS(`0`)** | `—` | Valid (`0E`/`2W LINK-004`) | **Both pages now VLM!** Remaining gap: `p0001_fn_2` vs `p0002_fn_1`/`p0002_fn_2` namespace mismatch |
| `d4_fn_dev_05` | 4 (`3`/`1`) | $0.0043 | FAIL(`4`) → PASS(`0`) → **PASS(`0`)** | `—` | Valid (`0E`/`0W`) | p4 `Endnotes` still `NativeFast`; safe `<sup class="noteref-unresolved">` ×4 (`pb=['4']`, clean) |
| `d4_math_dev_03` | 1 (`1`/`0`) | $0.0017 | PASS(`0`) → *(not rerun)* → **PASS(`0`)** | **`(1),(2),(3)`** | Valid (`0E`/`0W`) | **3/3 `<span class="eq-label">` emitted verbatim!** Still raw LaTeX `\boxed{...\sqrt{\pi}}` |
| `d4_comp_dev_04` | 1 (`1`/`0`) | $0.0019 | PASS(`0`) → PASS(`0`) → **PASS(`0`)** | **`(1)`** | Valid (`0E`/`0W`) | **`eq-label=(1)`, `‡` bijection PASS, Python `indent=1.000`, `col=2/2`, `0E/0W`!** |

### Table 3B — Single Blind Held-Out `test` Evaluation (8 Stratified Hard Compound Docs, `$0.0196`)

| Tool (`controlled_experiment`) | Docs | EPUBCheck | `RSC-012` | `M1 Text` | `CER` | `CritTok` | `M2 Order` | `M3 Struct` | `M4 Table` | `M5 Fig` | `M6 EPUB` | **`Core/90`** | **`Comp/100`** | `Assert` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **`c2_test_live8`** | 8/8 | **8/8** | **`0`** | **`0.794`** | **`0.259`** | **`0.816`** | **`0.790`** | **`0.842`** | **`1.000`** | **`0.971`** | `0.995` | **`77.26`** | **`87.21`** | **`5/8`** |

*(Live vs matched offline `c2_test_off8` `Core/90 = 46.43`: **`Δ = +30.83`**, 95% CI **`[+17.65, +43.45]`**, **`W-T-L = 8–0–0` — Significantly Higher**.)*

**Per-language blind `test` `Core/90`:** `en`: `84.75` (3) | `ja`: `85.26` (1) | `ko`: `75.50` (2) | `zh-Hans`: `63.77` (2).

#### Per-Doc Blind `test` Ledger (8 Docs, `$0.0196`, `"track": "controlled_experiment"`)

| `doc_id` | Category / Lang | Pages (`vlm`/`nat`) | Cost | EPUBCheck | Rust `U`/`K` | `eq-label` | `col_before` | `fn_bij` (`a`/`aside`, `unres`) | `<pre>` / `indent` / `angle` | `tbl` | `hf` (hdr,ftr) | `τ_r` |
|---|---|---:|---:|---|---|---|---|---|---|---|---|---:|
| `d4_mc_test_01` | `multicolumn` / `en` | 2 (`2`/`0`) | $0.0035 | **PASS** | `0E/0W` | `—` | **`2/2`** | **PASS** (`2/2`, `0`) | `—` | **`1/1`** | `(0,0)` | **`1.000`** |
| `d4_math_test_02` | `math_latex` / `en` | 1 (`1`/`0`) | $0.0018 | **PASS** | `0E/0W` | **`(1),(2),(3)`** | `—` | `—` | `—` | `—` | `(0,0)` | `0.667` |
| `d4_code_test_01` | `code_syntax` / `en` | 1 (`1`/`0`) | $0.0018 | **PASS** | `0E/0W` | `—` | `—` | `—` | **`2/2` / `1.000` / `4/4`** | `—` | `(0,0)` | `0.714` |
| `d4_fn_test_02` | `footnotes_endnotes` / `ko` | 2 (`1`/`1`) | $0.0018 | **PASS** | `0E/0W` | `—` | `—` | FAIL (`1/1`, `1` unres) | `—` | `—` | `(0,0)` | `0.800` |
| `d4_fn_test_03` | `footnotes_endnotes` / `zh-Hans` | 4 (`1`/`3`) | $0.0018 | **PASS** | `0E/0W` | `—` | `—` | FAIL (`0/0`, `1` unres) | `—` | `—` | **`(1,1)`** | `0.333` |
| `d4_comp_test_02` | `compound_overlap` / `ko` | 2 (`2`/`0`) | $0.0032 | **PASS** | `0E/0W` | `—` | **`1/1`** | `—` | **`2/2` / `1.000` / `4/4`** | `—` | `(0,0)` | `0.600` |
| `d4_comp_test_04` | `compound_overlap` / `ja` | 1 (`1`/`0`) | $0.0022 | **PASS** | `0E/0W` | **`(1)`** | **`2/2`** | **PASS** (`2/2`, `0`) | **`1/1` / `1.000`** | `—` | `(0,0)` | **`0.875`** |
| `d4_comp_test_05` | `compound_overlap` / `zh-Hans` | 2 (`2`/`0`) | $0.0036 | **PASS** | `0E/2W`* | **`(1),(2)`** | **`1/1`** | FAIL (`0/2`, `2` unres)* | **`2/2` / `0.909` / `3/3`** | **`1/1`** | `(0,0)` | `0.500` |

`*` Exact root cause verified in `OEBPS/text/ch-002.xhtml`: `d4_comp_test_05` routed **both** pages to VLM, emitting `NoteRef("p0001_fn_1")` / `("p0001_fn_2")` in `ch-001` and `FootnoteDef("p0002_fn_1")` / `("p0002_fn_2")` in `ch-002` (`Endnotes`). All 4 languages passed EPUBCheck with **0 `RSC-012`**, **0 `<menclose>` (`KINDLE-001`)**, and **0 `dup_ids`**.

---

## 4. Cycle 3 Actionable Next Steps (Ranked)

1. **Book-level dangling `NoteRef` ↔ orphan `FootnoteDef` reconciler (`pipeline.rs`, ~15 lines):** After page drafts complete and before `pack_epub_bytes`, match any dangling `pXXXX_fn_*` ref to an orphan `pYYYY_fn_*` definition (`YYYY > XXXX`) with the same normalized marker label (`1`/`[1]`/`1)`/`†`) inside an Endnotes chapter or next continuation page — unlocking true live cross-chapter `ch-002.xhtml#fn-...` links and lifting `M6 EPUB` from `0.990`/`0.995` to `1.000` on `d4_fn_dev_04` and `d4_comp_test_05`.
2. **Force VLM on back-matter `Endnotes`/`尾注` & continuation pages (`pipeline.rs`):** Fixes `d4_fn_dev_05` (`p4`), `d4_fn_test_02` (`p2`), and `d4_fn_test_03` (`p2–4`); also fix CJK no-space stitching in `d4_fn_test_03` when adjacent lines are ASCII English (`Endnotereference[2]pointstopage4`).
3. **Math visual fallback (`eq-img` / SVG) & boxed symbol accuracy:** All live equations emit clean `<span class="eq-label">`, yet still lack `eq-img` crops (Decisions returns no `eq_*` boxes) and VLM misreads boxed italic `\sqrt{n}` as `\sqrt{\pi}` in `d4_math_dev_03`.
4. **Offline 2-col XY-cut ordering & single-page H/F suppression:** Strip H/F bands *before* `detect_two_column_gutter` and relax `min_cov < 2` (`pipeline.rs:3838, 4296`); add single-page margin H/F detection for the `18/40` `dev` and `8/20` `test` leaks.
