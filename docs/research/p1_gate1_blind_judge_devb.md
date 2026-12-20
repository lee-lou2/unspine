# Gate-1 2-Family Position-Swapped Blind A/B Judge (`dev-B` Holdout, `n=10`)

- **Comparison:** `WAVEC Row A` (`bench/research/raw/wavec_cand_r1/epubs/`, `m2/candidate` `017d24d` without `--titlepage-landmark`) vs `BASE-v2.1` (`bench/research/raw/base_v2_1_ember/epubs/`, `da0e54c` default pipeline)
- **Split:** ALL `10` untouched `dev-B` holdout books (`106` physical / `112` logical pages; `5` KO, `2` EN, `1` JA, `1` ZH-Hans, `1` ZH-Hant; `5` digital, `5` scanned incl. `2` authentic 0-char scans and `1` 2-up spread) from `corpus/v2/dev_split.json` (`4d75fc4c...`)
- **Strict Scope:** Zero edits to `crates/`, zero git commits, zero access to `corpus/v2/test/`.
- **Total API Spend:** **`$0.3282 USD`** (`21` HTTP 200 calls, **`0` HTTP 429s**, **`0` errors**, cap `$0.45 USD`; logged atomically to `bench/spend.jsonl` under `GATE1-BLIND-JUDGE-DEVB` via `bench/research/api_client.py`).

## 1. Executive Summary

| Judge Family | Model / Mode | Eval Calls | `WAVEC` W–T–L (Pos-Inc) | Position Consistency | Position Picks (`A` / `B` / `TIE`) | Mean 4-Axis Δ (`WAVEC − BASE`) | Mean TOC Δ (`WAVEC − BASE`) | Spend |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| **Family 1 (Stateless API)** | `muse-wonder-full-1.0` (`low`) | 20 (`10×2`) | **`7W – 0T – 3L`** (`0`) | **`10/10` (100.0%)** | `10` / `10` / `0` | **`+0.44`** | **`+1.25`** | `$0.3282`* |
| **Family 2 (Direct Visual)** | Gemini Helium XHigh | 20 (`10×2`) | **`7W – 1T – 2L`** (`0`) | **`10/10` (100.0%)** | `9` / `9` / `2` | **`+0.78`** | **`+1.30`** | `$0.0000` |

*Total includes 1 discarded initial full-size probe (`$0.0274`, `pt=5052, ct=1023`) + 1 lean `order1` probe reused as `v2d_ja_tategaki_scan__order1` (`$0.0231`, `pt=3588, ct=1025`) + 18 lean calls (`$0.2777`, avg `$0.0146/call`). Active 20 calls cost `$0.3007`.*

- **Cross-Family Agreement (Overall Swapped Verdict):** **`7/10` (`70.0%`)** exact agreement, Cohen's **κ = `0.333`** (depressed by class skew since both families pick `WAVEC` on `7/10` books, raising expected chance agreement `P_e = 0.55`). Continuous **4-axis calibrated score-delta correlation between Meta and Gemini is `Spearman ρ = 0.916` / `Pearson r = 0.915`**, and full-book **`toc_navigation` verdict agreement is `9/10` (`90.0%`, κ = `0.756`)**.
- **Correlation with `eval-ruler-v2.1` (`WAVEC − BASE`):** Both families track the deterministic ruler cleanly across all 10 `dev-B` books — Meta 4-axis Δ vs R1 ruler Δ: **`ρ = 0.585`, `r = 0.687`** (vs 2×-cold mean Δ: **`ρ = 0.683`, `r = 0.712`**); Gemini 4-axis Δ vs R1 ruler Δ: **`ρ = 0.517`, `r = 0.593`** (vs 2×-cold mean Δ: **`ρ = 0.535`, `r = 0.607`**).
- **Gate-1 Takeaway:** Independent 2-family position-swapped blind judging **confirms `WAVEC Row A`'s holdout gain (`7W` on both families, `100%` position consistency, `ρ = 0.916` cross-family score alignment)** while pinpointing **3 real residual defects** (`v2d_ko_twoup_scan` minor OCR + missing `<noteref>`, `v2d_real_en_genzh_scan` bilingual p6→p7 splice + spurious `Section 5/6` TOC headings, and `v2d_real_ko_althusius_scan` p10 aged-scan OCR + fewer linked `<noteref>`s) and **2 `eval-ruler-v2.1` blind spots** (`v2d_real_ko_phwr_walk_scan` TOC `0.000` despite spotless 16-entry bilingual TOC; `v2d_ko_twoup_scan` seam penalty from a single OCR word `완벽히→완전히`).

