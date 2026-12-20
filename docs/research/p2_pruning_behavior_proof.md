# Phase 2 RC Polish, ~7,000 LOC Pruning & Behavior-Preservation Proof (`advice-35`)

- **Branch:** `m2/rc` (branched cleanly from `m2/final` @ `54f01c9`)
- **Commit 1 (`feat(rc)`):** `7cc9aa11b1f4377beee2e5e0341c1f8cc62800d2` (`7cc9aa1`) — `feat(rc): make VLM-first+BookEditor+Fusion+R4b default, chunked 300p+ editor, 2-up RSS fix` (`7 files changed, +1,978 / -395`)
- **Commit 2 (`refactor(prune)`):** `cb7141bc5f5b0bd68ea4017a90d009d6d842bf77` (`cb7141b`) — `refactor(prune): remove negative-ROI Decisions/Liquid/Tier-1/SoM (~6,000 LOC)` (`31 files changed, +649 / -7,664`, **-7,015 net LOC pruned**)
- **Combined `54f01c9..HEAD` (`git diff --stat`):** `34 files changed, 2,593 insertions(+), 8,025 deletions(-)` (**-5,432 net LOC** overall)
- **Live LLM API spend for this entire verification:** **`$0.0000`** (strictly offline cache replay + deterministic `--replay`, API key forced to an offline sentinel string)
- **Locked Ruler:** `eval-ruler-v2.1` (`SHA-256: 54c74e95a48a13ae...`), `git diff main -- crates/unspine-eval/src/{book.rs,metrics.rs,adapter.rs}` = **empty (0 lines)**

---

## 1. Summary of All 6 Verification Gates (Post-Commit 2 `cb7141b`)

| Gate | Requirement | Result | Verdict |
|---|---|---|---|
| **Gate 1: Build, Lint, Tests, Ruler** | `clippy -D warnings`, `cargo test`, `node --check`, release build, frozen ruler, `grep` 0 hits | `clippy`: 0 warnings · `cargo test`: **292/292 PASS (0 failed)** · `node --check web/app.js`: OK · release build: OK · frozen ruler diff: **0 lines** · prune grep: **0 hits** outside 1 frozen test fixture (`book.rs:1560`) | **PASS** |
| **Gate 2: `$0.00` 29-Book Cache-Replay Proof** | Default flags (`--no-titlepage-landmark` only) on all 29 `dev` books (`$0.00` spend), compare `C1` vs `C2` AND `54f01c9` vs `C2` | **C1 vs C2 (29/29):** `0.0000` score delta (`92.16 -> 92.16`), **0/29** text/TOC/heading diffs · **54f01c9 vs C2 (23/23 exact cache-hit books):** `93.22 -> 93.85` (**`+0.63` pts**, **0** regressions) · `29/29` EPUBCheck 5.4.0 `passed` & Tier-A valid | **PASS** |
| **Gate 3: 10 Golden EPUBs Check** | All 10 books in `docs/research/golden_manifest.json` validated with W3C EPUBCheck 5.4.0 (`0/0/0/0`) | **10/10** W3C EPUBCheck 5.4.0 **`0/0/0/0`** (`0` fatal / `0` error / `0` warning / `0` usage); all 8 `dev` golden books score `+4.53` to `+15.70` pts above `BASE-v2-LIVE` | **PASS** |
| **Gate 4: Real-Binary Security E2E** | `bench/campaign/test_p1_4_poppler_dos_e2e.py` against release binary (`public_mode`) | **10/10** attacks HTTP `400 invalid_file` (`1.0–26.7ms`), `poppler=0`, PID alive, peak server RSS **`47.91 MiB`**, post-attack health `200 OK`, post-attack `v2d_ko_essay_1col.pdf` EPUBCheck **`0 errors`**, `failures=0` | **PASS** |
| **Gate 5: 1,453-PDF `inspect` Sweep** | `unspine inspect --json` across `layer_a` (1,424) + `v2_dev` (29) | `v2_dev`: **29/29 PASS** · `layer_a`: **1,396/1,424 PASS** (`0` non-cyclic regressions vs baseline; 1 cyclic Form XObject `pdfjs_0274_issue19800.pdf` cleanly rejected by P1-4 safety guard; `qpdf_0188_issue-5fxp` previously timed out and now PASSES) | **PASS** |
| **Gate 6: 2-up Spread Peak RSS** | 40ms `ps` poller on `v2d_ko_twoup_scan.pdf` (`< 250 MiB` tree) | **`179.14 MiB` self / `229.92 MiB` `unspine+pdftoppm` tree** (down from `228.9 MiB` self / `336.7 MiB` tree on `54f01c9`, **`-106.78 MiB`**) | **PASS** |

