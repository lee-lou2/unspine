# Wave C Pre-Implementation Root-Cause Error Audit (`B3a: E2+E3(ember)` on `dev-A`)

- **Target Run:** `bench/research/raw/waveb_e2_e3_ember_deva/` (`m2/candidate` commit `5d26469`, `muse-ember-1.1`, `--vlm-first --book-editor same`, `eval-ruler-v2.1`, 19 `dev-A` books / 194 pages, 94 reference-text pages)
- **Baseline Score:** **`89.84` Book/100** (`10.161` pts remaining gap to `100.0`)
- **Spend / Mutations:** `$0.0000` API calls; zero edits to `crates/`, zero git commits, zero access to `corpus/v2/test/`
- **Methodology:** Reuses `bench/research/eval_sealed_v2.py` verbatim for exact `eval-ruler-v2.1` parity, cross-referenced against `B1` (`waveb_e2_deva/`), `events.jsonl` pre-editor HTML fragments, all 19 cached `BookEditor` DSL plans (`cache/ai_cache/`), `report.json`, and visual inspection of 10 rendered PDF pages.

## Executive Summary: Where the 10.161 Missing Points Actually Live

| Composite Bucket | Missing Points | Share of Gap | Primary Root Cause |
|---|---:|---:|---|
| **Cross-Page Seam (`stitch_loss`)** | **`4.500`** | **44.3%** | `E3` `set_seam: merge` bypasses terminal-punct guard (7/8 FP neg merges) + `ends_with_terminal_punct` misses `．` (U+FF0E) & trailing footnote digits + floating table-notes/sidebars block `rposition` (4/4 real unstitched POS) + OCR/glyph diffs in 14/18 "missed" POS |
| **TOC Hierarchy (`toc_loss`)** | **`4.269`** | **42.0%** | `assemble_book_ir_with_map` suppresses `H1` chapter splits across mid-sentence page breaks and `normalize_chapter_headings` silently demotes secondary `<h1>` → `<h2>` (wipes `H1` to `0.000` on academic/journal PDFs); `pack.rs` flattens `H3` → `L2` and drops 2–3 char CJK/KO headings; cover/title `<h1>` stays in chapter TOC on 15/19 books |
| **Body Text NES (`nes_loss`)** | **`1.280`** | **12.6%** | Mostly eval/parser artifacts (`<rp>(</rp>`, `<li>` skipped, `．`/`.`, `○`/`〇`, Hangul spaces, multi-paragraph GT lines) + 1 severe `repetition_loop`→`native_fast_path` fallback (`phwr_workforce` p12) + genuine aged-scan OCR (`butterfly_ws_scan`, `hanzi1956_scan`) |
| **Running H/F (`hf_loss`)** | `0.066` | 0.6% | Single leak (`healing_agri_scan`, `8.3%`) |
| **Media (`media_loss`)** | `0.046` | 0.5% | Single missing table (`steel_asean` p12 `表 6`, dropped by `repetition_loop` fallback) |
| **EPUB3 Validity (`epub_loss`)** | `0.000` | 0.0% | 19/19 EPUBCheck pass |
| **Total** | **`10.161`** | **100.0%** | **86.3% (`8.769` pts) is purely Seam + TOC** |

**Key Surprise:** Across the 10 worst-NES pages visually inspected, **9/10 are eval-normalization or `<rp>`/segmentation artifacts rather than dropped prose**; across the 18 "missed positive" seams, **14/18 (`77.8%`) are actually already stitched into the same `<p>`** (failing exact substring match due to OCR typos or punctuation/variant folding). Conversely, **7/8 false-positive merged negative seams (`87.5%`)** are direct code bugs where `BookEditor` `SetSeam::Merge` overrode terminal punctuation.

---

## 1. TOC Hierarchy Error Autopsy (`4.269` pts; `TOC 0.789`, `H1 0.713`, `Full 0.865`)

### Root-Cause Classification Key
- **(A)** VLM emitted as `Paragraph` or omitted heading text
- **(B)** VLM emitted wrong heading level (e.g., `<h2>` instead of `<h1>`)
- **(C)** `BookEditor` (`E3`) missed promotion or wrongly demoted heading
- **(D)** `assemble_book_ir_with_map` / `normalize_chapter_headings` (`pipeline.rs`) or `build_nav_xhtml` (`pack.rs`) dropped, flattened, or demoted heading level

### Per-Book Audit (All `dev-A` Books with `toc_chapter_f1 < 0.95` or `toc_h1_f1 < 0.90`)

> Note: 15/19 books (`v2d_en_book_1col`, `v2d_ko_essay_1col`, `v2d_ko_law_statute`, `v2d_ko_monograph_scan`, `v2d_zhs_book_digital`, `v2d_zhs_mono_scan`, `v2d_zht_mono_scan`, plus several real/academic books) also carry an extra L1 TOC entry for the **page-1 cover/book title `<h1>`**. This accounts for the uniform `0.923 / 0.889 / 0.957` ceiling on otherwise 100%-recall books (classified as **`(D-titlepage)`** below).

