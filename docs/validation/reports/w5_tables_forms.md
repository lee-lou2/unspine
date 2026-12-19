# W5 (`val-tables-forms`) — Layer D-2 Controlled Parametric Suite: Tables, Forms & Compound Faults

- **Track**: `controlled_experiment` (synthetic copyright-clean corpus; every doc and table tagged `"track": "controlled_experiment"`)
- **Generator & Evaluator**: [gen_d2_tables_forms.py](../../../corpus/campaign/gen_d2_tables_forms.py)
- **Dataset (gitignored)**: `corpus/campaign/data/layer_d/d2_tables/{dev,test}/` (**60 PDFs**: **40 `dev` / 20 `test`**, **52 docs with ≥3 overlapping faults**)
- **Raw Outputs (gitignored)**: `bench/campaign/raw/d2_tables/{offline,live}/`
- **Binary**: `./target/release/unspine` (`0.1.0`, commit `2349a30`)
- **Offline mode**: `unspine convert --replay` (all 40 `dev` docs, `$0.0000`, mean `12.3 s/doc`, max `18.2 s/doc`)
- **Live VLM mode**: `unspine convert --preset balanced` with `UNSPINE_VISION_CONCURRENCY=1`, runtime `.env` (`muse-ember-1.1` + `liquid` Decisions; 12 hardest `dev` docs, total **`$0.0356`**, mean `28.2 s/doc`, max `64.0 s/doc`)
- **EPUB Validator**: W3C EPUBCheck **5.4.0** (`bench/.tools/epubcheck/epubcheck.jar`) + `unspine validate` + `unspine eval`

> Note: No Rust files in `crates/` were edited during this wave.

---

## 1. Corpus Composition (60 Parametric PDFs: 40 `dev` / 20 `test`)

| Category | `dev` | `test` | Total | Representative Parametric Stress Factors |
|---|---:|---:|---:|---|
| `nested_spans` | 5 | 3 | 8 | 3–4 level nested headers (`colspan` + `rowspan` up to `rowspan=4`, `colspan=8`), KO/EN/JA/ZH-Hans/ZH-Hant |
| `borderless_zebra` | 5 | 2 | 7 | Pure whitespace borderless financials, horizontal rules-only + double underline, zebra-striped borderless, `(neg)`/`△` |
| `rotated_landscape` | 4 | 2 | 6 | 10–14 col wide schedules on portrait→`/Rotate 90`/`/Rotate 270`/true-landscape→portrait sequences |
| `multipage_split` | 5 | 3 | 8 | 2–4 page split tables, repeating vs non-repeating headers, forced mid-row breaks, captions + footnotes (`*1`, `주1)`, `※1`, `註1`) |
| `business_forms_invoices` | 6 | 3 | 9 | Korean official tax/petition/registration forms (`☑`/`☐`, nested boxes, red seal SVG), multi-currency invoices (`₩`, `$`, `¥`, `€`, `-0.05%`), spec sheet, dense 9-col comparison matrix (`✓/✗/△/○`), bilingual KO/EN & JA/ZH-Hant contracts |
| `compound_layout` | 6 | 3 | 9 | 2-column + full-width spanning table + footnotes + running HF; multi-page split table + page-2 vector chart + cross-page prose |
| `compound_scanned_wm` | 5 | 2 | 7 | Rasterized (180 DPI + warm tint + noise + ±1.5–1.9° skew + JPEG q80) borderless/merged/form/invoice + overlapping diagonal watermarks (`대외비`, `DRAFT`, `社外秘`, `機密`, `CONFIDENTIAL`) + seals |
| `compound_rotated_cjk` | 4 | 2 | 6 | `/Rotate 90`/`270` 12–13 col CJK tables + merged headers + diagonal watermarks + multi-page splits + inline math (`∑`, `±`, `≤`) + footnotes + charts |
| **Total** | **40** | **20** | **60** | **52 docs with ≥3 overlapping fault tags** |