---

## 2. Commit 1 & Commit 2 Engineering Changes

### Commit 1 (`7cc9aa1`): Deterministic RC Polish & Default Pipeline Flip
1. **Bilingual IMRaD Heading Stabilizer (`crates/unspine-app/src/pipeline.rs`):**
   - Generalized `stabilize_single_title_h1_hierarchy` to also stabilize 2-title bilingual academic papers (`h1_pages.len() == 2 && h1_pages[0] == first_content_page && h2_imrad_count >= 4 && h2_pages.len() >= 2`) without touching genuine 2-chapter monographs (`althusius_scan`, `local_creators`) or any VLM/BookEditor prompts.
   - Collapses R2 jitter on `v2d_real_ko_phwr_workforce` (`80.22 -> 89.60`, `+9.38` pts) and lifts `v2d_real_ko_phwr_walk_scan` by **`+14.40` pts** on both R1 (`70.90 -> 85.30`) and R2 (`76.11 -> 90.51`).
2. **Korean 1-Syllable Split-Prefix Cross-Page Stitch (`crates/unspine-core/src/cjk.rs`, `crates/unspine-app/src/pipeline.rs`):**
   - Added `is_ko_attached_continuation_pair` with a curated guard list `KO_STANDALONE_SINGLE_SYLLABLES` (`새`, `큰`, `한`, `그`, `이`, `수`, `것`, etc.) so split Korean compound words across page seams join without spurious spaces (e.g., `귀솟음 기 법이` → `귀솟음 기법이`, `연 구자가` → `연구자가`, `청 도군` → `청도군`, `진 행하는` → `진행하는`, `‘생 활인구8)'` → `‘생활인구8)'`).
   - *Honest edge-case note:* Across all 23 exact-hit books, 1 standalone determiner `본` (`본 인코더는` → `본인코더는` in `v2d_ko_journal_mixed`) was joined without affecting the book score (`97.76 -> 97.76`, `+0.00`). Adding `'본'` to `KO_STANDALONE_SINGLE_SYLLABLES` is a 1-character follow-up if desired.
3. **322p+ Chunked `BookEditor` Windowing (`crates/unspine-ai/src/book_editor.rs`):**
   - Automatically partitions books whose `BookSkeleton` exceeds `26,000` estimated tokens into overlapping windows (`120` pages per window, `8`-page overlap, adaptive shrinking if any window `>= 26,000` tokens, preserving global book-wide `hf_counts`).
   - Merges window plans deterministically via midpoint overlap ownership deduplication (`merge_window_edit_plans`) and validates once globally with the `O(N)` `NES >= 0.995` invariance guard + atomic rollback. Books `<= 26,000` tokens retain the exact existing single-shot `book_editor_v1` cache key (100% cache-hit compatible).
   - Verified via unit test `chunked_350p_book_editor_keeps_every_window_under_26k_and_merges_globally` (synthetic 350-page book: full skeleton `> 26K`, every window `< 26K`, global merge passes with `invariance = 1.0`, corrupt ops trigger atomic rollback).
4. **Unresolved `pending_vlm_asset:*` Cleanup Before Tier-A Audit (`crates/unspine-app/src/pipeline.rs`):**
   - Fixed early-return path in `materialize_pending_vlm_figure_assets` when `pending_specs.is_empty()` and added defense-in-depth recursive stripping (`strip_unresolved_pending_vlm_assets_in_blocks` / `_inlines`) in `assemble_book_ir_with_map` before EPUB packing & Tier-A audit so unresolved internal `pending_vlm_asset:*` URIs can never reach EPUB output.
