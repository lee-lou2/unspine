# 2-Family Position-Swapped Blind Visual Judge: `unspine M2` vs `IBM Granite Docling V2 2B` (`dev-B`)

- **Experiment ID:** `OSS-BLIND-JUDGE-W2-GRANITE`
- **Comparison (`n = 10` `dev-B` holdout books, `20` swapped pairs):** `unspine M2` (`Row A`, `m2_final_r1/epubs/`) vs `IBM Granite Docling V2 2B` (`ibm-granite/granite-docling-v2-2b`, `Apache-2.0`, `mlx-vlm 0.8.5` BF16 + `docling-core 2.110.0` + `pandoc 3.10`, `v2_dev_competitors/granite_docling_v2_2b/`)
- **Split:** All 10 `dev-B` holdout books (`106` physical / `112` logical pages; `5` KO, `2` EN, `1` JA, `1` ZH-Hans, `1` ZH-Hant; `5` digital, `5` scanned incl. `2` authentic 0-char scans and `1` 2-up spread) from `corpus/v2/dev_split.json` (`4d75fc4c...`).
- **Context (`eval-ruler-v2.1` all-29 `dev` means):** `unspine M2` **`92.47`** (2×-cold mean: R1 `92.65`, R2 `92.28`; `29/29` EPUBCheck) vs **`Granite Docling V2 2B` `72.08`** (`29/29` OK, `29/29` EPUBCheck, `Pos% = 0.0%`, `TOC_F1 = 0.486`, `NES = 0.921`). For W1 context: `MinerU 4.4.6` scored `73.34` (`25/29` EPUBCheck) and `Docling 2.159.1` scored `67.28` (`28/29` OK, `1` crash).
- **`dev-B` (`n = 10`) Ruler Means:** `unspine M2` **`89.12`** (R2 `89.37`) vs `Granite Docling V2 2B` **`73.35`** (W1 `MinerU`: `75.38`; W1 `Docling`: `66.94`, `74.38` ok-only).
- **Strict Scope:** Zero edits to `crates/`, tracked eval scripts, or `.env`; zero git commits; zero access to sealed corpus or `corpus/v2/test/`.
- **Total Meta API Spend:** **`$0.3365 USD`** (`20/20` HTTP 200 calls, **`0` HTTP 429s**, **`0` errors**, cap `$0.40 USD`, abort threshold `$0.395 USD`, avg `$0.0168/call`, avg latency `12.52s`; logged atomically to `bench/spend.jsonl` under `OSS-BLIND-JUDGE-W2-GRANITE` via `bench/research/api_client.py`).

## 1. Executive Summary

| Judge Family | Pairs | `unspine` W–T–L (Pos-Inc) | Position Consistency | Position Picks (`A` / `B` / `TIE`) | `cal4` Mean (`U` / `G` / `Δ`) | `TOC` Mean (`U` / `G` / `Δ`) | Cross-Family Verdict Agree | Spend |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **Meta `muse-wonder-full-1.0`** (`low`) | 20 | **`8W – 0T – 1L`** (`1`) | **`9/10` (90.0%)** | `11` / `9` / `0` | **`4.30` / `3.36` / `+0.94`** | **`4.35` / `2.45` / `+1.90`** | **`9/10` (90.0%)** (`κ = 0.630`) | `$0.3365` |
| **Gemini Helium XHigh** | 20 | **`9W – 0T – 1L`** (`0`) | **`10/10` (100.0%)** | `10` / `10` / `0` | **`4.53` / `3.55` / `+0.98`** | **`4.30` / `2.60` / `+1.70`** | *(same pair)* | `$0.0000` |