Every ground-truth JSON (`<doc_id>.ground_truth.json`) is generated from the same Python `TableSpec` object that renders the PDF via Playwright Chromium (`Noto Sans CJK KR/JP/SC/TC`), guaranteeing zero drift between visual PDF and GT `html`, `cell_matrix`, `footnotes`, and `critical_tokens`.

---

## 2. Headline Results

### 2.1 Offline (40 `dev` docs) vs Live VLM (12 hard `dev` docs)

| Evaluation Suite | Mode | Docs | TEDS_F1 | TEDS-S | CellF1 | SpanF1 | CritTok_Incl | CritTok_Tbl | CritTok_Body | NES | RO (KT) | EPUBCheck 5.4.0 | Rust Core/90 | Rust Comp/100 |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Custom Table+Body Eval | Offline (`--replay`) | 40 | **0.000** | 0.000 | 0.000 | 0.000 | 0.776 | 0.735 | 0.509 | 0.166 | 0.581 | **40/40** (0E/0W) | **33.26** | **43.26** |
| Custom Table+Body Eval (paired 12) | Offline (`--replay`) | 12 | **0.000** | 0.000 | 0.000 | 0.000 | 0.736 | 0.697 | 0.474 | 0.161 | 0.507 | **12/12** (0E/0W) | **30.44** | **40.44** |
| Custom Table+Body Eval (paired 12) | **Live VLM (`balanced`)** | 12 | **0.732** | **0.768** | **0.664** | **0.848** | **0.893** | **0.848** | **0.917** | **0.761** | **0.903** | **12/12** (0E/0W) | **67.13** | **77.05** |

- **Official Rust `unspine eval` paired comparison (`unspine_live` vs `unspine_offline`, 12 docs, 10,000 bootstrap resamples)**:
  - **Δ Core/90 = `+36.69`**, 95% CI **`[+28.47, +44.08]`**, W-T-L **`12-0-0`** (Significantly Higher).
  - Rust `M4 Table` (`0.732`) matches independent Python `teds_py` (`0.732`) to 3 decimal places.
  - Rust `M6 EPUB`: `1.000` (offline) vs `0.992` (live, 0 errors; 4 live docs hit `noteref_bijection` assertion / `LINK-004` warning — see F9).
  - Note on Rust `unspine eval` `CritTok`: `0.437` offline vs `0.474` live (see F11 — Rust `unspine-eval` checks body prose only, excluding `<table>` cells, so table token recovery was invisible to it!).

### 2.2 Offline Breakdown by Category (40 `dev` docs)

| Category | N | Pred/GT Tbl | TEDS_F1 | TEDS-S | CellF1 | SpanF1 | CT_Incl | CT_Tbl | CT_Body | NES | RO | WM Leak | HF Leak | Fn Rec. | EC 5.4.0 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `borderless_zebra` | 5 | 0/5 | 0.000 | 0.000 | 0.000 | 0.000 | 1.000 | 0.981 | 0.567 | 0.200 | 0.700 | 0 | 0 | - | 5/5 |
| `business_forms_invoices` | 6 | 0/6 | 0.000 | 0.000 | 0.000 | 0.000 | 1.000 | 0.929 | 0.673 | 0.226 | 0.583 | 0 | 0 | - | 6/6 |
| `compound_layout` | 6 | 0/6 | 0.000 | 0.000 | 0.000 | 0.000 | 0.983 | 0.970 | 0.547 | 0.209 | 0.625 | 0 | 2 | 0.83 | 6/6 |
| `compound_rotated_cjk` | 4 | 0/4 | 0.000 | 0.000 | 0.000 | 0.000 | **0.536** | **0.401** | 0.540 | 0.174 | 0.000 | **1** | **4** | 0.75 | 4/4 |
| `compound_scanned_wm` | 5 | 0/5 | 0.000 | 0.000 | 0.000 | 0.000 | **0.000** | **0.000** | 0.600 | 0.000 | 0.000 | 0 | 0 | 0.00 | 5/5 |
| `multipage_split` | 5 | 0/5 | 0.000 | 0.000 | 0.000 | 0.000 | **0.911** | **0.886** | 0.000* | 0.030 | 1.000 | 0 | 1 | 0.80 | 5/5 |
| `nested_spans` | 5 | 0/5 | 0.000 | 0.000 | 0.000 | 0.000 | 1.000 | 0.973 | 0.590 | 0.277 | 0.800 | 0 | 0 | - | 5/5 |
| `rotated_landscape` | 4 | 0/4 | 0.000 | 0.000 | 0.000 | 0.000 | **0.607** | **0.549** | 0.520 | 0.203 | 0.875 | 0 | **3** | - | 4/4 |

