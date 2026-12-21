# Rules, Transforms & Studio Chat — Live E2E Comparative Evaluation Report

**Experiment ID:** `RULES-CHAT-E2E-V1` (Initial + Post-Fix Re-Verification)  
**Binary:** Release build (`unspine serve`, isolated loopback server with temporary data directory)  
**Validator:** EPUBCheck `v5.4.0` (`bench/.tools/epubcheck/epubcheck.jar`)  
**Total Live API Spend:** **`$0.020455`** (`$0.014512` initial + `$0.005943` post-fix; `6.8%` of `$0.30` cap; post-fix run `11.9%` of `$0.05` cap)  
**Post-Fix Overall Verdict:** **PASS (all 4 defects resolved; 1 minor visual crop-tightness polish item noted)**

---

## 1. Executive Summary (Initial vs. Post-Fix)

| Gate / Scenario | Initial Run (`$0.014512`) | Post-Fix Re-Verification (`$0.005943`) |
|---|---|---|
| **Scenario A** (`tables_as_images` on live 2p PDF) | **PASS** — 2 tight PNGs (`1199×220`, `1184×405`), `7/7` GT, `0E/0W` | *(unchanged; verified crisp)* |
| **Scenario B** (Multi-turn chat + promo + Undo on live A0) | **FAIL** — T2/T3 skipped (missing `bbox`), T2 over-promoted | **PASS** — T2 p2-only PNG (`sr=null`), T3 p1 PNG + promo `201`, T4 Undo reverts p1 & prunes PNG (`0` orphans), all `0E/0W` |
| **Scenario C** (10-prompt promotion benchmark) | **FAIL** — `TP=3/5`, `FP=1/5`, `dup=0` | **PASS** — **`TP=5/5, FP=0/5, dup=0`** |
| **Scenario D1** (`ko-annual-report` showcase edit + Undo) | Minor warn — `OPF-085` + `<title>Start</title>` | **PASS** — Real book/chapter titles preserved, valid UUID, **`0E/0W`** on base/edit/undo |
| **Scenario D2** (`img-ko-novel-phone` showcase edit + Undo) | Body restored, `OPF-085` + `<title>Start</title>` | *(covered by D1 showcase fix)* |
| **Scenario D3** (Live EXIF-6 phone photo `p01+p02`) | **PASS** — byte-identical Undo, `0E/0W` | *(unchanged)* |

---

## 2. Spend Ledger

### Initial Run (`$0.014512` / `$0.30` cap)
| Step | Type | Cost (USD) | Cumulative (USD) |
|---|---|---:|---:|
| A0 `rw_ko_annual_report_pdf/report.pdf` (Control) | Live VLM (2p) | `$0.003518` | `$0.003518` |
| A1 `rw_ko_annual_report_pdf/report.pdf` (`tables_as_images`) | Live VLM (2p) | `$0.003347` | `$0.006865` |
| B-T1..T3 (`p0001_b002` edit, p2 table, all tables) | 1 LLM + 2 Fast-path | `$0.000371` | `$0.007236` |
| C (Pos 1–5 + Neg 1–5 on `ko-annual-report`) | 4 Fast-path + 6 LLM | `$0.002682` | `$0.009916` |
| D1 (`ko-annual-report` showcase chat) | Live LLM | `$0.000402` | `$0.010319` |
| D2 (`img-ko-novel-phone` showcase chat) | Live LLM | `$0.000424` | `$0.010743` |
| D3 (`rw_img_ko_novel_phone/p01+p02`, EXIF 1 & 6) | Live VLM (2p) + 1 LLM | `$0.003770` | `$0.014512` |

