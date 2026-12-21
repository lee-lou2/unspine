# 2-Family Position-Swapped Blind Visual Judge: `unspine M2` vs OSS Competitors (`dev-B`)

- **Experiment ID:** `OSS-BLIND-JUDGE-W1`
- **Primary Comparison (`n = 10` `dev-B` holdout books, `20` swapped pairs):** `unspine M2` (`m2_final_r1/epubs/`, `9fc2712`) vs `MinerU 4.4.6` (`standard`, `v2_dev_competitors/mineru/`)
- **Secondary Spot-Check (`n = 5` hardest `dev-B` books, `10` swapped pairs):** `unspine M2` vs `Docling 2.159.1` (`ocrmac`, `v2_dev_competitors/docling/`)
- **Split:** All 10 `dev-B` holdout books (`106` physical / `112` logical pages; `5` KO, `2` EN, `1` JA, `1` ZH-Hans, `1` ZH-Hant; `5` digital, `5` scanned incl. `2` authentic 0-char scans and `1` 2-up spread) from `corpus/v2/dev_split.json` (`4d75fc4c...`).
- **Context (`eval-ruler-v2.1` all-29 `dev` means):** `unspine M2` **`92.47`** (2×-cold mean: R1 `92.65`, R2 `92.28`; `29/29` EPUBCheck) vs `MinerU 4.4.6` **`73.34`** (`25/29` EPUBCheck) vs `Docling 2.159.1` **`67.28`** (`69.68` ok-only; `28/29` OK, `1` crash on `v2d_ja_tategaki_scan`, `28/28` EPUBCheck).
- **Strict Scope:** Zero edits to `crates/` or any tracked code file, zero git commits, zero access to sealed corpus or `corpus/v2/test/`.
- **Total Meta API Spend:** **`$0.5027 USD`** (`30/30` HTTP 200 calls, **`0` HTTP 429s**, **`0` errors**, cap `$0.55 USD`; logged atomically to `bench/spend.jsonl` under `OSS-BLIND-JUDGE-W1` via `bench/research/api_client.py`).

## 1. Executive Summary

| Suite | Judge Family | Pairs | `unspine` W–T–L (Pos-Inc) | Position Consistency | Position Picks (`A` / `B` / `TIE`) | `cal4` Mean Δ (`U − C`) | `TOC` Mean Δ (`U − C`) | Cross-Family Verdict Agree | Spend |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **vs `MinerU 4.4.6`** (`n=10`) | Meta `muse-wonder-full-1.0` (`low`) | 20 | **`9W – 0T – 1L`** (`0`) | **`10/10` (100.0%)** | `10` / `10` / `0` | **`+0.70`** | **`+1.20`** | **`9/10` (90.0%)** (`κ = 0.000`*) | `$0.3575` |
| **vs `MinerU 4.4.6`** (`n=10`) | Gemini Helium XHigh | 20 | **`10W – 0T – 0L`** (`0`) | **`10/10` (100.0%)** | `10` / `10` / `0` | **`+0.95`** | **`+1.00`** | *(same pair)* | `$0.0000` |
| **vs `Docling 2.159.1`** (`n=5`) | Meta `muse-wonder-full-1.0` (`low`) | 10 | **`5W – 0T – 0L`** (`0`) | **`5/5` (100.0%)** | `5` / `5` / `0` | **`+1.40`** | **`+2.50`** | **`5/5` (100.0%)** (`κ = 1.000`) | `$0.1452` |
| **vs `Docling 2.159.1`** (`n=5`) | Gemini Helium XHigh | 10 | **`5W – 0T – 0L`** (`0`) | **`5/5` (100.0%)** | `5` / `5` / `0` | **`+1.55`** | **`+2.20`** | *(same pair)* | `$0.0000` |

*\*Cohen's `κ = 0.000` on `MinerU` binary verdict is a textbook prevalence artifact: Gemini picked `unspine` on `10/10` books and Meta picked `unspine` on `9/10`, so expected chance agreement `P_e = 0.90` equals observed agreement `P_o = 0.90`. On continuous absolute 4-axis scores (`2n = 20` book-system points), cross-family agreement is **`Spearman ρ = 0.496`, `Pearson r = 0.427`** (`MinerU`) and **`ρ = 0.829`, `r = 0.763`** (`Docling`, `2n = 10`).*