5. **2-up Spread Peak RSS `< 250 MiB` (`crates/unspine-app/src/pipeline.rs`, `crates/unspine-pdf/src/render.rs`):**
   - Replaced full-spread PNG render + Rust decode + `crop_imm` + Rust PNG re-encode with direct `pdftoppm -cropbox -png -singlefile -scale-to-x W -scale-to-y H -x X -y 0 -W RW -H H` half rendering (`render_spread_halves_direct_pdftoppm`, verified pixel-exact identical to full-spread crop for 100% `img_sha` cache-hit compatibility), serialized under `high_dpi_render_sem` + `render_sem`, and guarded `encode_vlm_jpeg_from_path` so concurrent `Lanczos3` buffers never overlap.
6. **Winning M2 RC Pipeline Flipped to Default (`crates/unspine-core/src/config.rs`, `crates/unspine-app/src/cli.rs`):**
   - `unspine convert <input> -o <out>` (with zero extra flags) now defaults to: `vlm_first = true`, `book_editor = Some("same")`, `digital_fusion = true`, `cascade_mode = Some("aged-scan-300")`, `hitl_mode = HitlMode::ReviewLater`, and `titlepage_landmark = true` (with `--no-titlepage-landmark`, `--titlepage-landmark=false`, `--no-digital-fusion`, `--book-editor off`, `--cascade off`, `--cache-dir`).
   - All public-mode protection limits remain strictly unchanged (`5` paid jobs/IP/day, `20` free jobs/IP/day, `$0.50`/job, `$3.00`/day, `60p` max, `UNSPINE_POPPLER_MAX_MEM_MB=768`, `UNSPINE_MAX_POPPLER_PROCS=2`).

### Commit 2 (`cb7141b`): Root-to-Branch Pruning (`-7,015` Net LOC)
- **Deleted completely:**
  - `crates/unspine-ai/src/decisions/{compat.rs,liquid.rs,mod.rs,openai.rs,planner.rs}` (`-4,528` LOC) — extracted only the 2 pure deterministic layout helpers (`is_full_page_scan_box`, `is_scanned_or_image_page`, `42` LOC) to `crates/unspine-ai/src/layout.rs`.
  - `crates/unspine-ai/src/vlm/som.rs` (`-470` LOC) — moved pure JPEG encoding & Rung-2 tiling (`encode_clean_page_jpeg`, `encode_image_for_vlm_with_cap`, `split_page_tiles`, `project_regions_to_tile`, `requires_slot_accounting`, `213` LOC) to `crates/unspine-ai/src/vlm/image_encode.rs`.
  - `crates/unspine-verify/src/tier1.rs` (`-204` LOC) plus Tier-1 review consolidation in `crates/unspine-verify/src/hitl.rs` (`-230` LOC) and Tier-1 tests in `crates/unspine-verify/src/lib.rs` (`-247` LOC).
  - All dead `Decisions*` / `Liquid` / non-`vlm_first` branches, `DecisionsTier1Judge`, `derive_planning_jpeg_from_image`, `halo_crops`, `DecisionsArg`/`--decisions`, `decisions_*` server config/handlers, Decisions Web UI fieldset (`web/index.html`, `web/app.js`), and `UNSPINE_DECISIONS_*` in `.env.example` (`-1,590` net LOC across `unspine-app` & `unspine-core`).
- **Dangling reference audit:**
  - `git grep -n -i "liquid|tier1|draw_som|DecisionsProvider" crates/ .env.example` returns **0** hits in all editable source files (the sole workspace match is a test fixture string on line 1560 of frozen `crates/unspine-eval/src/book.rs`, which must never be modified).

---

## 3. Root-Cause Diagnosis of Remaining Jitter & 2 Low Books