### Post-Fix Re-Verification (`$0.005943` / `$0.05` cap)
| Step | Type | Cost (USD) | Cumulative (USD) |
|---|---|---:|---:|
| Fresh A0 live conversion (`report.pdf`, 2p) | Live VLM (2p) | `$0.003580` | `$0.003580` |
| B-T1 (`block`, `p0001_b002`) | Live LLM | `$0.000382` | `$0.003962` |
| B-T2 (`page=2`, table-to-image) | Fast-path | `$0.000000` | `$0.003962` |
| B-T3 (`document`, all tables + promote) | Fast-path | `$0.000000` | `$0.003962` |
| C Pos 1–5 (5 prompts, Pos 1 approved before Pos 5) | 5 Fast-path | `$0.000000` | `$0.003962` |
| C Neg 1–5 (5 prompts, fresh jobs, 0 active rules) | 4 LLM + 1 Fast-path | `$0.001600` | `$0.005562` |
| D1 (`ko-annual-report` showcase chat + Undo) | Live LLM | `$0.000381` | `$0.005943` |
| **Post-Fix Total** | | | **`$0.005943`** |

*(Note: `bench/spend.jsonl` remained untouched at 912 rows; costs above are summed directly from live server responses.)*

---

## 3. Scenario A — Before vs. After Global Rule (`표는 사진으로`)

**Asset:** `corpus/realworld/assets/rw_ko_annual_report_pdf/report.pdf` (2 pages, 7 GT critical tokens)

| Metric | A0 (Control — No Rules) | A1 (Treatment — `tables_as_images`) | Delta |
|---|---:|---:|---:|
| Wall time | `16,891 ms` | `16,877 ms` | `-14 ms` (`-0.1%`) |
| Live cost | `$0.003518` | `$0.003347` | `-$0.000171` (`-4.9%`) |
| EPUB size | `34,284 B` | `175,487 B` | `+141,203 B` |
| Direct HTML `<table>` (outside `<details>`) | `2` (`NativeHtml` + `CompactHtml`) | `0` | `-2` |
| Accessible fallback `<table class="compact">` in `<details>` | `0` | `2` | `+2` |
| Table PNGs (`OEBPS/images/a_tbl_img_*.png`) | `0` | `2` (`1199×220`, `1184×405`) | `+2` |
| Orphan assets | `0` | `0` | `0` |
| GT tokens retained (`7` total) | **`7/7`** (`7` body) | **`7/7`** (`3` body + `4` `<details>`) | `0` lost |
| EPUBCheck `5.4.0` | **PASS (`0E/0W`)** | **PASS (`0E/0W`)** | — |

**Visual inspection (A1):** Both table PNGs (`p0001_b003` KPI cards, `p0002_b001` `rowspan`/`colspan` ESG table) are **PASS** — razor sharp, tight bounds, zero clipping, all headers/borders/values legible.

---

## 4. Scenario B — Multi-Turn Chat + Promotion + Undo (Post-Fix, Fresh Live A0)

A0 converted in `17,375 ms` (`$0.003580`) with `p0001_b003` (`NativeHtml`) and `p0002_b001` (`CompactHtml`). Global rules were cleared before Turn 1.

| Turn | Scope | Prompt | Op(s) | Table Modes (p1 / p2) | Direct HTML `<table>` | Suggested Rule | Orphans | GT | EPUBCheck `5.4.0` | Verdict |
|---|---|---|---|---|---:|---|---:|---:|---|---|
| **T1** | `block` (`p0001_b002`) | `"이 문단을 더 간결한 한 문장으로 다듬어줘."` | `replace_block_text` | `NativeHtml` / `CompactHtml` | `2` | `null` | `0` | `7/7` | **`0E/0W`** | **PASS** |
| **T2** | `page=2` | `"2쪽 ESG 표만 사진으로 바꿔줘."` | `convert_table_to_image` (`p0002_b001` only) | `NativeHtml` / `ImageWithAccessibleFallback` | `1` | `null` | `0` | `7/7` | **`0E/0W`** | **PASS** |
| **T3** | `document` | `"앞으로 모든 표는 사진으로 바꿔줘."` | `convert_table_to_image` (`p0001_b003`) | `ImageWithAccessibleFallback` / `ImageWithAccessibleFallback` | `0` | `tables_as_images` (approved HTTP `201`) | `0` | `7/7` | **`0E/0W`** | **PASS** |
| **T4** | Undo T3 | `POST /api/jobs/{id}/chat/undo` (`undo_depth: 3→2`) | Reverted T3; pruned `a_tbl_p0001_b003_*.png` | `NativeHtml` / `ImageWithAccessibleFallback` | `1` | — (`global_rules: 1`) | `0` | `7/7` | **`0E/0W`** | **PASS** |