## 2. Blind Protocol, Parity Verification & Methodological Disclosures

1. **Strict Anonymization & Parity Check:**
   - All OPF metadata, tool/generator names, timestamps, filenames, image hashes, comments, CSS classes (`table-fallback-text`, etc.), `id`s, and `data-*` attributes were stripped into pure semantic markup (`<h1>`–`<h6>`, `<p>`, `<table>` with `<caption>`/`<tr>`/`<th>`/`<td>`/`colspan`/`rowspan`, `<figure>`, `[EMBEDDED_IMAGE #N: WxHpx alt="..."]`, `<figcaption>`, `<equation>`, `<footnote>`, `[noteref:...]`, `<details><summary>...</summary><table>...</table></details>`).
   - **XML `<table>` Extraction Parity (10/10 OK):** Fixed an initial `<details>` handler that would have flattened `BASE-v2.1`'s nested fallback tables, and verified exact raw-XHTML vs extracted `<table>` parity across all 10 books: `v2d_ko_tables_report` (`7/7` both), `v2d_real_en_genzh_scan` (`1/1` both), `v2d_real_en_sae_annot` (`2/2` both), `v2d_real_zhs_pubchoice` (`2/2` both), `v2d_zht_book_digital` (`3/3` both); remaining 5 books `0/0` both.
   - **Automated Leak Scan:** `0` hits across all 20 packets for tool names, run flags, `OEBPS/`, `.epub`, image filenames, model names, or private identifiers.
2. **Objective Source-Driven Page Selection (2 Representative Pages + Unlabeled Seams + Full `nav.xhtml` TOC):**
   - Chosen purely from `truth.json` / `pdfimages` before inspecting candidate EPUBs: covering a dense body/table/figure/seam page and a heading/opening/scan page per book (`pages` listed in Table 3).
   - Full `<nav epub:type="toc">` tree (indented by nesting depth; `<nav epub:type="landmarks">` omitted) was included in full for both candidates.
   - Unlabeled cross-page seam excerpts (`tail` → `head` with `tail_match`, `head_match`, `same_block`) were included without revealing GT `positive`/`negative` stitch labels.
3. **Axis Separation (W10 Calibration):**
   - **4 W10-calibrated page axes** (`text_completeness`, `reading_order`, `tables_figures`, `reading_experience`) scored strictly from the 2 shown pages & seam excerpts (`empty/unusable = 1` all axes; `no tables/figures and none hallucinated = 5`).
   - **Full-book `toc_navigation`** evaluated and reported **separately** by comparing the full `nav.xhtml` tree directly against source PDF structure (note: W10 rejected `toc_navigation` κ=`0.226` against strict string-match `toc_chapter_f1`, so it is kept distinct from the 4 page axes).
4. **Honest Bias & Budget Disclosures:**
   - **Meta `muse-wonder-full-1.0` lean budget optimization:** Dynamic model prefix read from `UNSPINE_VISION_MODEL` (never hardcoded); sequential `>= 10.5s` start-to-start pacing (`<= 5.71 RPM`, zero 429s) with explicit `30/60/120s` 429 backoff. Probe v1 (`1328×962`, full text, verbose JSON) cost `$0.0274/call` (`~$0.55` projected > `$0.45`). Switching Meta to a symmetric lean canvas (`768px`-wide side-by-side JPEG, `prose<=400`/`media<=750`/`seam<=160` chars, **full `nav.xhtml` TOC untouched**, compact-key JSON, `"Think very briefly (<300 reasoning tokens)"`, `reasoning_effort="low"`, `max_tokens=1400`) cut calls 3–20 to **`$0.0146/call`** (total **`$0.3282`**). Note: `v2d_ja_tategaki_scan__order1` reused lean probe v2 (`988×722`, `3693` chars, `$0.0231`) while `order2` used the final `768×566` lean packet (`$0.0148`); both orders agreed (`WAVEC`).
   - **Meta same-family disclosure:** `muse-wonder-full-1.0` shares the Meta Muse family with `muse-ember-1.1` (used by **both** `WAVEC` and `BASE-v2.1` pipelines). Because both candidates use the same transcription model family, stylistic preference cancels symmetrically between A and B; Gemini Helium still serves as an independent cross-family control.
   - **Gemini Helium single-session & probe-stdout disclosures:** All 20 Gemini blind packets (`G01`–`G20`, shuffled across 2 swapped batches with `blind_key.json` unread until after scoring) were frozen to `gemini_ab.jsonl` **before** unmasking and **before** running the 18 remaining Meta calls. However: (a) within a single session, cross-turn memory of identical PDF page images between Batch 1 and Batch 2 cannot be mathematically zeroed out (stateless Meta API serves as the memoryless swap control); (b) before Batch 1 was frozen, 1 stdout line from initial cost probe v1 printed `v2d_ja_tategaki_scan__order1 -> A->WAVEC` (without revealing which opaque `Gxx` ID mapped to which order).
   - **Subtle `alt` text cue:** Image `alt` text was sanitized for leaks but retained because accessibility descriptions are a genuine EPUB 3 output feature.

