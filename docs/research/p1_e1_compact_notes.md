# Phase 1 `E1-COMPACT` (`BASE-v2.1`) Implementation Notes

> **Branch:** `m2/e1-compact`  
> **Spend:** `$0.00` (pure Rust implementation + offline unit tests)  
> **Scope:** `crates/unspine-ai/src/vlm/`, `crates/unspine-core/src/`, `crates/unspine-verify/src/tier0.rs` (zero edits to `corpus/v2/test/`, `crates/unspine-eval/`, or `crates/unspine-app/src/server/handlers.rs`)

---

## 1. Summary of Changes

### 1.1 Compact Table Wire Schema (`crates/unspine-ai/src/vlm/schema.rs`)
- Implemented custom `Deserialize` for `VlmTableCell` and `VlmTableRow` plus `deserialize_table_rows` on `VlmBlock::Table.{headers, rows}` while keeping `Block::Table` lowering and `serde_json` round-trip serialization 100% unchanged:
  - **Compact rows**: plain cells deserialize from bare strings (`"1,080"`), bare numbers/booleans/nulls, bare inline objects (`{"math":"O(n)"}`), or inline-run arrays.
  - **Sparse span/header cells**: compact objects `{"t":"Total"|[...runs], "c":2, "r":2, "h":true}` omit default `colspan=1, rowspan=1, is_header=false`.
  - **Flat & multi-row headers**: supports single-row shorthand `"headers":["A","B"]`, multi-row compact `"headers":[[{"t":"FY2026","c":2},"Total"],["Q1","Q2","Sum"]]`, and 100% backwards-compatible legacy verbose `"headers":[{"cells":[{"content":[...],"colspan":1,"rowspan":1,"is_header":true}]}]` / `{"text":...}`.
- Updated `system_prompt_v1()` schema spec and Example 2 to instruct VLMs to emit the compact table format (`~60–65%` fewer output tokens on dense tables such as `odb_zh_hant_0da5ee88_p1`), while keeping the system prompt comfortably past the 1,024-token prefix-cache floor (`~6,830` chars).

### 1.2 Deterministic JSON Syntax & Bracket-Balance Repair (`crates/unspine-ai/src/vlm/schema.rs`)
- Strict `serde_json::from_str` still runs first so valid JSON passes completely untouched.
- On strict parse failure, `parse_transcription_json` now evaluates both the full `{...}` span (`extract_first_to_last_brace`, preventing premature depth-0 truncation when an interior spurious `}` appears) and `extract_outermost_json_object`, applying string-aware deterministic repair passes that never mutate content inside JSON string literals and never fabricate closing brackets at EOF (so genuinely truncated pages still fail):
  1. Unescaped LaTeX backslash repair + trailing comma removal (`,}` / `,]`).
  2. Container-stack-aware missing-comma insertion (`{"ruby":[...]} "next"`, `}{`, adjacent values/object members; never inserts commas where `:` is expected after an object key).
  3. Stack-aware spurious closer removal (`repair_bracket_balance`):
     - Drops unmatched extra `}` / `]` (e.g., extra `}` inside inline/block/table arrays), premature root `}` when more JSON tokens follow, and premature object `}` inside an array when immediately followed by `"key":`.
     - Fallback strategy also recovers mistyped `}` used in place of `]` to close an inner array inside an object (`[{"ruby":[{"base":"漢","rt":"かん"}}}, {"text":"字"}]` -> `]}`, and transposed `}}]` -> `]}`), directly addressing the `T1-16K-RETEST` 5/5 extra-closing-brace failure mode.
- Added `VlmInline::TextObj { text }` so inline `{"text":"..."}` objects lower cleanly alongside bare strings.

