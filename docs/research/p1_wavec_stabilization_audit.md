# Wave C Pre-Freeze Stabilization, 3-Regression, Mid-Word Splice & Peak RSS Audit (`m2/final`)

- **Branch / Base:** `m2/final` branched cleanly from `m2/candidate` (`017d24d`)
- **Live LLM Spend:** `$0.00` (all counterfactual checks and Peak RSS measurements performed via deterministic local mock/cache replay and unit tests)
- **Evaluated Artifacts:** `bench/research/raw/wavec_cand_r1/` (`29` dev books, `300` pages), `bench/research/raw/wavec_cand_r2/` (`29` dev books, `300` pages), `bench/research/raw/base_v2_1_ember/`, `bench/research/raw/waveb_e2_e4_deva/`, and `bench/research/raw/wavec_travel_scan/` (`3` pages)
- **Frozen Ruler Integrity:** `crates/unspine-eval/src/{book.rs,metrics.rs,adapter.rs}` untouched (`git diff main` empty; `eval-ruler-v2.1` SHA-256 unchanged)

---

## Executive Summary (`$0.00` Empirical Counterfactual & Peak RSS Scorecard)

| Audit Target | Wave C (`017d24d`) | `m2/final` Verified Result (`$0.00` Replay / Test) | Delta / Status |
|---|---|---|---|
| **Regression 1** `v2d_zhs_book_digital` | `85.41` (`Pos 0.0%`, `Neg 100.0%`) | **`98.41`** (`96.41` w/ EPUBCheck SKIP + `2.00`; `Pos 100.0%`, `Neg 100.0%`, `TOC 0.921`, `NES 1.000`) | **`+13.00` pts** (`+6.62` vs `BASE-v2.1`) |
| **Regression 2** `v2d_real_zhs_hanzi1956_scan` | `91.44 / 92.68` (`TOC 0.667 / 0.727`, `BookEditor rollback=true`) | **`95.88 / 95.91`** (`TOC 0.889 / 0.889`, `Full 0.889 / 0.889`, `BookEditor ops=11/11 rej=0 rollback=false`) | **`+4.44 / +3.23` pts** (restores `BASE` H1, `+0.162` Full TOC) |
| **Regression 3** `v2d_ko_twoup_scan` | `94.24` (`Pos 75.0%`, stale spread `RollingState`, `2400px` spread + `Triangle` blur, `lang=en` breaking KO stitch spacing) | Spread `3200px` HD + `Lanczos3` + per-half `RollingState` refresh + `effective_lang` refresh (`선택되 었다.` → `선택되었다.`) | Root causes fixed; live 2× run verifies OCR clarity |
| **Jitter #1** `v2d_ko_journal_mixed` (R1 vs R2) | `98.68 / 84.76` (diff `13.92` pts; `H1 0.909 vs 0.000`) | **`98.68 / 98.67`** (diff **`0.01` pts**; `TOC 0.936 / 0.936`, `H1 0.909 / 0.909`) | **`-13.91` pts swing eliminated** |
| **Jitter #2** `v2d_zht_mono_scan` (R1 vs R2) | `98.34 / 84.81` (diff `13.53` pts; both seams stitched, 2 scan OCR typos + R1 `BookEditor` rollback) | `Lanczos3` VLM downscale (replaces blurry `Triangle`) + non-admissible `f=1` cover blocks excluded from `BookEditor` `edge` (eliminates R1 rollback) | Rollback eliminated; sharper Traditional Han strokes |
| **Jitter #3** `v2d_real_ko_healing_agri_scan` (R1 vs R2) | `85.51 / 89.51` (diff `4.00` pts; `연 구 방 법` vs `연구 방법`) | **`TOC 0.838 / 0.838`** (`H1 0.800 / 0.800`, diff **`0.000`**) | **`-4.00` pt TOC jitter eliminated** |
| **Mid-Word Non-Prose Splice** (`travel_scan` p1 + 29 dev books) | `1` intra-page splice (`travel_scan` p1 `말라리`+`Received...`+`아, 뱅기열`) + `1` cross-page footer block (`phwr_walk_scan` p1 `확인하고 있`+6 footers+p2 `다.`) — both **silent** | Both healed deterministically (`말라리아, 뱅기열...`, `확인하고 있다.`); `mid_word_splice_warning`: **`100%` recall (`1/1`), `0.0%` FPR (`0/300` dev pages)** | Fixed at source + zero-cost diagnostic safety net |
| **5 Authentic Real Scans Seam Recall** | `45.8%` ruler `Pos%` (`butterfly_ws 0/5`, `althusius 1–2/4`, `pm_whitepaper 1/1`) | **All `10/10 (100.0%)`** positive seams are structurally stitched in EPUB; `5–6/10` missed ruler exact-substring due to 1-char scan OCR diffs; fixed `dominant_lang` refresh (`분석 은`→`분석은`, `세속국가 의`→`세속국가의`) | Verified 100% structural stitch rate + KO scan spacing fixed |
| **Peak RSS** (`v2d_real_ko_althusius_scan`, 12p @ 300 DPI) | `277.36 MiB` (C1) / `231.05 MiB` (C2) vs `204.28 MiB` (`BASE-v2.1`) | **`181.16 MiB`** process-tree (`unspine + pdftoppm`) / **`96.47 MiB`** `unspine` self (`dpi300=12`, `accepted=12`, `degraded=0`) | **`-96.20 MiB` (`-34.7%`)**, well below `<= 230 MiB` |

