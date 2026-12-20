# Phase 1 E6-PERF-OBS: ARM64 Efficiency, Pipeline Bug Fixes & T11 Zero-PII Telemetry

> **Branch:** `m2/e6-perf-obs`  
> **Spend:** `$0.00` (pure Rust + offline `corpus/v2/dev` benchmarks + unit/privacy canary tests)  
> **Scope:** `crates/unspine-app/src/pipeline.rs`, `crates/unspine-app/src/server/{guard.rs,mod.rs,telemetry.rs}`

## 1. Summary of Implemented Changes

### 1.1 Confirmed `pipeline.rs` Bug Fixes
1. **Real Cross-Page Seam Geometry & VLM Preservation (`pipeline.rs`):**
   - Replaced hardcoded `fill_ratio: 0.90, has_indent: false` with `compute_page_seam_geometry(&PageSignals)` computing actual column-aware first/last body-line `fill_ratio` and `has_indent` (handling both 1-column and 2-column layouts).
   - Uses `fill_ratio: 0.0` (unknown) when span geometry is absent (scans) instead of fabricating `0.90`, and skips floating `Figure`/`Table`/`PageBreak`/`FootnoteDef` blocks when locating seam endpoints.
   - `resolve_cross_page_continuation` preserves VLM visual `continues_prev_page` / `continues_next_page` signals when span geometry is missing or `score_cross_page` is `Uncertain`, while still enforcing hard splits on terminal punctuation and headings/lists.
2. **Journal Header Leak Fix in `normalize_hf_key` (K3, `pipeline.rs`):**
   - Stopped blanket-exempting every line with `numeric_tokens >= 3` (which caused 50–100% PHWR / J-STAGE journal H/F leaks on lines like `Public Health Weekly Report 2026 Vol. 19 No. 45`, `Vol 18, No 1, 2025`, and `주간 건강과 질병 제19권 제45호 (2026)`).
   - Scoped protection specifically to financial/currency/percentage rows (`₩`, `$`, `€`, `¥`, `£`, `%`), wide tabular rows (`\t`, `|`, multi-space columns), purely numeric rows (`word_tokens == 0`), and body-band non-journal numeric rows (`normalize_hf_key_with_context`).
   - Added 2-column margin-line key collection (`collect_margin_keys_for_page`) so split 2-column footers (`www.phwr.org` + `Vol 18, No 1, 2025`) strip cleanly on `v2d_real_ko_phwr_workforce.pdf` (**0/16** occurrences remaining in EPUB).
3. **Silent `FixedLayoutRaster` Routing Guard (`M0-AUDIT` C25/C26, `pipeline.rs`):**
   - Added `guard_silent_fixed_layout_raster` immediately after `plan_page`: legible scans with VLM available promote `FixedLayoutRaster -> VlmImageOnly`, and born-digital text/table pages promote `FixedLayoutRaster -> VlmAnchored` (`AnchorTrust::High`/`Partial`).
   - `FixedLayoutRaster` now occurs only when explicitly degraded after recovery (Rung 4) or when no VLM and no usable digital text exist (`DegradedReason::ProviderUnavailable`).
4. **`nav.xhtml` / TOC Recall & Hygiene (`M0-AUDIT` C01/C02/C11/C30, `pipeline.rs`):**
   - Extended PDF outline ingestion from `level <= 2` to `level <= 3`.
   - Updated `normalize_chapter_headings` to:
     - Strip TOC dot leaders (`……`, `····`, `....`) and downgrade printed-TOC dot-leader folio entries (`終章………383`), raw filename slugs (`c_zht_bureaucracy_scan`), and lowercase prose fragments (`lenge is deciding...`) to `Block::Paragraph` (lossless text, clean `nav.xhtml`).
     - Deduplicate numbered-vs-unnumbered headings (`Cost Estimates` vs `B Cost Estimates`).
     - Demote secondary `<h1>` headings inside a chapter (differing from `chapter_title`, e.g. `1 INTRODUCTION` below paper title) to `<h2>` so `pack.rs` includes them in `nav.xhtml`.
     - Promote clean `<h3>` section headings (capped at 48) when `H1+H2 >= 8` so subsection recall is preserved in `nav.xhtml`.