*\*`CT_Body = 0.000` on `multipage_split` is an evaluator precision artifact: `gt_blocks` contained no prose numbers while flattened table text leaked numbers into `pred.body_text`. Exact `CT_Incl` / `CT_Tbl` reflect real token recall (`0.911` / `0.886`), where 3 of 5 docs silently dropped real table rows (see F3).*

### 2.3 Per-Document Live VLM Results (12 hard `dev` docs, `$0.0356` total)

| Doc ID | Category | Tbl P/G | TEDS_F1 | TEDS-S | CellF1 | SpanF1 | CT_Incl | CT_Tbl | NES | RO | WM* | HF | Fn | EC 5.4.0 | Cost |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|
| `d2_span_02_en_matrix_depth4` | `nested_spans` | 1/1 | **1.000** | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 0 | 0 | - | PASS | $0.0023 |
| `d2_bdr_02_ko_balance_borderless` | `borderless_zebra` | 1/1 | **1.000** | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 0.990 | 1.000 | 0 | 0 | - | PASS | $0.0020 |
| `d2_bdr_04_en_zebra_portfolio` | `borderless_zebra` | 1/1 | **1.000** | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 0 | 0 | - | PASS | $0.0019 |
| `d2_cmp_01_ko_2col_span_fn_hf` | `compound_layout` | 1/1 | **1.000** | 1.000 | 1.000 | 1.000 | 0.994 | 1.000 | 1.000 | 1.000 | 0 | 0 | 1.00 | PASS | $0.0027 |
| `d2_cmp_03_ko_mp_chart_xpage_prose` | `compound_layout` | **3/1** | **0.184** | 0.368 | 0.533 | 1.000 | 0.978 | 1.000 | 1.000 | 1.000 | 0 | 0 | 1.00 | PASS | $0.0061 |
| `d2_mp_02_ko_norepeat_hdr_3p` | `multipage_split` | **3/1** | **0.184** | 0.368 | 0.533 | 1.000 | 0.977 | 1.000 | 1.000 | 1.000 | 0 | 0 | 1.00 | PASS | $0.0056 |
| `d2_mp_03_ko_midrow_break_2p` | `multipage_split` | 1/1 | **0.533** | 0.538 | 0.678 | 1.000 | 0.967 | **0.583** | **0.072** | 1.000 | 0 | 0 | 1.00 | PASS | $0.0037 |
| `d2_frm_01_ko_tax_application` | `business_forms_invoices` | 1/1 | 0.889 | 0.889 | 0.059† | 0.182† | 1.000 | 1.000 | 0.452 | 0.500 | 0 | 0 | - | PASS | $0.0021 |
| `d2_rot_02_ko_10col_rot90` | `rotated_landscape` | 1/1 | **0.462** | 0.462 | 0.571 | 1.000 | **0.328** | **0.250** | 0.719 | 0.833 | 0 | 0 | - | PASS | $0.0024 |
| `d2_rcj_01_ko_rot90_12col_math_fn` | `compound_rotated_cjk` | 1/1 | **0.772** | 0.772 | 0.857 | 1.000 | **0.549** | **0.421** | 0.460 | 1.000 | 0 | **1** | 1.00 | PASS | $0.0028 |
| `d2_scn_01_ko_borderless_wm_scan` | `compound_scanned_wm` | 1/1 | 0.774 | 0.821 | **0.044** | **0.000** | 1.000 | 1.000 | 1.000 | 1.000 | 0* | 0 | - | PASS | $0.0019 |
| `d2_scn_03_ko_taxform_wm_scan` | `compound_scanned_wm` | 1/1 | 0.982 | 1.000 | 0.688 | 1.000 | **0.929** | 0.917 | 0.436 | 0.500 | 0* | 0 | - | PASS | $0.0021 |