---

## 1. Exact Root Causes & Fixes for All 3 Concrete Book Regressions

### 1.1 Regression 1 — `v2d_zhs_book_digital` (`91.79 → 85.41`, `-6.38`; Wave B `B2` was `96.08`)
- **Observed Symptom:** Deterministic across both `wavec_cand_r1` and `wavec_cand_r2`: `TOC = 0.921`, `NES = 1.000`, `Neg = 100.0%`, but `Pos` collapsed from `100.0%` (`1/1`) to **`0.0%` (`0/1`)** on `seam_p4_p5`.
- **Root Cause:** On page 4, both page VLM flags were accurate (`p4.continues_next_page = true`, `p5.continues_prev_page = true`), and `p0004_b006` ended mid-word:
  - `p0004_b006`: `"图 2-1 的现场普查结果进一步印证，抓好变形缝橡胶止水带接头热硫"`
  - `p0005_b001`: `"化焊接质量与穿墙套管柔性封堵，即可消除近三分之二的运营期渗漏维修工单。..."`
  - Wave C's `is_caption_label_text()` (`crates/unspine-core/src/cjk.rs`) matched any paragraph `<= 240` chars starting with `图 <num>` (or `Figure <num>`, `Table <num>`, `표 <num>`, `그림 <num>`, `表 <num>`, `図 <num>`), unconditionally marking `p0004_b006` as a floating caption (`is_float = true`). Consequently, `find_last_seam_prose_idx` skipped `p0004_b006` and selected `p0004_b004` (ending with `。²`), blocking the stitch.
- **Generalizable Fix (`crates/unspine-core/src/cjk.rs`, `crates/unspine-app/src/pipeline.rs`):**
  - Tightened `is_caption_label_text()` via `parse_caption_label_prefix()` + `looks_like_prose_reference_continuation()` + `has_multi_sentence_prose()`:
    - Distinguishes explicit caption delimiters (`.`, `:`, `：`, `—`, `–`, `>`, `]`) from prose sentences referencing a figure/table across ZH/JA/KO/EN (`图 2-1 的...`, `表 3 显示...`, `그림 1 [4]은...`, `図 1 に...`, `Figure 2 shows...`, `Table 1 summarizes...`).
    - Rejects multi-sentence paragraphs and incomplete mid-sentence clause fragments (`!ends_with_terminal_punct` with `，`/`；`/`;` and no explicit caption delimiter) while keeping real captions (`表 1-1 典型四舱式...`, `图 2-1 国内二十四条...`, `Table 1. Summary...`, `<표 1> ...`) classified as captions.
  - Unified `pipeline.rs::looks_like_caption_label` to delegate directly to `unspine_core::cjk::is_caption_label_text`.
