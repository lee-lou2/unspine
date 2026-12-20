# Worker 28 — 322p Chunked BookEditor & Tier-A Verification (`0f73f03` RC)

- **Status:** **COMPLETE** (Chunked BookEditor **PASS**, `pending_vlm_asset` **FIXED LIVE**, EPUBCheck `5.4.0` **`0/0/0/0`**, Peak RSS `self` **`202.88 MiB`** `< 250 MiB`; **1 real pre-existing Tier-A gap found: `L7 CJK-003` Kangxi radical leak `U+2F8F`/`U+2F45`**)
- **Target PDF:** `corpus/campaign/data/layer_a/files/gov_ja_digital_0002_20260715_resources_standard_guid.pdf` (`322p`, JA born-digital, no `book_truth.json`)
- **Frozen RC Binary:** `target/release/unspine` (code at `0f73f03`; `HEAD` is `68e4e71`, docs-only commits on top of `0f73f03`)
- **Invocation (zero extra pipeline flags):**
  `target/release/unspine convert <pdf> -o .../gov_ja_digital_0002.epub --cache-dir .../cache --report .../gov_ja_digital_0002.report.json --hitl review-later`
  with env overrides `UNSPINE_VISION_CONCURRENCY=2`, `UNSPINE_HITL_MODE=review_later`, `UNSPINE_MAX_COST_USD=0.80`, `UNSPINE_MAX_COST_USD_CAP=0.80` (note: `--max-cost-usd` is not a CLI flag on `0f73f03`).
- **Caches:**
  - Original baseline cache `bench/research/raw/gate1_longdoc_live/cache`: **`672` JSON files (untouched)**
  - Working cache `bench/research/raw/p2_322p_chunked_verify/cache`: copied `672` + `72` warmed in aborted Run 1 + newly written Run 2 pages & `3` BookEditor window entries
- **Spend (`bench/spend.jsonl`, `P2-322P-CHUNKED-EDITOR-VERIFY`, approved cap `$0.85` total):**
  - Run 1 (aborted cache-miss run, stopped at `72/322` completed / `76` calls): **`$0.141654`**
  - Run 2 (resumed, `exit=0`, `274` live calls + `58` cache hits, net incremental only): **`$0.544061`**
  - **Worker 28 Total:** **`$0.685715`** (`$0.1643` under `$0.85` approved cap)
  - Remaining daily UTC cap: **`$0.9167`** (`$11.0833 / $12.00` used)
  - Remaining cumulative cap: **`$13.9167`** (`$11.0833 / $25.00` used)

---

## 1. Before (`017d24d`) vs After (`0f73f03` RC) Comparison Table