**Headline Takeaway:** Both independent judge families confirm that `eval-ruler-v2.1`'s macro ranking (**`unspine M2` > `MinerU 4.4.6` > `Docling 2.159.1`**) accurately reflects true human/visual conversion accuracy (`abs ρ = 0.682–0.805`, `r = 0.688–0.892`). Crucially, Meta's lone `MinerU` win (**`v2d_real_en_genzh_scan`**) was **not** judge noise — forensic inspection confirmed `unspine M2` actually converted page 2 as a fixed raster PNG rather than reflowable HTML prose, while `MinerU` extracted reflowable English prose. The visual audit also caught **three real `unspine M2` semantic/table bugs** and **two major `eval-ruler-v2.1` blind spots**.

## 2. Mean Absolute 1–5 Accuracy Rubric Scores (All Axes)

| Suite / System | Judge | `text_completeness` | `reading_order` | `tables_figures` | `reading_experience` | **`cal4` Mean** | `toc_navigation` *(sep.)* |
|---|---|---:|---:|---:|---:|---:|---:|
| `MinerU` pair — **`unspine M2`** (`n=10`) | Meta | **4.20** | **4.35** | **4.55** | **4.10** | **4.30** | **4.15** |
| `MinerU` pair — `MinerU 4.4.6` (`n=10`) | Meta | 3.40 | 3.75 | 4.25 | 3.00 | 3.60 | 2.95 |
| `MinerU` pair — **`unspine M2`** (`n=10`) | Gemini | **4.90** | **4.80** | **4.60** | **4.40** | **4.68** | **4.30** |
| `MinerU` pair — `MinerU 4.4.6` (`n=10`) | Gemini | 4.30 | 3.40 | 4.30 | 2.90 | 3.73 | 3.30 |
| `Docling` pair — **`unspine M2`** (`n=5`) | Meta | **4.70** | **4.60** | **4.30** | **4.50** | **4.53** | **4.70** |
| `Docling` pair — `Docling 2.159.1` (`n=5`) | Meta | 3.00 | 3.20 | 3.90 | 2.40 | 3.13 | 2.20 |
| `Docling` pair — **`unspine M2`** (`n=5`) | Gemini | **5.00** | **4.80** | **4.40** | **4.40** | **4.65** | **4.80** |
| `Docling` pair — `Docling 2.159.1` (`n=5`) | Gemini | 3.80 | 2.60 | 3.40 | 2.60 | 3.10 | 2.60 |