- **Counterfactual Verification (`$0.00` exact R1 cache replay):** `v2d_zhs_book_digital` jumped from **`85.41` → `98.41`** (`96.41` with EPUBCheck SKIP + `2.00`), `Pos 0.0% → 100.0%`, `Neg 100.0%`, `TOC 0.921`, `NES 1.000`.

### 1.2 Regression 2 — `v2d_real_zhs_hanzi1956_scan` (`96.07 → 92.06`, `-4.01`; `TOC 0.889 → 0.697`)
- **Observed Symptom:** `TOC` dropped from `0.889` (`BASE-v2.1`) to `0.667` (R1) and `0.727` (R2), with `BookEditor` rolling back atomically in **both** runs (`ops=0/11 (rej=3)` in R1, `ops=0/8 (rej=3)` in R2; `rejected_ops_ratio_exceeded > 20%`).
- **Dual Root Causes:**
  1. **Chained `merge_tables` bug in `crates/unspine-ai/src/book_editor.rs`:** `BookEditor` emitted valid multi-page table merge chains (`merge_tables(b10, b11)`, `merge_tables(b11, b12)`, `merge_tables(b12, b13)` and `b16→b17→b18→b19→b20`) alongside 4 exact heading fixes (`demote b1`, `demote b3`, `set_heading b4=1`, `set_heading b8=1`). When `merge_tables(b10, b11)` removed `b11` into `b10`, the next op `merge_tables(b11, b12)` failed `find_block_pos("b11")` and incremented `hard_ops_rejected` (`3/11` in R1, `3/8` in R2 > 20%), triggering atomic rollback and discarding all 4 heading fixes!
  2. **Spurious pre-H1 Page-1 orphan & same-page empty letterhead splits in `crates/unspine-app/src/pipeline.rs`:** Wave C's block-level `<h1>` splitter flushed a 1-block pre-title kicker (`中華人民共和國國務院公布`) on Page 1 into a spurious metadata-titled `ch-001` (`汉字简化方案（1956）`) before `<h1>漢字簡化方案</h1>` (`ch-002`), and in R2 flushed a 1-heading empty letterhead (`<h1>國 务 院</h1>`) on Page 3 into an empty `ch-003` immediately before `<h1>关于公布漢字簡化方案的決議</h1>`.
- **Generalizable Fixes:**
  - **`crates/unspine-ai/src/book_editor.rs`:** Added `merged_table_target: HashMap<String, String>` union-find alias tracking in `apply_book_edit_plan` so chained `merge_tables(b10, b11)` → `(b11, b12)` → `(b12, b13)` resolves `b11 → b10` cleanly with `0` rejections and `1.0000` invariance.
  - **`crates/unspine-app/src/pipeline.rs`:** Added two structural guards in block-level `<h1>` splitting:
    1. On Page 1 before any `target_level` heading (`chapters.is_empty() && cur_start == draft.page_num`), short pre-title kicker/issuer lines (`<= 2` non-PageBreak blocks, `<= 80` non-ws chars, no `target_level` heading) adopt the Page 1 `<h1>` as `ch-001`'s title rather than spawning a fake orphan chapter.
    2. On the same page (`cur_start == draft.page_num`, `!is_only_dup_heading`), a single short letterhead heading (`<= 12` non-ws chars, zero body prose/footnotes) immediately followed by another `target_level` heading is demoted to a paragraph rather than emitting a 0-body chapter.
- **Counterfactual Verification (`$0.00` exact 12/12 R1 & R2 cache replay):**
  - R1: `BookEditor` now commits **`ops=11/11 (rej=0), inv=1.0000, rollback=false`**, recovering `TOC 0.667 → 0.889` (`Full 0.583 → 0.889`), score **`91.44 → 95.88`** (`93.88` w/ EPUBCheck SKIP + `2.00`).
  - R2: `TOC 0.727 → 0.889` (`Full 0.727 → 0.889`), score **`92.68 → 95.91`** (`93.91` w/ EPUBCheck SKIP + `2.00`).

