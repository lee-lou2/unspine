# Cycle 2 Offline Evaluation — Layer B (`dev` + Blind Frozen `test`)

**Date:** 2026-12-20  
**Binary evaluated:** `./target/release/unspine` at commit `2cad6b3` (zero `crates/` edits, zero live VLM calls, API keys stripped from subprocess env)  
**Lockfile status:** `corpus/campaign/FROZEN_CAMPAIGN_B.sha256` verified **`346/346 OK`** (`0` mismatches, `0` untracked files in `test/`) before `dev`, before `test`, and after `test`.  
**Blind discipline:** Single offline pass on all `173` frozen `test` docs (`1,246` pages); aggregates only reported below.

---

## 1. Executive Verdict

- **Stability & EPUB Validity (all `349` docs / `2,487` pages):** **`176/176` `dev` + `173/173` blind `test` = `349/349` (`100.0%`) exit `0`**, **`349/349` (`100.0%`) Tier-A pass**, and **`349/349` (`100.0%`) W3C EPUBCheck 5.4.0 pass**.
- **Hygiene (all `349` docs):** **`0`** NFD Hangul jamo leaks, **`0`** Kangxi radical leaks, **`0`** PUA/`U+FFFD` leaks, **`0`** `{{FIGURE:...}}` placeholder leaks, **`0`** duplicate page-1 title headings, **`0`** `H1 -> H3` jumps (down from `29/176` in v0), **`0`** empty chapters (down from `16/176` in v0).
- **Overall Official Rust `unspine eval` (`dev` paired `v0 → C2`, `n=176`, 10,000-iter paired bootstrap):**
  - `Core/90`: **`37.60 → 37.81` (`Δ = +0.21`, 95% CI `[-0.28, +0.73]`, W-T-L `28-129-19`) → Statistically Tied (동급)**
  - `Comp/100`: **`47.40 → 47.58`**
  - Blind `test` (`n=173`): **`Core/90 = 37.25`, `Comp/100 = 47.05`** (closely matches `dev`, no overfitting).
- **Clear Cycle 2 Wins (statistically significant on `dev`):**
  - **2-col XY-cut reading order:** `M2 Order` **`0.137 → 0.170`**, Python `kendall_tau_weighted` **`0.0893 → 0.1058` (`+0.0166`, CI `[+0.0080, +0.0261]`)**, digital **`0.1989 → 0.2357` (`+0.0369`, CI `[+0.0190, +0.0577]`)**, KO PHWR digital **`0.2683 → 0.3939` (`+0.1255`, CI `[+0.0847, +0.1650]`)**.
  - **H/F leak reduction:** `dev` leaked lines **`13/364 → 5/364` (`-61.5%`)**, `hf_score` **`0.9888 → 0.9937` (`+0.0049`, CI `[+0.0005, +0.0123]`)**.
  - **`ws_zh_hant_9496b46364_*` spread split fixed:** `10→19/20` and `7→14` in v0 became `10→10` and `7→7` in C2.
- **Confirmed Gaps / Regressions (Cycle 2 offline):**
  - **Offline latency regression (`3.7×` slower mean on `dev`):** `6,809 ms → 25,359 ms` (`+18,550 ms`, CI `[+15,898, +21,450]`). Six `ws_ja` 10p→20p landscape spreads timed out at `180s` under 6 workers and took **`109.9–114.4s` even solo** (vs `56.3–59.1s` in v0); `author_latex` jumped `4.7s → 47.6s` (`10×`). Blind `test` under 3 workers averaged `11,892 ms`.
  - **Partial KO PHWR `dc:language=ko` fix:** `dev` **`0/11 → 4/11`** (`1085`, `358`, `773`, `937`), blind `test` **`2/11`** (`ko` digital overall `12/19` `dev`, `7/16` `test`).
  - **4:3 PPT & near-square scan false spread splits remain:** `odb_en_ppt2pdf_fdf076396d71` (`1→2p`), `olmocr_en_old_scans_99fcb20615` (`1→2p`), plus `odb_zh_hans_ppt2pdf_*` / `magazine` / `odb_zh_hant_historical_doc_*` (`17` scan docs changed page count on `dev`, `14` on blind `test`, `0` digital).
  - **`Tr=3`/OCR'd silent-empty PDFs claiming `native_match` remain:** **`7`** on `dev`, **`11`** on blind `test`.
  - **Digital-native table HTML reconstruction still `0`:** **`0/14` `dev`**, **`0/20` blind `test`** (`0/34` total).