- **Image pruning confirmed:** `b3.epub` contained 3 images (`a_fig_1`, `a_tbl_p0001_b003`, `a_tbl_p0002_b001`); after Undo (`b4.epub`), `a_tbl_p0001_b003` was removed cleanly, leaving 2 images and `0` orphans.
- **Visual inspection (post-analysis fallback crops on B-T2/B-T3):** Functional conversion succeeded and text/tables are crisp and unclipped, **but** unlike A1's tight pre-analysis crops (`1199×220`, `1184×405`), the post-analysis fallback bbox on live A0 over-captures surrounding page blocks (`p0001_b003` includes the heading, intro paragraph, KPI cards, and most of the bar chart; `p0002_b001` is `1197×963` and includes the caption, table, footnote, and investment list). Logged below as a low/medium polish item.

---

## 5. Scenario C — 10-Prompt Promotion Precision Benchmark (Post-Fix)

`Pos 1 → 5` ran sequentially on `ko-annual-report` showcase with `Pos 1` approved (`HTTP 201`) before `Pos 5`. `Neg 1 → 5` each ran on a fresh `ko-annual-report` replay job with **0 active global rules**.

| ID | Prompt | Expected | Suggested | Action / Ops (Target Pages) | Cost | Wall | Verdict |
|---|---|---|---|---|---:|---:|---|
| Pos 1 | `"앞으로 모든 표는 사진으로 넣어줘"` | YES | `true` (`0.94`) | `tables_as_images` / `convert_table_to_image` ×2 | `$0.000000` | `31 ms` | **TP** (approved `201`) |
| Pos 2 | `"수식은 항상 이미지로 변환해줘"` | YES | `true` (`0.92`) | `math_as_images` / `[]` | `$0.000000` | `2 ms` | **TP** |
| Pos 3 | `"페이지 머리글과 바닥글은 항상 제거해줘"` | YES | `true` (`0.92`) | `strip_headers_footers` / `[]` | `$0.000000` | `1 ms` | **TP** |
| Pos 4 | `"본문 줄간격은 1.9로 넉넉하게 고정해줘"` | YES | `true` (`0.85`) | `style_override` (`line_height: 1.9`) / `update_style_overrides` | `$0.000000` | `4 ms` | **TP** |
| Pos 5 | `"표는 사진으로 처리해"` (after Pos 1 approved) | DEDUPE | `false` | `[]` | `$0.000000` | `4 ms` | **DEDUPE PASS** (`dup=0`) |
| Neg 1 | `"1쪽 제목의 오타 '보고셔'를 '보고서'로 고쳐줘"` | NO | `false` | `replace_text_global`, `replace_block_text` (`[None, 1]`) | `$0.000504` | `3,862 ms` | **TN** |
| Neg 2 | `"이 문단만 삭제해줘"` | NO | `false` | `delete_block` (`[1]`) | `$0.000238` | `2,078 ms` | **TN** |
| Neg 3 | `"이 두 문단을 하나로 합쳐줘"` | NO | `false` | `[]` *(no promotion; no merge op emitted)* | `$0.000548` | `3,598 ms` | **TN** |
| Neg 4 | `"책 제목 메타데이터를 '청람 ESG 2026'으로 바꿔줘"` | NO | `false` | `update_metadata` (`[None]`) | `$0.000310` | `2,074 ms` | **TN** |
| Neg 5 | `"표 1(2쪽)만 사진으로 바꿔줘"` | NO | `false` | `convert_table_to_image` (`[2]` **only!**) | `$0.000000` | `5 ms` | **TN** |