**Headline Takeaway:** Both independent judge families **unanimously** corroborate `eval-ruler-v2.1`'s ranking (**`unspine M2` beats `Granite Docling V2 2B` by `+0.94` to `+0.98` on `cal4` and `+1.70` to `+1.90` on `TOC`**, with **`90.0%` exact agreement and `κ = 0.630`** — no prevalence artifact because **both** families awarded **`v2d_real_en_genzh_scan`** to `Granite V2 2B`). Unlike W1 where Meta alone picked `MinerU` on `genzh_scan`, Granite beat `unspine M2` on **both** judge families (`-1.25` / `-1.75`) and on the ruler (`79.53` vs `71.72`, `Δ = -7.81`) because `unspine M2` rasterized PDF p2 while Granite produced clean reflowable HTML prose and preserved `Ch’iehyün`. Meanwhile, Granite's **`0.0%` positive cross-page stitch rate**, flat/typo-ridden TOCs, `0/0` linked footnotes, `0/26` descriptive `alt` tags (plus leaked DocLang caption tags), aged-KO repetition loop (`28` `U+FFFD`), and vertical-JA kanji/numeric drift keep it well behind `unspine M2`.

## 2. Mean Absolute 1–5 Accuracy Rubric Scores & Axis W–T–L

| System / Judge | `text_completeness` | `reading_order` | `tables_figures` | `reading_experience` | **`cal4` Mean** | `toc_navigation` *(sep.)* |
|---|---:|---:|---:|---:|---:|---:|
| **`unspine M2`** — Meta | **4.20** | **4.30** | **4.50** | **4.20** | **4.30** | **4.35** |
| `Granite V2 2B` — Meta | 3.30 | 3.20 | 4.15 | 2.80 | 3.36 | 2.45 |
| **`unspine M2`** — Gemini | **4.70** | **4.70** | **4.40** | **4.30** | **4.53** | **4.30** |
| `Granite V2 2B` — Gemini | 4.30 | 3.10 | 3.90 | 2.90 | 3.55 | 2.60 |

*Position-consistent axis W–T–L (`U` / `G` / `TIE` / `Pos-Inc`) and cross-family agreement (`n = 10`):*

| Axis | Meta W–T–L (Pos-Inc) | Gemini W–T–L (Pos-Inc) | Mean `Δ` Meta / Gemini | Cross-Family Exact Agree (`κ`) |
|---|---|---|---|---|
| `text_completeness` | `7 / 1 / 0` (`2`) | `4 / 1 / 5` (`0`) | `+0.90` / `+0.40` | `5/10` (`κ = 0.296`) |
| `reading_order` | `8 / 1 / 0` (`1`) | `9 / 1 / 0` (`0`) | `+1.10` / `+1.60` | **`9/10` (`κ = 0.630`)** |
| `tables_figures` | `3 / 1 / 4` (`2`) | `4 / 2 / 4` (`0`) | `+0.35` / `+0.50` | `6/10` (`κ = 0.429`) |
| `reading_experience` | `8 / 1 / 0` (`1`) | `7 / 0 / 3` (`0`) | `+1.40` / `+1.40` | `7/10` (`κ = 0.318`) |
| `toc_navigation` *(sep.)* | `9 / 1 / 0` (`0`) | `9 / 1 / 0` (`0`) | `+1.90` / `+1.70` | **`10/10` (`κ = 1.000`)** |

*Cross-family continuous agreement (`2n = 20` book-system points):* **`Spearman ρ = 0.793`, `Pearson r = 0.761`** (`cal4 Δ`, `n = 10`: `ρ = 0.590`, `r = 0.770`).

## 3. Blind Protocol, Anonymization & Verification