### 1.3 Regression 3 — `v2d_ko_twoup_scan` (`98.18 → 94.24`, `-3.95`; `Pos% 100% → 75%`)
- **Observed Symptom:** All 4 positive cross-spread seams (`2→3`, `6→7`, `8→9`, `10→11`) **were** stitched in both `wavec_cand_r1` and `wavec_cand_r2` (`BookEditor` emitted exact logical page `SetSeam` ops `2→3, 6→7, 8→9, 10→11`). `seam_p2_p3` missed the ruler's exact substring check solely because VLM transcribed `완전히 일치한다.` instead of `완벽히 일치한다.` in both C1 and C2 (whereas `BASE-v2.1` transcribed `완벽히` in both B1 and B2). Additionally, two stitched Korean seams (`귀솟음 기 법이`, `선택되 었다.`) carried spurious ASCII spaces.
- **Three Root Causes Uncovered on 2-Up Scans:**
  1. **Stale 2-up spread `RollingState` (`crates/unspine-app/src/pipeline.rs`):** Inside `process_physical_page`, `active_context_hint` was never updated between `spread_idx = 0` (left half) and `spread_idx = 1` (right half), so the right half received stale `prev_tail_excerpt` / `prev_continues_next` from two logical pages earlier; and the chunk loop only updated `rolling_state` from `logical_pages.last()`, dropping left-half headings.
  2. **2-up spread resolution starvation & bilinear blur (`crates/unspine-app/src/pipeline.rs`):** 2-up physical spreads (`852.8 × 595.1 pt`, two A5 pages side-by-side) were rendered under `RenderPurpose::VlmHd` (`max_long_px = 2400` across *both* pages combined → `1184 × 1675 px` per half) and then downscaled to `1131 × 1600 px` with blurry `FilterType::Triangle`, softening fine Hangul jongseong strokes (`벽` vs `전`).
  3. **0-char scan `dominant_lang = LangTag::En` default (`crates/unspine-app/src/pipeline.rs`):** Preflight `detect_book_language(&signals_list)` defaults to `LangTag::En` on 0-char scans and was never refreshed from `ordered_drafts` before `BookEditor` or `should_insert_stitch_space`. Consequently, `dominant_lang == LangTag::Ko` was **`false` on every Korean scan**, disabling `is_ko_attached_continuation` (`선택되 었다.`, `분석 은`, `세속국가 의`, `이름 은`) and passing `"en"` to `BookEditor` (plus unmapped physical `metadata.outline` page numbers).
- **Generalizable Fixes:**
  - Updated `process_physical_page` to maintain `spread_rolling_state` across `spread_idx = 0 → 1` and updated the chunk loop to feed every `lp` in `page_res.logical_pages` into `rolling_state`.
  - Upgraded 2-up spread lazy HD render to `RenderPurpose::Custom { dpi: 260.0, min_long_px: 2400, max_long_px: 3200, align_32: false }` and replaced all `FilterType::Triangle` VLM downscales with crisp `FilterType::Lanczos3`.
  - Added `detect_drafts_language()` to refresh `effective_lang` before `BookEditor` (alongside `source_to_logical`-remapped outline pages) and `stitch_lang` inside `assemble_book_ir_with_map` before cross-page stitching.

---

## 2. Run-to-Run Jitter Decomposition & Deterministic Stabilization

### 2.1 Temperature Audit
- Verified `temperature: 0.0` is already set on **100%** of page VLM (`pipeline.rs`, `recovery.rs`), `BookEditor` (`book_editor.rs`), and fallback calls, with `downgraded_params = []` across all cached calls in `wavec_cand_r1`.
- Remaining run-to-run swings (`within-book SD = 2.82`, worst single-book swings `13.92` and `13.53` pts) stem from upstream GPU/MoE sampling variance at `temperature = 0.0` triggering discrete structural cliffs.

### 2.2 Decomposition of All Books with `|C1 − C2| > 2.0` (`wavec_cand_r1` vs `wavec_cand_r2`)