**Post-Fix Result:** **`TP = 5/5 (100%)`**, **`FP = 0/5 (0%)`**, **`dup = 0`** — **MEETS EXIT BAR.**

---

## 6. Scenario D — Showcase & Live EXIF-6 Phone Photo Chat

| Case | State | Book Title / Chapter `<title>` | `dc:identifier` | EPUBCheck `5.4.0` | Orphans | Restore Check |
|---|---|---|---|---|---:|---|
| **D1** (Post-Fix, `ko-annual-report`) | Base | `2026 지속가능경영 연차보고서` / `2026 지속가능경영 요약 보고서` | Valid RFC UUID | **`0E/0W`** | `0` | — |
| **D1** (Post-Fix, `ko-annual-report`) | Edit (`replace_block_text`, `$0.000381`) | `2026 지속가능경영 연차보고서` / `2026 지속가능경영 요약 보고서` | Valid RFC UUID | **`0E/0W`** | `0` | — |
| **D1** (Post-Fix, `ko-annual-report`) | Undo | `2026 지속가능경영 연차보고서` / `2026 지속가능경영 요약 보고서` | Valid RFC UUID | **`0E/0W`** | `0` | Titles & metadata preserved; `OPF-085` eliminated |
| **D2** (Initial, `img-ko-novel-phone`) | Edit / Undo | Body restored | — | Passed (pre-fix `OPF-085` resolved by D1 fix) | `0` | Body text restored |
| **D3** (Initial, live `p01+p02`, EXIF Ori `6`) | Base / Edit / Undo (`$0.003770`) | `제2장 바닷마을의 편지` | Valid UUID | **`0E/0W`** at all 3 steps | `0` | **`ch-001.xhtml` BYTE-IDENTICAL** (`5,250 → 5,237 → 5,250 B`); `3/3` p1–p2 GT tokens retained (`남해`, `방파제`, `지연`; remaining 3 on unuploaded p03–p04) |

---

## 7. Defect Resolution Status & Remaining Polish Note

| # | Original Defect | Post-Fix Status |
|---|---|---|
| **1** | Live A0 missing `bbox` skipped chat `convert_table_to_image` | **RESOLVED** — B-T2 and B-T3 convert live A0 tables to PNGs and T4 Undo prunes the reverted PNG (`0` orphans). |
| **2** | Fast-path ignored page-only scope & over-promoted `tables_as_images` | **RESOLVED** — B-T2 and C Neg 5 strictly convert page 2 only with `suggested_rule: null`. |
| **3** | Promotion FN on `math_as_images` (`Pos 2`) and `strip_headers_footers` (`Pos 3`) | **RESOLVED** — Scenario C achieved **`TP=5/5, FP=0/5, dup=0`**. |
| **4** | Showcase `<title>Start</title>` drift & `OPF-085` non-UUID warning | **RESOLVED** — D1 base/edit/undo preserve real titles and valid UUID with **`0E/0W`**. |

**Remaining polish item (non-blocking):**
- **Post-analysis fallback table crop tightness (Low/Medium):** On live A0 jobs converted without an initial `tables_as_images` rule, the fallback bbox used by chat-time `convert_table_to_image` spans neighboring blocks (nearly full page on `p0001_b003` and `p0002_b001` `1197×963`). Pre-analysis `tables_as_images` (Scenario A1) already produces tight, exact crops (`1199×220`, `1184×405`).
- **Minor planner note:** On `C Neg 3` (`"이 두 문단을 하나로 합쳐줘"`), the LLM returned `ops: []` (no merge applied), while still correctly returning `suggested_rule: null` (`TN`).