| Book ID | `B3a` TOC / H1 / Full | `B1` TOC | Missed / Wrong-Level / Extra Entries | Root Cause | Evidence (Pre-Editor → `E3` → `nav.xhtml`) |
|---|---:|---:|---|---|---|
| `v2d_en_acad_2col` | `0.400 / 0.000 / 0.800` | `0.400` | 4/4 GT L1s (`1.`, `2.`, `3.`, `4.`) → **L2**; extra L1 = paper title | **(D)** + (B/C partial on `1.`/`2.`) + (D-titlepage) | Pre-editor: `3.`, `4.` already `<h1>`; `E3` promoted `1.` (`b5`) & `4.` (`b17`) to `<h1>` (`ops=10/10`, `rej=0`). Yet `pipeline.rs:7541` (`!(prev_ended_mid_sentence && next_starts_with_prose)`) blocked chapter splits because e.g. p3's last `<p>` ends `"exceeding effective"` (no period; footnote `<aside>` trails it), and `pipeline.rs:9659` demoted all 4 `<h1>`s to `<h2>`. Single-chapter EPUB (`ch-001.xhtml` only)! |
| `v2d_ko_journal_mixed` | `0.389 / 0.000 / 0.778` | `0.389` | 5/5 GT L1s (`1.`–`5.`) → **L2**; extra L1 = paper title | **(D)** + (D-titlepage) | Pre-editor VLM emitted **perfect `<h1>` for all 5 sections**. `pipeline.rs:7541` suppressed every split across mid-sentence page breaks (p1 ends `에서의`, p3 ends/p4 starts mid-sentence, p4→p5 ends `수행하였다`/prose, p5→p6), and `pipeline.rs:9659` demoted all 5 `<h1>`s to `<h2>`. |
| `v2d_en_degraded_scan` | `0.676 / 0.500 / 0.852` | `0.676` | 3/5 GT L1s (`2.`, `4.`, `5.`) → **L2**; `2.2` orphaned under `3.` | **(D)** + (D-titlepage) | Pre-editor VLM emitted **perfect `<h1>` for all 5 sections** (`1.`–`5.`). `pipeline.rs:7541` blocked splits on `2.`, `4.`, `5.`, and `pipeline.rs:9659` demoted them to `<h2>`. Because splits only occur at **page boundaries** (never mid-page before `<h1>`), `2.2` on top of p4 fell inside ch `3.`. |
| `v2d_ko_tech_2col` | `0.778 / 0.667 / 0.889` | `0.778` | 2/5 GT L1s (`3.`, `4.`) → **L2**; `4.2` orphaned under `5.` | **(D)** + (D-titlepage) | Pre-editor VLM emitted **perfect `<h1>` for all 5 sections**. `3.` (mid-p4) and `4.` (mid-p5) were suppressed by `pipeline.rs:7541` (p3 ends `출력`, p4 ends `보상받기`) and demoted at `9659`. `4.2` at top of p6 landed under chapter `5.` due to page-boundary-only splitting. |
| `v2d_real_ja_vqa_gaze` | `0.532 / 0.333 / 0.732` | `0.524` | GT L1 `1 はじめに`, `2 関連研究` → **L2**; `3 LookVQA` → **L2**; **7/7 GT L3s** (`3.2.1`–`3.2.4`, `3.3.1`–`3.3.2`, `4.1.1`) → **L2** | **(D)** (`3`, all 7 L3s) + **(B/C)** (`1`, `2`) + (D-titlepage) | Pre-editor had `3 LookVQA` as **`<h1>`** (demoted by `7541`+`9659`); `1` and `2` were `<h2>` and not promoted by `E3`. All 7 L3s were **correct `<h3>`** pre-editor, then flattened to `L2` by `pipeline.rs:9668` (`promote_clean_h3`) and `pack.rs:894-958` (no 3-level `<ol>` nesting). |
| `v2d_real_ko_phwr_workforce` | `0.527 / 0.533 / 0.522` | `0.480` | `초 록`, `서 론` **dropped** from nav; `Introduction`, `Results` → **L2**; `2. Status...` demoted; `Discussion` missed; 8 extra L2s (`1)`–`3)` H3s + `Declarations`/`Refs`/title) | **(D)** (`초 록`, `서 론` drop + H3 flatten) + **(B/C)** (`Intro`/`Results` `<h2>`, `b129` `demote_heading_to_paragraph`) + **(A)** (`Discussion` on `repetition_loop` fallback p13!) | Pre-editor had `초 록` and `서 론` as `<h2>`; **`pack.rs:855` (`char_len <= 3 && !has_leading_numbering`) silently dropped them** (both are 3 chars incl. space)! `1)`–`3)` were `<h3>` pre-editor, flattened to `L2`. `E3` emitted `demote_heading_to_paragraph` on `b129` (`Governments` split fragment). `Discussion` was lost when p13 hit `repetition_loop`→`native_fast_path`. |
| `v2d_real_ko_pm_whitepaper_scan` | `0.668 / 0.800 / 0.536` | `0.583` | GT L3 `가. 민·관공동위원회 개요` → **L2**; 11 extra L2s (`라.~사.`, `가.~사.` H3s promoted to L2); dup `제 2 장` L1 | **(D)** (H3 flatten/promote) + minor dup | Pre-editor emitted `가. 민·관공동위원회 개요` and all 11 sub-items as **`<h3>`**. `normalize_chapter_headings` (`9668`) promoted them to `<h2>`, and `pack.rs` emitted flat `<ol>`, cutting precision (`Full = 0.536`). |
| `v2d_real_ko_healing_agri_scan` | `0.867 / 0.800 / 0.933` | `0.650` | 100% GT recall; extra L1 = paper title | **(D-titlepage)** | `E3` promoted `서 론` (`b9`) to `<h1>`, lifting TOC `0.650 → 0.867` (+3.69 pts overall). Only remaining loss is page-1 paper title. |
| `v2d_real_zhs_hanzi1956_scan` | `0.889 / 0.889 / 0.889` | `0.750` | 100% GT recall; extra L1 = book title | **(D-titlepage)** | `E3` demoted `國 務 院` (`b3`) and promoted 2 tables (`b4`, `b8`), lifting TOC `0.750 → 0.889`. |
| `v2d_real_zht_steel_asean` | `0.800 / 0.800 / 0.800` | `0.000` | 100% GT recall; extra L1 = paper title | **(D-titlepage)** | `E3` promoted `壹、前言` (`b6`) & `貳、越南鋼鐵產業…` (`b42`) to `<h1>`, lifting TOC `0.000 → 0.800` (+17.24 pts!). |
| `v2d_en_book_1col`, `v2d_ko_essay_1col`, `v2d_ko_law_statute`, `v2d_ko_monograph_scan`, `v2d_zhs_book_digital`, `v2d_zhs_mono_scan`, `v2d_zht_mono_scan` | `0.921–0.924 / 0.889 / 0.952–0.960` | same | **100% GT recall & exact levels**; 1 extra L1 = book title | **(D-titlepage)** | All 7 books have flawless pre-editor headings and exact hierarchy except page-1 book title in `nav.xhtml`. |