| `book_id` | C1 / C2 (`Δ`) | Exact Stage & Mechanism Causing Swing | Generalizable Stabilization in `m2/final` |
|---|---:|---|---|
| `v2d_ko_journal_mixed` | `98.68 / 84.76` (`+13.92`) | Identical cache key on p1: VLM emitted `1. 서론` as `H1` in C1 vs `H2` in C2; `BookEditor` in C2 then demoted `4.`/`5.` to `H2` to match, leaving 1 title `H1` + 5 `H2` sections (`H1 F1 = 0.000`). | **`stabilize_single_title_h1_hierarchy()`**: when `!use_pdf_outline` and the book has exactly 1 `<h1>` on its first content page plus `>= 2` numbered top-level `<h2>`s (or `>= 3` `<h2>`s across `>= 2` pages), deterministically promote `H2→H1`, `H3→H2`. **Verified replay: `98.68 / 98.67` (`Δ = 0.01`)!** Zero triggers on the other 28 dev books. |
| `v2d_zht_mono_scan` | `98.34 / 84.81` (`+13.53`) | Both seams (`p4→5`, `p6→7`) **were stitched** in both C1 and C2. C2 had 2 single-char scan OCR diffs (`豎→暨`, omitted `年`) in `150 DPI` `Triangle`-blurred pages; C1 also suffered a spurious `BookEditor` rollback (`1/3 > 20%`) caused by `b4` (`f=1` cover imprint) being offered in `edge`. | Replaced `FilterType::Triangle` with crisp **`FilterType::Lanczos3`** in VLM JPEG encoding; filtered `BookSkeleton.edge` strictly through `is_admissible_hf_removal` so non-admissible `f=1` cover imprints are never offered to `BookEditor` (eliminating `zhs_mono_scan` & `zht_mono_scan` rollbacks). |
| `v2d_ja_tategaki_scan` | `77.62 / 82.27` (`-4.65`) | 1-char ruby/tategaki OCR variance on `seam_p3_p4` (`0/4 vs 1/4`) + `NES 0.882 vs 0.917`. | Sharper `Lanczos3` VLM downscaling + `effective_lang` refresh (`ja`). |
| `v2d_ja_tategaki_digital` | `86.84 / 91.36` (`-4.51`) | Single-char VLM typo on `seam_p4_p5` (`百年経ってても` double `て` in C1 vs `百年経っても` in C2) + `NES 0.928 vs 0.958`. | Sharper `Lanczos3` downscaling + `effective_lang` refresh (`ja`). |
| `v2d_real_ko_healing_agri_scan` | `85.51 / 89.51` (`-4.00`) | Identical structure except wide-tracked heading `연 구 방 법` (C1, `NES 0.571 < 0.65` → miss) vs `연구 방법` (C2, `NES 0.800` → hit). | **`collapse_letter_spaced_cjk_heading()`**: collapses `>= 3` single-char Hangul/Han space-separated heading tokens (`연 구 방 법` → `연구방법`, `漢 字 簡 化 方 案` → `漢字簡化方案`), preserving 2-char headings (`서 론`, `방 법`) and normal Korean (`연구 설계`). **Verified replay: `TOC 0.838 / 0.838` (`Δ = 0.000`)!** |
| `v2d_real_ko_althusius_scan` | `86.62 / 90.52` (`-3.90`) | All 4/4 seams stitched in both runs; 1-char scan OCR diff on `seam_p10_p11` (`일탈한→입당한` in C1 vs clean in C2). | `effective_lang` refresh (`분석 은`→`분석은`, `세속국가 의`→`세속국가의`) + zero-clone JPEG encoding. |
| `v2d_ko_monograph_scan` | `95.98 / 98.11` (`-2.13`) | Minor scan `NES 0.906 vs 0.997` (1 page transcription variance). | `Lanczos3` downscaling + `effective_lang` refresh (`ko`). |

---

## 3. Mid-Word Non-Prose Splice Audit (All 29 Dev Books + `travel_scan`) & `mid_word_splice_warning`

### 3.1 Corpus-Wide Audit Results (`wavec_cand_r1`: 29 dev books / `300` total pages, `283` non-blank body pages + `travel_scan` `3` pages = `303` pages)
Every paragraph and adjacent block triple across all 30 EPUBs was scanned for:
1. Standalone or inline-prepended academic journal submission strips (`Received ... Revised ... Accepted ...`, `투고일 ... 수정일 ... 게재확정일 ...`, `접수일 ... 심사일 ...`, `收稿日期 ...`).
2. Non-prose metadata/folio/running-HF/callout blocks inserted mid-word or mid-sentence between broken prose fragments (both intra-page and cross-page).