| Metric | `017d24d` Baseline (`gate1_longdoc_live`) | `0f73f03` RC (`p2_322p_chunked_verify` Run 2) | Delta / Verdict |
|---|---|---|---|
| Exit / Timeout | `exit=0`, `timed_out=false` | `exit=0`, `timed_out=false` | PASS |
| CLI Flags | `--vlm-first --book-editor same --digital-fusion --cascade aged-scan-300` | Default pipeline flags only (`-o`, `--cache-dir`, `--report`, `--hitl review-later`) | RC defaults verified |
| Contiguous Pages | `322/322` (`0` missing, `0` extra, `0` dup) | **`322/322`** (`0` missing, `0` extra, `0` dup) | **PASS** |
| Degraded Pages | `0` | **`0`** | **PASS** |
| Review Requests / Open Reviews | `0` (`auto_resolved=0`) | **`0`** (`0` files, `0` cards, `0` open) | **PASS** |
| Pages by Route | `vlm_anchored=301`, `vlm_image_only=21` | `vlm_anchored=305`, `vlm_image_only=17` | Equivalent |
| BookEditor Mode | Single-shot (over `28K` cap) | **Chunked overlapping windows (`120p` / `8p` overlap)** | **FIXED** |
| BookEditor Full Skeleton Est. | `54,612` tok | `51,332` tok | Triggered `> 26K` threshold |
| BookEditor Windows / Max Window Tok | `1` / `54,612` (`input=64,472`) | **`3` / `25,882`** (`< 26,000` cap) | **PASS** |
| BookEditor Ops (raw / merged / applied / rejected) | `0 / 0 / 0 / 0` | `292 / 283 /` **`282`** `/ 1` | **PASS** |
| BookEditor `invariance_score` | `1.0` | **`1.0`** (`>= 0.995`) | **PASS** |
| BookEditor `rolled_back` | **`true`** (`token budget exhausted: rsn=4771, out=8281`) | **`false`** | **FIXED** |
| BookEditor Cost / Tokens (in / out / rsn) | `$0.014639` (`64,472 / 8,281 / 4,771`) | `$0.021705` (`78,959 / 16,435 / 9,542`, `0` cached) | Clean 3-window pass |
| `pending_vlm_asset:fig_1` Dangling Ref | **`1` dangling ref (`slot_ledger_ok=false` caveat)** | **`0`** (purged at `p5`, `0` occurrences in EPUB, `0` broken internal refs) | **FIXED LIVE** |
| `epub_tier_a_passed` (`unspine validate` L1–L7) | **`false`** (`1` `CJK-003` Error + `10` `CJK-004` Warnings) | **`false`** (`2` `CJK-003` Errors + `10` `CJK-004` Warnings) | **FAIL (pre-existing Kangxi leak; see §3)** |
| W3C EPUBCheck `5.4.0` | `0F / 0E / 0W / 0U` (`passed`) | **`0F / 0E / 0W / 0U` (`passed`)** | **PASS** |
| `slot_ledger_ok` | `false` (`246` HF/page-num, `0` non-HF/visual) | `false` (`246` HF/page-num, `0` non-HF/visual) | Same HF-only accounting false-positive |
| Orphan Placeholders / Assets | `0 / 0` | **`0 / 0`** | PASS |
| Orphan Footnote Definitions | `11` | `10` (`p0026_fn_marginal`, `p0033_fn_1`, ...) | `−1` |
| Fusion (pages / char edits / rejected untrusted) | `189 / 83 / 124` | `192 / 69 / 124` | Consistent |
| Cascade (`dpi300 / spark / wonder / accepted`) | `1 / 0 / 0 / 1` | `2 / 0 / 0 / 2` | `0` Tier-2 escalations |
| Escalations (`budget_or_flip / tile / total`) | `8 / 1 / 9` | `3 / 1 / 4` | Fewer retries |
| Diagnostic Badges (`aged / tc_sc / rep / low_cov`) | `1 / 2 / 0 / 8` | `1 / 2 / 0 / 6` | `−2` low-coverage |
| Chapters / Media / EPUB Size | `10 / 19 / 2.62 MiB` | `10 / 19 / 2.64 MiB` (`2,771,875` B) | Equivalent |
| Body Chars (no ws) | `265,176` | `264,417` | `-0.29%` |
| TOC Entries (`total`: `H1 / H2 / H3`, empty) | `477` (`10 / 78 / 389`, `0` empty) | `486` (`10 / 70 / 406`, `0` empty) | Clean 3-level TOC |
| Body Headings (`H1 / H2 / H3 / H4-6`) | `35 / 78 / 392 / 82` | `25 / 70 / 406 /` **`0`** | BookEditor eliminated all 82 `H4-6` & 10 extra `H1` |
| Skipped Heading Transitions | `4` (`H1→H3` in `ch-003`, `ch-004`, `ch-007`) | `3` (`H1→H3` in `ch-008`, `ch-009`, `ch-010`) | `−1` |
| Peak RSS (`self` / `tree`) | `310.44 MiB` / `844.45 MiB` (`5,208` samples) | **`202.88 MiB` / `804.06 MiB`** (`4,603` samples) | **`−107.56 MiB` (`−34.6%`), now `< 250 MiB` ARM64 target!** |
| Wall Time (`inspect / render / vlm / pack`) | `1,454.4s` (`1.16 / 77.7 / 2,759 / 2.05s`) | `1,380.0s` (`1.14 / 77.4 / 2,511 / 2.15s`) | `−74.4s` (`58` cached pages) |
| Run Cost (USD) | `$0.639780` (`334` calls, `0` hits) | `$0.544061` net incremental (`274` calls, `58` hits) | `$0.685715` incl. aborted Run 1 |
| Tokens (in / out / rsn / cached) | `2,178,427 / 521,694 / 272,582 / 997,348` | `2,171,304 / 456,576 / 234,765 / 1,246,517` | `muse-ember-1.1` only |

---

## 2. Per-Window Chunked BookEditor Breakdown (`0f73f03`)

Log line from `live.log`:
`INFO unspine_ai::book_editor: book_editor skeleton exceeded 26K cap; running overlapping chunked windows total_pages=322 full_skeleton_tokens_est=51332 window_count=3 max_window_tokens=25882`

| Cache Key Prefix | Input Tok | Output Tok | Reasoning Tok | Cost (USD) | Raw Ops | Op Breakdown |
|---|---:|---:|---:|---:|---:|---|
| `25af304b47a0` | `26,048` | `4,634` | `2,736` | `$0.006688` | `78` | `set_heading: 47`, `set_seam: 18`, `demote_heading_to_paragraph: 7`, `merge_tables: 5`, `remove_running_hf: 1` |
| `512fc89f80bb` | `27,126` | `6,137` | `3,906` | `$0.007751` | `91` | `set_heading: 51`, `set_seam: 23`, `merge_tables: 8`, `demote_heading_to_paragraph: 7`, `remove_running_hf: 2` |
| `ca9a49d89f29` | `25,785` | `5,664` | `2,900` | `$0.007266` | `123` | `demote_heading_to_paragraph: 67`, `merge_tables: 20`, `set_heading: 20`, `set_seam: 15`, `remove_running_hf: 1` |
| **Total (3 windows)** | **`78,959`** | **`16,435`** | **`9,542`** | **`$0.021705`** | **`292`** | Merged to **`283`** (`282` applied, `1` rejected), **`invariance=1.0`**, **`rolled_back=false`** |