## 3. Per-Book Blind Verdict Table (All 10 `dev-B` Holdout Books, Unmasked Post-Scoring)

| `book_id` | Lang/Type (Pages) | Shown Pages | **Meta** O1 / O2 → **Verdict** | Meta 4-Axis Δ (`TC`/`RO`/`TF`/`RE`) \| `TOC` Δ | **Gemini** O1 / O2 → **Verdict** | Gemini 4-Axis Δ (`TC`/`RO`/`TF`/`RE`) \| `TOC` Δ | Agree? | Ruler R1 Δ (2× Mean Δ) |
|---|---|---|---|---|---|---|---|---|
| `v2d_ja_tategaki_scan` | ja/scn (10) | p1, p5 | `WAVEC`/`WAVEC` → **`WAVEC`** | `+1.0`/`0.0`/`0.0`/`+1.0` \| `+1.5` | `WAVEC`/`WAVEC` → **`WAVEC`** | `+1.0`/`+1.0`/`0.0`/`+1.0` \| `+1.0` | **YES** | `-4.04` (`-0.68`) |
| `v2d_ko_tables_report` | ko/dig (8) | p2, p5 | `WAVEC`/`WAVEC` → **`WAVEC`** | `+1.0`/`+0.5`/`0.0`/`+0.5` \| `+2.5` | `WAVEC`/`WAVEC` → **`WAVEC`** | `0.0`/`+1.0`/`+1.0`/`+1.0` \| `+3.0` | **YES** | `+14.01` (`+7.37`) |
| `v2d_ko_twoup_scan` | ko/2up-scn (6/12) | p1, p3 | `BASE`/`BASE` → **`BASE`** | `-1.0`/`-1.0`/`0.0`/`-1.0` \| `0.0` | `BASE`/`BASE` → **`BASE`** | `-1.0`/`0.0`/`0.0`/`-1.0` \| `0.0` | **YES** | `-3.96` (`-3.95`) |
| `v2d_real_en_genzh_scan` | en/scn* (10) | p2, p6 | `WAVEC`/`WAVEC` → **`WAVEC`** | `+1.0`/`0.0`/`0.0`/`0.0` \| `-1.0` | `BASE`/`BASE` → **`BASE`** | `0.0`/`0.0`/`0.0`/`0.0` \| `-2.0` | NO | `+3.19` (`+2.68`) |
| `v2d_real_en_sae_annot` | en/dig (12) | p1, p9 | `WAVEC`/`WAVEC` → **`WAVEC`** | `+1.5`/`+2.5`/`0.0`/`+2.5` \| `+3.0` | `WAVEC`/`WAVEC` → **`WAVEC`** | `+2.0`/`+4.0`/`+1.0`/`+4.0` \| `+3.0` | **YES** | `+10.29` (`+9.36`) |
| `v2d_real_ko_althusius_scan` | ko/scn* (12) | p1, p10 | `BASE`/`BASE` → **`BASE`** | `-1.0`/`0.0`/`0.0`/`-1.0` \| `-1.0` | `WAVEC`/`WAVEC` → **`WAVEC`** | `0.0`/`0.0`/`0.0`/`0.0` \| `+1.0` | NO | `+0.20` (`+5.01`) |
| `v2d_real_ko_local_creators` | ko/dig (14) | p4, p7 | `WAVEC`/`WAVEC` → **`WAVEC`** | `+1.5`/`+1.5`/`0.0`/`+3.0` \| `+1.0` | `WAVEC`/`WAVEC` → **`WAVEC`** | `+1.0`/`+2.0`/`+1.0`/`+3.0` \| `+1.0` | **YES** | `+8.64` (`+8.72`) |
| `v2d_real_ko_phwr_walk_scan` | ko/scn (14) | p1, p11 | `WAVEC`/`WAVEC` → **`WAVEC`** | `+1.5`/`+2.5`/`0.0`/`+1.0` \| `+3.0` | `WAVEC`/`WAVEC` → **`WAVEC`** | `+2.0`/`+4.0`/`+2.0`/`+2.0` \| `+3.0` | **YES** | `+11.57` (`+8.48`) |
| `v2d_real_zhs_pubchoice` | zh_hans/dig (12) | p1, p9 | `WAVEC`/`WAVEC` → **`WAVEC`** | `0.0`/`0.0`/`0.0`/`+1.0` \| `+2.5` | `WAVEC`/`WAVEC` → **`WAVEC`** | `0.0`/`0.0`/`0.0`/`-1.0` \| `+2.0` | **YES** | `+9.24` (`+9.35`) |
| `v2d_zht_book_digital` | zh_hant/dig (8) | p2, p4 | `BASE`/`BASE` → **`BASE`** | `0.0`/`0.0`/`-1.0`/`0.0` \| `+1.0` | `TIE`/`TIE` → **`TIE`** | `0.0`/`0.0`/`0.0`/`0.0` \| `+1.0` | NO | `+0.00` (`+0.00`) |