*Axis-level exact cross-family verdict agreement (and Cohen's `κ`):*
- **`MinerU` (`n=10`):** `text_completeness` `4/10` (`κ=0.077`), `reading_order` `5/10` (`κ=0.107`), `tables_figures` `6/10` (`κ=0.310`), `reading_experience` `7/10` (`κ=0.167`), `toc_navigation` `7/10` (`κ=0.388`).
- **`Docling` (`n=5`):** `text_completeness` `3/5` (`κ=-0.111`), `reading_order` `4/5` (`κ=0.583`), `tables_figures` `2/5` (`κ=0.063`), `reading_experience` **`5/5` (`κ=1.000`)**, `toc_navigation` **`5/5` (`κ=1.000`)**.

*Note: On `Docling`, Meta credited `Docling` with higher `tables_figures` on `v2d_real_ko_phwr_walk_scan` (`3.5 vs 2.5`) because Docling extracted two HTML `<table>` representations of Figure 2's logic model, whereas `unspine` kept crisp raster figures. Gemini noted Docling's 16 tiny `~108×45px` icon crops alongside those 4 figures and scored `unspine` `4.0 vs 3.0`.*

## 3. Blind Protocol, Anonymization & Methodological Disclosures

1. **Strict OSS Anonymization (`0` leak hits across all 30 packets):**
   - Reused Gate-1's objective source-driven 2-page selection (`DEVB_PAGE_PLAN`) and rendered PDF page PNGs (`pdftoppm -r 150`), unlabeled cross-page seam excerpts, and full `<nav epub:type="toc">` trees.
   - Stripped all tool/generator/model/path/CSS/attribute fingerprints (`unspine`, `mineru`, `docling`, `pandoc`, `calibre`, `pdf-craft`, `magic-pdf`, `ocrmac`, `docvortex`, `OEBPS/`, `EPUB/`, `ch-001`, `ch001`, `title_page.xhtml`, `stylesheet1.css`, image filenames/hashes, `id`, `class`, `data-*`, comments, and OPF metadata).
   - **Neutralized 3 OSS-specific side-channel fingerprints:** (a) stripped **all `alt` text** into uniform `[EMBEDDED_IMAGE #N: WxHpx]` placeholders (so `unspine`'s descriptive `alt` tags, `Docling`'s literal `"Image"`, and `MinerU`'s empty `alt` could not leak identity); (b) omitted `Spine XHTML files` count from the stats header (since MinerU bundles into 1–2 files while Docling splits every heading into 4–27 files); (c) skipped Pandoc's synthetic `title_page.xhtml` stub and replaced exact `book_id` strings injected by Pandoc (`--metadata title=<book_id>`) inside `nav.xhtml`/`ch001.xhtml` on `v2d_real_ko_local_creators` and `v2d_real_ko_phwr_walk_scan` with `[UNTITLED_FALLBACK]`.
2. **XML `<table>` Extraction Parity (`100%` OK):**
   - Raw-XHTML vs extracted `<table>` parity passed on every book:
     - `MinerU` suite (`U / M`): `ko_tables_report` `7/7, 7/7`, `en_genzh_scan` `1/1, 0/0`, `en_sae_annot` `2/2, 2/2`, `zhs_pubchoice` `4/4, 2/2`, `zht_book_digital` `3/3, 3/3` (remaining 5 books `0/0`).
     - `Docling` suite (`U / D`): `ko_tables_report` `7/7, 7/7`, `en_sae_annot` `2/2, 2/2`, `phwr_walk_scan` `0/0, 2/2` (remaining 2 books `0/0`).
   - Verified `0` `<details>` table fallbacks in all 3 systems across `dev-B`.
3. **Blinding & Budget Disclosures:**
   - **Blinding sequence enforced in code:** All 30 Gemini blind packets (`G01`–`G20` for `MinerU`, `D01`–`D10` for `Docling`, randomized Batch 1 + swapped Batch 2) were inspected directly alongside all 20 full-res source PDF page PNGs and frozen to `gemini_ab.jsonl` **before** running a single Meta call and **before** reading `blind_key.json`.
   - **Single-session Gemini disclosure:** Cross-turn memory between Batch 1 and Batch 2 within one session cannot be mathematically zeroed out; the stateless Meta API serves as the memoryless swap control.
   - **Meta same-family disclosure:** `muse-wonder-full-1.0` shares the Meta Muse family with `muse-ember-1.1` used by `unspine M2` (not by MinerU or Docling). To minimize stylistic bias, `alt` text, filenames, CSS, and XHTML split counts were stripped; concrete PDF-verified error fields (`eA`/`eB`) were logged on every call.
   - **Meta lean format & pacing:** `768px`-wide side-by-side JPEG (`quality=86`), symmetric excerpt caps (`prose<=440`, `media<=800`, `seam<=190` chars, **full `nav.xhtml` TOC untouched**), `reasoning_effort="low"`, `max_tokens=1400`, sequential `>= 8.5s` pacing (`<= 7.06 RPM`), dynamic model prefix read from `UNSPINE_VISION_MODEL` at runtime. Probe 1 (`mineru__v2d_ja_tategaki_scan__order1`, `$0.01951`) is reused as part of the 30 active calls; avg cost = `$0.0168/call` (`$0.5027` total).
   - **Note on `eval-ruler-v2.1` `dev-B` means:** On the 10-book `dev-B` holdout subset specifically, R1 means are `unspine M2` **`89.12`** (R2 `89.37`), `MinerU 4.4.6` **`75.38`**, and `Docling 2.159.1` **`66.94`** (`74.38` across 9 OK books excluding the `ja_tategaki_scan` crash).

## 4. Per-Book Blind Verdict & Accuracy Tables

### 4.1 Primary: `unspine M2` vs `MinerU 4.4.6` (`n = 10` `dev-B` Holdout Books)

| `book_id` | Lang/Scan (Pages) | Shown | Ruler `U` / `M` (`Δ`) | `TOC_F1` `U`/`M` | EC `U`/`M` | **Meta** O1/O2 → **Verdict** (`cal4` `U` / `M` / `Δ`, `TOC` `U`/`M`) | **Gemini** O1/O2 → **Verdict** (`cal4` `U` / `M` / `Δ`, `TOC` `U`/`M`) | Agree? |
|---|---|---|---|---|---|---|---|---|
| `v2d_ja_tategaki_scan` | ja/scn (10) | p1, p5 | `78.48` / `80.65` (`-2.17`) | `0.817`/`0.955` | P/P | `U`/`U` → **`U`** (`4.63`/`3.25`/`+1.38`, `5.0`/`3.0`) | `U`/`U` → **`U`** (`4.75`/`3.50`/`+1.25`, `4.0`/`4.0`) | **YES** |
| `v2d_ko_tables_report` | ko/dig (8) | p2, p5 | `98.42` / `83.62` (`+14.80`) | `0.923`/`0.391` | P/P | `U`/`U` → **`U`** (`4.75`/`3.75`/`+1.00`, `5.0`/`3.0`) | `U`/`U` → **`U`** (`4.25`/`4.50`/`-0.25`, `5.0`/`4.0`) | **YES** |
| `v2d_ko_twoup_scan` | ko/2up (6/12) | p1, p3 | `98.08` / `66.49` (`+31.59`) | `0.924`/`0.400` | P/P | `U`/`U` → **`U`** (`4.88`/`3.38`/`+1.50`, `5.0`/`3.0`) | `U`/`U` → **`U`** (`4.75`/`3.50`/`+1.25`, `5.0`/`3.0`) | **YES** |
| `v2d_real_en_genzh_scan` | en/scn* (10) | p2, p6 | `71.72` / `72.73` (`-1.01`) | `0.093`/`0.512` | P/P | `M`/`M` → **`M`** (`3.25`/`4.25`/`-1.00`, `2.0`/`4.0`) | `U`/`U` → **`U`** (`4.50`/`3.00`/`+1.50`, `3.0`/`4.0`) | NO |
| `v2d_real_en_sae_annot` | en/dig (12) | p1, p9 | `98.54` / `82.77` (`+15.77`) | `0.950`/`0.342` | P/P | `U`/`U` → **`U`** (`4.63`/`3.50`/`+1.12`, `4.5`/`3.0`) | `U`/`U` → **`U`** (`5.00`/`4.75`/`+0.25`, `5.0`/`4.0`) | **YES** |
| `v2d_real_ko_althusius_scan` | ko/scn* (12) | p1, p10 | `94.48` / `61.20` (`+33.28`) | `1.000`/`0.583` | P/**F** | `U`/`U` → **`U`** (`4.38`/`3.13`/`+1.25`, `4.0`/`2.0`) | `U`/`U` → **`U`** (`4.75`/`3.25`/`+1.50`, `4.0`/`1.0`) | **YES** |
| `v2d_real_ko_local_creators` | ko/dig (14) | p4, p7 | `87.09` / `78.94` (`+8.15`) | `0.778`/`0.333` | P/P | `U`/`U` → **`U`** (`4.13`/`3.25`/`+0.88`, `4.0`/`2.0`) | `U`/`U` → **`U`** (`4.75`/`4.00`/`+0.75`, `4.0`/`3.0`) | **YES** |
| `v2d_real_ko_phwr_walk_scan` | ko/scn (14) | p1, p11 | `70.90` / `61.44` (`+9.46`) | `0.000`/`0.000` | P/**F** | `U`/`U` → **`U`** (`3.88`/`3.63`/`+0.25`, `4.0`/`2.5`) | `U`/`U` → **`U`** (`4.75`/`3.50`/`+1.25`, `5.0`/`2.0`) | **YES** |
| `v2d_real_zhs_pubchoice` | zh_hans/dig (12) | p1, p9 | `95.11` / `82.96` (`+12.15`) | `0.931`/`0.341` | P/P | `U`/`U` → **`U`** (`4.25`/`3.63`/`+0.62`, `3.5`/`3.5`) | `U`/`U` → **`U`** (`5.00`/`3.25`/`+1.75`, `3.0`/`4.0`) | **YES** |
| `v2d_zht_book_digital` | zh_hant/dig (8) | p2, p4 | `98.41` / `82.99` (`+15.42`) | `0.921`/`0.350` | P/P | `U`/`U` → **`U`** (`4.25`/`4.25`/`+0.00`, `4.5`/`3.5`) | `U`/`U` → **`U`** (`4.75`/`4.50`/`+0.25`, `5.0`/`4.0`) | **YES** |

### 4.2 Secondary: `unspine M2` vs `Docling 2.159.1` (`n = 5` Hardest `dev-B` Books)

| `book_id` | Lang/Scan (Pages) | Shown | Ruler `U` / `D` (`Δ`) | `TOC_F1` `U`/`D` | EC `U`/`D` | **Meta** O1/O2 → **Verdict** (`cal4` `U` / `D` / `Δ`, `TOC` `U`/`D`) | **Gemini** O1/O2 → **Verdict** (`cal4` `U` / `D` / `Δ`, `TOC` `U`/`D`) | Agree? |
|---|---|---|---|---|---|---|---|---|
| `v2d_ko_tables_report` | ko/dig (8) | p2, p5 | `98.42` / `75.23` (`+23.19`) | `0.923`/`0.548` | P/P | `U`/`U` → **`U`** (`4.63`/`3.13`/`+1.50`, `5.0`/`2.5`) | `U`/`U` → **`U`** (`4.25`/`4.00`/`+0.25`, `5.0`/`3.0`) | **YES** |
| `v2d_ko_twoup_scan` | ko/2up (6/12) | p1, p3 | `98.08` / `69.11` (`+28.97`) | `0.924`/`0.555` | P/P | `U`/`U` → **`U`** (`4.75`/`2.88`/`+1.88`, `4.5`/`2.5`) | `U`/`U` → **`U`** (`4.75`/`3.00`/`+1.75`, `5.0`/`3.0`) | **YES** |
| `v2d_real_ko_althusius_scan` | ko/scn* (12) | p1, p10 | `94.48` / `63.64` (`+30.84`) | `1.000`/`0.367` | P/P | `U`/`U` → **`U`** (`5.00`/`2.88`/`+2.12`, `4.5`/`1.0`) | `U`/`U` → **`U`** (`4.75`/`1.75`/`+3.00`, `4.0`/`1.0`) | **YES** |
| `v2d_real_en_sae_annot` | en/dig (12) | p1, p9 | `98.54` / `88.50` (`+10.04`) | `0.950`/`0.702` | P/P | `U`/`U` → **`U`** (`4.50`/`3.38`/`+1.12`, `4.5`/`3.0`) | `U`/`U` → **`U`** (`5.00`/`4.00`/`+1.00`, `5.0`/`4.0`) | **YES** |
| `v2d_real_ko_phwr_walk_scan` | ko/scn (14) | p1, p11 | `70.90` / `74.80` (`-3.90`) | `0.000`/`0.514` | P/P | `U`/`U` → **`U`** (`3.50`/`3.13`/`+0.38`, `5.0`/`2.0`) | `U`/`U` → **`U`** (`4.50`/`3.00`/`+1.50`, `5.0`/`2.0`) | **YES** |

*Asterisk (`*`) = authentic 0-char real-world scan; `EC` = `EPUBCheck v5.4.0` (`P`=passed, `F`=failed). Note: Docling additionally crashed (`exit=1`) on `v2d_ja_tategaki_scan` (0 EPUB produced, ruler `0.00`).*

## 5. Does `eval-ruler-v2.1` Accurately Reflect True Conversion Accuracy?

| Correlation | `MinerU` Suite | `Docling` Suite |
|---|---|---|
| **Meta absolute `cal4` vs Ruler `R1` (`2n` book-system pts)** | **`ρ = 0.683`, `r = 0.702`** (`n=20`) | **`ρ = 0.745`, `r = 0.892`** (`n=10`) |
| **Gemini absolute `cal4` vs Ruler `R1` (`2n` book-system pts)** | **`ρ = 0.682`, `r = 0.688`** (`n=20`) | **`ρ = 0.805`, `r = 0.797`** (`n=10`) |
| Meta `cal4 Δ` vs Ruler `R1 Δ` (`U − C`) | `ρ = 0.427`, `r = 0.533` (`n=10`) | **`ρ = 0.900`, `r = 0.934`** (`n=5`) |
| Gemini `cal4 Δ` vs Ruler `R1 Δ` (`U − C`) | `ρ = -0.136`, `r = -0.030` (`n=10`) | `ρ = 0.600`, `r = 0.378` (`n=5`) |
| Meta `cal4 Δ` vs `2×-cold` mean `U − C` | `ρ = 0.451`, `r = 0.479` | `ρ = 0.700`, `r = 0.929` |
| Gemini `cal4 Δ` vs `2×-cold` mean `U − C` | `ρ = -0.167`, `r = -0.036` | `ρ = 0.500`, `r = 0.311` |
| Meta `toc_navigation Δ` vs Ruler `toc_chapter_f1 Δ` | `ρ = -0.020`, `r = 0.478` | `ρ = 0.400`, `r = -0.041` |
| Gemini `toc_navigation Δ` vs Ruler `toc_chapter_f1 Δ` | `ρ = -0.025`, `r = 0.250` | `ρ = 0.158`, `r = -0.241` |
| **Meta vs Gemini absolute `cal4` (inter-family)** | **`ρ = 0.496`, `r = 0.427`** | **`ρ = 0.829`, `r = 0.763`** |

**Interpretation:**
- **Absolute accuracy validity is strong (`ρ = 0.682–0.805`, `r = 0.688–0.892`):** The large ruler gap (`92.47` vs `73.34` vs `67.28`) is **real**, not benchmark gaming or rubric bias.
- **Why Gemini's `MinerU` *delta* correlation was `-0.136`:** Two factors compressed and flipped the *delta* ranking across the 10 books: (1) on `v2d_ko_tables_report` (ruler `+14.80`), Gemini penalized `unspine` heavily for Table 4's `rowspan="2"` + empty `<th>` 9-col overflow and `희생ESS` (`cal4Δ = -0.25`, still won overall on footnotes + TOC + spacing); (2) on `v2d_ja_tategaki_scan` (ruler `-2.17`), Gemini gave `unspine` `+1.25` because MinerU **reversed p5 vertical paragraph order**; and (3) on `v2d_real_zhs_pubchoice` (ruler `+12.15`), Gemini gave `unspine` `+1.75` because MinerU emitted `U+FFFD` glyphs (`N`, `k`, `1−k`).
- **Four Concrete `eval-ruler-v2.1` Blind Spots Exposed:**
  1. **`v2d_ja_tategaki_scan` (`U=78.48` vs `MinerU=80.65`):** Ruler favored MinerU despite **unanimous** Meta (`+1.38`) & Gemini (`+1.25`) wins for `unspine` — NES/stitch metrics failed to catch MinerU's reversed p5 vertical column reading order and `島影→鳥影` / `輿地→興地` kanji errors.
  2. **`v2d_real_ko_phwr_walk_scan` (`U=70.90` vs `Docling=74.80`; `TOC_F1: U=0.000` vs `Docling=0.514`):** Ruler favored Docling despite **unanimous** Meta (`+0.38`, `TOC=5.0 vs 2.0`) & Gemini (`+1.50`, `TOC=5.0 vs 2.0`) wins for `unspine`. Strict string-matching scored `unspine`'s clean 16-entry bilingual TOC **`0.000`** while rewarding Docling's noisy 26-entry TOC (with `[UNTITLED_FALLBACK]`, `ntroduction`, duplicated `③ 시사점은?`) **`0.514`**.
  3. **Table HTML geometry & caption quality unmeasured:** Ruler did not penalize `unspine`'s Table 4 `rowspan="2"` + empty `<th>` overflow (`ko_tables_report`) or `Docling`'s `<figcaption>Image</figcaption>` caption wipe (`sae_annot`).
  4. **Linked footnote & accessibility `alt` gaps unmeasured:** Neither `MinerU` nor `Docling` emitted a single `<noteref>/<footnote>` link (`0/0` across all 10 `dev-B` books), and neither emitted descriptive `alt` text (`MinerU`: `0/21`, `Docling`: generic `"Image"` on `40/40`, vs `unspine M2`: **`14/14` descriptive `alt` tags**, audited post-unmask only).

## 6. Concrete Verified Factual Errors (PDF-Image Audited)

### 6.1 Real `unspine M2` Defects Caught (Honest Audit)
- **Major #1 — `v2d_real_en_genzh_scan` p2 raster fallback (explains Meta's lone `MinerU` win!):** Full EPUB audit confirmed `unspine M2` converted PDF p2 (`PART ONE GENERAL REPORT`, `1.1–1.3`) as a fixed raster image (`a_raster_p0002_914a0439.png`, `1137×1568px`) instead of reflowable HTML text, explaining both Meta's `MINERU` verdict (`cal4Δ=-1.00`) and the ruler's `-1.01` delta. Both `unspine` and `MinerU` also spliced Chinese `2.1 中國音韻的教學` before English `done on the basis` on p6 (`unspine` additionally dropped `y` in `Ch'iehyün→Ch'iehün` and inserted spurious `Section 4` in TOC). *(Note: Gemini only saw `unspine`'s p6 block boundary separated from `2.1` while MinerU fused them inline, tipping Gemini toward `unspine`.)*
- **Major #2 — `v2d_ko_tables_report` Table 4 HTML collision + typo:** Exact XHTML contains `<th rowspan="2">` on `투자 분야` / `5년 합계` / `국비 매칭률` **plus** 3 empty `<th></th>` placeholders in row 2 (`9`-column overflow colliding in EPUB readers; Table 1 has empty `<th>` without `rowspan`, so no shift), plus `회생ESS → 희생ESS`.
- **Major #3 — `v2d_real_zhs_pubchoice` fragmented Table 2 + split TOC heading:** Splits Table 2 into 3 separate `<table>` blocks (`4` total tables vs `2` source tables), leaves raw LaTeX `\hat{M}_n` / `P(S_A)` in text, and splits/duplicates the last TOC entry (`五、公共政策的量子干涉机制：` + `涉机制：提升社会福利的量子策略`).
- **Confirmed `v2d_real_ko_phwr_walk_scan` seam break:** `Figure 2` was placed directly between `"give them a sense"` (p11 end) and `"of accomplishment. These"` (p12 start), breaking the sentence mid-phrase (independently flagged by both Meta and Gemini!).
- **Minor verified slips:** `v2d_ja_tategaki_scan` (stray `［` at p1→p2, ruby `塵劫記` `劫(こ)` drops `う`, flat TOC w/ `獻` drift); `v2d_ko_twoup_scan` (`휨→휜`, `번와와`, `0/4` linked `<noteref>`s, 4 footnote bodies kept); `v2d_zht_book_digital` (Fig 2-1 caption drops `霧林`: `檜木霧林樣區→檜木樣區`, `2/4` linked noterefs); `v2d_real_ko_local_creators` (`지역사회의→지역사회회의`, spurious `Section 1` TOC item, stray `)` after `[noteref:1]`); `v2d_real_ko_althusius_scan` (minor aged-scan slips `세계→세제`, `臣民→住民`, `결탁→충돌`, `장→잘`, TOC dup `問題提起`); `v2d_real_en_sae_annot` (raw LaTeX `10^{-4}` / `F_1` in Abstract).

### 6.2 `MinerU 4.4.6` (`standard`) Systemic Defects
- **EPUBCheck XML breakage:** `4/29` overall (`2/10` `dev-B`: `v2d_real_ko_althusius_scan` and `v2d_real_ko_phwr_walk_scan`) fail `EPUBCheck v5.4.0` (`RSC-005`: illegal `<br>` / raw text inside element).
- **Reversed vertical RTL reading order (`v2d_ja_tategaki_scan`):** Swapped p5's two vertical paragraphs, misread `島影→鳥影` and `輿地→興地`, dropped 6th TOC entry, and failed to stitch `p1→p2`.
- **Severe Korean/Hanja/multilingual OCR errors:** `v2d_ko_twoup_scan` (`거뜬히→거此后`, `꼽힌다→꿽힌다`, `깎아→짧아`, `栱包→棋包`, `흙벽→흡벽`, `p3→p4` un-stitched); `v2d_real_ko_althusius_scan` (`제국이념→제국이 turf`, `교황→교량`, `52→62`, missing `II` & `1` in TOC); `v2d_real_ko_phwr_walk_scan` (garbled TOC heading `장이 빠리`, `검기실천율`, `브로서`, `p1→p2` split 13 blocks).
- **Pervasive mid-word Hangul spacing:** `스마 트`, `완 료된`, `대한민국 은`, `접어들 었다` (`ko_tables_report`, `local_creators`, `twoup_scan`).
- **Math corruption & media fragmentation:** `10` `U+FFFD` replacement chars (``) corrupting `N`, `k`, `1−k` on `v2d_real_zhs_pubchoice` p9 (and only `2` tables vs `4` in `unspine`); `12` fragmented sub-image crops (e.g., `164×142`, `220×221`, `254×205`px) instead of 4 clean figures on `v2d_real_en_sae_annot`.
- **Structural omissions:** `0/0` `<noteref>/<footnote>` links, `0` `<figure>/<figcaption>` wrappers, `0` `alt` texts across all 10 `dev-B` books; Pandoc injected `book_id` title wrapper into TOC on `local_creators` and `phwr_walk_scan`.

### 6.3 `Docling 2.159.1` (`ocrmac`) Systemic Defects
- **Crash (`exit=1`):** Failed completely on `v2d_ja_tategaki_scan` (0 EPUB output).
- **Catastrophic aged-scan OCR (`v2d_real_ko_althusius_scan`):** Unreadable gibberish (`國家學→뼈는`, `上에→노예`, `16→1G`, `ab/%`), garbage TOC (`!. .. . 대 배성`), `11` spurious university-stamp image crops (`165×80` to `186×210`px), and `4–8` block seam splits.
- **Scrambled 2-up spread (`v2d_ko_twoup_scan`):** Interleaved left & right spread lines inside the same `<p>`, garbled Hanja (`栱包→채`, `柱頭→초`), both seams un-stitched.
- **Caption loss & decorative over-cropping:** Replaced Figure 4's full 200-word caption with literal `<figcaption>Image</figcaption>` on `v2d_real_en_sae_annot` (`775×389` vs `1049×528`px); emitted `20` embedded images on `v2d_real_ko_phwr_walk_scan` (`16` tiny `~108×45`px icons/ORCID badges + `4` figures) and noisy 26-entry TOC (`[UNTITLED_FALLBACK]`, `③ 시사점은? ③ 시사점은?`, `ntroduction Introduction`), though it **did** genuinely recover 2 semantic HTML `<table>` representations of Figure 2's logic model.
- **Bonus check — `v2d_real_zhs_pubchoice`:** **`95` `U+FFFD` replacement characters** (inspected post-unmask outside the 5-book `Docling` visual spot-check).
- **Structural omissions:** `0/0` `<noteref>/<footnote>` links, publisher leak (`국가철도교통통계센터`) in `ko_tables_report` TOC, flattened multi-row headers (`- 2023년`), generic `"Image"` `alt` on `40/40` `dev-B` images.

## 7. Artifacts & Reproducibility

- **Standalone runner (gitignored):** `bench/research/raw/v2_dev_oss_judge/run_oss_blind_judge.py` (`prepare`, `run-meta`, `report`).
- **Raw blind outputs (gitignored):** `bench/research/raw/v2_dev_oss_judge/` (`mineru/`, `docling/`, `combined_summary.json`; each suite stores `manifest.json`, `blind_key.json`, `gemini_ab.jsonl`, `meta_ab.jsonl`, `summary.json`, `packets/`, `meta_lean/`).
- **Authoritative spend log:** `bench/spend.jsonl` (`exp_id = "OSS-BLIND-JUDGE-W1"`, `30/30` HTTP 200, **`$0.5027 USD`** / `$0.55` cap).