- **Reused exact W1 pipeline** (`bench/research/raw/v2_dev_oss_judge/run_oss_blind_judge.py` imported unmodified by `granite_v2_2b/run_granite_blind_judge.py`): same `DEVB_PAGE_PLAN`, 150-DPI source PDF page PNGs, unlabeled cross-page seam excerpts, full `nav.xhtml` TOC trees, neutral `[EMBEDDED_IMAGE #N: WxHpx]` placeholders (all `alt` text stripped), omitted XHTML spine-file counts, and stripped Pandoc `title_page.xhtml` wrappers (`10/10` Granite books stripped) + exact `book_id` strings replaced with `[UNTITLED_FALLBACK]`.
- **Extended leak scan (`0` hits across all 20 full & 20 lean packets):** Added `granite`, `doclang`, `mlx[-_ ]?vlm`, `pypdfium`, `ibm[-_ ]?granite`, `docling[-_ ]?core`, `granite[-_ ]?docling` on top of W1's regex set.
- **XML `<table>` parity (`100%` OK, `0` `<details>` fallbacks):** `U / G` raw-vs-extracted counts matched on every book (`ko_tables_report` `7/7`, `en_genzh_scan` `1/0`, `en_sae_annot` `2/2`, `zhs_pubchoice` `4/3`, `zht_book_digital` `3/3`; remaining 5 books `0/0`).
- **Strict blinding order:** Opaque packets `R01`–`R20` (`seed = 2026122103`, Batch 1 `R01`–`R10`, swapped Batch 2 `R11`–`R20`) were judged by Gemini against all 20 high-res PDF PNGs and frozen to `gemini_ab.jsonl` **before** running the Meta probe/batch and **before** reading `blind_key.json`, `manifest.json`, or `scores_granite_docling_v2_2b/`.
- **Disclosures:** Single-session Gemini cannot mathematically eliminate cross-turn Batch 1→2 memory (the stateless Meta API serves as the memoryless swap control). `muse-wonder-full-1.0` shares the Meta Muse family with `unspine M2`'s vision backend (`muse-ember-1.1`), mitigated by stripping `alt`/CSS/filenames/spine counts and logging concrete PDF-verified errors (`eA`/`eB`). Dynamic model prefix was read from `.env` at runtime; pacing stayed `>= 8.5s` start-to-start (`<= 7.06 RPM`).

## 4. Per-Book Blind Verdict & Score Table (`n = 10` `dev-B`)