*Asterisk (`*`) denotes an authentic 0-char real-world scan. Order 1 = `(A=WAVEC, B=BASE-v2.1)`; Order 2 = `(A=BASE-v2.1, B=WAVEC)`. Deltas are `(WAVEC − BASE)` averaged across both orders (`TC=text_completeness`, `RO=reading_order`, `TF=tables_figures`, `RE=reading_experience`, `TOC=toc_navigation`).*

## 4. Per-Axis Swapped W–T–L, Mean Score Deltas & Inter-Family Agreement

| Axis | Status | Meta W–T–L (Pos-Inc) | Meta Mean Δ | Gemini W–T–L (Pos-Inc) | Gemini Mean Δ | Exact Cross-Family Agree | Axis Cohen's κ |
|---|---|---:|---:|---:|---:|---:|---:|
| `text_completeness` | W10-Calibrated | `6–2–2` (`0`) | `+0.55` | `4–5–1` (`0`) | `+0.50` | `7/10` (70%) | `0.531` |
| `reading_order` | W10-Calibrated | `3–5–1` (`1`) | `+0.60` | `5–5–0` (`0`) | `+1.20` | `7/10` (70%) | `0.500` |
| `tables_figures` | W10-Calibrated | `0–7–1` (`2`) | `-0.10` | `4–6–0` (`0`) | `+0.50` | `5/10` (50%) | `0.138` |
| `reading_experience` | W10-Calibrated | `5–2–2` (`1`) | `+0.70` | `5–3–2` (`0`) | `+0.90` | `7/10` (70%) | `0.538` |
| **`toc_navigation`** | **Separate (Full `nav.xhtml`)** | **`7–1–2`** (`0`) | **`+1.25`** | **`8–1–1`** (`0`) | **`+1.30`** | **`9/10` (90%)** | **`0.756`** |

- Note on `tables_figures`: Meta showed 2 `Pos-Inc` cells on `tables_figures` (caused by tie-breaking across `768px` image crops) while giving `BASE` `-1.0` on `v2d_zht_book_digital` (tighter chart crop). Gemini credited `WAVEC` on `v2d_ko_tables_report` (inline `표 1` HTML vs `<details>` raster fallback), `v2d_real_en_sae_annot` (`0` vs `2` `<details>` table fallbacks), `v2d_real_ko_local_creators` (Figure 1 cleanly placed between p4 and p5), and `v2d_real_ko_phwr_walk_scan` (no full-page facsimile of p11).

## 5. Correlation with `eval-ruler-v2.1` Delta (`WAVEC − BASE`, `n=10` `dev-B` Books)