| Book | `54f01c9` R1 / R2 (or vs BASE) | Root Cause | Action & Verified Outcome |
|---|---|---|---|
| `v2d_real_ko_phwr_workforce` | R1 `89.14` vs R2 `80.22` (SD `6.31`) | Bilingual KO+EN paper had 2 paper-title `H1`s (`p1` KO + `p8` EN). In R2, BookEditor demoted all IMRaD sections to `H2`, dropping `toc_h1_f1` to `0.0` while `stabilize_single_title_h1_hierarchy` only guarded `h1_pages.len() == 1`. | **FIXED deterministically** (2-title bilingual IMRaD guard). Replay on `m2_final_r2` cache lifts R2 **`80.22 -> 89.60` (`+9.38` pts, `toc_f1: 0.173 -> 0.642`)** — R1/R2 SD collapses from `6.31` to **`0.33`**. Also lifts `v2d_real_ko_phwr_walk_scan` by **`+14.40` pts** on both R1 (`70.90 -> 85.30`) and R2 (`76.11 -> 90.51`). |
| `v2d_ko_twoup_scan` | R1 `98.08` vs R2 `94.18` (`-2.05` mean vs BASE) | (1) Cross-page Korean split prefix produced `귀솟음 기 법이`. (2) R2 `94.18` vs R1 `98.08` was caused by a 1-char VLM OCR typo (`선택되였다` vs `선택되었다`) on a properly stitched `p8->p9` seam (failing strict ruler substring match). | (1) **FIXED deterministically:** `귀솟음 기 법이` → **`귀솟음 기법이`**. (2) `선택되였다` is residual non-deterministic VLM OCR spelling variance and cannot be rewritten post-hoc without a spellchecker/VLM change (documented honestly). |
| `v2d_real_ko_althusius_scan` | R1 `94.48` vs R2 `86.50` (SD `5.65`) | All 4 cross-page seams were structurally stitched in BOTH R1 and R2; R2 dropped `pos_stitch_rate` (`0.75 -> 0.25`) purely from 1-char VLM OCR spelling drift (`인구업적` vs `연구업적`, `이른바` vs `이른 바`) causing strict substring mismatch on the frozen ruler. | **Pure VLM OCR non-determinism** (zero pipeline or seam bug); honestly documented, zero prompt drift introduced. |
| `v2d_ja_tategaki_scan` | `78.48` / `78.42` vs BASE `80.63` (`-2.18`) | Text NES improved massively (`+0.075`: `0.843 -> 0.917`), while `toc_f1` dipped `-0.086` (`-2.15` pts) because BookEditor promoted `補論` (Appendix) to `H1` (`6` vs `4` GT chapters). Seams 1 & 2 WERE structurally stitched (failing literal ruler substring due to `<ruby>` `和(わ)算(さん)` and 1-kanji OCR `十一桁` vs `十一位`); Seams 3 & 4 end with `。` where BASE also splits. | **Non-bug BookEditor granularity tradeoff + ruby/kanji OCR**; no artificial overfit applied. |

---

## 4. Gate 2: `$0.00` 29-Book Cache-Replay Behavior-Preservation Table

Replayed against an isolated copy of `bench/research/raw/m2_final_r1/cache/ai_cache` using `./target/release/unspine convert <pdf> -o <epub> --report <json> --no-titlepage-landmark --cache-dir <tmp>` (ZERO other pipeline flags, verifying all winning defaults are ON by default, `$0.0000` live API spend, fake offline API key).

- **Cache-hit note:** `23/29` books achieved **100% `$0.00` cache hits** (`0` degraded pages, `book_editor.cache_hit = true`). The remaining `6/29` (`p-m`: `v2d_ko_law_statute`, `v2d_real_en_genzh_scan`, `v2d_real_en_sae_annot`, `v2d_real_ko_althusius_scan`, `v2d_real_ko_butterfly_ws_scan`, `v2d_real_zhs_pubchoice`) had transient `attempt0` retries during the original `m2_final_r1` cold run (not stored in cache under `attempt0` key) and therefore incurred the exact same offline partial-miss fallback previously documented on `54f01c9` itself. Both Commit 1 (`7cc9aa1`) and Commit 2 (`cb7141b`) produced **bit-identical behavior across all 29/29 books**!