### Exact Root Causes & Generalizable Architectural Fixes for TOC (`H1: 0.713 → 0.944`, `TOC: 0.789 → 0.941`)

1. **Fix T1 — Mid-Page & Mid-Sentence `<h1>` Chapter Splitting (`pipeline.rs:7541, 9659`)**
   - **Root defect:** `assemble_book_ir_with_map` suppresses chapter splits whenever `prev_ended_mid_sentence && next_starts_with_prose`, AND only splits at **page** boundaries instead of **block** boundaries (`<h1>`), after which `normalize_chapter_headings` (`9659`) silently demotes every non-leading `<h1>` to `<h2>`.
   - **Generalizable fix:** When `use_pdf_outline` is false, split chapters at **every `Block::Heading { level: 1, .. }` block** (even mid-page, and even when the prior page ended mid-sentence — finish stitching the continuing prose paragraph into the *previous* chapter BEFORE flushing and starting the new chapter at the `<h1>`!). This simultaneously fixes all 5 academic/journal/2-col books AND stops `2.2` / `4.2` from being orphaned under the wrong chapter.
   - **Counterfactual `dev-A` gain:** **`+1.707` Book/100** (`H1 F1: 0.713 → 0.854`, `+0.142`; `en_acad_2col +10.49`, `ko_journal_mixed +10.94`, `en_degraded_scan +5.20`, `ko_tech_2col +3.17`, `ja_vqa_gaze +2.63`).
2. **Fix T2 — True 3-Level Nested `<ol>` in `nav.xhtml` + Remove `promote_clean_h3` + Allow Short CJK/KO Section Headings (`pipeline.rs:9668`, `pack.rs:855, 894-958`)**
   - **Root defect:** `pack.rs:build_nav_xhtml` only emits 2 `<ol>` levels (`h1` → flat `h2|h3`) and `normalize_chapter_headings` actively flattens `h3 → h2` when `est_h12_count >= 8`; `pack.rs:855` drops valid 2–3 char CJK/KO headings (`초 록`, `서 론`, `前言`, `緒言`, `結論`).
   - **Generalizable fix:** Emit genuine nested `<ol>` for `h3` beneath its parent `h2`; disable `promote_clean_h3` level rewriting; relax `is_valid_toc_subheading` for CJK/Hangul scripts (allow `>= 2` non-ASCII CJK/Hangul characters even without leading numbering, rejecting only punctuation/digits). Also tighten `BookEditor` prompt Rule 1 to keep standalone top-level sections (`Introduction`, `Abstract`, `서 론`, `초 록`, `1 はじめに`) consistently at `level: 1` when sibling sections are `level: 1`.
   - **Counterfactual `dev-A` gain:** **`+0.059` net** (up to `+0.18+` when `초 록`/`서 론` are promoted to `L1` rather than `L2`; `ja_vqa_gaze +0.98`, `pm_whitepaper_scan +0.36`).
3. **Fix T3 — Separate Non-Chapter Title/Cover Page from Chapter `nav.xhtml` (`pipeline.rs:7440` / `pack.rs`)**
   - **Root defect:** On 15/19 books, page 1's book/paper title `<h1>` becomes `ch-001` in `nav.xhtml` ahead of Chapter 1 (`제1장`, `Chapter 1`, `1. Introduction`, `壹、前言`). In EPUB3 publishing conventions, the title page belongs in `landmarks` (`epub:type="titlepage"`), not as the first chapter TOC entry.
   - **Generalizable fix:** When `ch-001` spans only a title/front-matter page whose heading matches `ir.metadata.title` (or precedes a numbered `1.` / `Chapter 1` / `제1장` / `第一章` / `壹、` section with no body prose, or only abstract/metadata), emit `ch-001` as a titlepage spine item referenced from `<nav epub:type="landmarks">` (`titlepage`) rather than `<nav epub:type="toc">`.
   - **Counterfactual `dev-A` gain (joint with T1+T2):** lifts **`TOC` `0.876 → 0.941`, `H1` `0.854 → 0.944`, `Full` `0.898 → 0.938`** (**`+1.33` pts** marginal on top of T1+T2+Seam fixes!).

---

## 2. Cross-Page Seam Error Autopsy (`4.500` pts; `Pos% 68.5%`, `Neg% 90.2%`)

Across all 19 `dev-A` books (61 positive seams, 75 negative seams in `.truth.json`):
- **Micro counts:** `POS`: `43/61` (`70.5%` micro; `68.5%` book-macro), **18 missed** | `NEG`: `67/75` (`89.3%` micro; `90.2%` book-macro), **8 falsely merged**
- *(Note: `B1` (`E2` without `E3`) had `41/61` POS and `72/75` NEG — **`E3` traded `-5` false merges for only `+2` extra ruler-scored POS hits**, net losing `Neg%` from `96.9% → 90.2%`!)*

### 2a. ALL 18 Missed Positive Seams — Striking Finding: 14/18 Are Already Stitched!