---

## 2. Official Rust `unspine eval` Tables (Both `dev` Paired & Blind `test`)

| Split / Tool | Docs | M1 Text | CER | CritTok | M2 Order | M3 Struct | M4 Table | M5 Fig | M6 EPUB | Core/90 | **Comp/100** | Mean ms | Assert* |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `dev` — `unspine_v0_replay` | 176/176 | 0.374 | 31.492 | 0.593 | 0.137 | 0.500 | 0.756 | 0.423 | 0.980 | 37.60 | **47.40** | 6,809 | 162/176 |
| `dev` — `unspine_c2_replay` | 176/176 | 0.361 | 29.157 | 0.533 | **0.170** | **0.504** | 0.756 | 0.417 | 0.977 | **37.81** | **47.58** | 25,359 | 162/176 |
| `test` — `unspine_c2_replay` *(blind)* | 173/173 | 0.341 | 20.065 | 0.524 | **0.173** | **0.535** | 0.746 | 0.376 | 0.980 | **37.25** | **47.05** | 11,892 | 155/173 |

\* Scored identically by the `2cad6b3` `unspine-eval` binary: `dev` misses are `2` `zero_dot_leaders` + `12` `noteref_bijection` (same on both `v0` and `C2`; W2's v0 binary scored `174/176` before the `noteref_bijection` check tightened); blind `test` misses are `18` `noteref_bijection` and **`0` `zero_dot_leaders`**.

### Per-Language Official `Core/90`

| Lang | `dev` `v0` (`n`) | `dev` `C2` (`n`) | Δ (`dev`) | Blind `test` `C2` (`n`) |
|---|---:|---:|---:|---:|
| `en` | 37.15 (36) | **38.35** (36) | +1.20 | 38.38 (36) |
| `ja` | 42.09 (34) | 41.13 (34) | -0.96 | 39.90 (34) |
| `ko` | 34.49 (35) | **36.17** (35) | +1.68 | 33.27 (33) |
| `zh-Hans` | 33.57 (36) | 33.43 (36) | -0.14 | 33.92 (37) |
| `zh-Hant` | 40.94 (35) | 40.18 (35) | -0.76 | 41.00 (33) |

*(Note: `ws_zh_hant_9496b46364_p21_30`/`p31_37` dropped `-12.00` Core/90 and `ws_ja_*` dropped `-6.57` solely from offline scan `M5 Fig` / placeholder-stub changes in `Core/90`, not OCR regression — live VLM wave will measure true scan extraction accuracy.)*

---

## 3. Paired Bootstrap 95% CI on `dev` (`v0 → C2`, `10,000` resamples, `seed=42`)

| Subset (`n`) | Metric | `v0` Mean | `C2` Mean | Δ (`C2 - v0`) | 95% Bootstrap CI | Direction |
|---|---|---:|---:|---:|---:|---|
| All `dev` (176) | `Core/90` *(Rust eval)* | 37.60 | 37.81 | +0.21 | `[-0.28, +0.73]` | Tie |
| All `dev` (176) | `NES` | 0.3492 | 0.3492 | +0.0000 | `[-0.0021, +0.0022]` | Tie |
| All `dev` (176) | `CritTok F1` | 0.6026 | 0.5423 | -0.0603 | `[-0.0986, -0.0271]` | Lower (offline scan stubs) |
| All `dev` (176) | `Order τ (wtd)` | 0.0893 | 0.1058 | **+0.0166** | `[+0.0080, +0.0261]` | **Win** |
| All `dev` (176) | `H/F Score` | 0.9888 | 0.9937 | **+0.0049** | `[+0.0005, +0.0123]` | **Win** |
| All `dev` (176) | `Elapsed ms` | 6,809 | 25,359 | +18,550 | `[+15,898, +21,450]` | **Regression** |
| Full-transcript (166) | `CER` | 0.7949 | 0.7984 | +0.0035 | `[-0.0004, +0.0088]` | Tie |
| Full-transcript (166) | `Order τ (wtd)` | 0.0880 | 0.1038 | **+0.0157** | `[+0.0073, +0.0254]` | **Win** |
| `digital` (79) | `NES` | 0.7779 | 0.7746 | -0.0033 | `[-0.0071, -0.0009]` | Slight dip |
| `digital` (79) | `Order τ (wtd)` | 0.1989 | 0.2357 | **+0.0369** | `[+0.0190, +0.0577]` | **Win** |
| `digital` (79) | `H/F Score` | 0.9751 | 0.9859 | **+0.0109** | `[+0.0012, +0.0278]` | **Win** |
| `digital` (79) | `Assertion rate` (7) | 0.3190 | 0.4127 | +0.0937 | `[0.0000, +0.2524]` | Tie (`+`) |
| `publisher_html` dig (11) | `Order τ (matched)` | 0.9610 | 0.9763 | **+0.0153** | `[+0.0034, +0.0304]` | **Win** |
| `publisher_html` dig (11) | `Order τ (wtd)` | 0.2683 | 0.3939 | **+0.1255** | `[+0.0847, +0.1650]` | **Win** |
| `author_latex` (11) | `NES` | 0.9512 | 0.9497 | -0.0015 | `[-0.0052, +0.0020]` | Tie |
| `author_latex` (11) | `Elapsed ms` | 4,663 | 47,574 | +42,912 | `[+38,379, +47,354]` | **Regression** |
| `dual_extracted` (33) | `NES` | 0.9557 | 0.9503 | -0.0055 | `[-0.0137, -0.0007]` | Slight dip |
| `wikisource` dig (17) | `NES` | 0.6963 | 0.6944 | -0.0019 | `[-0.0058, +0.0001]` | Tie |

---

## 4. Specific Cycle 2 Verification Checks (`dev` Spot Checks + Blind `test` Aggregates)

| Check | `v0` `dev` | `C2` `dev` | `C2` Blind `test` | Verdict |
|---|---:|---:|---:|---|
| Bilingual KO PHWR `dc:language=ko` | `0 / 11` | **`4 / 11`** (`1085`, `358`, `773`, `937`) | **`2 / 11`** | Partial fix (`7/11` dev, `9/11` test still `en`) |
| `dc:language` accuracy (all digital) | `ko` 8/19, `en` 24/24, `ja` 11/14, `zh_hans` 12/13, `zh_hant` 8/9 | `ko` **12/19**, `en` 24/24, `ja` 11/14, `zh_hans` 12/13, `zh_hant` 8/9 | `ko` 7/16, `en` 22/22, `ja` 12/15, `zh_hans` **14/14**, `zh_hant` 9/10 | Improved on `ko`, `zh_hans` `100%` on test; 2 dev + 1 test ZH still `ja` |
| 4:3 PPT `odb_en_ppt2pdf_fdf076396d71` | `1 → 2` | `1 → 2` (`16.95s`) | — *(blind)* | **Not fixed** |
| `olmocr_en_old_scans_99fcb20615` | `1 → 2` | `1 → 2` (`38.65s`) | — *(blind)* | **Not fixed** |
| `ws_zh_hant_9496b46364_p11_20 / p21_30 / p31_37` | `10→19 / 10→20 / 7→14` | **`10→10 / 10→10 / 7→7`** | — *(blind)* | **Fixed** (but `124–169s` latency) |
| `ws_ja_3e079b4ee7_*` / `8345f317f6_*` (landscape 2-up) | `10→20` (`56–59s`) | `10→20` (**`110–114s` solo**) | — *(blind)* | Legit split, **`2×` slower** |
| 2-col XY-cut `phwr_ko_digital_358` | `ro_w=0.152`, footer splice | **`ro_w=0.376`**, no footer splice, `dc:lang=ko`, spaced refs | — *(blind)* | **Fixed** |
| 2-col XY-cut `phwr_ko_digital_784` | `ro_w=0.163`, mid-sentence splice | **`ro_w=0.245`**, tail is legit Ref #6 citation (`Public Health Wkly Rep 2024;17:455-69.`) | — *(blind)* | **Fixed** (still `dc:lang=en`) |
| `Tr=3` silent-empty `native_match` | `7` | `7` (unchanged) | `11` | **Not fixed** |
| Digital table docs emitting `<table>` | `0 / 14` | `0 / 14` | `0 / 20` | **Not fixed** |
| H/F leaked lines | `13 / 364` | **`5 / 364`** (`olmocr_42f34a7486`: `6→1/9`; `zenodo_ja_23306571`: `4/3`) | `23 / 490` (`hf_score=0.987`) | **Improved** |
| `dup_title_heading` / `h1_h3_jump` / `empty_chapter` | `>0 / 29 / 16` | **`0 / 0 / 0`** | **`0 / 0 / 0`** | **Fixed (100%)** |
| `zero_dot_leaders` hits | `2` | `2` (`arxiv_en_2612_28814v1`, `ws_en_4fc0163789_p49_60`) | **`0`** | Clean on `test` |
| W3C EPUBCheck 5.4.0 | `35 / 35` sample | **`176 / 176` (`100%`)** | **`173 / 173` (`100%`)** | **100% pass** |

### Blind `test` Summary by Subset (`n=173`, `1,246` pages, offline)

| Subset | Docs | CER Mean / Med | NES Mean | CritTok F1 | Order τ (matched / wtd) | H/F Leak | EPUBCheck | Mean ms |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| All blind `test` | 173 | 19.91 / 1.000 | 0.323 | 0.530 | 0.337 / 0.117 | 23 / 490 | 173 / 173 | 11,892 |
| Full-transcript GT | 163 | 0.753 / 1.000 | 0.335 | 0.544 | 0.352 / 0.118 | 12 / 457 | 163 / 163 | 12,407 |
| Tier-1 non-circular | 130 | 0.924 / 1.000 | 0.185 | 0.476 | 0.210 / 0.080 | 0 / 309 | 130 / 130 | 14,460 |
| `digital` | 77 | 42.88 / 0.063 | 0.724 | 0.650 | 0.758 / 0.262 | 23 / 287 | 77 / 77 | 7,022 |
| `scan` | 96 | 1.50 / 1.000 | 0.001 | 0.433 | 0.000 / 0.000 | 0 / 203 | 96 / 96 | 15,798 |
| `author_latex` (`en`) | 11 | 0.064 / 0.054 | **0.950** | 0.523 | **0.943** / 0.287 | 0 / 0 | 11 / 11 | 7,211 |
| `dual_extracted` (Zenodo) | 33 | 0.078 / 0.045 | **0.928** | 0.811 | **0.912** / 0.264 | 12 / 148 | 33 / 33 | 4,319 |

*Per-language blind `test` `digital` + `scan` combined:* `ko` `NES=0.370` (`33`), `en` `0.325` (`36`), `ja` `0.298` (`34`), `zh_hans` `0.353` (`37`), `zh_hant` `0.268` (`33`). All 5 languages scored **`100%` EPUBCheck 5.4.0 pass** and **`0` hygiene failures**.

---

## 5. Artifacts & Next Step

- `bench/campaign/outputs/layer_b_c2_dev/{c2_dev_summary.json,per_doc_scores.json,unspine_eval_official_paired_dev.md}`
- `bench/campaign/outputs/layer_b_c2_test/{c2_test_summary.json,per_doc_scores.json,unspine_eval_official_test.md}`
- Ready for the staggered **40-doc hard-category live VLM `test` wave** once dispatched.