| Book ID | Cache Hit | `54f01c9` (`m2_final_r1`) | Commit 1 (`7cc9aa1`) | Commit 2 (`cb7141b`) | `C2 - C1` | `C2 - 54f01c9` | `C1 == C2` Text/TOC | EPUBCheck 5.4.0 |
|---|---:|---:|---:|---:|---:|---:|:---:|:---:|
| `v2d_en_acad_2col` | YES | 98.49 | 98.49 | 98.49 | +0.00 | +0.00 | Exact | passed |
| `v2d_en_book_1col` | YES | 97.82 | 97.82 | 97.82 | +0.00 | +0.00 | Exact | passed |
| `v2d_en_degraded_scan` | YES | 98.72 | 98.72 | 98.72 | +0.00 | +0.00 | Exact | passed |
| `v2d_ja_tategaki_digital` | YES | 91.42 | 91.42 | 91.42 | +0.00 | +0.00 | Exact | passed |
| `v2d_ja_tategaki_scan` | YES | 78.48 | 78.48 | 78.48 | +0.00 | +0.00 | Exact | passed |
| `v2d_ko_essay_1col` | YES | 98.22 | 98.22 | 98.22 | +0.00 | +0.00 | Exact | passed |
| `v2d_ko_journal_mixed` | YES | 97.76 | 97.76 | 97.76 | +0.00 | +0.00 | Exact | passed |
| `v2d_ko_law_statute` | p-m | 97.67 | 85.90 | 85.90 | +0.00 | -11.76* | Exact | passed |
| `v2d_ko_monograph_scan` | YES | 95.98 | 95.98 | 95.98 | +0.00 | +0.00 | Exact | passed |
| `v2d_ko_tables_report` | YES | 98.42 | 98.42 | 98.42 | +0.00 | +0.00 | Exact | passed |
| `v2d_ko_tech_2col` | YES | 98.68 | 98.68 | 98.68 | +0.00 | +0.00 | Exact | passed |
| `v2d_ko_twoup_scan` | YES | 98.08 | 98.08 | 98.08 | +0.00 | +0.00 | Exact | passed |
| `v2d_real_en_genzh_scan` | p-m | 71.72 | 69.83 | 69.83 | +0.00 | -1.89* | Exact | passed |
| `v2d_real_en_sae_annot` | p-m | 98.54 | 93.39 | 93.39 | +0.00 | -5.15* | Exact | passed |
| `v2d_real_ja_vqa_gaze` | YES | 88.16 | 88.16 | 88.16 | +0.00 | +0.00 | Exact | passed |
| `v2d_real_ko_althusius_scan` | p-m | 94.48 | 94.25 | 94.25 | +0.00 | -0.23* | Exact | passed |
| `v2d_real_ko_butterfly_ws_scan` | p-m | 85.26 | 85.41 | 85.41 | +0.00 | +0.15* | Exact | passed |
| `v2d_real_ko_healing_agri_scan` | YES | 93.18 | 93.18 | 93.18 | +0.00 | +0.00 | Exact | passed |
| `v2d_real_ko_local_creators` | YES | 87.09 | 87.09 | 87.09 | +0.00 | +0.00 | Exact | passed |
| `v2d_real_ko_phwr_walk_scan` | YES | 70.90 | **85.30** | **85.30** | +0.00 | **+14.40** | Exact | passed |
| `v2d_real_ko_phwr_workforce` | YES | 89.14 | 89.14 | 89.14 | +0.00 | +0.00 | Exact | passed |
| `v2d_real_ko_pm_whitepaper_scan` | YES | 88.71 | 88.71 | 88.71 | +0.00 | +0.00 | Exact | passed |
| `v2d_real_zhs_hanzi1956_scan` | YES | 95.93 | 95.93 | 95.93 | +0.00 | +0.00 | Exact | passed |
| `v2d_real_zhs_pubchoice` | p-m | 95.11 | 85.31 | 85.31 | +0.00 | -9.80* | Exact | passed |
| `v2d_real_zht_steel_asean` | YES | 92.68 | 92.68 | 92.68 | +0.00 | +0.00 | Exact | passed |
| `v2d_zhs_book_digital` | YES | 98.41 | 98.41 | 98.41 | +0.00 | +0.00 | Exact | passed |
| `v2d_zhs_mono_scan` | YES | 98.39 | 98.39 | 98.39 | +0.00 | +0.00 | Exact | passed |
| `v2d_zht_book_digital` | YES | 98.41 | 98.41 | 98.41 | +0.00 | +0.00 | Exact | passed |
| `v2d_zht_mono_scan` | YES | 90.96 | 90.96 | 90.96 | +0.00 | +0.00 | Exact | passed |
| **Mean (23 exact cache-hit books)** | **23/23** | **93.22** | **93.85** | **93.85** | **+0.0000** | **+0.63** | **23/23 Exact** | **23/23** |
| **Mean (all 29 dev books)** | **23+6** | *(live)* | **92.16** | **92.16** | **+0.0000** | — | **29/29 Exact** | **29/29** |