*\*Auto substring audit flagged `wm_leak=1` on `d2_scn_01` and `d2_scn_03`, but manual XHTML inspection confirmed `"대외비"` came from the document **title/caption** (`표 1. 스캔 무테두리 대외비 재무 요약`, `세액감면 신청서 (스캔 대외비)`), NOT the diagonal watermark overlay — the live VLM actually dropped the diagonal watermark and recorded `watermark(대외비)` in `dropped_elements`.*
*†On `d2_frm_01_ko_tax_application`, the live VLM preserved 100% of cells, `rowspan=3`, `colspan`, `☑`/`☐`, and numbers (`CT_Incl=1.000`), but placed the form banner row inside `<thead>` rather than outside `<table>`, shifting all expanded grid row indices by `+1` (causing `CellF1=0.059`, `SpanF1=0.182`). This is a GT boundary mismatch, not cell corruption.*

---

## 3. Open-Coding Failure Catalog (with Exact Rust Root-Cause Pointers)

### F1 [P0 — Silent Financial Column Loss, Both Offline & Live]: `/Rotate 90`/`270` drops rightmost ~30% of wide tables and poisons Tier-0 verification
- **Affected docs (7/7 rotated docs offline + 2/2 live)**:
  - Offline: `d2_rot_01_en_12col_rot90` (`CT_Tbl=0.385`), `d2_rot_02_ko_10col_rot90` (`CT_Tbl=0.396`), `d2_rot_04_zh_hans_12col_rot270` (`CT_Tbl=0.417`), `d2_rcj_01_ko_rot90_12col_math_fn` (`CT_Tbl=0.414`), `d2_rcj_02_ja_rot90_12col_merged_wm` (`CT_Tbl=0.414`), `d2_rcj_03_zh_hans_rot90_13col_mp_fn` (`CT_Tbl=0.393`), `d2_rcj_04_en_rot90_2col_12col_chart` (`CT_Tbl=0.382`).
  - **Controlled A/B proof**: True landscape A4 (`/Rotate 0`, `d2_rot_03_ja_14col_landscape`) scored **`CT_Incl=1.000, CT_Tbl=0.997, misses=[]`**, whereas every `/Rotate 90`/`270` page lost all columns past `x = 595.92pt` (`7월`, `8월`, `9월`, `10월`, `합계`/`合计`).
  - **Live VLM poisoning (`d2_rcj_01_ko_rot90_12col_math_fn`, page 2)**: Even though the VLM viewed the upright full 12-column image, it anchored to the truncated native text and silently dropped `9월`, `10월`, `합계` (`₩6,323`, `₩4,491`, `₩7,058`, `₩4,583`, `₩5,637`, `₩6,268`), **and Tier-0 `crit_tok_f1` falsely passed with `f1=0.983 (native=58, draft=58)`** because both anchor and verifier shared the same clipped span list!
  - **Live VLM extreme truncation (`d2_rot_02_ko_10col_rot90`, page 2)**: VLM emitted only 4 of 10 columns (`항목, 1월, 2월, 3월`; `CT_Tbl=0.250`, missing `₩4,392`..`₩4,153`). Tier-0/1 flagged `f1=0.657`, `p_complete=0.425`, `fidelity=1.72/4.00`, yet `attempts` stayed at **`1`** (no retry recovery fired).