### 1.3 Adaptive `max_tokens`, Non-Retryable `ModelOutputDefect`, and Parallel Rung 2 (`recovery.rs`, `client.rs`, `error.rs`)
- **Adaptive Rung 0 floor (`adaptive_attempt0_max_tokens`)**: raises Attempt 0 `max_tokens` floor from `6,144` to **`8,192`** by default, and **`16,384`** when `plan` has table regions (`plan.has_tables` or `RegionKind::Table`), multi-column layout (`TwoColumn`/`MultiColumn`/`Mixed`/`likely_two_column`), vertical CJK (`VerticalRl`), dense CJK (`>= 900` chars), or dense general text (`>= 2,400` chars). Rung 1 never lowers `max_tokens` below Attempt 0.
- **Non-retryable `ModelOutputDefect` (`crates/unspine-core/src/error.rs`, `client.rs`, `schema.rs`)**:
  - Added `AppError::model_output_defect(reason)` and `AppError::is_model_output_defect(&self)` backed by `AppError::Other("model_output_defect: ...")` so `crates/unspine-app/src/server/handlers.rs` requires zero edits while `unspine_ai::ratelimit::is_retryable` / `with_retry` never retry bad model output.
  - Updated `parse_chat_completion_response` so repetition loops and malformed/truncated HTTP 200 JSON return `AppError::model_output_defect` instead of `AppError::Transient` (empty choices, empty content, and `finish_reason="length"` continue returning non-retryable `AppError::TokenBudgetExhausted`). Eliminates `3×3=9` retry amplification in `with_retry` while letting `recovery.rs` descend cleanly to Rung 1–4.
- **Parallel Rung 2 tiles (`recovery.rs`)**: replaced sequential `req_a.await; req_b.await` with `tokio::try_join!` while preserving per-tile error tags and cost accounting for any tile that finished before a sibling failed.

### 1.4 Targeted `tier0.rs` & `cjk.rs` Bugfixes (`R0-ARCH-C` K4/K6)
- **`crates/unspine-verify/src/tier0.rs`**: replaced blind `s.nfc()` in `has_composable_nfd` with `unspine_core::cjk::nfc_preserving_protected(s) != s`, stopping false `composable_nfd` failures on preserved JIS compatibility ideographs (`U+FA0E..=U+FA2D` including `鶴` `U+FA2D`, `U+FA6B..=U+FA6D`) while still rejecting genuine NFD Hangul/kana and unprotected compatibility ideographs.
- **`crates/unspine-core/src/cjk.rs`**: improved bilingual Korean/English density weighting in `detect_dominant_lang` to `ko >= 12 && ko * 5 >= latin && ko * 100 >= cjk_total * 15` (with `ko >= arabic && ko >= ja_kana`).
  - *Math note*: prior code already checked `ko * 4 >= total` (equivalent to `ko * 3 >= latin` for pure KO+EN) and `ko >= 15 && ko * 4 >= latin`, which still mislabeled `~4.4×` bilingual KO-EN pages such as `phwr_ko_digital_691` as `En`. Raising the Hangul density weight to `5×` (`ko * 5 >= latin`, `ko >= 12`, aligned with the `15%` `cjk_total` guard) strictly subsumes `3×`/`4×`, fixes `4.4×–5.0×` bilingual KO-EN pages, and keeps English papers with `< 12` Hangul chars or brief Korean quotes as `En` and Chinese papers quoting short Korean text as `ZhHans`.

---

## 2. Verification

- Added unit tests across `unspine-ai`, `unspine-core`, and `unspine-verify` covering:
  - Compact table deserialization (strings, bare inline objects, numbers/nulls, sparse `{t,c,r,h}`, flat/multi-row headers, legacy verbose `{cells:[{content/text,...}]}`, identical `Block::Table` IR, `serde_json` round-trip, and both `system_prompt_v1()` gold examples).
  - Deterministic JSON repair for missing commas (`{"ruby":[...]} "next"`, `}{`), trailing commas, spurious extra `}` / `]` (`}}}` -> `]}`, `]}}`, premature `}` before `"key":`, transposed `}}]`), untouched string literals, and hard failure on genuinely truncated JSON.
  - Adaptive `8,192` vs `16,384` `max_tokens` in both `adaptive_attempt0_max_tokens` and `transcribe_with_recovery`.
  - Non-retryable `ModelOutputDefect` on repetition loops and truncated JSON with `0` `with_retry` amplification (1 call on Attempt 0, 2 total calls to recover on Rung 1).
  - True concurrent Rung 2 2-tile execution via `tokio::try_join!` proven with a 2-party `tokio::sync::Barrier`.
  - JIS-safe `tier0::has_composable_nfd` (`鶴` `U+FA2D` passes; real NFD fails) and bilingual KO-EN `detect_dominant_lang`.
- Ran `cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings`: **all 189 workspace tests pass, 0 warnings**.