### 1.2 Phase 1 ARM64 Efficiency (T10)
- **Zero In-RAM Binary Pinning (`WaitingReview` RAM Leak Fix):** Removed `epub_bytes` and `asset_bytes` fields from `JobMutable` completely. Assets are written atomically to disk in `register_asset`; `run_job` and `rebuild_epub_after_edit` load only pruned `ir.assets` from disk, pack EPUB, persist atomically, and drop buffers immediately regardless of `Completed` vs `WaitingReview`.
- **No Eager Full-Page HD PNG Pin:** Removed eager `raster_pXXXX` PNG encoding before VLM transcription. Passed `full_page_raster_asset_id: None` into `transcribe_with_recovery`; full-page raster PNGs are lazily registered directly from existing page PNGs on disk (`register_lazy_full_page_raster` + `patch_raster_fallback_asset_id`) only if Rung 4 / raster fallback actually fires.
- **Drop `DynamicImage` Before `.await`:** Replaced `LogicalPageUnit.image: DynamicImage` with disk-backed `image_path: PathBuf`. Preview/planning decode, spread splitting, and figure cropping drop `DynamicImage` buffers synchronously before returning across `.await`. VLM calls load a compact `<= 1600px` image and drop it immediately after `transcribe_with_recovery` returns (before Tier-1 verification and event emissions).
- **Single-Render + Zero Per-Page `pdfinfo` + Bounded `Semaphore`:**
  - Added `render_page_png_to_path_with_transform` using cached `PageTransform` (`width_pt`, `height_pt`, `rotation_deg`) to render directly to `pXXXX_preview.png` via `pdftoppm` with zero per-page `pdfinfo` forks and zero Rust PNG re-encoding (dimensions read from the 24-byte PNG IHDR header).
  - Derived `planning_jpeg` in memory via `FilterType::Triangle` (`derive_planning_jpeg_from_image`) instead of a 2nd `pdftoppm` + `pdfinfo` pair.
  - Lazily renders `VlmHd` (capped at `2048px`) only when a page has visual crops or a detected 2-up spread.
  - Added server-wide `render_sem: Arc<Semaphore>` (`UNSPINE_RENDER_CONCURRENCY`, default `2`, clamped `1..=16`) guarding Poppler subprocesses and heavy crop/encode blocks.

### 1.3 T11 Privacy-Safe Operational Telemetry & PII Hardening
- **Closed-Schema Telemetry (`crates/unspine-app/src/server/telemetry.rs`):** Emits exactly one single-line JSON event (`schema: "unspine.job_telemetry.v1"`) on `target: "unspine_telemetry"` for every terminal job state (`completed`, `failed`, `cancelled`, `waiting_review`) guarded by `AtomicBool` (`telemetry_emitted`).
  - Contains strictly: `schema`, `job_id` (sanitized random ULID), `status`, `total_pages`, `pages_by_route`, `models_used` (prefix-stripped bare model names), `escalations`, `cost_usd`, `stage_latencies_ms` (`inspect_ms`, `render_ms`, `vlm_ms`, `pack_ms`, `total_ms`), `error_code` (closed `TelemetryErrorCode` slug), `review_requests`, `auto_resolved_reviews`.
- **Removed Raw Error / Filename Log Leaks (`pipeline.rs`):** Replaced every `error = %err` in `tracing::error!` / `tracing::warn!` (including `pipeline.rs:483`) with `error_code = classify_app_error(&err).as_str()`.
- **Privacy-Safe HTTP Trace Middleware (`server/mod.rs`):** Replaced `TraceLayer::new_for_http()` with `trace_http_privacy_safe` logging only `method`, `matched_path` (route template), `status`, and `latency_ms` — never query strings, cookies, or IP headers.
- **Salted IP Hashing in `AdmissionGuard` (`server/guard.rs`):** Replaced plaintext client IPs in memory maps and `daily_budget.json` with per-UTC-day ephemeral salted SHA-256 bucket keys (`h_<16-hex>`), rotated on UTC day rollover.

---

## 2. Offline Before-vs-After Benchmark (`corpus/v2/dev`, `$0.00` spend)

Measured on macOS arm64 (`target/debug/unspine`, `UNSPINE_VISION_CONCURRENCY=4`, `UNSPINE_RENDER_CONCURRENCY=2`) with `/usr/bin/time -l` and `PATH` wrappers counting exact `pdftoppm` and `pdfinfo` subprocess forks across two real `corpus/v2/dev` books (`v2d_real_ko_phwr_workforce.pdf` 16p digital 2-col journal; `v2d_real_ko_phwr_walk_scan.pdf` 14p scan) in both `--replay` and localhost mock-VLM (`--preset balanced --decisions none`) modes:

| Benchmark Case (`corpus/v2/dev`) | Wall Time (Before → After) | Peak RSS (Before → After) | Peak Footprint (Before → After) | `pdftoppm` | `pdfinfo` | Total Poppler Forks | Assets on Disk |
|---|---:|---:|---:|---:|---:|---:|---:|
| `phwr_workforce_16p_replay` | `13.76s → 5.31s` (**-61%**) | `124.4 MB → 97.9 MB` (**-21%**) | `101.5 MB → 74.7 MB` (**-26%**) | `16 → 16` | `17 → 1` | `33 → 17` (**-48%**) | `11.43 MB → 1.38 MB` (**-88%**) |
| `phwr_walk_scan_14p_replay` | `73.50s → 29.78s` (**-59%**) | `300.2 MB → 244.1 MB` (**-19%**) | `258.2 MB → 215.9 MB` (**-16%**) | `14 → 14` | `15 → 1` | `29 → 15` (**-48%**) | `35.67 MB → 27.07 MB` (**-24%**) |
| `phwr_workforce_16p_mockvlm` | `87.77s → 13.40s` (**-85%**) | `259.5 MB → 265.5 MB` (+2%) | `228.4 MB → 237.7 MB` (+4%) | `32 → 22` | `33 → 1` | `65 → 23` (**-65%**) | `18.21 MB → 1.81 MB` (**-90%**) |
| `phwr_walk_scan_14p_mockvlm` | `132.27s → 51.02s` (**-61%**) | `514.8 MB → 246.9 MB` (**-52%**) | `471.2 MB → 221.7 MB` (**-53%**) | `28 → 28` | `29 → 1` | `57 → 29` (**-49%**) | `57.22 MB → 30.21 MB` (**-47%**) |

Notes:
- Single remaining `pdfinfo` fork per job comes from `unspine-pdf::inspect::inspect_pdf` (outside E6 file scope); per-page `pdfinfo` forks dropped to **0**.
- On `phwr_workforce_16p_mockvlm`, only the 6 figure-bearing pages triggered lazy HD rendering (`16 + 6 = 22` `pdftoppm` vs `32` before); with live Decisions enabled, in-memory `Triangle` planning JPEG derivation eliminates an additional 16 `pdftoppm` + 16 `pdfinfo` forks.
- On `phwr_workforce_16p_replay`, PHWR running footers `Vol 18, No 1, 2025` and `www.phwr.org` dropped to **0** occurrences in the output EPUB.

---

## 3. Verification Checklist

- `cargo test --workspace`: **189 passed, 0 failed** (`unspine-ai`: 44, `unspine-app`: 46, `unspine-core`: 15, `unspine-epub`: 20, `unspine-eval`: 17, `unspine-pdf`: 31, `unspine-verify`: 16).
  - Includes new unit tests:
    - `server::telemetry::tests::privacy_canary_emits_zero_pii_across_completed_failed_and_budget_disk` (verifies `0` occurrences of `"SECRET_CLIENT_FILENAME_999.pdf"`, `"CONFIDENTIAL_PII_TOKEN_XYZ"`, and `"203.0.113.42"` across completed + failed jobs, telemetry JSON, tracing logs, and `daily_budget.json`).
    - `server::telemetry::tests::strip_model_prefix_and_error_classification_strip_all_namespaces_and_raw_text`.
    - `server::guard::tests::daily_budget_persists_salted_ip_hashes_never_plaintext_ips`.
    - `server::tests::http_trace_middleware_omits_query_cookies_and_client_ip`.
    - `pipeline::tests::seam_geometry_computes_real_fill_ratio_and_indent_and_preserves_vlm_continues`.
    - `pipeline::tests::normalize_hf_key_strips_journal_headers_while_protecting_financial_and_tabular_rows`.
    - `pipeline::tests::silent_fixed_layout_raster_guard_promotes_legible_scans_and_digital_tables`.
    - `pipeline::tests::nav_toc_assembly_includes_secondary_h1_h2_clean_h3_and_filters_junk_and_dot_leaders`.
    - `pipeline::tests::waiting_review_serves_epub_from_disk_without_pinning_ram_or_eager_rasters`.
- `cargo clippy --workspace --all-targets -- -D warnings`: **0 warnings**.
- OSS hygiene diff scan: **0 matches**.