- **Root-cause pointer**:
  - `crates/unspine-pdf/src/inspect.rs:699-706` (`parse_bbox_layout_xml`): divides `<word xMin/xMax>` by Poppler's **unswapped** `<page width="595.92" height="842.88">` and passes it into `NormBox::try_new(top, bottom, left, right).ok()`. Every word with `xMin >= 595.92pt` (the entire rightmost 29.3% of A4 landscape!) yields `left >= 1.0`, fails `NormBox::try_new`, and is **silently discarded BEFORE** `pdftotext_rect_to_crop_norm(w.raw_pt)` (`inspect.rs:126-145`, `346`) ever executes!
  - `crates/unspine-app/src/pipeline.rs:3083`: `attempts: 1` is hardcoded; `d2_rot_02` logged failing `crit_tok_f1` / `overall_fidelity` without triggering recovery.

### F2 [P0 — Severe Crop Clipping]: Rotated-page `ImageWithAccessibleFallback` table PNG chops off 55% of table width
- **Affected doc (live)**: `d2_rcj_01_ko_rot90_12col_math_fn`, `OEBPS/images/a_p0002_tbl_01_5ee549fb.png` (`1565 × 243 px`).
- **Evidence**: Visual inspection confirmed the fallback PNG slices straight through column **`5월`** (`₩8…`, `₩5…`, `₩9…`, `₩2…`, `₩9…`, `₩3…`), cutting off 6+ columns (`5월`–`10월`, `합계`) while bleeding bottom edge of the heading `Wide 12-Column Schedule` and top edge of footnote `주1)`. Offline `d2_rot_02` table crop was also clipped (`1147 × 111 px`).
- **Root-cause pointer**:
  - `crates/unspine-ai/src/vlm/schema.rs:996-1000`: routes wide tables (`col_count >= 7 && fallback_asset_id.is_some()`) to `ImageWithAccessibleFallback`, so a bad crop directly hides data from readers even when HTML fallback exists.
  - `crates/unspine-pdf/src/crop.rs:48-115` + upstream `RegionBox` seed on rotated pages (`inspect.rs:168-179` / `planner.rs:846` box snapping constrained by clipped span anchors).

### F3 [P0 — Silent Row Deletion + Tier-0 Token Laundering]: `normalize_hf_key` collapses data rows across continuation pages and erases their numbers from verification
- **Affected docs (offline)**: `d2_mp_02_ko_norepeat_hdr_3p` (dropped rows **08** `₩86,514` and **16** `₩93,232`), `d2_mp_05_zh_hant_norepeat_3p` (dropped `¥65,559` + continuation top row), `d2_mp_04_ja_repeat_4p_notes` (`¥49,458` missing).
- **Verified mechanism on `d2_mp_02_ko_norepeat_hdr_3p`**:
  1. On non-repeating header continuation pages, row 08 (p2, `yMin=49.3pt / 842.9pt = 0.0585`) and row 16 (p3, `yMin=65.1pt / 842.9pt = 0.0772`) both fall inside `HEADER_BAND_MAX_TOP = 0.085` (`71.6pt`).
  2. `normalize_hf_key` (`pipeline.rs:4095-4117`) replaces **all digit runs with `#`**, turning `08 Item-08 보안팀 ₩86,514 Ref-008` and `16 Item-16 보안팀 ₩93,232 Ref-016` into the **exact same key** `"# Item-# 보안팀 ₩#,# Ref-#"`.
  3. `collect_repeated_margin_lines` (`pipeline.rs:3915-3941`) hits `pages.len() == 2` and **deletes both data rows** from `body_lines` as `"repeated_margin_band"`.
  4. **Token laundering**: `check_crit_tok_f1` (`crates/unspine-verify/src/tier0.rs:399-404`) then subtracts `dropped_elements` (`₩86,514`, `₩93,232`) from `native_tokens`, yielding **`crit_tok_f1 = 1.000 (overlap=24/24)` and `proxy_score = 100.0`** on a page missing real financial rows!
- **Root-cause pointers**: `crates/unspine-app/src/pipeline.rs:3521-3542`, `3805` (`HEADER_BAND_MAX_TOP = 0.085`), `3915-3941`, `4095-4117`; `crates/unspine-verify/src/tier0.rs:399-404`.