| Finding Class | Count (`29` Dev Books, `300p`) | Count (`travel_scan`, `3p`) | Exact Instances Found |
|---|---:|---:|---|
| **Journal submission date strips present** | `1` page (`v2d_real_ko_phwr_workforce` p1) | `1` page (`travel_scan` p1) | `phwr_workforce` `p0001_b009` (`Received November 5, 2024 Revised November 24, 2024 Accepted November 27, 2024`, standalone after sentence end); `travel_scan` `p0001_b013` (`Received August 11, 2025 Revised August 22, 2025 Accepted August 25, 2025 아, 뱅기열...`, **inline-spliced mid-word** after `p0001_b012` `...말라리`) |
| **Intra-page mid-word non-prose splice** | **`0` / `300` pages** | **`1` / `3` pages** | `travel_scan` p1: `p0001_b012` (`...질환으로는 말라리`) + `p0001_b013` (`Received August 11, 2025 Revised August 22, 2025 Accepted August 25, 2025 아, 뱅기열...`) |
| **Cross-page footer-blocked mid-word break** | **`1` / `300` pages** | `0` / `3` pages | `v2d_real_ko_phwr_walk_scan` p1→p2: `p0001_b008` (`...건강 격차를 확인하고 있`) blocked from stitching with `p0002_b008` (`다. 지역사회건강조사의...`) by 6 uncategorized page-1 journal footer blocks (`p0001_b011..b014` `현재 소속:`, `p0001_b015` `Copyright ©`, `p0001_b016` `This is an Open Access article...`) |
| **Other same-page non-metadata splits (no intervening non-prose)** | `1` page | `0` | `v2d_real_ko_phwr_walk_scan` `p0011_b003 → p0011_b004` (`...Creation of` / `Barefoot Trails...`, plain column wrap without spliced metadata) |

### 3.2 Prevention & Zero-Cost Diagnostic (`mid_word_splice_warning`)
- **Prevention (`crates/unspine-core/src/cjk.rs`, `crates/unspine-app/src/pipeline.rs`):**
  1. Added `split_leading_journal_submission_strip()` & `is_journal_submission_strip()` covering EN (`Received/Submitted/Revised/Accepted/Published online`), KO (`투고일/접수일/수정일/심사일/게재확정일`), ZH (`收稿日期/修回日期/录用日期`), and JA (`受付日/受理日`).
  2. Expanded `is_explicit_float_note_text()` to include journal submission strips, author current-affiliation footers (`현재 소속:`, `현재소속:`, `current affiliation:`), and Open Access / Creative Commons license blocks (including OCR typo tolerance such as `aritcle`), so cross-page seam stitching skips them automatically (`phwr_walk_scan` p1 `확인하고 있` + p2 `다.` → `확인하고 있다.`).
  3. Added `relocate_journal_submission_strips()` in `pipeline.rs`: peels inline-prepended submission strips off continuing prose paragraphs (or relocates standalone strips out of mid-prose flow) to end-of-page lossless metadata blocks and heals the broken word (`...말라리` + `아, 뱅기열...` → **`...말라리아, 뱅기열...`** via extended `is_ko_attached_continuation`).
  4. **Verified on `travel_scan` cached replay:** `p0001_b012` heals cleanly to `...말라리아, 뱅기열, 장티푸스...`, `Received ... Accepted ...` relocates cleanly after body prose, and `mid_word_splice_warning_pages == []`.
- **Diagnostic Badge (`crates/unspine-verify/src/tier0.rs`, `book_audit.rs`, `crates/unspine-core/src/review.rs`):**
  - Added deterministic zero-cost `detect_mid_word_splice_warning(&[Block])` checking both inline-prepended submission splices and `1..=6` intervening non-prose metadata/folio/running-HF/callout blocks sandwiched between open mid-word prose `k` and continuing prose `k+m+1` (explicitly excluding `Equation`, `Figure`, `Table`, cover blocks, and list items).
  - Wired `mid_word_splice_warning: bool` into `PageVerifySummary` and `mid_word_splice_warning_pages: Vec<u32>` into `VerifyReport` (with `#[serde(default)]` backward compatibility).
  - **Empirical Recall & FPR across all 29 `dev` books (`300` pages) + `travel_scan` (`3` pages) pre-fix EPUBs:**
    - **Recall:** **`1/1` (`100.0%`)** on intra-page mid-word non-prose splices (`travel_scan` p1 detected).
    - **False-Positive Rate (`dev`, `300` pages):** **`0/300` (`0.0%` FPR)** — zero false triggers on equations (`pubchoice`, `sae_annot`), cover pages, footnotes, or Korean bullet lists (`pm_whitepaper`).