*(Note: `rejected_reasons` for the single rejected op out of `283` is not serialized into `report.json` or logged at `INFO` level.)*

---

## 3. Exact Findings on `epub_tier_a_passed: false` & `slot_ledger_ok: false`

1. **`pending_vlm_asset:fig_1` is FIXED LIVE:**
   - `live.log`: `WARN unspine::pipeline: dropped unresolved pending_vlm_asset figure(s) lacking valid crop bbox page_num=5 dropped=1`.
   - `0` occurrences of `pending_vlm_asset` in the emitted EPUB ZIP and `0` broken internal `href`/`src` references across all XHTML/OPF/NCX files.
2. **Actual Tier-A failure (`L7 CJK-003`) — pre-existing Kangxi radical leak in BOTH `017d24d` and `0f73f03`:**
   Running `target/release/unspine validate` directly on both EPUBs exposes the exact `IssueSeverity::Error` items:
   - **`017d24d` baseline (`1` Error, `10` Warnings):**
     - `L7 CJK-003 @ OEBPS/text/ch-002.xhtml`: **`U+2F45` (`⽅`, KANGXI RADICAL SQUARE)** — `て、他のＰＪＭＯの関わり⽅について定義するとともに`
     - `10 × L7 CJK-004` Warning (`ch-001`..`ch-010`): raw TOC dot-leader sequence detected in chapter text
   - **`0f73f03` RC (`2` Errors, `10` Warnings):**
     - `L7 CJK-003 @ OEBPS/text/ch-004.xhtml`: **`U+2F8F` (`⾏`, KANGXI RADICAL WALK ENCLOSURE)** — `や他部門とも相互に協力を⾏いながら利用者のニーズを`
     - `L7 CJK-003 @ OEBPS/text/ch-007.xhtml`: **`U+2F8F` (`⾏`, KANGXI RADICAL WALK ENCLOSURE)** — `計画書に基づいて、実際に⾏うテストの内容を詳細化し`
     - `10 × L7 CJK-004` Warning (`ch-001`..`ch-010`): raw TOC dot-leader sequence detected in chapter text
   - Recommended surgical follow-up (not applied under freeze): normalize `U+2F00..U+2FDF` Kangxi radicals to standard CJK unified ideographs before XHTML emission / after digital fusion so JA/ZH born-digital PDFs reliably pass Tier-A `L7 CJK-003`.
3. **`slot_ledger_ok: false` is 100% running-HF/page-number accounting (`0` visual drops):**
   - Both `017d24d` and `0f73f03` report `246` `slot_accounting_bijection` page-check failures (`crit_tok_f1`: `260` vs `269`, `footnote_bijection`: `9` vs `8`, `unicode_nfc_and_mojibake`: `1` vs `2`, `script_preservation`: `2` vs `1`).
   - Across all `246` failing pages on both builds, **`0` failures mention a figure/table/chart/pending slot or anything outside `running_header` / `page_number` / `running_footer`**.
4. **Runtime `WARN` resilience on `0f73f03`:**
   - Only `5` VLM recovery warnings across `322` pages (`p130` `invalid_json` attempt0+rung1, `p170` `invalid_json`, `p173` `invalid_json`, `p222` `token_budget_exhausted` `rsn=731, out=16405`), vs `10` in `017d24d`. Every page recovered cleanly (`0` dropped, `0` degraded).

---

## 4. Cache-Key Compatibility Note (`017d24d` → `0f73f03`)

Run 1 hit `0/76` cache entries from `017d24d`'s `gate1_longdoc_live/cache` and was stopped early at `$0.141654` (`72` pages saved). Root cause verified via `git diff 017d24d..0f73f03`:
- `017d24d` pre-resized `>1600px` PNGs with **`FilterType::Triangle`** (`crates/unspine-app/src/pipeline.rs:4184-4192`, `4216-4222`).
- `54f01c9` (merged into `0f73f03`) replaced that with `encode_vlm_jpeg_from_path` → `encode_clean_page_jpeg` (`crates/unspine-ai/src/vlm/image_encode.rs`), which uses **`FilterType::Lanczos3`**.
- `gov_ja_digital_0002` A4 pages render at `1240×1754` (`>1600px`), changing `img_sha` in `RetryingCachedVlmProvider::cache_key` on every page. (`p0001_preview.png` SHA-256, `cache_key` code, `context.rs`, and `page_routed` were all unchanged.)
- Run 2 reused `58` of the `72` pages warmed in Run 1, bringing total Worker 28 spend to `$0.685715` (`<= $0.85` approved cap).

---

## 5. Freeze Compliance

- Zero edits under `crates/`, frozen Phase 3 scripts (`run_sealed_v2_2.py`, `api_client.py`, `eval_sealed_v2.py`), or `.env`.
- Zero commits or pushes.
- `bench/research/raw/gate1_longdoc_live/cache` untouched (`672` JSON files).