### F4 [P0 — Zero Cross-Page Table Stitching]: Multi-page split tables emit separate `<table>` blocks (or drop into prose)
- **Affected docs (live & offline)**:
  - `d2_cmp_03_ko_mp_chart_xpage_prose` (live): **perfect cross-page prose stitch** + page-2 chart + `CritTok_Tbl=1.000`, `RO=1.000`, `Fn=1.00`, yet **3 separate `<table>` elements (`3/1`) → `TEDS_F1=0.184`**.
  - `d2_mp_02_ko_norepeat_hdr_3p` (live): `CritTok_Tbl=1.000`, `NES=1.000`, `RO=1.000`, `Fn=1.00`, yet **3 separate `<table>` elements (`3/1`) → `TEDS_F1=0.184`**.
  - `d2_mp_03_ko_midrow_break_2p` (live): **mixed-route cliff** — page 1 used VLM and emitted clean HTML `<table>` (rows 01–07), while page 2 fell back to `NativeFastPath` (`p0002_n001..n004`), dumping the repeated header, mid-row continuation, rows 08–14, and `주1)` into flattened prose (`TEDS_F1=0.533`, **`CT_Tbl=0.583`**, **`NES=0.072`**).
- **Root-cause pointer**:
  - `crates/unspine-app/src/pipeline.rs:4579-4639`: cross-page stitching handles `Block::Paragraph` only and treats `Block::Table` solely as a float to skip over; no header-signature/column-count continuation merge or previous-page table-active routing hint exists.

### F5 [P1 — Offline Table Extraction Absent & Double-Emitted Scrambled Prose]: 0/40 offline docs emit `<table>`
- **Affected docs**: ALL 40/40 offline `dev` docs (`TEDS_F1=0.000`). 22/40 docs emit 38 cropped table PNGs (`<figure><img class="dark-plate"/></figure>`) **AND** simultaneously duplicate the exact same table text underneath as flattened `<h3/p>` prose (e.g. `d2_span_01_ko_fin_depth3`: header row `"2026년 상반기 실적 연간 전망"` promoted to `<h3>`, cell labels scrambled `"사업부문 매출액 1분기 영업이익..."`, closing paragraph glued onto `"합계"` row).
- **Root-cause pointers**:
  - `crates/unspine-app/src/pipeline.rs:2698-2713` & `5047-5077`: `--replay` bypasses table reconstruction and routes all digital pages (`char_count >= 30`) directly to `build_native_fast_draft`, and scanned pages (`d2_scn_01`–`05`) to image-only `FixedLayoutRaster` (`CT_Incl=0.000`, `NES=0.000`).
  - `crates/unspine-app/src/pipeline.rs:3506`: `!visual_boxes.iter().any(|vb| vb.iou(&s.bbox) > 0.65)` uses **IoU** instead of **containment**, so tiny cell-text spans inside a huge table bbox (`IoU < 0.05`) are never excluded when a table image crop is emitted!

### F6 [P1 — Diagonal Watermark Interleaves Into Numbers & Becomes `<h1>`]: Offline text extraction ignores translucent rotated watermarks
- **Affected doc (offline)**: `d2_rcj_02_ja_rot90_12col_merged_wm` — diagonal `社外秘` (`alpha=0.17`, `-28°`) passed through as `SpanTrust::Clean`, **corrupted inline math/percentages** (`許容誤差社±0.05%、閾値外 ≤秘1.2%。`), **interleaved between `¥` cells** (`社¥796¥376`), and was promoted to **`<h1>社 外 秘</h1>`**!
- **Contrast (live)**: Live VLM properly suppressed diagonal `대외비` on `d2_scn_01` and `d2_scn_03`, though `tier0.rs` flagged `unverified_dropped_elements=["watermark(대외비)"]` because rasterized PDFs lack native span bboxes (`tier0.rs:368`).
- **Root-cause pointer**: `crates/unspine-pdf/src/inspect.rs:390-396` — `is_occluded` only drops `fill_alpha < 0.05` and `white_on_white`, with zero translucent+rotated watermark filter (e.g., `fill_alpha < 0.35 && |angle_deg| ∈ [10°, 80°]`).