| `book_id` | Lang/Scan (P) | Shown | Ruler `U` / `G` (`Δ`) | `TOC_F1` `U`/`G` | **Meta** O1/O2 → **Verdict** (`cal4` `U`/`G`/`Δ`, `TOC` `U`/`G`) | **Gemini** O1/O2 → **Verdict** (`cal4` `U`/`G`/`Δ`, `TOC` `U`/`G`) | Agree? |
|---|---|---|---|---|---|---|---|
| `v2d_ja_tategaki_scan` | ja/scn (10) | p1, p5 | `78.48` / `75.80` (`+2.68`) | `0.817`/`0.817` | `U`/`U` → **`U`** (`4.63`/`3.25`/`+1.38`, `5.0`/`3.0`) | `U`/`U` → **`U`** (`4.75`/`3.00`/`+1.75`, `4.0`/`2.0`) | **YES** |
| `v2d_ko_tables_report` | ko/dig (8) | p2, p5 | `98.42` / `75.33` (`+23.09`) | `0.923`/`0.548` | `U`/`U` → **`U`** (`5.00`/`3.50`/`+1.50`, `5.0`/`2.0`) | `U`/`U` → **`U`** (`4.25`/`3.75`/`+0.50`, `5.0`/`3.0`) | **YES** |
| `v2d_ko_twoup_scan` | ko/2up (6/12) | p1, p3 | `98.08` / `70.32` (`+27.76`) | `0.924`/`0.530` | `U`/`U` → **`U`** (`5.00`/`3.25`/`+1.75`, `5.0`/`2.0`) | `U`/`U` → **`U`** (`4.75`/`3.50`/`+1.25`, `5.0`/`2.0`) | **YES** |
| `v2d_real_en_genzh_scan` | en/scn* (10) | p2, p6 | `71.72` / **`79.53`** (`-7.81`) | `0.093`/`0.512` | `G`/`G` → **`G`** (`3.00`/`4.25`/`-1.25`, `2.5`/`4.0`) | `G`/`G` → **`G`** (`3.00`/`4.75`/`-1.75`, `2.0`/`4.0`) | **YES** |
| `v2d_real_en_sae_annot` | en/dig (12) | p1, p9 | `98.54` / `74.72` (`+23.82`) | `0.950`/`0.682` | `U`/`U` → **`U`** (`4.25`/`3.63`/`+0.62`, `4.5`/`2.5`) | `U`/`U` → **`U`** (`4.75`/`4.25`/`+0.50`, `5.0`/`3.0`) | **YES** |
| `v2d_real_ko_althusius_scan` | ko/scn* (12) | p1, p10 | `94.48` / `67.17` (`+27.31`) | `1.000`/`0.450` | `U`/`U` → **`U`** (`5.00`/`2.88`/`+2.12`, `5.0`/`1.5`) | `U`/`U` → **`U`** (`4.75`/`2.00`/`+2.75`, `4.0`/`1.0`) | **YES** |
| `v2d_real_ko_local_creators` | ko/dig (14) | p4, p7 | `87.09` / `69.99` (`+17.10`) | `0.778`/`0.333` | `U`/`U` → **`U`** (`3.88`/`2.88`/`+1.00`, `4.0`/`2.0`) | `U`/`U` → **`U`** (`4.50`/`3.50`/`+1.00`, `4.0`/`3.0`) | **YES** |
| `v2d_real_ko_phwr_walk_scan` | ko/scn (14) | p1, p11 | `70.90` / `73.31` (`-2.41`) | `0.000`/`0.471` | `U`/`G` → **`Pos-Inc`** (`3.38`/`3.63`/`-0.25`, `4.0`/`2.5`) | `U`/`U` → **`U`** (`4.75`/`3.25`/`+1.50`, `5.0`/`2.0`) | NO |
| `v2d_real_zhs_pubchoice` | zh_hans/dig (12) | p1, p9 | `95.11` / `71.10` (`+24.01`) | `0.931`/`0.412` | `U`/`U` → **`U`** (`4.13`/`3.38`/`+0.75`, `3.5`/`2.5`) | `U`/`U` → **`U`** (`4.75`/`4.00`/`+0.75`, `4.0`/`3.0`) | **YES** |
| `v2d_zht_book_digital` | zh_hant/dig (8) | p2, p4 | `98.41` / `76.28` (`+22.13`) | `0.921`/`0.600` | `U`/`U` → **`U`** (`4.75`/`3.00`/`+1.75`, `5.0`/`2.5`) | `U`/`U` → **`U`** (`4.75`/`3.50`/`+1.50`, `5.0`/`3.0`) | **YES** |

*Asterisk (`*`) = authentic 0-char real-world scan. All 10 books passed `EPUBCheck v5.4.0` on both `unspine M2` and `Granite V2 2B`.*

## 5. `eval-ruler-v2.1` Calibration Check

| Correlation | `Granite V2 2B` (W2) | W1 `MinerU 4.4.6` *(ref.)* | W1 `Docling 2.159.1` *(ref.)* |
|---|---:|---:|---:|
| **Meta absolute `cal4` vs Ruler `R1` (`2n`)** | **`ρ = 0.842`, `r = 0.858`** | `ρ = 0.683`, `r = 0.702` | `ρ = 0.745`, `r = 0.892` |
| **Gemini absolute `cal4` vs Ruler `R1` (`2n`)** | **`ρ = 0.678`, `r = 0.681`** | `ρ = 0.682`, `r = 0.688` | `ρ = 0.805`, `r = 0.797` |
| Meta `cal4 Δ` vs Ruler `R1 Δ` (`U − C`) | **`ρ = 0.644`, `r = 0.786`** | `ρ = 0.427`, `r = 0.533` | `ρ = 0.900`, `r = 0.934` |
| Gemini `cal4 Δ` vs Ruler `R1 Δ` (`U − C`) | `ρ = 0.152`, `r = 0.451` | `ρ = -0.136`, `r = -0.030` | `ρ = 0.600`, `r = 0.378` |
| Meta `cal4 Δ` vs `2×-cold` mean `U − C` | `ρ = 0.486`, `r = 0.738` | `ρ = 0.451`, `r = 0.479` | `ρ = 0.700`, `r = 0.929` |
| Gemini `cal4 Δ` vs `2×-cold` mean `U − C` | `ρ = -0.012`, `r = 0.398` | `ρ = -0.167`, `r = -0.036` | `ρ = 0.500`, `r = 0.311` |
| Meta `TOC Δ` vs Ruler `TOC_F1 Δ` | **`ρ = 0.505`, `r = 0.664`** | `ρ = -0.020`, `r = 0.478` | `ρ = 0.400`, `r = -0.041` |
| Gemini `TOC Δ` vs Ruler `TOC_F1 Δ` | `ρ = 0.038`, `r = 0.356` | `ρ = -0.025`, `r = 0.250` | `ρ = 0.158`, `r = -0.241` |

