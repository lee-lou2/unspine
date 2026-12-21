# 2-Family Position-Swapped Blind Visual Judge: `unspine M2` vs `pdf-craft 2.7.1` (`dev-B`)

- **Experiment ID:** `OSS-BLIND-JUDGE-W2-PDFCRAFT`
- **Comparison (`n = 10` `dev-B` holdout books, `20` swapped pairs):** `unspine M2` (`m2_final_r1/epubs/`, `9fc2712`) vs `pdf-craft 2.7.1` (`doc-page-extractor 1.2.4`, `epub-generator 0.1.7`, `v2_dev_competitors/pdf_craft/` — #1 standalone OSS on `eval-ruler-v2.1`)
- **Split:** All 10 `dev-B` holdout books (`106` physical / `112` logical pages; `5` KO, `2` EN, `1` JA, `1` ZH-Hans, `1` ZH-Hant; `5` digital, `5` scanned incl. `2` authentic 0-char scans and `1` 2-up spread) from `corpus/v2/dev_split.json` (`4d75fc4c...`).
- **Context (`eval-ruler-v2.1` all-29 `dev` means):** `unspine M2` **`92.47`** (2×-cold mean: R1 `92.65`, R2 `92.28`; `29/29` EPUBCheck) vs `pdf-craft 2.7.1` **`74.15`** (`29/29` EPUBCheck, `0` crashes, `0` `U+FFFD` chars). On the 10-book `dev-B` subset specifically: `unspine M2` **`89.12`** (R2 `89.37`) vs `pdf-craft 2.7.1` **`74.32`**.
- **Strict Scope:** Zero edits to `crates/` or any tracked code file, zero git commits, zero access to sealed corpus or `corpus/v2/test/`, zero overwrites of `mineru/`, `docling/`, or `granite_v2_2b/`.
- **Total Meta API Spend:** **`$0.3581 USD`** (`20/20` HTTP 200 calls, **`0` HTTP 429s**, **`0` errors**, cap `$0.40 USD`, abort threshold `$0.395 USD`; avg `$0.0179/call`, avg latency `11.96s`; logged atomically to `bench/spend.jsonl` under `OSS-BLIND-JUDGE-W2-PDFCRAFT` via `bench/research/api_client.py`).

## 1. Executive Summary

| Judge Family | Pairs | `unspine` W–T–L (Pos-Inc) | Position Consistency | Position Picks (`A` / `B` / `TIE`) | `cal4` Mean Δ (`U − P`) | `TOC` Mean Δ (`U − P`) | Cross-Family Verdict Agree | Spend |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Meta `muse-wonder-full-1.0` (`low`) | 20 | **`8W – 0T – 0L`** (`2`) | **`8/10` (80.0%)** | `12` / `8` / `0` | **`+1.03`** | **`+1.65`** | **`8/10` (80.0%)** (`κ = 0.286`*) | `$0.3581` |
| Gemini Helium XHigh | 20 | **`9W – 0T – 1L`** (`0`) | **`10/10` (100.0%)** | `10` / `10` / `0` | **`+0.80`** | **`+1.60`** | *(same pair)* | `$0.0000` |

*\*Cohen's `κ = 0.286` (both 4-class and 3-class) reflects heavy prevalence skew (`8–9/10` `UNSPINE`). On continuous absolute 4-axis scores (`2n = 20` book-system points), cross-family agreement is **`Spearman ρ = 0.809`, `Pearson r = 0.740`** (and **`ρ = 0.759`, `r = 0.769`** on paired `cal4 Δ`, `n = 10`).*

**Headline Takeaway:** Even against the **#1 standalone OSS converter (`pdf-craft 2.7.1`, `74.15`)**, both independent judge families decisively confirm `unspine M2`'s visual quality lead (**Meta `8–0–0` with `2` `Pos-Inc`; Gemini `9–0–1`; `0` consistent losses on Meta, `1` on Gemini**; `cal4 Δ = +0.80` to `+1.03`; `TOC Δ = +1.60` to `+1.65`). Both judges caught the same genuine `unspine M2` regression on **`v2d_real_en_genzh_scan`** (p2 raster fallback — Gemini awarded `pdf-craft` its lone win, Meta split `O1: U / O2: P` with `cal4 Δ = -0.25`) and the same tradeoff on **`v2d_real_ko_phwr_walk_scan`** (Meta split `O1: U / O2: P`; `pdf-craft` stitched `p11→p12` cleanly and included `①②③`/`Key messages` in TOC). Unlike `MinerU` and `Docling`, `pdf-craft 2.7.1` achieved `29/29` EPUBCheck, zero `U+FFFD` glyphs, and valid 6-col `Table 4` HTML — yet suffered pervasive Korean/Traditional-Chinese OCR errors, dropped figure captions, hardcoded `dc:language = zh`, `0/0` linked footnotes, `0/19` `alt` texts, and severe aged-scan gibberish on `althusius_scan`.

## 2. Mean Absolute 1–5 Accuracy Rubric Scores (All Axes)

| System | Judge | `text_completeness` | `reading_order` | `tables_figures` | `reading_experience` | **`cal4` Mean** | `toc_navigation` *(sep.)* |
|---|---|---:|---:|---:|---:|---:|---:|
| **`unspine M2`** (`n=10`) | Meta | **4.40** | **4.30** | **4.55** | **4.30** | **4.39** | **4.15** |
| `pdf-craft 2.7.1` (`n=10`) | Meta | 3.25 | 3.40 | 4.05 | 2.75 | 3.36 | 2.50 |
| **`unspine M2`** (`n=10`) | Gemini | **4.70** | **4.70** | **4.50** | **4.20** | **4.53** | **4.40** |
| `pdf-craft 2.7.1` (`n=10`) | Gemini | 3.90 | 3.60 | 4.50 | 2.90 | 3.73 | 2.80 |

*Axis-level exact cross-family verdict agreement (and Cohen's `κ`):*
- `text_completeness`: `6/10` (`κ=0.091`) — Meta `7U/3Inc`, Gemini `8U/1P/1T`
- `reading_order`: `5/10` (`κ=0.242`) — Meta `4U/4Inc/1P/1T`, Gemini `8U/2T`
- `tables_figures`: `5/10` (`κ=0.398`) — Meta `2U/5Inc/3T`, Gemini `4U/3P/3T` (closest axis — `pdf-craft` scored `5.0` on valid `Table 4` HTML, `genzh` reflowable p2, and unsplit `pubchoice` tables, while losing on dropped captions & spurious stamps)
- `reading_experience`: `8/10` (`κ=-0.053`*) — Meta `9U/1Inc`, Gemini `9U/1T` (*prevalence artifact*)
- `toc_navigation`: `8/10` (`κ=0.444`) — Meta `8U/2Inc`, Gemini `8U/1P/1T`

## 3. Blind Protocol, Anonymization & Methodological Disclosures

1. **Strict OSS Anonymization (`0` leak hits across all 20 packets):**
   - Reused `run_oss_blind_judge.py`'s exact objective source-driven 2-page plan (`DEVB_PAGE_PLAN`), rendered PDF page PNGs (`pdftoppm -r 150`), unlabeled cross-page seam excerpts, and full `<nav epub:type="toc">` trees.
   - Extended leak patterns with `pdf-craft`/`epub-generator`/`doc-page-extractor`/`oomol`/`deepseek`/`qwen`/`OEBPS/Text/`/`part\d+\.xhtml`/`head\.xhtml`/`pdf2image`/`pypdf` in addition to all W1 patterns (`unspine`, `mineru`, `docling`, `pandoc`, `calibre`, CSS, hashes, hostnames, paths).
   - Preserved W1 side-channel neutralizations: all `alt` text stripped to uniform `[EMBEDDED_IMAGE #N: WxHpx]`, Spine XHTML file count omitted (`pdf-craft` outputs `3–21` files across `dev-B`), Pandoc synthetic title wrappers checked/stripped.
2. **XML `<table>` Extraction Parity (`100%` OK) & `<details>` Check:**
   - All 10 `dev-B` books passed raw-XHTML vs extracted `<table>` parity for both `unspine M2` and `pdf-craft 2.7.1`: `ko_tables_report` `7/7, 7/7`, `en_genzh_scan` `1/1, 0/0`, `en_sae_annot` `2/2, 2/2`, `zhs_pubchoice` `4/4, 3/3`, `zht_book_digital` `3/3, 3/3` (remaining 5 books `0/0`).
   - Verified `0` `<details>` table fallbacks in both systems across all 10 `dev-B` books.
3. **Blinding & Budget Disclosures:**
   - **Blinding sequence enforced in code:** All 20 opaque Gemini packets (`P01`–`P20`, randomized Batch 1 `P01`–`P10` + swapped Batch 2 `P11`–`P20`, `seed=2026122104`) were judged directly against the 20 source PDF page PNGs and frozen to `gemini_ab.jsonl` **before** running a single Meta call and **before** reading `blind_key.json`.
   - **Single-session Gemini disclosure:** Cross-turn memory between Batch 1 and Batch 2 within one session cannot be mathematically zeroed out; the stateless Meta API serves as the memoryless swap control (and revealed `2` borderline `Pos-Inc` books with mild `A=12 / B=8` bias).
   - **Meta same-family disclosure:** `muse-wonder-full-1.0` shares the Meta Muse family with `muse-ember-1.1` used by `unspine M2` (not by `pdf-craft`). Strict anonymization stripped `alt` text, filenames, CSS, and spine counts; concrete PDF-verified error fields (`eA`/`eB`) were logged on every call.
   - **Meta lean format & pacing:** `768px`-wide side-by-side JPEG (`quality=86`), symmetric excerpt caps (`prose<=440`, `media<=800`, `seam<=190` chars, **full `nav.xhtml` TOC untouched**), `reasoning_effort="low"`, `max_tokens=1400`, sequential `>= 8.5s` pacing (`<= 7.06 RPM`), dynamic model prefix resolved from `UNSPINE_VISION_MODEL` at runtime. Probe 1 (`v2d_ja_tategaki_scan__order1`, `$0.01935`) is reused in the 20 active calls (`$0.358128` total).

## 4. Per-Book Blind Verdict & Accuracy Table (`n = 10` `dev-B` Holdout Books)

| `book_id` | Lang/Scan (Pages) | Shown | Ruler `U` / `P` (`Δ`) | `TOC_F1` `U`/`P` | EC `U`/`P` | **Meta** O1/O2 → **Verdict** (`cal4` `U` / `P` / `Δ`, `TOC` `U`/`P`) | **Gemini** O1/O2 → **Verdict** (`cal4` `U` / `P` / `Δ`, `TOC` `U`/`P`) | Agree? |
|---|---|---|---|---|---|---|---|---|
| `v2d_ja_tategaki_scan` | ja/scn (10) | p1, p5 | `78.48` / `82.41` (`-3.93`) | `0.817`/`0.958` | P/P | `U`/`U` → **`U`** (`4.50`/`3.25`/`+1.25`, `4.5`/`2.0`) | `U`/`U` → **`U`** (`5.00`/`3.75`/`+1.25`, `5.0`/`3.0`) | **YES** |
| `v2d_ko_tables_report` | ko/dig (8) | p2, p5 | `98.42` / `82.01` (`+16.41`) | `0.923`/`0.184` | P/P | `U`/`U` → **`U`** (`4.88`/`3.63`/`+1.25`, `5.0`/`3.0`) | `U`/`U` → **`U`** (`4.25`/`4.00`/`+0.25`, `5.0`/`4.0`) | **YES** |
| `v2d_ko_twoup_scan` | ko/2up (6/12) | p1, p3 | `98.08` / `67.67` (`+30.41`) | `0.924`/`0.159` | P/P | `U`/`U` → **`U`** (`4.75`/`3.50`/`+1.25`, `5.0`/`2.0`) | `U`/`U` → **`U`** (`4.75`/`4.00`/`+0.75`, `5.0`/`2.0`) | **YES** |
| `v2d_real_en_genzh_scan` | en/scn* (10) | p2, p6 | `71.72` / `78.43` (`-6.71`) | `0.093`/`0.347` | P/P | `U`/`P` → **`Pos-Inc`** (`3.38`/`3.63`/`-0.25`, `3.0`/`3.5`) | `P`/`P` → **`P`** (`3.00`/`3.75`/`-0.75`, `3.0`/`3.0`) | NO |
| `v2d_real_en_sae_annot` | en/dig (12) | p1, p9 | `98.54` / `79.97` (`+18.57`) | `0.950`/`0.097` | P/P | `U`/`U` → **`U`** (`5.00`/`3.25`/`+1.75`, `5.0`/`2.0`) | `U`/`U` → **`U`** (`4.75`/`3.75`/`+1.00`, `5.0`/`2.0`) | **YES** |
| `v2d_real_ko_althusius_scan` | ko/scn* (12) | p1, p10 | `94.48` / `48.08` (`+46.40`) | `1.000`/`0.100` | P/P | `U`/`U` → **`U`** (`4.75`/`3.00`/`+1.75`, `4.5`/`1.0`) | `U`/`U` → **`U`** (`4.75`/`2.50`/`+2.25`, `4.0`/`1.0`) | **YES** |
| `v2d_real_ko_local_creators` | ko/dig (14) | p4, p7 | `87.09` / `73.48` (`+13.61`) | `0.778`/`0.214` | P/P | `U`/`U` → **`U`** (`4.00`/`3.25`/`+0.75`, `4.0`/`3.0`) | `U`/`U` → **`U`** (`4.75`/`3.75`/`+1.00`, `4.0`/`2.0`) | **YES** |
| `v2d_real_ko_phwr_walk_scan` | ko/scn (14) | p1, p11 | `70.90` / `69.02` (`+1.88`) | `0.000`/`0.000` | P/P | `U`/`P` → **`Pos-Inc`** (`3.75`/`3.50`/`+0.25`, `3.5`/`3.5`) | `U`/`U` → **`U`** (`4.75`/`4.00`/`+0.75`, `4.0`/`5.0`) | NO |
| `v2d_real_zhs_pubchoice` | zh_hans/dig (12) | p1, p9 | `95.11` / `94.07` (`+1.04`) | `0.931`/`0.775` | P/P | `U`/`U` → **`U`** (`4.00`/`3.38`/`+0.62`, `3.0`/`2.0`) | `U`/`U` → **`U`** (`4.50`/`4.75`/`-0.25`, `4.0`/`3.0`) | **YES** |
| `v2d_zht_book_digital` | zh_hant/dig (8) | p2, p4 | `98.41` / `68.10` (`+30.31`) | `0.921`/`0.176` | P/P | `U`/`U` → **`U`** (`4.88`/`3.25`/`+1.62`, `4.0`/`3.0`) | `U`/`U` → **`U`** (`5.00`/`3.50`/`+1.75`, `5.0`/`3.0`) | **YES** |

*Asterisk (`*`) = authentic 0-char real-world scan; `EC` = `EPUBCheck v5.4.0` (`P`=passed).*

## 5. Ruler Alignment (`eval-ruler-v2.1` vs Blind Judges)

| Correlation | Value |
|---|---|
| **Meta absolute `cal4` vs Ruler `R1` (`2n = 20`)** | **`ρ = 0.738`, `r = 0.759`** |
| **Gemini absolute `cal4` vs Ruler `R1` (`2n = 20`)** | **`ρ = 0.643`, `r = 0.759`** |
| **Meta `cal4 Δ` vs Ruler `R1 Δ` (`n = 10`)** | **`ρ = 0.775`, `r = 0.751`** (`2×-cold`: **`ρ = 0.800`**, `r = 0.732`) |
| **Gemini `cal4 Δ` vs Ruler `R1 Δ` (`n = 10`)** | **`ρ = 0.573`, `r = 0.722`** (`2×-cold`: **`ρ = 0.628`**, `r = 0.714`) |
| Meta ordinal verdict vs Ruler `R1 Δ` | `ρ = 0.522`, `r = 0.527` |
| Gemini ordinal verdict vs Ruler `R1 Δ` | `ρ = 0.522`, `r = 0.439` |
| **Meta `TOC Δ` vs Ruler `TOC_F1 Δ`** | **`ρ = 0.775`, `r = 0.661`** |
| **Gemini `TOC Δ` vs Ruler `TOC_F1 Δ`** | **`ρ = 0.804`, `r = 0.715`** |
| **Meta vs Gemini absolute `cal4` (`2n = 20`)** | **`ρ = 0.809`, `r = 0.740`** |
| **Meta vs Gemini `cal4 Δ` (`n = 10`)** | **`ρ = 0.759`, `r = 0.769`** |

**Interpretation:** Strongest cross-family and delta alignment seen across all OSS blind judges (`ρ = 0.809` inter-family abs, `ρ = 0.775` Meta delta vs ruler, `ρ = 0.804` Gemini TOC vs `TOC_F1`). Notably, the single ruler reversal that disagrees with **both** visual judges is again **`v2d_ja_tategaki_scan`**: `eval-ruler-v2.1` scored `pdf-craft` higher (`82.41` vs `78.48`, `-3.93`; `TOC_F1 = 0.958` vs `0.817`) because string-level metrics missed `pdf-craft`'s mid-sentence `※` footnote splice+duplication, `一一〇・七五 → 二〇・七五` numeric corruption, `間範`, `閔孝和`, and bogus TOC nesting (`補論` under `第四講`, `主要年表` under `補論`). On `v2d_real_en_genzh_scan` (`-6.71`), both the ruler and visual judges agree `unspine M2` took a real hit from its p2 raster fallback.

## 6. Concrete Verified Visual Wins & Failures (Post-Unmask Forensic Audit)

### 6.1 Genuine `pdf-craft 2.7.1` Strengths (vs `unspine M2` & other OSS)
- **Zero `U+FFFD` glyphs & `29/29` EPUBCheck v5.4.0** across the entire 29-book dev corpus (beats `MinerU` `25/29` and `Docling`'s `95` `U+FFFD` on `pubchoice`).
- **Reflowable p2 on `v2d_real_en_genzh_scan`:** Preserved `PART ONE GENERAL REPORT` + `1.1–1.3` as reflowable HTML prose (causing Gemini's lone `PDFCRAFT` win and Meta's `Pos-Inc`), while `unspine M2` fell back to a raster PNG (`a_raster_p0002_914a0439.png`).
- **Valid `Table 4` HTML on `v2d_ko_tables_report`:** Emitted clean 6-column `rowspan="2"`/`colspan="3"` structure for both `Table 1` and `Table 4` with exact `회생ESS` (no empty `<th>` 9-col overflow), though caption stayed as plain `<p>` below the table.
- **Clean `v2d_real_ko_phwr_walk_scan` seam & rich TOC:** Stitched `"give them a sense of accomplishment. These"` cleanly across `p11→p12` (verified in XHTML; `unspine M2` broke it with `Figure 2`), and extracted `①②③` / `Key messages` subheadings into its 20-entry bilingual TOC.
- **Strong digital ZH-Hans (`v2d_real_zhs_pubchoice`):** Ruler `94.07` (within `1.04` of `unspine M2`), fewer fragmented tables (`3` vs `unspine`'s `4`, source has `2`), unsplit `五` final heading.

### 6.2 `pdf-craft 2.7.1` Systemic Failures (PDF-Image & EPUB Verified)
- **Dropped figure captions & zero `<figure>` wrappers (`0` across all 10 `dev-B` books):** The entire `Figure 4:` caption (`clumping factor` / `Annotations of protein features`) is **completely absent** from `v2d_real_en_sae_annot.epub`; Figure 2-1's caption (`年度淨碳吸收量`) is **completely absent** from `v2d_zht_book_digital.epub`.
- **Hardcoded Chinese language metadata:** OPF `<dc:language>zh</dc:language>` and XHTML `xml:lang="zh"` hardcoded on non-Chinese books (verified on `ja_tategaki_scan`, `ko_tables_report`, `en_sae_annot`, `ko_althusius_scan`) — breaks screen readers, CJK glyph fallback, and hyphenation.
- **Accessibility & footnote omission (`dev-B` totals):** **`0/19`** `alt` texts, **`0/0`** linked `<noteref>/<footnote>` (vs `unspine M2`: **`14/14`** descriptive `alt`, **`68/101`** `<noteref>/<footnote>`, **`31`** `<figure>` wrappers).
- **Aged-scan collapse (`v2d_real_ko_althusius_scan`, ruler `48.08`):** Severe Hangul/Hanja/Latin gibberish (`암두지우스`, `흙며니즘사상`, `교향권력`, `재구이형`, `suum`, `(52)→(62)`), garbled TOC (`I. 2. 제1 의 2. 提走`, `서구 소대표`, `이산적 보대`), `4` spurious university-stamp image crops (`376×378`–`430×451`px), `9`-block `p10→p11` seam split, `HF% = 75.0%` running header/footer leak.
- **Mid-sentence footnote splice + duplication (`v2d_ja_tategaki_scan`):** p1 inserts `※「塵劫記」...` mid-sentence after `和算を` AND duplicates it in the next `<p>`; misreads `一一〇・七五 → 二〇・七五` (verified against `unspine`'s `一一〇・七五` & PDF PNG), `間縄 → 間範`, `関孝和 → 閔孝和`; misnests `補論` under `第四講` and `主要年表` under `補論`.
- **Numeric & Hanzi/Hangul OCR drift:** `v2d_zht_book_digital` (`十一點八 → 一點八`, `渦度 → 溷度/溼度`, `棲蘭山 → 樓蘭山`, `檜木 → 檣木`, `逕流 → 逐流`); `v2d_ko_tables_report` (`전역별`, `이용 껴이`, `마이크로폴필먼트`, `노선과부산`); `v2d_ko_twoup_scan` (`차마`, `棋包`, `귀높을`, `있는 이유`, `글루펩`, inline `fn2` mid-body, missing `제2장–제4장` TOC); `v2d_real_zhs_pubchoice` (`理论基石 → 理论基础`, `支持一反对`, dropped fn1, `三` nested under `二`, missing `三（一）`).
- **TOC & spacing defects:** `v2d_real_en_sae_annot` drops `Section 3` heading and misnests §§3–6 under `2`, pervasive hyphen-space splits (`low- complexity`, `Swiss- Prot`, `P- loop`); `v2d_real_ko_local_creators` emits `Preface`, drops `제1장 서론`, splits `‘생` / `활인구’` across footnote 7, mid-word Hangul spaces; `v2d_real_ko_phwr_walk_scan` has `걷기실천을` title typo, `p1→p2` 11-block split, and `2` small badge crops (`102×105`, `131×62`px) alongside 4 figures; `v2d_real_en_genzh_scan` splices Chinese `2.1` mid-sentence into English p6 and drops diacritics (`Ch'iehyun`, `Peres`).

### 6.3 Real `unspine M2` Defects Re-Confirmed (Honest Audit)
- **Major #1 — `v2d_real_en_genzh_scan` p2 raster fallback:** `unspine M2` fell back to a fixed raster PNG on p2 (`PART ONE`, `1.1–1.3`), causing Gemini's lone `PDFCRAFT` win (`-0.75`) and Meta's `Pos-Inc` (`-0.25`); also `Ch'iehün` (drops `y`) and spurious `Section 4` TOC entry.
- **Major #2 — `v2d_ko_tables_report` Table 4 HTML overflow + typo:** `<th rowspan="2">` plus 3 empty `<th></th>` cells in row 2 (9-column overflow) + `희생ESS` typo (whereas `pdf-craft` produced a valid 6-col grid with `회생ESS`).
- **Confirmed `v2d_real_ko_phwr_walk_scan` seam & TOC gaps:** `Figure 2` splits `give them a sense` / `of accomplishment` at `p11→p12`; omits `①②③` / `Key messages` from TOC.
- **Confirmed `v2d_real_zhs_pubchoice` fragmentation & misplaced noteref:** Table 2 split across 3 `<table>` blocks (`4` total vs `2` source tables), final TOC heading split (`五、公共政策的量子干涉机制：` + `涉机制：...`), `[noteref:1]` placed mid-sentence (`政府公共性的[noteref:1]理想化预设`) rather than on author `赵恢林¹`.
- **Minor slips:** `v2d_ja_tategaki_scan` (stray `［`, ruby `劫(こ)` drops `う`, `獻` variant); `v2d_ko_twoup_scan` (`휨→휜`, `번와와`, `기 법`, `0/4` linked noterefs); `v2d_zht_book_digital` (Fig 2-1 caption drops `霧林`, `2/4` linked noterefs); `v2d_real_ko_local_creators` (`지역사회회의`, spurious `Section 1`, stray `)` after `[noteref:1]`); `v2d_real_ko_althusius_scan` (`세제`, `住民`, `충돌`, `잘`, unlinked `52`, dup `問題提起`); `v2d_real_en_sae_annot` (raw LaTeX `10^{-4}` / `F_1` in Abstract).

## 7. Artifacts & Reproducibility

- **Runner (gitignored):** `bench/research/raw/v2_dev_oss_judge/pdf_craft/run_pdfcraft_blind_judge.py` (`prepare`, `run-meta`, `report`; imports `../run_oss_blind_judge.py` read-only).
- **Raw blind outputs (gitignored):** `bench/research/raw/v2_dev_oss_judge/pdf_craft/` (`manifest.json`, `blind_key.json`, `gemini_ab.jsonl`, `meta_ab.jsonl`, `summary.json`, `packets/`, `meta_lean/`).
- **Authoritative spend log:** `bench/spend.jsonl` (`exp_id = "OSS-BLIND-JUDGE-W2-PDFCRAFT"`, `20/20` HTTP 200, **`$0.358128 USD`** / `$0.40` cap).