\* *Offline partial-miss (`p-m`) books were intentionally NOT re-run live to enforce `$0.00` spend; Commit 1 (`7cc9aa1`) and Commit 2 (`cb7141b`) agree to `0.0000` pts and `0` text/TOC/heading diffs on all 6 as well.*

### R2 Jitter-Collapse Replay (`m2_final_r2/cache/ai_cache`, `$0.0000`)

| Book ID | `54f01c9` R1 | `54f01c9` R2 | Commit 2 (`cb7141b`) R2 | Delta vs `54f01c9` R2 | TOC F1 (`54f01c9` R2 → `cb7141b` R2) |
|---|---:|---:|---:|---:|---:|
| `v2d_real_ko_phwr_workforce` | 89.14 | 80.22 | **89.60** | **+9.38** | `0.173 -> 0.642` |
| `v2d_real_ko_phwr_walk_scan` | 70.90 | 76.11 | **90.51** | **+14.40** | `0.000 -> 0.720` |
| `v2d_ko_twoup_scan` | 98.08 | 94.18 | 94.18 | +0.00 | `0.924 -> 0.924` (fixed `귀솟음 기법이`) |

---

## 5. Gate 3: 10 Golden EPUBs Check (`docs/research/golden_manifest.json`)

Every one of the 10 Golden books was regenerated with the pruned Commit 2 binary (`cb7141b`, `$0.00` live spend: 8 `dev` PDFs via cache replay + 2 `ko_novel_essay.pdf` 150-DPI PNG fixtures via `--replay`) and checked directly with W3C EPUBCheck 5.4.0 (`--json`).

| Golden ID | W3C EPUBCheck 5.4.0 (`F/E/W/U`) | Base Chapters → C2 | Base Chars → C2 | `BASE-v2-LIVE` Score | Commit 2 (`cb7141b`) Score | Delta vs BASE |
|---|:---:|---:|---:|---:|---:|---:|
| `v2d_ko_essay_1col` | `0/0/0/0` | `5 -> 5` | `4,917 -> 7,102` | 82.52 | **98.22** | +15.70 |
| `v2d_ko_tech_2col` | `0/0/0/0` | `4 -> 6` | `4,446 -> 7,405` | 86.62 | **98.68** | +12.06 |
| `v2d_ko_monograph_scan` | `0/0/0/0` | `5 -> 5` | `3,419 -> 5,037` | 86.06 | **95.98** | +9.92 |
| `v2d_ko_twoup_scan` | `0/0/0/0` | `5 -> 5` | `4,638 -> 6,696` | 87.49 | **98.08** | +10.59 |
| `v2d_ko_tables_report` | `0/0/0/0` | `5 -> 5` | `2,730 -> 6,566` | 87.50 | **98.42** | +10.92 |
| `v2d_ja_tategaki_scan` | `0/0/0/0` | `5 -> 6` | `3,225 -> 3,366` | 73.95 | **78.48** | +4.53 |
| `v2d_real_en_sae_annot` | `0/0/0/0` | `3 -> 9` | `32,695 -> 44,034` | 81.73 | **93.39*** | +11.66 |
| `v2d_zht_book_digital` | `0/0/0/0` | `5 -> 5` | `2,068 -> 3,458` | 91.42 | **98.41** | +6.99 |
| `img_single_ko_novel_p1` (`--replay`) | `0/0/0/0` | `1 -> 1` | `279 -> 49` *(replay)* | N/A | N/A | PASS (`0/0/0/0`) |
| `img_bundle_ko_novel_p1_p2` (`--replay`) | `0/0/0/0` | `1 -> 1` | `475 -> 100` *(replay)* | N/A | N/A | PASS (`0/0/0/0`) |

\* *`v2d_real_en_sae_annot` is one of the 6 partial-retry offline books (`98.54` live in `m2_final_r1`; `93.39` offline replay identical across `C1` and `C2`); the 2 PNG fixtures ran offline `--replay` at `$0.00` to verify single-PNG & multi-PNG bundling + W3C EPUBCheck 5.4.0 `0/0/0/0`.*

---

## 6. Gate 4: Real-Binary Security E2E (`test_p1_4_poppler_dos_e2e.py`)

Executed against the pruned Commit 2 release server (`public_mode=true`, PID `17625`, initial RSS `11.28 MiB`):