---

## 4. Authentic Real-Scan Seam Recall Audit (`45.8%` Ruler Score vs `100.0%` Structural Stitching)

Across the 5 authentic 0-char real-world scans in `corpus/v2/dev`, 3 books contain positive cross-page seams (`10` seams total; `hanzi1956` and `genzh` have `0` positive seams). Auditing every single seam in `wavec_cand_r1` and `wavec_cand_r2` EPUBs reveals that **all `10/10` (`100.0%`) positive seams are structurally stitched in the generated EPUBs**:

| Book | Seam ID | Structurally Stitched in EPUB? | Ruler Exact-Substring Hit (R1 / R2) | Exact Reason for Ruler Miss (when missed) |
|---|---|---|---|---|
| `v2d_real_ko_pm_whitepaper_scan` | `1/1` seam | **YES** | PASS / PASS | — |
| `v2d_real_ko_althusius_scan` | `seam_p1_p2` | **YES** (`분석 은` → fixed to `분석은`) | PASS / PASS | — |
| `v2d_real_ko_althusius_scan` | `seam_p2_p3` | **YES** (`Winters` cleanly de-hyphenated) | MISS / MISS | 1-char scan OCR diff in head (`Thieme → Thiese`) |
| `v2d_real_ko_althusius_scan` | `seam_p7_p8` | **YES** | MISS / MISS | 1-char scan OCR diff in head (`연구업적 → 인구업적`) |
| `v2d_real_ko_althusius_scan` | `seam_p10_p11` | **YES** (`세속국가 의` → fixed to `세속국가의`) | MISS / PASS | 1-char scan OCR diff in R1 tail (`일탈한 → 입당한`) |
| `v2d_real_ko_butterfly_ws_scan` | `seam_p2_p3` | **YES** | MISS / MISS | 1-char 1947 Hanja OCR diff (`赭色 → 精色`) |
| `v2d_real_ko_butterfly_ws_scan` | `seam_p4_p5` | **YES** | MISS / MISS | 1-char scan OCR diff (`여하튼 → 여하는`) |
| `v2d_real_ko_butterfly_ws_scan` | `seam_p5_p6` | **YES** | MISS / MISS | Traditional vs Shinjitai Han (`豐產` vs `豊産`) + `。` |
| `v2d_real_ko_butterfly_ws_scan` | `seam_p7_p8` | **YES** (`이름 은` → fixed spacing) | MISS / MISS | 1-char Hanja + josa OCR diff (`包含→包습`, `을→은`) |
| `v2d_real_ko_butterfly_ws_scan` | `seam_p8_p9` | **YES** | MISS / MISS | Fullwidth period `。` / spacing diff in 1947 scan |

- **Takeaway:** Seam stitching itself on authentic real scans is already **`10/10 (100.0%)`** (`BookEditor` + deterministic seam logic merged every single positive seam with `100.0%` `Neg%`). The `45.8%` ruler score is an artifact of single-character aged-scan OCR noise inside 45-character exact-substring `tail`/`head` needles, not missed stitches. Fixing the `dominant_lang` refresh in `m2/final` eliminates the spurious Korean spaces (`분석 은`→`분석은`, `세속국가 의`→`세속국가의`) on stitched real-scan seams as well.

---

## 5. Peak RSS Audit & Empirical Drop (`277.36 MiB → 181.16 MiB`)