*Why `v2d_real_ko_phwr_walk_scan` produced Meta `Pos-Inc` (`order1=U`, `order2=G`):* Under the lean packet's tight slice budget, `unspine M2`'s p11 slice started mid-page while Granite kept p11's opening lines and listed `10` images (6 of which are `49×50` to `209×62px` icons/logos/ORCID badges hidden from the stats header count). In `order2` (Granite=`A`), Meta penalized `unspine` for that truncated p11 opening and the `p11→p12` break — even though raw EPUB inspection confirms **both** systems broke `"give them a sense"` → `Figure 2` → `"of accomplishment"` on p11→p12! Meanwhile, ruler `TOC_F1` gave `unspine` `0.000` vs Granite `0.471` (same string-match blind spot seen in W1: `unspine`'s clean 16-entry bilingual TOC lost to Granite's 27-entry flat TOC containing `걸기실천율`, `건기실천율`, `건강의 사회학적 결정요인`, and `연구 논문`).

## 6. Architectural Answer: Where `Granite Docling V2 2B` Matches/Beats vs Fails `unspine M2`

### 6.1 Exact Axes & Pages Where `Granite V2 2B` Matches or BEATS `unspine M2`

1. **`v2d_real_en_genzh_scan` — Unanimous Book Win (`Meta -1.25`, `Gemini -1.75`, Ruler `-7.81`):**
   - `unspine M2` fell back to a fixed raster PNG on PDF p2 (`a_raster_p0002_914a0439.png`, `1137×1568px`, `alt="Rendered facsimile of page 2"`), losing all reflowable text for `PART ONE GENERAL REPORT` and `1.1–1.3`, dropped `y` in `Ch'iehün` on p6, and added spurious `Section 4` in TOC (`TOC_F1 = 0.093`).
   - `Granite V2 2B` extracted **reflowable HTML prose** on p2 (`PART ONE GENERAL REPORT`, `I The Nature of General Chinese`, `1.1–1.3`), preserved **`Ch’iehyün`** on p6, and emitted a clean 11-entry bilingual TOC (`TOC_F1 = 0.512`). *(Shared bug: both systems spliced Chinese `2.1 中國音韻的教學` before English `done on the basis` on p6; Granite also had minor `教舉` typo and `0/0` linked footnotes.)*
2. **`v2d_ko_tables_report` Table 4 HTML Geometry & `회생ESS` (Gemini `tables_figures`: `G=4.0` vs `U=3.0`):**
   - `unspine M2` emitted `<th rowspan="2">` on `투자 분야` / `5년 합계` / `국비 매칭률` **plus** 3 empty `<th></th>` placeholders in row 2 → **9-column HTML overflow/collision**, and misread **`전력·회생ESS 구축`** as `희생ESS`.
   - `Granite V2 2B` emitted **valid 6-column HTML** (`연도별 소요 예산(억 원) - 2026년`, `<colgroup>`, zero overflow) and preserved **`회생ESS`** cleanly (though it lost `<caption>` and flattened headers, and had `밑도`, `마이크로플필먼트`, `즙감`, `영업수재`).