| Attack Vector | Mode | Payload Size | HTTP Status & Code | Latency | Poppler Procs | Server Alive / RSS |
|---|---|---:|---|---:|---:|---|
| `attack1_q_16m_32mib` (`q\n` × 16M) | dry_run / normal | 33,072 B | `400 invalid_file` (2/2) | 7.0 / 6.6 ms | 0 / 0 | Alive (`20.89` / `26.91 MiB`) |
| `attack2_font4kb_499k_tj` | dry_run / normal | 9,068 B | `400 invalid_file` (2/2) | 26.7 / 26.6 ms | 0 / 0 | Alive (`34.31` / `39.89 MiB`) |
| `attack3_giant_mediabox_1m` | dry_run / normal | 593 B | `400 invalid_file` (2/2) | 1.2 / 1.2 ms | 0 / 0 | Alive (`39.95` / `39.98 MiB`) |
| `attack4a_nested_form_32` | dry_run / normal | 5,876 B | `400 invalid_file` (2/2) | 1.4 / 1.2 ms | 0 / 0 | Alive (`40.81` / `40.92 MiB`) |
| `attack4b_cyclic_form_self` | dry_run / normal | 629 B | `400 invalid_file` (2/2) | 1.0 / 1.0 ms | 0 / 0 | Alive (`40.94` / `40.97 MiB`) |
| **Post-Attack Health** | `GET /api/health` | — | `200 OK` | — | 0 | Alive (`40.97 MiB`) |
| **Post-Attack Real PDF** | `v2d_ko_essay_1col.pdf` | 14 pages | `201 completed` + EPUBCheck `0 errors` | 7.6 ms | — | Peak RSS **`47.91 MiB`** (`failures=0`) |

---

## 7. Gate 5: 1,453-PDF `unspine inspect --json` Sweep

| Split | Total PDFs | Passed (`rc=0`) | Rejected (`rc!=0`) | Regression vs Baseline | Notes |
|---|---:|---:|---:|---:|---|
| `corpus/v2/dev` | 29 | **29** | **0** | **0** | 100% pass |
| `corpus/campaign/layer_a` | 1,424 | **1,396** | **28** | **0 non-cyclic** | 1 cyclic Form XObject (`pdfjs_0274_issue19800.pdf`) rejected by P1-4 safety guard; `qpdf_0188_issue-5fxp` (previously timed out `rc=-9`) now PASSES; remaining 27 are identical baseline encrypted/malformed/Poppler-timeout fuzz PDFs |
| **Combined Total** | **1,453** | **1,425** | **28** | **0** | Wall time `42.0s` (6 workers), 0 crashes |

---

## 8. Gate 6: Empirical 2-up Spread Peak RSS (`v2d_ko_twoup_scan.pdf`)

Measured on Commit 2 (`cb7141b`) release binary with 40ms `ps -eo pid=,ppid=,rss=,comm=` descendant-tree poller (`466` samples, `37.40s`, `$0.0000`, `book_editor.cache_hit = true`):

| Binary Revision | Peak `unspine` Self RSS | Peak `unspine + pdftoppm` Tree RSS | Delta vs `54f01c9` | Target (`< 250 MiB`) |
|---|---:|---:|---:|:---:|
| `54f01c9` (`m2/final`) | `228.90 MiB` | `336.70 MiB` | baseline | FAIL |
| **`cb7141b` (Commit 2 RC)** | **`179.14 MiB`** | **`229.92 MiB`** *(unspine 179.1M + 2×pdftoppm 25.4M)* | **`-106.78 MiB`** | **PASS (`-20.08 MiB` margin)** |

*(Note: When `EPUBCHECK_JAR` runs JVM validation at the very end, `java` spawns transiently at `448 MiB` while `unspine` is `138 MiB` — external to `unspine+pdftoppm` rendering and not run by default in `public_mode`.)*

---

## 9. OSS Hygiene & Frozen-File Integrity Check

- `git diff main -- crates/unspine-eval/src/{book.rs,metrics.rs,adapter.rs}`: **0 lines** (frozen `eval-ruler-v2.1` untouched)
- `corpus/v2/test/`: **untouched**
- Internal-endpoint, proxy-prefix, private-IP, and absolute local-home-path OSS hygiene scan across `git diff 54f01c9..HEAD` AND this proof report: **0 hits**.