### F7 [P1 — Intra-Page Title Deletion]: `strip_repeated_book_hf` deletes `<h1>` titles matching table captions on 1-page docs
- **Affected docs (offline)**: `d2_bdr_02_ko_balance_borderless`, `d2_bdr_03_zh_hans_cashflow_rule`, `d2_bdr_05_ko_zebra_payroll` (`count(h1) == 0`; exact titles stripped after Tier-0 passed `100.0`). Longer English titles (`d2_bdr_01`, `d2_bdr_04`, >36 chars) survived.
- **Root-cause pointer**: `crates/unspine-app/src/pipeline.rs:4002-4053` — `strip_repeated_book_hf` counts any `Block::Paragraph | Block::Heading` ≤36 chars without terminal punctuation; when an H1 and table caption share text (`c >= 2`), **both** are removed as `"intra-page repeated running banner"`.

### F8 [P1 — False Traditional→Simplified Drift on Every `zh-Hant` Doc]: All Han-dominant pages forced to `LangTag::ZhHans`
- **Affected docs (offline)**: `d2_mp_05_zh_hant_norepeat_3p` (p1 & p3 `tc_sc_drift`: `purity=0.000`, `wrong=6/6`, samples `['門','發','資','財','動','結']`), `d2_span_05_zh_hant_esg_depth4` (p1: `purity=0.000`, **`wrong=31/31`**, samples `['發','資','證','體','頭','與']`), dropping `proxy_score` to `90.48`.
- **Root-cause pointer**: `crates/unspine-core/src/cjk.rs:786-787` — `else if han * 4 >= total { LangTag::ZhHans }` never distinguishes Traditional vs Simplified Han character sets.

### F9 [P1 — Orphan Table Footnotes (`LINK-004` / `noteref_bijection`)]: 4/4 footnote-bearing live docs fail bijection
- **Affected docs (live)**:
  - `d2_cmp_01_ko_2col_span_fn_hf` (`noteref=0`, `aside=1`, `#fn-p0001_fn_1`)
  - `d2_cmp_03_ko_mp_chart_xpage_prose` (`noteref=0`, `aside=2`, `#fn-p0003_fn_1`, `#fn-p0003_fn_2`)
  - `d2_mp_02_ko_norepeat_hdr_3p` (`noteref=3`, `aside=2`, `#fn-p0003_fn_1`)
  - `d2_rcj_01_ko_rot90_12col_math_fn` (`noteref=0`, `aside=1`, `#fn-p0002_fn_1`)
- **Note**: W3C EPUBCheck 5.4.0 passed all 4 (`0E/0W`), but Rust `unspine validate` emitted `L5 LINK-004` warnings and `unspine eval` marked all 4 as `noteref_bijection` assertion failures.
- **Root-cause pointer**: `crates/unspine-ai/src/vlm/schema.rs` & `crates/unspine-epub/src/render.rs:502-504, 778-795` — table cell markers like `Ref-003 주1)` remain plain text instead of `<a epub:type="noteref">`, while footer notes emit `<aside epub:type="footnote">`.

### F10 [P1 — 2-Column Line Interleaving & Running-Header Leakage in `NativeFastPath`]:
- **Affected docs (offline + live p1 fast-path)**:
  - `d2_cmp_01_ko_2col_span_fn_hf` (offline): `좌측 단 첫 문단이다. 2단 레이아웃 중간에 전폭(column- 본 문서는 3단계 병합 헤더(rowspan·colspan) 구조를 포함한 span:all)...` — left & right columns merged on Y overlap.
  - `d2_rcj_01_ko_rot90_12col_math_fn` (live p1, `NativeFastPath`!), `d2_rot_04_zh_hans_12col_rot270` (offline): leaked `"Rotated Compound · d2_rcj_01_ko_rot90_12col_math_fn REV 2026.12"` and scrambled `<h1>` word order (`Compound(...)Rotated 12-Col Annex`).