| # | Book ID (`lang`, mode) | Pages | `B1` | `E3` (`rb`) | Tail (last ≤60 chars) | Head (first ≤60 chars) | Actual Root Cause |
|---:|---|---|:---:|:---:|---|---|---|
| 1 | `v2d_real_ja_vqa_gaze` (`ja`, dig) | p3→p4 | F | `merge` (F) | `VQA を扱うベースライン (Mokady et al. 2021) に` | `線形層のアダプタ (Dumoulin et al. 2018) を追加する．` | **Stitched (`P[11]`)** — 1-char VLM kana diff (`扱える` vs `扱う`) |
| 2 | `v2d_real_ko_butterfly_ws_scan` (`ko`, scn) | p2→p3 | F | `merge` (F) | `…ochracea 의 오-카色 (赭色) 이란 全然 特徵이` | `못되는 色이므로 翅緣을둘린 굵은黑色部를 따서 命名하였다.` | **Stitched (`P[9]`)** — aged scan OCR (`精色`/`좁은`/`命令을 하였다`) |
| 3 | `v2d_real_ko_butterfly_ws_scan` (`ko`, scn) | p4→p5 | F | `merge` (F) | `…여하튼 朝鮮産 6種의 흰점팔랑나비 中` | `第一 작은種類이니 꼬마를 붙인것이다.` | **Stitched (`P[22]`)** — aged scan OCR (`딸랑나비`, `產` vs `産`) |
| 4 | `v2d_real_ko_butterfly_ws_scan` (`ko`, scn) | p5→p6 | F | `merge` (F) | `…배추흰나비에 못지않게 많은것이다. 日` | `本名으로는 科名을 代表하는 이름으로 되어있지만…` | **Stitched (`P[27]`)** — aged scan OCR (`蝶蠶명의` vs `朝鮮名의`) |
| 5 | `v2d_real_ko_butterfly_ws_scan` (`ko`, scn) | p7→p8 | F | `merge` (F) | `…最初의發見地인 金剛山을 따서 이름` | `을 짓기로 한다. 이 種類의 朝鮮産은 1926年에…` | **Stitched (`P[36]`)** — aged scan OCR (`包솝된`/`떠서`/`온`) |
| 6 | `v2d_real_ko_butterfly_ws_scan` (`ko`, scn) | p8→p9 | F | `merge` (F) | `…歐羅巴와 共通되는것은 後者이고 그 英` | `名은 Wood White이라고 한다.` | **Stitched (`P[40]`)** — aged scan OCR (`이라코한다` vs `이라고 한다`) |
| 7 | `v2d_real_ko_healing_agri_scan` (`ko`, scn) | p2→p3 | F | `merge` (F) | `…강대구 외, 2018; 김경미 외, 2018). 청도` | `군농업기술센터가 2026년 「반려식물 활용…` | **Stitched (`P[7]`)** — VLM dropped opening `「` bracket |
| 8 | `v2d_real_ko_healing_agri_scan` (`ko`, scn) | p5→p6 | F | `merge` (F) | `…제품·도구 연구(Type 1)의 틀에서, 개발자가` | `개발 활동을 수행하면서 동시에 그 과정을 연구하는…` | **Stitched (`P[13]`)** — 1-char VLM typo (`다르다` vs `다룬다`) |
| **9** | **`v2d_real_ko_phwr_workforce` (`ko`, dig)** | **p3→p4** | **F** | **`None` (F)** | `…간호직, 기타 인력, 행정직 등의 순이었` | `다. 보건직은 주로 기타 감염병 대응 업무(2명)…` | **TRUE UNSTITCH** — floating `표 1` + table-note `<p>` (`▲=증가, ▽=감소.`) at top of p4 blocked `rposition` (`pipeline.rs:7625`) & hid prose seam from `BookEditor` (`book_editor.rs:456`) |
| **10** | **`v2d_real_ko_phwr_workforce` (`ko`, dig)** | **p5→p6** | **F** | **`None` (F)** | `…2019년에 비하여 2023년에 증가함을` | `알 수 있었다. 지자체의 법정 감염병 대응…` | **TRUE UNSTITCH** — floating `표 3` + table-note `<p>` (`최대 인력 수임.`) at top of p6 blocked `rposition` & `BookEditor` skeleton |
| 11 | `v2d_real_ko_phwr_workforce` (`ko`, dig) | p6→p7 | F | `merge` (F) | `…시ㆍ도지사에 한정되었으나, 개정된 법에서는 시` | `장ㆍ군수ㆍ구청장까지 확대되었다. 특히…` | **Stitched (`P[37]`)** — eval middle-dot mismatch (`U+00B7` `·` vs `U+318D` `ㆍ`) |
| **12** | **`v2d_real_ko_phwr_workforce` (`ko`, dig)** | **p8→p9** | **F** | **`merge` (F)** | `and their operating system. Following the` | `amendment of Article 17, the first fact-finding…` | **TRUE UNSTITCH** — `Key messages` floating box at top of p9 blocked `rposition` (and p8 bottom had `* Corresponding author`) even though `E3` emitted `merge`! |
| **13** | **`v2d_real_ko_phwr_workforce` (`ko`, dig)** | **p11→p12** | **F** | **`None` (F)** | `When examining the full-time jobs that accounted for the` | `largest proportion of employment by infectious…` | **TRUE UNSTITCH** — `repetition_loop` fallback on p12 flattened `Table 1` + caption `<p>` before body prose |
| 14 | `v2d_real_zht_steel_asean` (`zh_hant`, dig) | p2→p3 | F | `merge` (F) | `…35％用於國內製造業，25％用於國內的營建業，30` | `％出口到其他國家。在對外出口的國家中…` | **Stitched (`P[24]`)** — eval `%` (`U+0025`) vs `％` (`U+FF05`) folding mismatch |
| 15 | `v2d_zhs_book_digital` (`zh_hans`, dig) | p4→p5 | F | `merge` (F) | `…抓好变形缝橡胶止水带接头热硫` | `化焊接质量与穿墙套管柔性封堵…` | **Stitched (`P[9]`)** — 1-char VLM hallucination (`热硫化学焊接` vs `热硫化焊接`); **fixed by `E4` digital fusion (+13.00 pts at $0!)** |
| 16 | `v2d_zhs_mono_scan` (`zh_hans`, scn) | p4→p5 | F | `merge` (T*) | `…受机电深井大规模抽采地下水与上游修建混凝土` | `防渗水库截流影响，吐鲁番盆地地下水位…` | **Stitched (`P[11]`)** — deterministic stitch worked despite `E3` rollback; 1-char OCR drop (`凝土` missing `混`) |
| 17 | `v2d_zht_mono_scan` (`zh_hant`, scn) | p4→p5 | F | `merge` (F) | `…常夾雜蘇州碼子數字符號、多幣種換算豎表以及紅色騎` | `縫官印疊壓。長期以來，這些珍貴統計資料…` | **Stitched (`P[11]`)** — 1-char OCR typo (`暨表` vs `豎表`) |
| 18 | `v2d_zht_mono_scan` (`zh_hant`, scn) | p6→p7 | F | `merge` (F) | `…共有逾四十艘中外商船於鵝鑾鼻、澎湖漁翁島及淡水口外觸` | `礁沉沒。在海關總稅務司赫德推動下…` | **Stitched (`P[16]`)** — `○` (`U+25CB`) vs `〇` (`U+3007`) year zero mismatch |