3. **`v2d_real_zhs_pubchoice` Table 2 Fidelity & Unsplit Final TOC Entry:**
   - `unspine M2` split Table 2 into **3 separate `<table>` blocks** (`4` total vs `2` source), corrupting the 4th block's cells (`坍缩结果概率）`, `) 8, P(S_B) 2`) and leaving raw LaTeX `\hat{M}_p`/`\hat{M}_n`; it also split the final TOC entry (`涉机制：…`).
   - `Granite V2 2B` split Table 2 into **2 clean, uncorrupted 6-column tables** (`正向干涉` and `负向干涉`, all probabilities `P(SB) = 0.8, P(SA) = 0.2` / `P(SA) = 0.8, P(SB) = 0.2` and `ˆMp`/`ˆMn` intact) and kept the **complete final TOC entry** (`五、公共政策的量子干涉机制：提升社会福利的量子策略`). *(Granite did duplicate row header `决策机制` on Table 1 soft wrap and broke both seams.)*
4. **`v2d_real_en_sae_annot` Math Typography (Meta `reading_experience`: `G=4.0` vs `U=3.5`):**
   - `Granite V2 2B` rendered clean HTML inline math (`<span class="math inline">` → `10−4`, `F1`) via Pandoc vs `unspine M2`'s raw LaTeX (`10^{-4}`, `F_1`). *(Granite lost Figure 4's caption inside `<figcaption aria-hidden="true">Image</figcaption>`, leaked `<p>Chemistry molecular structure</p>`, output smaller `775×387` vs `1049×528px`, listed author `Aditya N. Singh` in TOC, and misspelled `REPRODICIBILITY STATEMENT`.)*
5. **Operational Reliability & Math `U+FFFD` Robustness:**
   - `29/29` OK, `29/29` `EPUBCheck v5.4.0` PASS, `0` crashes (vs `Docling`'s `ja_tategaki_scan` crash and `MinerU`'s `4/29` EPUBCheck failures), and **`0` `U+FFFD`** on `v2d_real_zhs_pubchoice` (vs `MinerU=10`, `Docling=95`). Only `2/29` Granite books contained `U+FFFD` (`althusius_scan=28`, `butterfly_ws_scan=5`).

### 6.2 Exact Systemic Failures of `Granite Docling V2 2B` vs `unspine M2`