- **Root-cause pointer**: `crates/unspine-app/src/pipeline.rs:3819-3886` (`group_spans_into_lines` ignores `sig.likely_two_column` and horizontal gutter gaps) and `3915-3941` (margin header differs across p1/p2 by `REV 2026.12` token, defeating exact-key repeat stripping).

### F11 [P2 — Evaluation & Guard Blind Spots]: `unspine-eval` / `tier0` miss table numbers and negative signs
- **Root-cause pointers**:
  - `crates/unspine-eval/src/metrics.rs:453`: `compute_crit_tok_f1` passes `gt_body_raw` / `pred_body_raw`, **excluding all `<table>` cells**.
  - `crates/unspine-eval/src/metrics.rs:16-26` & `crates/unspine-verify/src/tier0.rs:17`: `CRIT_TOK_RE` ignores leading `-` signs, `△` negative markers, and accounting parentheses `(1,234.50)`, so sign flips (`-0.05%` → `0.05%`) are not distinguished.
  - `crates/unspine-app/src/pipeline.rs:2037-2057` (`is_spotless_digital_prose`): pure borderless financial tables without `Table N`/`표 N` captions or vector grid lines satisfy every fast-path check and risk skipping Decisions/VLM in `Fast`/`Balanced` live mode (note: `d2_bdr_02` still invoked VLM at `$0.0020` in `Balanced` because of its caption/first-page check, so this remains a latent risk on captionless borderless tables).

### F12 [P2 — Scanned Table Header Flattening & Checkbox Glyph Drift]:
- **Affected docs (live)**:
  - `d2_scn_01_ko_borderless_wm_scan`: all 6 numbers preserved (`CT_Tbl=1.000`), but 2-level merged header (`국내 사업`/`해외 사업` `colspan=2`) flattened into 1 row (`SpanF1=0.000`, `CellF1=0.044`, `TEDS_F1=0.774`).
  - `d2_scn_03_ko_taxform_wm_scan`: `TEDS-S=1.000`, `SpanF1=1.000`, `TEDS_F1=0.982`, but corrupted `☐` (`U+2610`) → `□` (`U+25A1`, `CT_Incl=0.929`) and `㈜` → `(주)`.

---

## 4. Recommended Remediation Priority (for Next Wave)

1. **Fix `inspect.rs:699-706` (`parse_bbox_layout_xml`)** to store raw `[xmin, ymin, xmax, ymax]` without pre-rejecting against unswapped `<page width>` on `/Rotate 90`/`270` pages, eliminating both F1 (silent 30% column loss in anchor & verifier) and F2 (clipped fallback table crops).
2. **Tighten `HEADER_BAND_MAX_TOP`, `normalize_hf_key`, and `strip_repeated_book_hf`** (`pipeline.rs:3805, 3915-3941, 4002-4053, 4095-4117`) and prevent `tier0.rs:399-404` from laundering dropped currency/data rows (F3, F7).
3. **Add cross-page table continuation routing & stitching** (`pipeline.rs:4579-4639`) so continuation pages stay on VLM and merge matching tables cleanly without duplicating headers or dropping mid-row breaks into prose (F4).
4. **Filter translucent rotated watermark spans** in `inspect.rs:390-396`, switch `visual_boxes` exclusion to containment in `pipeline.rs:3506`, and split `group_spans_into_lines` by horizontal gutter on 2-column pages (F5, F6, F10).
5. **Add TC/SC character detection** in `cjk.rs:786-787` (F8), **emit `<a epub:type="noteref">` inside table cells** or downgrade orphan table notes cleanly (F9), and **enable table-inclusive + sign-aware `CRIT_TOK_RE`** in `unspine-eval`/`tier0` (F11) plus **recovery retry** when `crit_tok_f1 < 0.90` on VLM output (`d2_rot_02`, F1).