**Summary of 18 missed POS:** **4** true unstitches (all in `phwr_workforce`, caused by floating tables/notes/boxes & `repetition_loop` fallback), **10** real VLM OCR/typo/dropped-char errors near the seam (5 in 1930s `butterfly_ws_scan`, 1 fixed by `E4`), **4** Unicode punctuation/variant mismatches (`U+00B7`/`U+318D`, `%`/`％`, `○`/`〇`, dropped `「`).

### 2b. ALL 8 Falsely Merged Negative Seams (100% Pipeline Bugs — Fixable to `Neg% = 100.0%`!)

| # | Book ID (`lang`, mode) | Pages | `B1` | `E3` | Tail (last ≤60 chars) | Head (first ≤60 chars) | Exact Bug |
|---:|---|---|:---:|:---:|---|---|---|
| 1 | `v2d_en_book_1col` (`en`, dig) | p6→p7 | F | **`merge`** | `hold their breath during every vernier reading.` | `Local Cree and Sami guides proved indispensable` | `pipeline.rs:7707`: `force_merge` overrode terminal `.` |
| 2 | `v2d_ja_tategaki_digital` (`ja`, dig) | p2→p3 | F | **`merge`** | `…持ち主の顔にほっとした安堵が浮かぶ。` | `夕方五時、湾の入り口に停泊していた貨物船が…` | `pipeline.rs:7707`: `force_merge` overrode terminal `。` |
| 3 | `v2d_real_ja_vqa_gaze` (`ja`, dig) | p2→p3 | **T** | `None` | `…本データセットが転用できる．` | `図 1 に示すように，LookVQA は…` | **`cjk.rs:2086`**: `ends_with_terminal_punct` lacks **fullwidth `．` (`U+FF0E`)**! |
| 4 | `v2d_real_ko_healing_agri_scan` (`ko`, scn) | p11→p12 | F | **`merge`** | `…강사, 전문가 자료는 연구문제 3의 자료이다.` | `주관식 설문의 문항은 선행연구가 밝힌…` | `pipeline.rs:7707`: `force_merge` overrode terminal `.` (plus p11 ended in table, p12 started prose) |
| 5 | `v2d_real_ko_pm_whitepaper_scan` (`ko`, scn) | p1→p2 | F | **`merge`** | `…5권을 공개하라는 원고 일부 승소 판결을 내렸다.` | `이후 정부는 한일 관계에 미칠 파장을 근거로…` | `pipeline.rs:7707`: `force_merge` overrode terminal `.` |
| 6 | `v2d_real_ko_pm_whitepaper_scan` (`ko`, scn) | p2→p3 | F | **`merge`** | `…관련 문서 57권 중 5권, 1,200여 쪽을 공개하였다.` | `5권의 문서공개에 대하여 일제강제동원…` | `pipeline.rs:7707`: `force_merge` overrode terminal `.` |
| 7 | `v2d_zhs_book_digital` (`zh_hans`, dig) | p2→p3 | **T** | **`merge`** | `…将舱内环境温度控制在摄氏四十度以下。` (inline `1` after `。`) | `实践表明，综合管廊的规划成败取决于…` | Trailing `Inline::NoteRef` digit **`1`** after `。` fooled `ends_with_terminal_punct` in both `B1` AND `E3` (`force_merge`)! |
| 8 | `v2d_zhs_book_digital` (`zh_hans`, dig) | p6→p7 | **T** | **`merge`** | `…早期检出率由百分之六十四提升至百分之九十六点二。` (inline `3` after `。`) | `随着数字孪生底座与城市信息模型（CIM）…` | Trailing `Inline::NoteRef` digit **`3`** after `。` fooled `ends_with_terminal_punct` in both `B1` AND `E3` (`force_merge`)! |

### Generalizable Seam Fixes (Targeting **`True Pos% = 100%` AND `Neg% = 100%`**)

1. **Fix S1 — Hard Terminal-Punctuation Guard on `SetSeam::Merge` + `U+FF0E` + Trailing `NoteRef` Stripping (`cjk.rs:2085`, `book_editor.rs:825`, `pipeline.rs:7707`)**
   - Add `'．'` (`U+FF0E`), `'｡'` (`U+FF61`) to `ends_with_terminal_punct`.
   - Before checking `ends_with_terminal_punct` on `Block::Paragraph`, strip trailing `Inline::NoteRef` / superscript reference tokens (rather than flattening them via `.plain_text()` which yields `"以下。1"`).
   - Remove the `force_merge` bypass of `!ends_with_terminal_punct(prev_trim)` in `pipeline.rs:7707`, enforce the same guard inside `book_editor.rs:825` (reject invalid `set_seam: merge` when `prev` ends with terminal punct, or when `next` is a heading/list/caption/indented paragraph), and state explicitly in `book_editor_system_prompt()` Rule 3: *"NEVER emit `merge` if `prev.tp == true` or `next` starts a new paragraph/section/figure caption."*
   - **Expected impact:** Recovers **8/8 FP negative merges** (`Neg%: 90.2% → 100.0%`, **`+0.712` Book/100**)!