| Comparison | Spearman ρ | Pearson r |
|---|---:|---:|
| Meta 4-axis mean Δ vs **R1 ruler Δ** (`wavec_cand_r1 − base_v2_1_ember`) | **`0.585`** | **`0.687`** |
| Gemini 4-axis mean Δ vs **R1 ruler Δ** | **`0.517`** | **`0.593`** |
| Meta ordinal verdict (`+1/0/-1`) vs R1 ruler Δ | `0.570` | `0.641` |
| Gemini ordinal verdict (`+1/0/-1`) vs R1 ruler Δ | `0.479` | `0.514` |
| Meta `toc_navigation` Δ vs R1 `toc_chapter_f1` Δ | `0.548` | `0.598` |
| Gemini `toc_navigation` Δ vs R1 `toc_chapter_f1` Δ | `0.621` | `0.569` |
| Meta 4-axis mean Δ vs **2×-cold mean ruler Δ** (context) | **`0.683`** | **`0.712`** |
| Gemini 4-axis mean Δ vs **2×-cold mean ruler Δ** (context) | **`0.535`** | **`0.607`** |
| **Meta vs Gemini 4-axis mean Δ (inter-family)** | **`0.916`** | **`0.915`** |

## 6. Qualitative Audit of Key Books, Disagreements & Ruler Blind Spots

### 6.1 Unanimous `BASE-v2.1` Win
- **`v2d_ko_twoup_scan`** (`R1: 98.18 → 94.22, -3.96`; **Meta `BASE`, Gemini `BASE`**):
  - Both families agree `TOC` (13 identical entries) and 2-up spread left→right reading order are clean on both systems.
  - On the shown spread pages (`p1`, `p3`), `WAVEC` has 3 minor Korean/Hanja OCR regressions (`뻗어→빼어`, `주두→주도`, `완벽히→완전히`) and `0/4` linked `<noteref>`s (vs `BASE` `1/4`).
  - **Crucial Ruler Audit Discovery:** A direct full-book seam audit across all 4 positive seams (`p1→p2`, `p3→p4`, `p4→p5`, `p5→p6`) shows **`WAVEC` actually stitched ALL 4/4 seams (`same_block=YES`)!** The `-16.2pp` ruler `stitch_score` drop (`1.000 → 0.8375`) came from the single OCR word `완벽히→완전히` dropping `p1→p2` `head_match` from `1.00` to `0.88`. This is a minor OCR/noteref quality regression, **not** a broken 2-up spread stitcher.

### 6.2 Books with `BASE` Win, `TIE`, or Cross-Family Disagreement
- **`v2d_real_en_genzh_scan`** (`R1: 73.52 → 76.71, +3.19`, `TOC: 0.368 → 0.194`; **Meta `WAVEC`, Gemini `BASE`**):
  - **Shared defect on BOTH systems:** Identically spliced p7 Chinese text (`2.1 中國音韻的教導——...是以公元六`) directly into p6 English (`done on the basis of the dictionary Ch'iehün...`), dropped `y` in `Ch'iehyün`, and wrongly merged p6 English `2.3` with p7 Chinese `廣韻` (`same_block=YES`).
  - **TOC (both judges favored `BASE`):** Meta `toc Δ = -1.0`, Gemini `toc Δ = -2.0` — `BASE` outputs a clean 10-entry TOC, whereas `WAVEC` inserts spurious **`Section 5` / `Section 6`** placeholders and truncated junk entries **`2. 2 基本漢語——` / `2. 3 羅馬字拼法——`**.
  - **Why overall split:** On `meta_lean`'s `160`-char trimmed seam, Meta saw `p2→p3` `head_match=0.90` (`WAVEC`) vs `0.69` (`BASE`) and gave `WAVEC` `+1.0` `text_completeness` (tipping overall to `WAVEC`), whereas Gemini saw the full `p2→p3` block (both preserve p3 Chinese, only differing in `爲了`/`（` vs `為`/`(`) and weighted `BASE`'s cleaner TOC.