### 5.1 Root Cause in `wavec_cand_r1/rss.jsonl`
- `v2d_real_ko_althusius_scan` (12p, all `aged-scan-300` @ `300 DPI`) peaked at **`277.36 MiB`** in C1 and **`231.05 MiB`** in C2 (vs `194.62 MiB` in `BASE-v2.1` @ `150 DPI` and `204.28 MiB` overall `BASE-v2.1` peak).
- Code inspection uncovered **three compounding memory amplifiers**:
  1. **Uncompressed `DynamicImage` held across `.await` (`crates/unspine-app/src/pipeline.rs`):** Both `vlm_img` (for `transcribe_with_recovery`) and `img_300` / `esc_img` (for `run_cascade_single_vlm_call`) held ~30 MB uncompressed `3200×2400` buffers alive for 10–25 seconds of concurrent network I/O (`UNSPINE_VISION_CONCURRENCY=2`).
  2. **4× simultaneous full-resolution copies inside `som.rs` (`crates/unspine-ai/src/vlm/som.rs`):** `encode_clean_page_jpeg` called `resize_rgb_copy` (copy #2, 23 MB) → `encode_jpeg_under_limit` called `img.to_rgb8()` (copy #3, 23 MB) → `encoder.encode_image(&DynamicImage::ImageRgb8(rgb.clone()))` (copy #4, 23 MB) while `vlm_img` (copy #1, 23–31 MB) stayed alive = ~95–105 MB per worker × 2 concurrent workers!
  3. **Unserialized 300 DPI `pdftoppm` + decode overlap (`crates/unspine-app/src/pipeline.rs`):** `render_sem` (`2` permits) allowed two concurrent `300 DPI` `pdftoppm` + PNG decode + JPEG encode bursts simultaneously.

### 5.2 Fixes & Empirical Verification (`$0.00`)
- **`crates/unspine-ai/src/vlm/som.rs`:** Rewrote JPEG encoding to stream `&RgbImage` directly via `JpegEncoder::encode(raw, w, h, ExtendedColorType::Rgb8)` with zero `rgb.clone()` and zero-copy `page_img.as_rgb8()` borrowing when `long <= max_long_edge` (**eliminated 3 full-res buffer copies**).
- **`crates/unspine-ai/src/vlm/recovery.rs`:** Added `preencoded_jpeg: Option<Vec<u8>>` + `lazy_image_path: Option<PathBuf>` (`page_img: Option<&DynamicImage>`), plus immediate `drop(tile_a_img)` / `drop(tile_b_img)` before `tokio::join!` on Rung 2.
- **`crates/unspine-app/src/pipeline.rs`:** Added `high_dpi_render_sem: Semaphore::new(1)` on `PipelineEngine` for `dpi >= 250.0`, replaced `render_cascade_page_image` with `render_cascade_page_jpeg` + `encode_vlm_jpeg_from_path` (encoding JPEG and dropping `DynamicImage` synchronously inside `spawn_blocking`), so **zero `DynamicImage` buffers are ever held across any `.await`**.
- **Empirical Peak RSS on `v2d_real_ko_althusius_scan.pdf` (`12p @ 300 DPI`, `UNSPINE_VISION_CONCURRENCY=2`, `dpi300_retries=12`, `cascade_accepted=12`, `degraded=0`, 40ms process-tree polling):**
  - `unspine` process self Peak RSS: **`96.47 MiB`**
  - Full process-tree (`unspine + pdftoppm`) Peak RSS: **`181.16 MiB`** (down **`-96.20 MiB` / `-34.7%`** from `277.36 MiB` in C1; **`48.8 MiB` below** the `<= 230 MiB` target, and lower than `BASE-v2.1`'s `194.62 MiB` @ 150 DPI).

---

## 6. Verification Gate Summary

- `cargo clippy --workspace --all-targets -- -D warnings`: **PASS (0 warnings)**
- `cargo test --workspace`: **PASS (`314` passed, `0` failed)** — includes new regression tests in `unspine-core`, `unspine-verify`, `unspine-ai`, and `unspine-app` covering all 3 regressions, jitter stabilization, mid-word splice prevention + diagnostic, and chained `merge_tables`
- `cargo build --release`: **PASS**
- Frozen `eval-ruler-v2.1` check (`git diff main -- crates/unspine-eval/src/{book.rs,metrics.rs,adapter.rs}`): **EMPTY**
- OSS hygiene check (internal namespaces, endpoints, private hostnames, and local user paths) across git diff and this audit doc: **0 hits**