2. **Fix S2 — Float-Aware Prose Boundaries in `assemble_book_ir_with_map`, `book_editor.rs`, and `RollingState` (`pipeline.rs:7625`, `book_editor.rs:456`)**
   - In `book_editor.rs:456-478`, populate `first`/`last` from `non_float_indices` (skipping `Table`, `Figure`, table footnotes/notes, and sidebar boxes) instead of `non_struct.first()/last()`.
   - In `pipeline.rs:7625`, extend `rposition` float-skipping to skip table captions/legend notes (`▲=`, `※`, `Note:`, `Source:`) and boxed callouts (`Key messages`), and do not abort seam checking if the preceding page's bottom block is a footnote/correspondence line.
   - In `RollingState` (`vlm/context.rs`), carry the **last incomplete prose sentence** across pages containing floating tables/figures (instead of resetting to the table's last row or caption).
   - **Expected impact:** Fixes all **4/4 truly unstitched POS seams** (`phwr_workforce` `Pos%: 37.5% → 87.5%`, **`+0.342` Book/100**; true same-`<p>` `Pos%` across all 19 books reaches **`61/61 = 100.0%`**).
3. **Fix S3 — Aged-Scan 300-DPI / `wonder` Option & Hangul-Guarded `E4` Fusion**
   - `E4` already turns `zhs_book_digital` `Pos% 0% → 100%` (**`+0.684` mean `dev-A` at `$0.00`**) once mid-word ASCII space injection between Hangul syllables is blocked in `fusion.rs`.
   - For genuine aged mixed-script scans (`butterfly_ws_scan`, 5/18 seam misses due to OCR typos), the 300-DPI retry trigger from `P1-A4` (`−31%` relative CER at `+$0.0002/p`) needs to actually fire on aged/low-contrast scans (currently `cascade_dpi300_retries=0` across all 8 `dev-A` scans!).

---

## 3. Worst-10-Pages Visual Body-Text NES Autopsy (`real_public` vs `synthetic_exact`)

Rendered 10 PDF pages to PNGs (`120 DPI`), visually inspected every image side-by-side against `B3a` EPUB text, pre-editor `events.jsonl` HTML, and `.truth.json`:

### 3a. 5 Worst `real_public` Pages

| # | Book / Page (`lang`, mode) | Eval NES | True Recall* | Flagged? | Visual Inspection & Exact Classification |
|---:|---|---:|---:|:---:|---|
| 1 | `v2d_real_ko_phwr_workforce` p12 (`ko`, dig) | `0.3711` | `0.8349` | **YES** (`rev`, `tlf`) | **Engine Defect (`repetition_loop` → `native_fast_path` fallback):** Full-width bordered `Table 1` (19 rows) above 2-col English prose (`largest proportion...` left col, `1 to 4 nationally...` right col). `ember` hit false-positive `repetition_loop` on `attempt0`/`rung1`/`rung2`, falling back to `NativeFastPath` which garbled `Table 1` (`Metropolitangovernmentslocal divisionsNo.of teamsNo.of Totalofmem-bersteamno.`) and scrambled 2-col prose order. |
| 2 | `v2d_real_ja_vqa_gaze` p4 (`ja`, dig) | `0.4634` | **`1.0000`** | NO | **Eval/Normalization Artifact:** Crisp 1-col Japanese paper (folio `6`), 3 prose paragraphs + `2 関連研究` + `2.1 VQA`. VLM text is **100% intact**! Score collapsed solely because VLM emitted ASCII `.` instead of fullwidth `．` (`U+FF0E`), breaking `seg in full_book`, AND `.truth.json` collapsed 3 paragraphs into one 555-char line and one 890-char line (`edit_sim(555,222)=0.395`, `edit_sim(890,303)=0.506`). |
| 3 | `v2d_real_ko_pm_whitepaper_scan` p3 (`ko`, scn) | `0.5724` | **`1.0000`** | NO | **Eval/Parser Artifact:** Clean authentic KO scan (folio `9`) with 2 `○` bullets, 1 body paragraph, `【 문서공개 내역 】` + 5 `○` bullets. VLM emitted `<ul><li>` **perfectly** — `eval_sealed_v2.py` `_SimpleXhtmlExtractor` only collects `<p>` (skips `<li>`!), so `seg[1]`/`seg[2]` collided with p2's bullets (`sim=0.21`), plus straight `'` vs curly `‘` (`sim=0.987`). |
| 4 | `v2d_real_ja_vqa_gaze` p2 (`ja`, dig) | `0.5751` | `0.9827` | NO | **Eval Artifact (+ minor seam defect):** Crisp 1-col paper (folio `4`), English abstract tail + `Key Words` + `1 はじめに` + 3 JA paragraphs ending in `転用できる．`. `.truth.json` joined all 3 paragraphs into one 1,199-char line (`edit_sim(1199,498)=0.575`); also p2→p3 over-merged due to missing `．` in `ends_with_terminal_punct`. |
| 5 | `v2d_real_ja_vqa_gaze` p10 (`ja`, dig) | `0.5789` | `0.9989` | NO | **Minor Format / Eval Artifact:** Crisp 1-col paper (folio `12`), `3.4 事例分析`, 3 paragraphs with subscripts (`q_AQ`, `y_0`, `y_{1:9}`) + `図 3` + 3 footnotes. VLM emitted `<span class="math-fallback">q_{AQ}</span>` (LaTeX syntax) vs GT plain `q AQ`, and `.truth.json` joined 3 paragraphs into a 900-char line (`edit_sim(900,444)=0.579`). |

### 3b. 5 Worst `synthetic_exact` Pages

| # | Book / Page (`lang`, mode) | Eval NES | True Recall* | Flagged? | Visual Inspection & Exact Classification |
|---:|---|---:|---:|:---:|---|
| 6 | `v2d_ko_monograph_scan` p4 (`ko`, scn) | `0.6012` | **`1.0000`** | NO | **Eval/Spacing × Stitch Artifact:** Clean KO scan (`4/9`), 3.5 continuation lines + footnote `2`. Single space difference (`기계기구` vs GT `기계 기구`) failed exact substring match; fallback compared 106-char line to 173-char stitched paragraph (`sim=0.601`). Zero dropped chars. |
| 7 | `v2d_ja_tategaki_digital` p3 (`ja`, dig) | `0.7345` | **`1.0000`** | NO | **Eval HTML Extractor Bug (`<rp>`):** Clean vertical JA (`3/10`), 2 furigana words (`防波堤`, `日誌`). VLM emitted **valid HTML5 `<ruby><rb>防</rb><rp>(</rp><rt>ぼう</rt><rp>)</rp>…</ruby>`**. `_SimpleXhtmlExtractor` skips `<rt>` but **forgets to skip `<rp>`**, turning it into `防()波()堤()` / `日()誌()` and crashing `sim` to `0.509` against stitched `P[3]`! |
| 8 | `v2d_ko_law_statute` p7 (`ko`, dig) | `0.8134` | **`1.0000`** | NO | **Eval/Spacing × Stitch Artifact:** Clean KO digital (`7/12`), continuation line `· 형사상…` + 1 paragraph. Single space after middle dot (`· 형사상` vs GT `·형사상`) failed substring match; 89-char line vs 232-char stitched paragraph (`sim=0.384`). `seg[1]` is exact substring (`1.000`). |
| 9 | `v2d_ja_tategaki_digital` p1 (`ja`, dig) | `0.8253` | **`1.0000`** | NO | **Eval HTML Extractor Bug (`<rp>`):** Clean vertical JA (`1/10`), `第一章 潮風の時計台`, 2 paragraphs with 7 furigana words + vertical footnote `※1`. Same `<rp>(</rp><rp>)</rp>` leak (`港町()`, `工房()`, `時計師()`, `歯車()`). Zero VLM error. |
| 10 | `v2d_zhs_mono_scan` p5 (`zh_hans`, scn) | `0.9080` | **`1.0000`** | NO | **Unicode Variant × Stitch Artifact:** Clean ZH scan (`5/8`), continuation paragraph + 1 full paragraph. VLM emitted `○` (`U+25CB`) vs GT `〇` (`U+3007`) in `二○○九年`, dropping `seg[0]` to `sim=0.756` against 127-char stitched `P[11]`; `seg[1]` exact substring (`1.000`). |

*\*`True Recall` strips `<rt>`/`<rp>`, includes `<li>`, folds `．`/`。`/`○`/`·`/curly-quotes/whitespace, and checks character sequence recall inside the best matching window.*

**Note on the remaining genuine `real_public` text defects (outside Top-5 worst eval NES):**
- `v2d_real_ko_healing_agri_scan` p7 (`eval_NES=0.7497`, `true_recall=0.9983`): literally **1 Hangul char** (`지각한` → `자각한` at offset +428 in a 676-char paragraph, multiplied by 1,196-char stitched paragraph).
- `v2d_real_ko_butterfly_ws_scan` (`eval_NES` `0.8516`–`0.9298`, `true_recall` `0.9212`–`0.9784`): genuine 1930s aged mixed Hangul+Hanja OCR typos (`각씨멧노랑나비`→`각시넷노랑나비`, `赭色`→`精色`, `팔랑나비`→`딸랑나비`, `朝鮮名`→`蝶蠶명`, `包含`→`包솝`).
- `v2d_real_zhs_hanzi1956_scan` (`eval_NES` `0.8684`–`0.9211`, **`true_recall` `0.8158`–`0.9213`**): genuine script-normalization defect — 1956 mixed Simplified/Traditional scan where VLM silently normalized Traditional `簡化漢字/括弧里边/原來/簡繁` → Simplified `简化汉字/括号里/原来/繁简`.

*(All 10 temporary PNGs in `/tmp/wavec_diag_pngs/` were deleted after visual inspection.)*

---

## 4. Zero-Review Silent-Defect Rate Audit (`advice-31` `GATE-1` Requirement)

Across all **94 evaluated reference-text pages** in `B3a` (`dev-A`, 19 books):
- **Total pages with any existing user-visible indicator** (`review_required`, `degraded_raster_pages`, `text_layer_fallback_pages`, `blank_skipped_pages`, `intentional_raster_pages`): **`1 / 94`** (`v2d_real_ko_phwr_workforce` p12 only; book-level total across all 194p = 7 `review_required` / `text_layer_fallback_pages`: `phwr_workforce` p10–15 + `steel_asean` p12, all caused by `repetition_loop`).

| Defect Definition | Defective Pages | Flagged | **Unflagged (Silent)** | **Silent-Defect Rate** (`silent / 94`) | % of Defective Unflagged |
|---|---:|---:|---:|---:|---:|
| **Strict `eval-ruler-v2.1`: `NES < 0.95`** | `27` | `1` | **`26`** | **`27.7%`** | **`96.3%`** |
| Strict `eval-ruler-v2.1`: `NES < 0.90` | `14` | `1` | **`13`** | **`13.8%`** | `92.9%` |
| Strict Union (`NES < 0.95` or book table/fig collapse)* | `30` | `1` | **`29`** | **`30.9%`** | `96.7%` |
| **True Content Recall `< 0.95`** (post-artifact isolation) | `6` | `1` | **`5`** | **`5.3%`** | **`83.3%`** |
| True Content Minor OCR (`0.95 <= recall < 0.995`) | `7` | `0` | **`7`** | **`7.4%`** | `100.0%` |
| Pure Eval/Parser Artifact (`true_recall >= 0.995`) | `14` | `0` | `14` | `14.9%` | (not real defects) |

*\*`v2d_real_zht_steel_asean` has `table_preservation_rate = 0.8333` (5/6 tables; missing `表 6` is on **flagged** `p12`, which is not in the book's 5 reference pages `[2, 5, 6, 7, 9]`). All 5 genuine silent content defects (`true_recall < 0.95`) live in just **2 aged archival scans**: `v2d_real_ko_butterfly_ws_scan` (`p1=0.935`, `p3=0.921`) and `v2d_real_zhs_hanzi1956_scan` (`p4=0.868`, `p8=0.816`, `p13=0.921`).*

### Why Current Signals Miss All 5 Real Silent Defects — and Spam Noise Elsewhere
- `slot_accounting_bijection` (78 fails) and `crit_tok_f1` (57 fails) fire on **14/14 pages of `v2d_ko_essay_1col` (`NES=0.999`, `98.21/100`)**, making them unusable as user-facing warnings (would destroy `reviews/100p`).
- Meanwhile, `v2d_real_ko_butterfly_ws_scan` and `v2d_real_zhs_hanzi1956_scan` had **`0` failed checks and `0` user-visible warnings** because `crit_tok_f1` is skipped when `anchor_trust=none` and `tc_sc_drift` (`tier0.rs:796`) only fires when `detected_lang` is already flagged with high drift — missing a **mixed** historic Simplified/Traditional document!

### Zero-Cost, Non-Blocking Silent-Defect Signals (Keeping Blocking `reviews/100p < 5`)
Emit these as **`severity: "warning"` / `ReviewLater` advisory badges** (never blocking export or inflating blocking HITL reviews):
1. **Aged / Degraded Scan Quality Badge (`$0`, deterministic pixel stats):** Trigger `advisory: aged_scan_low_contrast` when a 0-char scan has low stroke contrast / paper yellowing / high speckle variance (targets `butterfly_ws_scan`, `hanzi1956_scan`, and also fixes `E5`'s broken `dpi300_retries=0` trigger!).
2. **Mixed Han/TC-SC Drift Warning (`$0`, `tier0.rs:796`):** Whenever a page contains `>= 10%` Han characters and **both** Simplified-only and Traditional-only glyph forms appear above a threshold (regardless of `detected_lang`), emit a non-blocking `tc_sc_mixed_warning` (catches `hanzi1956_scan` p4/p8/p13 AND archaic KO Hanja variant drift without false-positiving modern KO/EN).
3. **True `repetition_loop` Escalation/Diagnostic Tag (`$0`, `client.rs:679`):** Report `kind: "repetition_loop"` distinctly instead of conflating with `length_exhausted`, and exclude HTML/table markup tokens (`<...>`, repeated numeric/blank cells) from Check 2 so dense multi-row tables stop triggering fallback.
4. **Digital-Page Text-Coverage Ratio (`$0`, deterministic):** For digital PDFs with a trusted text layer (not `anchor_trust=none`), compare normalized non-table char count of VLM output vs PDF text layer; emit `advisory: low_text_coverage` only when `ratio < 0.85` or `ratio > 1.25` (zero FP on clean pages like `essay_1col`, catches silent drops or hallucinations).

---

## 5. Ranked Top 5 (+2) Highest-Leverage Wave C Fixes (Exact Counterfactual `dev-A` Projection)

| Rank | Wave C Fix (Generalizable — Zero Dataset Overfitting) | Code Location (`m2/candidate`) | Projected `dev-A` Gain | Key Secondary Impact |
|---:|---|---|---:|---|
| **1** | **Block-level `<h1>` chapter splitting (no mid-sentence suppression, no silent `H1→H2` demotion)** | `pipeline.rs:7541, 9659` | **`+1.707` pts** | `H1 F1: 0.713 → 0.854` (`+0.142`); fixes `acad_2col`, `journal_mixed`, `en_degraded_scan`, `ko_tech_2col`, `ja_vqa_gaze` `3 LookVQA` |
| **2** | **Separate cover/title page (`titlepage`) from chapter `nav.xhtml` TOC** *(confirm EPUB3 convention)* | `pipeline.rs:7440`, `pack.rs` | **`+1.185` pts** *(joint w/ #1: `+1.33`)* | `TOC F1 → 0.941`, `H1 F1 → 0.944`, `Full F1 → 0.938` across 15/19 books |
| **3** | **Hard terminal-punct guard on `SetSeam::Merge` + add `U+FF0E`/`U+FF61` + strip trailing `NoteRef` digits** | `cjk.rs:2085`, `book_editor.rs:601,825`, `pipeline.rs:7707` | **`+0.712` pts** | **`Neg%: 90.2% → 100.0%`** (`8/8` FP merges eliminated) |
| **4** | **Enable `E4` digital fusion with Hangul mid-word ASCII space guard** | `fusion.rs` | **`+0.684` pts** | **`$0.0000` API cost**; recovers `zhs_book_digital` `Pos% 0→100%` (`+13.00` book pts) with zero KO space regression |
| **5** | **Skip floating tables/captions/sidebars in `BookEditor` `first`/`last`, `rposition`, and `RollingState`** | `book_editor.rs:456`, `pipeline.rs:7625`, `vlm/context.rs` | **`+0.342` pts** | Recovers `4/4` real unstitched seams (`phwr` `Pos% 37.5→87.5%`; **true same-`<p>` `Pos% = 61/61 = 100%`**) |
| *6* | *Fix `detect_repetition_loop` FP on dense tables (exclude HTML/markup & table-cell repeats; stop conflating with `length_exhausted`)* | `client.rs:679`, `recovery.rs` | *`+0.158` pts* | **Eliminates `7/7` `length_exhausted` reviews (`rev/100p: 3.61 → 0.00`)**, recovers `phwr` p12 (`NES 0.37→0.98`) & `steel_asean` `表 6`, saves `~$0.055`/run (`68%` of B3a spend!) & `~150s` latency |
| *7* | *3-level nested `<ol>` in `nav.xhtml` + disable `promote_clean_h3` + allow 2–3 char CJK/KO headings* | `pack.rs:855, 894`, `pipeline.rs:9668` | *`+0.059`+ pts* | Preserves `H3` depth (`ja_vqa_gaze +0.98`, `pm_whitepaper +0.36`); stops dropping `초 록`/`서 론` (higher gain if `E3` promotes sibling top-level sections to `L1`) |

### Joint Counterfactual `dev-A` Score Projection (Exact `eval-ruler-v2.1` Re-Scoring)
- **Without #2 (titlepage separation):** `89.84` → **`93.49`** (`+3.65` pts | `TOC 0.876`, `H1 0.854`, `Full 0.898`, `Neg% 100.0%`, true `Pos% 100.0%`, `rev/100p 0.00`)
- **With #2 (titlepage separation):** `89.84` → **`94.82`** (`+4.98` pts | `TOC 0.941`, `H1 0.944`, `Full 0.938`, `Neg% 100.0%`, true `Pos% 100.0%`, `rev/100p 0.00`)

### Secondary Eval-Ruler Hygiene Note (Do Not Game — Report Separately if Revisited in `v2.2`)
For honest future ruler calibration (never applied retroactively to `eval-ruler-v2.1`): `_SimpleXhtmlExtractor` in `eval_sealed_v2.py` should skip `<rp>` alongside `<rt>` and extract `<li>` text, and `canonicalize_text` / `canonicalize_for_match` should fold `．`/`。`, `○`/`〇`, `·`/`ㆍ`, and `%`/`％` symmetrically. That removes 14 pure-artifact pages from `silent NES<0.95` without touching model quality.