- **Cross-page seam stitching (`Pos% = 0.0%` across ALL 29 books):** Every single positive cross-page boundary stays broken — e.g., `local_creators` inserts a footnote `<ol>` directly mid-word between `‘생` and `활인구8)’`; `phwr_walk_scan` splits `확인하고 있` / `다.` across 19 blocks; `ko_tables_report` splits `노선과` / `부산 1개`; `ko_twoup_scan` splits `귀솟음 기` / `법이`; `zht_book_digital` splits `強紫外` / `線，壓低` (changing `、`→`，`); `pubchoice` breaks `p1→p2` across 3 blocks and splits `个体理` / `性行为`.
- **Flat, noisy, typo-ridden TOC (`Meta 2.45 vs 4.35`, `Gemini 2.60 vs 4.30`, `10/10` agree `κ = 1.000`):** Flattened heading hierarchy on `9/10` books (only `phwr_walk_scan`'s EN half nests), author/publisher/kicker leaks (`최영석`, `Aditya N. Singh`, `국가철도교통통계센터`, `연구 논문`), OCR typos (`壓劫記`, `点鐞術`, `그렇이질`, `지봉`, `즙감`, `영업수재`, `사구 군대료`, `걸기실천율`, `건기실천율`, `淘度`, `REPRODICIBILITY`), and Pandoc `title_page.xhtml` `<book_id>` wrapper injected on `10/10` books.
- **Aged Korean/Hanja scan (`v2d_real_ko_althusius_scan`):** Heavy Hangul/Hanja/Latin corruption (`法體系學뿌`, `눈民`, `算法으로 무터`, `결탄한`, `soucraineté`, `52→62`, unreadable TOC `사구 군대료`), **`28` `U+FFFD` chars + hallucinated repetition loop** (`Limnaeus는 / Arnisaeus는 특히 2019 자 환경과...` repeated 3×), and **`7` spurious university-stamp crops** (`178×217` to `183×191px`, `alt="Image"`).
- **Vertical Japanese scan (`v2d_ja_tategaki_scan`):** Maintained RTL column flow better than `MinerU`'s reversed p5, **but** produced severe kanji/content errors (`壓劫記`, `点鐞術`, `興地全図`, `十二間`, `連鑛`, `十地`, `改正`), a garbled/hallucinated p1 sentence merging footnote text, and misread footnote **`※3 → ※5`** while dropping `一` from `〇・一パーセント` → `〇・パーセント` (10× numeric error).
- **Korean 2-up spread (`v2d_ko_twoup_scan`):** Separated left/right spread pages cleanly (unlike `Docling`'s interleaved lines), **but** suffered `25+` Hangul/Hanja OCR errors (`栱터`, `흡벽`, `기동`, `그렇이질`, `지봉`, `거뜻히`, `쇠몬`, `합수율`, `훈개미`), inline footnote 2, broken seams, and flat typo TOC.
- **Korean scanned journal (`v2d_real_ko_phwr_walk_scan`):** Systemic **`걷기 → 건기`** substitution across the Korean abstract/intro/keywords/TOC, `19`-block `p1→p2` split, and **`6` tiny icon/logo/ORCID crops** (`49×50`, `77×31`, `109×41`, `110×46`, `182×68`, `209×62px`).
- **Footnotes, `alt` text & leaked DocLang picture labels (`0` across all 10 `dev-B` books):** **`0/0` `<noteref>/<footnote>` links** (vs `unspine M2`: **`68/101`**), **`0/26` descriptive `alt` tags** (vs `unspine M2`: **`14/14`**), generic `<figcaption aria-hidden="true">Image</figcaption>` replacing real captions, and leaked DocLang figure-class paragraphs (`Line chart`, `Bar chart`, `Scatter chart`, `Chemistry molecular structure`, `Icon`, `Logo`, `Flow chart`) injected directly into body text after every `<figure>`.
- **Non-blocking `unspine M2` defects re-confirmed:** `en_genzh_scan` p2 raster fallback + `Ch'iehün` + `Section 4` + p6 Chinese/EN splice; `ko_tables_report` Table 4 `rowspan`+empty-`<th>` 9-col overflow + `희생ESS`; `pubchoice` Table 2 3-way split + cell corruption + raw LaTeX + split final TOC; `phwr_walk_scan` Figure 2 splitting `"give them a sense"` / `"of accomplishment"`; `sae_annot` raw LaTeX `10^{-4}` / `F_1`; `zht_book_digital` dropping `霧林` in Fig 2-1 caption; `ja_tategaki_scan` stray `［` + ruby `劫(こ)` + `文獻`; `local_creators` `지역사회회의` + `Section 1` + stray `)`.

## 7. Artifacts & Reproducibility

- **Standalone runner (gitignored):** `bench/research/raw/v2_dev_oss_judge/granite_v2_2b/run_granite_blind_judge.py` (`prepare`, `run-meta`, `report`; imports helpers unmodified from `../run_oss_blind_judge.py`).
- **Raw blind outputs (gitignored):** `bench/research/raw/v2_dev_oss_judge/granite_v2_2b/` (`manifest.json`, `blind_key.json`, `gemini_ab.jsonl`, `meta_ab.jsonl`, `summary.json`, `packets/`, `meta_lean/`). W1 `mineru/` and `docling/` untouched.
- **Authoritative spend log:** `bench/spend.jsonl` (`exp_id = "OSS-BLIND-JUDGE-W2-GRANITE"`, `20/20` HTTP 200, **`$0.3365 USD`** / `$0.40` cap).