- **`v2d_real_ko_althusius_scan`** (`R1: 86.42 → 86.62, +0.20`, `2× mean: +5.01`; **Meta `BASE`, Gemini `WAVEC (slight)`**):
  - Dead-heat R1 ruler (`+0.20`). On p1, `WAVEC` is cleaner (`저명한`, `2세기 半`, `격찬` vs `BASE`'s `지명한`, `2세기 쭉`, `적찬`) and keeps Hanja `提起` in the TOC (vs `제기`). On p10, `BASE` is cleaner on Korean words (`휴머니즘`, `보편적인`, `상태나 지위`, `결탁`, `일탈한` vs `WAVEC`'s `휴더니즘`, `모멸적인`, `상대나`, `접탁한`, `무터 입당한`) and links far more footnotes (**`45/53`** vs **`32/49`**). *(Note: PDF p10 reads `서구 근대의`; Meta O2 mistakenly praised `BASE`'s `근대초` while `WAVEC` had `근대에` — both are minor OCR slips on `의`.)*
- **`v2d_zht_book_digital`** (`R1: 98.40 → 98.40, +0.00`; **Meta `BASE`, Gemini `TIE`**):
  - Virtually tied across text, seams, 3 HTML tables, and `2/4` footnotes. `WAVEC` fixes a missing space in TOC `4.2 開放生態資料庫` (`toc Δ = +1.0` on both families) and adds one stray comma (`平衡，而`) on p4. Meta gave `BASE` `-1.0` on `tables_figures` for its tighter chart crop (`1039×418` vs `1039×556` px).

### 6.3 Major Unanimous `WAVEC` Wins (Including Two Ruler Blind Spots)
- **`v2d_real_ko_phwr_walk_scan`** (`R1: 64.60 → 76.17, +11.57`, **`TOC F1: 0.000 → 0.000`**; **Meta `WAVEC`, Gemini `WAVEC`**):
  - **Major ruler blind spot confirmed by both families (`toc Δ = +3.0` on both):** `WAVEC` produces a **clean 16-entry bilingual TOC** (`초록/서론/방법/결과/논의/Declarations/References` + `ABSTRACT/Introduction/Methods/Results/Discussion/Declarations/References`) whereas `BASE` outputs a broken 8-entry TOC missing `초록`, `서론`, `ABSTRACT`, `Introduction`, and `Methods`. On p11, `BASE` dropped body blocks, spliced unrelated text across columns, and dumped a full-page facsimile (`Rendered facsimile of page 11`); `WAVEC` preserved exact two-column prose without facsimile fallback.
- **`v2d_ja_tategaki_scan`** (`R1: 81.66 → 77.62, -4.04`, `2× mean: -0.68`; **Meta `WAVEC`, Gemini `WAVEC`**):
  - **Both families unanimously reversed the `-4.04` R1 ruler delta:** On p1, `BASE` dropped `が刊行した『`, duplicated `塵劫記(じんこうき)`, over-merged an extra p2 paragraph into `p1→p2`, and drifted `参考文献 → 参考文獻`. `WAVEC` preserved exact p1 wording/ruby and JA kanji (only dropping one `る` in `押し上げ原動力`, while flattening GT level-2 `補論` — `BASE` nested `補論` under `第四講` per GT, though `p3→p4` `tail_match` was outside shown pages).
- **`v2d_real_en_sae_annot`** (`+10.29`), **`v2d_ko_tables_report`** (`+14.01`), **`v2d_real_ko_local_creators`** (`+8.64`), and **`v2d_real_zhs_pubchoice`** (`+9.24`): All unanimous `WAVEC` wins (`BASE` interleaved arXiv watermark/2-col abstract on `sae_annot`, leaked subtitle/publisher + `첨단시간` ×3 + 2 `<details>` table fallbacks on `ko_tables_report`, fragmented p7 line-by-line and spliced footnote 7 into body on `local_creators`, and omitted Section `二` + `(1)` from TOC on `pubchoice`). Minor residual `WAVEC` blemishes noted during blind review: `회생ESS→희생ESS` on `ko_tables_report` p5 Table 4 and `0/1` vs `1/1` noteref link on `pubchoice`.

## 7. Artifacts & Reproducibility

- **Reusable script:** `bench/research/run_gate1_blind_judge.py` (`prepare`, `prepare-meta-lean`, `run-meta --lean`, `report`).
- **Gitignored raw outputs:** `bench/research/raw/gate1_blind_judge/` (`manifest.json`, `blind_key.json`, `meta_ab.jsonl`, `meta_ab_probe_v1.jsonl`, `gemini_ab.jsonl`, `summary.json`, `pages/`, `packets/`, `meta_lean/`).
- **Authoritative spend log:** `bench/spend.jsonl` (`exp_id = "GATE1-BLIND-JUDGE-DEVB"`, `21/21` HTTP 200, **`$0.3282 USD`**).
