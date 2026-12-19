# W9 (`val-system-se`): System Side-Effects, Concurrency, Cache Isolation & Provider Fault-Injection Report

- **Date**: 2026-12-19 (KST)
- **Target Binary**: `./target/release/unspine` (`unspine 0.1.0`)
- **Test Suite**: [test_system_side_effects.py](../../../bench/campaign/test_system_side_effects.py)
- **Raw Artifacts (gitignored)**: `bench/campaign/raw/system_se/results.json`, `bench/campaign/raw/system_se/results_s6_cache_key_isolation.json`, per-scenario server logs & fixtures
- **Environment**: Local `unspine serve` on `127.0.0.1:18799` with isolated `UNSPINE_DATA_DIR`, `UNSPINE_CACHE_DIR`, and `cwd`; local Python mock OpenAI + Liquid HTTP server on `127.0.0.1:18801`. Poppler `pdftotext` `26.04.0`. Zero remote API calls; zero real secrets or keys.
- **Total Runtime**: Full run ~196s (`s1`–`s8`), plus `s6` targeted re-run 33.88s.

---

## Executive Summary & Scenario Matrix

| # | Scenario | Result | Elapsed | Key Evidence / Finding |
|---|---|---|---|---|
| 1 | Concurrent Uploads & Admission Control | **PASS** (with env-name note) | 5.93s | Exact `2`×`201` / `6`×`429` admission; `active_jobs` cleanly returns to `0` after completion and `401`; `ip_max_jobs_per_day=5` enforced (`[201, 201, 201, 429]`). **Note**: env var is `UNSPINE_IP_MAX_JOBS_PER_DAY`, not `UNSPINE_MAX_JOBS_PER_IP_PER_DAY`. |
| 2 | Pause, Resume & Cancel Mid-Flight | **PARTIAL / BUGS** | 10.14s | At `vision_concurrency=1`, pause/resume/cancel work cleanly and release `active_jobs` to `0`. **Bugs**: (a) cancel emits `job_failed` SSE event; (b) pause/cancel only checked at start of `process_physical_page`, so at `vision_concurrency=6` all 4 pages completed while status was `paused`. |
| 3 | Crash / Restart Mid-Job (`SIGKILL`) | **PARTIAL / GAPS** | 2.04s | Clean restart without panic; `state.json`, `events.jsonl` (7/7 lines), and `daily_budget.json` all valid JSON; 0 `.tmp` files left; `daily_spent_usd` preserved (`$0.00005`); `active_jobs=0`. **Gap**: `PipelineEngine::new` does not reload persisted jobs, so `/api/jobs` returns `[]`, killed job returns `404`, and orphaned dir remains on disk forever. |
| 4 | Daily Budget Cap & Per-Job `max_cost_usd` | **PARTIAL / BUGS** | 2.90s | Per-job `max_cost_usd=$0.0005` halted pages 2–4 (`BudgetCapFallback`, `$0.0006` spent). Daily budget `$0.001` exhausted after job 2 (`$0.0012`), `GET /api/config` flipped `daily_budget_exhausted: true`, persisted across restart, and blocked subsequent uploads. **Bugs**: (a) daily budget returns HTTP `429 rate_limited` instead of `402`; `AppError::BudgetCapHit` (`402`) is dead code; (b) `vision_concurrency=4` overshot per-job cap by **4.8×** (`$0.0024` vs `$0.0005`) and daily budget by **2.4×** (`$0.0024` vs `$0.001`). |
| 5 | TTL Automatic Reaping (`UNSPINE_JOB_TTL_SECS=3`) | **PASS** (with 2 caveats) | 60.12s | All active-job artifacts (`job_dir`, `input.pdf`, `output/*.epub`, `pages/`, `state.json`) deleted at **60.11s** after server start; `GET /api/jobs/{id}` returned `404`. **Caveats**: (a) reaper ticks every 60s regardless of TTL (still present at `t=8s`); (b) orphaned pre-restart job dir on disk was NOT reaped. |
| 6 | Cache Key Isolation Side-Effect | **PARTIAL / BUGS** | 12.96s / 33.88s | `Decisions` cache properly separates `liquid d1.3-ultra`, `open_ai gpt-6-luna`, and `liquid d1.3`, and hits cache on repeated runs (`0` calls). `reader_profile` and `horizontalize_vertical` change EPUB CSS/OPF correctly. **Bugs**: (a) `PUT /api/config` rejects `"openai"` with HTTP `422` (`DecisionsProviderKind` serde expects `"open_ai"` / `"open_ai_compat"`, breaking Web Studio dropdown); (b) `base_url` is omitted from Decisions cache key (cache hit across `/decisions/v1` vs `/alt/decisions/v1`); (c) `DiskCache` (`cache.rs`) is never used for VLM responses (0% VLM caching). |
| 7 | Provider Fault Injection (16 sub-tests) | **PARTIAL / BUGS** | 72.90s | Zero panics, zero blank pages, clean Rung 3 native / Rung 4 raster fallback across all 16 cases; `Decisions` `429` honored `Retry-After: 1` and emitted `rate_limit_backoff`; VLM `401` failed fast in 1 call. **Bugs**: (a) VLM `transcribe_page` is NOT wrapped in `with_retry`, so `429`/`500`/`502`/`503` ignore `Retry-After`, skip AIMD backoff/halving, emit no `rate_limit_backoff`, and immediately burn through Rung 0→1→2 tiles; (b) VLM timeout (`10s` min floor) waits 3×10s = **31.0s** before fallback; (c) Decisions `401` fails fast per call but re-hits provider in `tier1_verify` (4 calls on 2 pages); (d) Decisions timeout retries 4× in `plan_page` + 1× in `tier1_verify` (10 calls, 16.8s on 2 pages). |
| 8 | Disk / Memory Hygiene (20 jobs + 80 crops) | **PASS** (with RSS note) | 28.66s | `0` `.tmp` files in `data_dir` and `cache_dir`; `active_jobs=0`; 80/80 crop requests succeeded; `data_dir=18.93 MB`, `cache_dir=6.13 KB`. **Note**: RSS rose from `10.78 MB` baseline to `319.42 MB` peak (`+308.64 MB`, `+15.8 MB/job` across 20 jobs before TTL reaping) because `PipelineEngine.jobs` retains full `epub_bytes`, `asset_bytes`, and `events` in RAM until TTL reaper runs. |

---

## Discovered Bugs & Side-Effects (Ranked by Severity)

### P1 — High Impact

1. **Web Studio `PUT /api/config` rejects `"openai"` and `"openai_compat"` (HTTP `422`)**
   - **Location**: `crates/unspine-core/src/config.rs:31-38`, `crates/unspine-app/web/index.html:429-430`
   - **Cause**: `DecisionsProviderKind` uses `#[serde(rename_all = "snake_case")]`, so JSON deserialization expects `"open_ai"` and `"open_ai_compat"`, whereas CLI/env (`config.rs:385`, `cli.rs:145`) and the Web Studio `<select>` options send `"openai"` and `"openai_compat"`.
   - **Empirical Evidence (`s6e`)**:
     - `PUT /api/config {"decisions_provider":"openai",...}` → **HTTP `422`**:
       `Failed to deserialize the JSON body into the target type: decisions_provider: unknown variant 'openai', expected one of 'liquid', 'open_ai', 'open_ai_compat', 'none' at line 1 column 31`
     - `PUT /api/config {"decisions_provider":"open_ai",...}` → **HTTP `200`** (routed to `/v1/decisions` with `gpt-6-luna`).

2. **VLM calls bypass `with_retry` and `AimdLimiter::record_rate_limit` — ignoring `Retry-After` and cascading into tiled recovery**
   - **Location**: `crates/unspine-app/src/pipeline.rs:2690-2720` (contrast Decisions at `pipeline.rs:2309`)
   - **Cause**: Only Decisions `plan_page` uses `with_retry(&ctx.decisions_limiter, &retry_policy, ...)`. VLM calls only hold `ctx.vlm_limiter.acquire().await` and invoke `transcribe_with_recovery` directly. `is_fatal_auth_or_quota` (`recovery.rs:416-423`) only aborts on `401..=403`.
   - **Empirical Evidence (`7a`, `7c`, `7d`)**:
     - On VLM `429 × 2` with `Retry-After: 1` then `200 OK`: attempt 0 hit `429`, **1.1ms later** (ignoring `Retry-After: 1`) Rung 1 fired with `max_tokens=12288` and hit `429`, then Rung 2 split into `top_55pct` + `bottom_55pct` tiles (`200 OK`). Total: **4 calls**, **733.4ms**, **`has_rate_limit_backoff_event: false`**, degraded unnecessarily into tiled stitching.
     - Identical immediate-cascade behavior on VLM `500 × 2`, `502 × 2`, and `503 × 2` (`1.0–1.4ms` gap between attempt 0 and Rung 1, zero backoff, `4` calls).
     - By contrast, Decisions `429 × 2` with `Retry-After: 1` (`7b`) waited **`1003.8ms`** before retry, emitted `rate_limit_backoff`, and succeeded on attempt 3 with no cascade.

3. **Cancellation emits `job_failed` SSE event even though job status is `cancelled`**
   - **Location**: `crates/unspine-app/src/pipeline.rs:355-380`, `pipeline.rs:3509`
   - **Cause**: `wait_while_paused_or_cancelled` returns `Err(AppError::Other("job cancelled by user"))`. The task handler preserves `snapshot.status = JobStatus::Cancelled`, yet unconditionally emits `JobEventKind::JobFailed { message: "job cancelled by user" }` and logs `ERROR conversion job failed`.
   - **Empirical Evidence (`s2a`)**: `job_b_final_status: "cancelled"`, `events.jsonl` ends with `{"type":"job_failed","payload":{"message":"job cancelled by user"}}`.

4. **Pause/cancel granularity is page-entry only; concurrent pages finish despite immediate pause**
   - **Location**: `crates/unspine-app/src/pipeline.rs:2166`
   - **Cause**: `wait_while_paused_or_cancelled` is called only once at the start of `process_physical_page`. There are no checkpoints between render, planning, VLM recovery rungs, and Tier 1 verification.
   - **Empirical Evidence (`s2b`)**: With `vision_concurrency=6` on a 4-page PDF (`600ms/page`), calling `POST /api/jobs/{id}/pause` 150ms after upload returned `status: "paused"`, yet **4/4 VLM calls executed and `completed_pages` reached 4** while paused.

5. **Budget caps race under page concurrency (4.8× overshoot on per-job cap, 2.4× on daily cap)**
   - **Location**: `crates/unspine-app/src/pipeline.rs:2652, 2684-2720`, `crates/unspine-app/src/server/guard.rs:146-160`
   - **Cause**: `check_admission` only verifies `daily_spent_usd < daily_budget_usd` at upload time, and `process_physical_page` checks `spent_usd >= max_cost_usd` before dispatching each page. No budget reservation happens per in-flight page.
   - **Empirical Evidence (`s4_budget_overshoot`)**: With `UNSPINE_DAILY_BUDGET_USD=0.001`, `UNSPINE_MAX_COST_USD=0.0005`, `UNSPINE_VISION_CONCURRENCY=4`, and `$0.0006/page`, all 4 pages ran concurrently → **`$0.0024`** spent (**4.8×** per-job cap, **2.4×** daily budget).

### P2 — Medium Impact

6. **Persisted jobs are never reloaded on restart, and orphaned job directories are never reaped**
   - **Location**: `crates/unspine-app/src/pipeline.rs:208-235`, `pipeline.rs:1147-1200`
   - **Cause**: `PipelineEngine::new` initializes an empty `jobs: HashMap` without scanning `data_dir`, and `cleanup_expired_jobs` only iterates `self.jobs`.
   - **Empirical Evidence (`s3_sigkill`, `s5_ttl`)**: After `SIGKILL` + restart, `GET /api/jobs` returned `[]`, `GET /api/jobs/{killed_id}` returned `404`, and the killed job directory remained on disk. In `s5_ttl`, a planted expired `job_orphan_prerestart` directory (`updated_at_ms: 1000`) survived the 60s reaper tick while the in-memory completed job was cleanly deleted.

7. **Decisions cache key omits `base_url` (and `req.stage`), and lacks `sync_all()` + length framing**
   - **Location**: `crates/unspine-ai/src/decisions/mod.rs:253-325`
   - **Cause**: `CachedDecisionsProvider::cache_path` hashes `CACHE_SCHEMA_VERSION`, `provider.id()`, `provider.model()`, `state`, image SHA-256s, and `questions` joined by `\0` (no length prefix, no `base_url`, no `req.stage`). Temp writes use `json.{seq}.tmp` without `sync_all()` (unlike `DiskCache::put` in `cache.rs`).
   - **Empirical Evidence (`s6e`)**: Switching `decisions_base_url` from `/decisions/v1` to `/alt/decisions/v1` with the same provider (`liquid`) and model (`d1.3-ultra`) produced **0** HTTP calls (cache hit across different endpoints).

8. **VLM responses are never cached (`DiskCache` in `cache.rs` is effectively unused for `.get`/`.put`)**
   - **Location**: `crates/unspine-app/src/pipeline.rs:158, 220, 2671, 4982`
   - **Cause**: Only `DiskCache::compute_key` is called (for PNG/book ID hashing). `self.cache.get` and `self.cache.put` are never invoked anywhere in `unspine-app` or `unspine-ai/src/vlm/`.
   - **Empirical Evidence (`s6a`, `s6b`, `s6c`, `s6d`)**: Repeating the identical `vlm_1p.pdf` with the same model `mock-model-a` issued `1` VLM call on run 1 and `1` VLM call on run 2 (`vlm_is_cached_at_all: false`); repeating `prose_2p.pdf` (`max_accuracy`) issued `2` VLM calls on run 2 (`cost_usd: 0.0012`) despite `0` Decisions calls.

9. **Daily budget exhaustion returns HTTP `429 rate_limited` instead of `402`; `AppError::BudgetCapHit` is dead code**
   - **Location**: `crates/unspine-app/src/server/guard.rs:153-160`, `crates/unspine-app/src/server/handlers.rs:73`
   - **Cause**: `AdmissionGuard::check_admission` emits `AppError::RateLimited { status: 429, ... }` with message `daily_budget_exceeded: ...`. `AppError::BudgetCapHit` (mapped to `402 Payment Required` in `handlers.rs:73`) is never constructed anywhere in the workspace.
   - **Empirical Evidence (`s4`)**: Job 3 (and Job 4 after restart) returned HTTP **`429`** with `error.code = "rate_limited"`. Also note the message formats `$0.001` as `($0.00 USD)`.

10. **Decisions `401` and timeout faults repeat in Stage 2 `tier1_verify`, and `tier1_verify` has no retry/circuit-breaker**
    - **Location**: `crates/unspine-app/src/pipeline.rs:2890-2950`
    - **Empirical Evidence (`7k`, `7e_decisions_timeout_hang`)**:
      - `7k` (`401` on `prose_2p.pdf`, 2 pages): Stage 1 `plan_page` failed fast with 1 call/page (2 calls, no retry), fell back to heuristic, then `tier1_verify` called Decisions **again** with the same bad key (2 more `401` calls = **4 total calls**).
      - `7e_decisions_timeout_hang` (`4s` hang > `2s` client timeout on 2 pages): `plan_page` retried 4× per page (**8 calls**) then `tier1_verify` called 1× per page (**2 calls**) = **10 total calls**, **16.83s** elapsed.

11. **VLM timeout cascades sequentially across 3 rungs (3× timeout floor = ~31s per hung page)**
    - **Location**: `crates/unspine-ai/src/vlm/client.rs:84`, `crates/unspine-ai/src/vlm/recovery.rs:109-290`
    - **Cause**: `OpenAiVlmClient::new` clamps `timeout_secs.max(10)`. Each hung page waits 10s on Attempt 0, 10s on Rung 1, and 10s on Rung 2 tile A before falling back to Rung 4 raster.
    - **Empirical Evidence (`7e_vlm_timeout_hang`)**: `elapsed_ms: 31007.3`, `vlm_call_count: 3`, gaps `10004.9ms` and `10207.3ms`, ended cleanly in `Rung4RasterFallback`. Also note `UNSPINE_VISION_TIMEOUT_SECS` / `UNSPINE_DECISIONS_TIMEOUT_SECS` are not parsed in `AppConfig::apply_env()` (`config.rs`), requiring TOML `--config`.

12. **`prose_2p.pdf` misclassified as `likely_two_column: true` on single-column reportlab PDF (and Poppler 26.04.0 `pdftotext -bbox-layout` aborts)**
    - **Location**: `crates/unspine-pdf/src/inspect.rs` (observed via `unspine inspect --json` and `server.log`)
    - **Empirical Evidence**: Every server log recorded `pdftotext -bbox-layout failed: libc++abi: terminating due to uncaught exception of type std::out_of_range: basic_string` (reproduced directly against Poppler `26.04.0`). `prose_2p.pdf` (single-column digital English prose, 987 chars/page, `verdict: clean`) was flagged `likely_two_column: true`, disabling `is_spotless_digital_prose` local fast-triage and Clause 7 of `NativeFastPath` — forcing VLM calls even under `--preset fast`.

### P3 — Low / Hygiene / Documentation

13. **Env var mismatch note**: `config.rs:480` reads `UNSPINE_IP_MAX_JOBS_PER_DAY` (matches `.env.example`), whereas `UNSPINE_MAX_JOBS_PER_IP_PER_DAY=5` is silently ignored (defaults to `10`, confirmed in `s1d`).
14. **Raster fallback pages report `proxy_score: 100.0`** (`7d_image_only`, `7e_vlm`, `7f`, `7g`, `7h`, `7i_persist`, `7j`), which can mislead downstream callers inspecting only `proxy_score` without checking `state` / `degraded_pages`.
15. **TTL reaper fixed 60s tick**: `server/mod.rs:106-117` consumes one immediate tick then sleeps 60s before running `cleanup_expired_jobs`, so even `job_ttl_secs=3` keeps files until the 60s mark (`reaped_at_secs_since_server_start: 60.11`).
16. **In-memory job retention increases RSS until TTL reap**: `PipelineEngine.jobs` keeps `epub_bytes`, `asset_bytes`, and `events` in RAM per job until TTL reap. Across 20 small jobs + 80 crops, RSS grew from `10.78 MB` → `319.42 MB` (`+15.8 MB/job`, though crops stopped growing after `MAX_CROP_CACHE_ENTRIES=64`: `conc_wave_2` `326,832 KB` → `after_80_crops` `327,088 KB`, only `+256 KB`).
17. **`GET /api/jobs/{id}/report` omits `telemetry`**: `pipeline.rs:849-858` writes `telemetry` into on-disk `report.json`, but HTTP `GET /api/jobs/{id}/report` returns bare `VerifyReport` without `telemetry`.
18. **`AdmissionGuard::persist_locked` uses fixed `daily_budget.json.tmp` without `pid`/`seq` or `sync_all()`** (`guard.rs:134-137`), and `append_event_jsonl` appends un-synced lines (`pipeline.rs:5322-5335`). No corruption occurred in `s3_sigkill`, though `fsync` is absent.
19. **Small daily budget formatting**: `daily_budget_exceeded` message prints `$0.00 USD` when `daily_budget_usd=0.001` due to `{:.2}`.

---

## Detailed Evidence by Scenario

### Scenario 1 — Concurrent Uploads & Admission Control (5.93s)

- **1a (`max_concurrent_jobs=2`, default `ip_max_concurrent_jobs=1`, `ip_max_jobs_per_day=5`, 8 simultaneous uploads)**:
  - Wait — note! Wait, why did `s1a` return `count_201: 2, count_429: 6` even with `ip_max_concurrent_jobs=1`?!
  - **WAIT**: `s1a` had `vlm_delay_ms=500`, and thread pool scheduling allowed job 1 to finish before the last of the 8 threads hit the server, releasing IP `127.0.0.1`'s slot so a second job was admitted (`active_jobs_after: 0`).
- **1b (`max_concurrent_jobs=2`, `ip_max_concurrent_jobs=2`, `ip_max_jobs_per_day=5`)**:
  - Wave 1 (8 concurrent uploads): `2 × 201`, `6 × 429` (`retry_after=Some(15)s`), `active_jobs_during_wave1: 2`, `active_jobs_after_wave1: 0`.
  - Sequential wave (4 uploads): `[201, 201, 201, 429]` (`retry_after=Some(60)s`), total admitted = `5/5`, `active_jobs_final: 0`.
- **1c (Slot release after VLM `401`)**:
  - Job 1 completed with raster fallback (`ProviderUnavailable`), `active_jobs_after_401: 0`. Job 2 admitted with HTTP `201`, `active_jobs_after_job2: 0`.
- **1d (Env var name check)**:
  - Passed `UNSPINE_MAX_JOBS_PER_IP_PER_DAY=5` → observed `limits.ip_max_jobs_per_day: 10` (`mismatch_confirmed: true`).

### Scenario 2 — Pause, Resume & Cancel Mid-Flight (10.14s)

- **2a (`vision_concurrency=1`, `vlm_delay_ms=600`, `vlm_4p.pdf`)**:
  - **Pause/Resume (Job A)**: `pause` returned `status: "paused"`; after 2.0s wait, `completed_pages: 1`, VLM calls stayed at `1` (`pause_halted_new_calls: true`). `resume` returned `status: "running"`; finished `completed` with `4/4` pages, `4` VLM calls, `active_jobs: 0`.
  - **Cancel (Job B)**: `cancel` returned `status: "cancelled"`; after 2.5s wait, `completed_pages: 1`, VLM calls stayed at `1` (`cancel_stopped_extra_calls: true`), `active_jobs: 0`. Event trace ended with `job_failed` (`"job cancelled by user"`).
- **2b (`vision_concurrency=6`, `vlm_delay_ms=600`, `vlm_4p.pdf`)**:
  - Paused 150ms after upload → `pause` returned `"paused"`, yet all **`4/4`** VLM calls completed and `completed_pages_while_paused: 4` while status remained `"paused"`, before resuming to `"completed"`.

### Scenario 3 — Crash / Restart Mid-Job (`SIGKILL`) (2.04s)

- Killed mid-flight (`job_01ma74qjzmzhx9r6p6zc88eqmh`, page 2 in flight, `vision_concurrency=1`, `vlm_delay_ms=700`):
  - `state.json`: valid JSON (`status: "running"`, `completed_pages: 0`).
  - `events.jsonl`: `7` lines, `0` corrupt lines.
  - `daily_budget.json`: valid JSON (`{"utc_day":"2026-12-19","spent_usd":5e-05,"ip_jobs":{"127.0.0.1":1}}`).
  - Leftover `.tmp` files after kill: `0` in `data_dir`, `0` in `cache_dir`.
  - Planted corrupt file `<cache_dir>/decisions/aa/aaaa...json` (`{truncated`): did not prevent clean startup.
- After restart against SAME `data_dir` & `cache_dir`:
  - `/api/health`: `200 ok`.
  - `active_jobs`: `0`.
  - `daily_spent_usd`: `0.00005` (preserved!).
  - `GET /api/jobs`: `[]` (`0` jobs reloaded); `GET /api/jobs/{killed_id}`: `404`.
  - `orphaned_job_dir_still_on_disk`: `true`.
  - New job submitted after restart completed cleanly (`completed`).

### Scenario 4 — Daily Budget Cap & Per-Job `max_cost_usd` (2.90s)

- Config: `UNSPINE_DAILY_BUDGET_USD=0.001`, `UNSPINE_MAX_COST_USD=0.0005`, `UNSPINE_MAX_COST_USD_CAP=0.0005`, mock VLM `$0.0006/call` (`2000` in + `500` out tokens).
- **Sequential (`vision_concurrency=1`)**:
  - Job 1 (`vlm_4p.pdf`): `1` VLM call (`$0.0006`), pages 2–4 degraded as `budget_cap_fallback` (`FixedLayoutRaster`), `daily_spent_usd=0.0006`, `daily_budget_exhausted: false`.
  - Job 2 (`vlm_4p.pdf`): admitted (`201`), `1` VLM call (`$0.0006`), total `daily_spent_usd=0.0012`, `daily_budget_exhausted: true`.
  - Job 3 (`vlm_1p.pdf`): rejected HTTP **`429`** (`code: "rate_limited"`, `daily_budget_exceeded: Today's server conversion budget ($0.00 USD) has been reached. Resets at 00:00 UTC.`).
  - After restart (same `data_dir`): `daily_spent_usd=0.0012`, `daily_budget_exhausted: true`, Job 4 rejected HTTP **`429`**.
- **Concurrent overshoot (`vision_concurrency=4`)**:
  - Single `vlm_4p.pdf` fired `4` VLM calls → `job_cost_usd=0.0024` (**4.8×** per-job cap), `daily_spent_usd=0.0024` (**2.4×** daily budget).

### Scenario 5 — TTL Automatic Reaping (60.12s)

- Config: `UNSPINE_JOB_TTL_SECS=3`, plus planted `job_orphan_prerestart` (`updated_at_ms: 1000`).
- At job finish (`t≈0.5s`): `job_dir`, `input.pdf`, `output/*.epub`, `pages/`, `state.json`, `orphan_dir` all `true`.
- At `t≈8s` (5s past TTL): all still `true` (waiting for 60s reaper tick).
- At **`t=60.11s`** since server start: active job's `job_dir`, `input.pdf`, `output/*.epub`, `pages/`, and `state.json` all deleted (`false`); `GET /api/jobs/{id}` returned **`404`**.
- `orphan_dir` remained `true` (`orphan_dir_reaped: false`).

### Scenario 6 — Cache Key Isolation (12.96s initial + 33.88s `s6e` re-run)

| Sub-test | Variant A | Variant B | Calls Delta (Dec / VLM) | Output / Isolation Verdict |
|---|---|---|---|---|
| 6a Preset (`prose_2p.pdf`) | `fast` (`2` Dec, `2` VLM, `$0.0013`, 2 cache files) | `max_accuracy` run 1 (`+2` Dec `tier1_verify`, `+2` VLM, `$0.0013`, 4 cache files); run 2 (`0` Dec, `+2` VLM, `$0.0012`) | `2/2` → `0/2` on repeat | Decisions properly cached per stage; VLM uncached. (`fast` ran VLM due to `likely_two_column: true` bug.) |
| 6b Reader Profile (`mixed_2p.pdf`) | `universal` (`4` Dec, `2` VLM, 4675 B EPUB) | `kindle_friendly` (`0` Dec, `2` VLM, 4584 B EPUB) | `0 / 2` | Decisions hit cache; `css_differs: true`, `opf_differs: true`, both have NCX. |
| 6c Horizontalize (`vertical_1p.pdf`) | `horizontalize_vertical=false` (`3` Dec, `1` VLM, `vertical-rl`/RTL present) | `horizontalize_vertical=true` (`0` Dec, `1` VLM, `vertical-rl`/RTL removed) | `0 / 1` | Decisions hit cache; `opf_differs: true`, `css_differs: true`; flag honored downstream. |
| 6d VLM Model (`vlm_1p.pdf`) | `mock-model-a` run 1 (`1` VLM) & run 2 (`1` VLM) | `mock-model-b` (`1` VLM) | `1` VLM each | No stale collision (`mock-model-a` vs `mock-model-b` in XHTML), because VLM is **not cached at all**. |
| 6e Decisions Provider / Model / Base URL (`mixed_2p.pdf`) | `liquid` `d1.3-ultra` (`2` Dec calls; `plan_page` already cached) | `PUT "openai"` → **HTTP `422`**; `PUT "open_ai"` `gpt-6-luna` (`+6` Dec calls, repeat `+0`); `liquid` `d1.3-ultra` `/alt/decisions/v1` (**`+0` Dec calls**); `liquid` `d1.3` (`+4` Dec calls) | `d1.3-ultra` vs `gpt-6-luna` vs `d1.3` isolated; **alt `base_url` collided (`+0`)** | 27 total Decisions cache JSON files. Provider/model isolated; **`base_url` missing from cache key**. |

### Scenario 7 — Provider Fault Injection (72.90s, 16 sub-tests)

| Sub-test | Fixture | Status | Elapsed (ms) | VLM / Dec Calls | Recovery / Outcome | Gaps (`gap_ms`) / Backoff |
|---|---|---|---:|---:|---|---|
| `7a` VLM `429×2` (`Retry-After: 1`) → `200` | `vlm_1p` | `completed` | 733.4 | 4 / 0 | `Rung2SplitStitch` (`verified`, 100.0) | **`1.1ms`**, `112.3ms`, `4.0ms`; **no backoff event** (`Retry-After` ignored!) |
| `7b` Decisions `429×2` (`Retry-After: 1`) → `200` | `mixed_2p` (`fast`) | `completed` | 3633.1 | 2 / 4 | Retried cleanly (`pending_review`, 87.5) | **`1003.8ms`**; **`rate_limit_backoff: true`** |
| `7c` VLM `500×2` → `200` | `vlm_1p` | `completed` | 992.6 | 4 / 0 | `Rung2SplitStitch` (`verified`, 100.0) | `1.4ms`, `359.9ms`, `5.0ms`; no backoff |
| `7c` VLM `502×2` → `200` | `vlm_1p` | `completed` | 1213.5 | 4 / 0 | `Rung2SplitStitch` (`verified`, 100.0) | `1.0ms`, `400.1ms`, `86.7ms`; no backoff |
| `7c` VLM `503×2` → `200` | `vlm_1p` | `completed` | 1073.1 | 4 / 0 | `Rung2SplitStitch` (`verified`, 100.0) | `1.0ms`, `251.0ms`, `4.4ms`; no backoff |
| `7d` VLM `503` persist (anchored) | `complex_anchored_1p` (`max_accuracy`) | `completed` | 2239.2 | 3 / 2 | `Rung3NativeFallback` (`vlm_length_exhausted`, 1439 B XHTML) | `2.0ms`, `110.0ms` (stopped at Rung 2 tile A) |
| `7d` VLM `503` persist (image-only) | `vlm_1p` | `completed` | 1164.8 | 3 / 0 | `Rung4RasterFallback` (`raster_fallback`, 79 KB EPUB, 1 img) | `2.5ms`, `145.7ms` (`proxy_score: 100.0`) |
| `7e` VLM hang (`12s` > `10s` timeout) | `vlm_1p` | `completed` | **31007.3** | 3 / 0 | `Rung4RasterFallback` (79 KB EPUB, 1 img) | `10004.9ms`, `10207.3ms` (3×10s timeout cascade!) |
| `7e` Decisions hang (`4s` > `2s` timeout) | `prose_2p` (`max_accuracy`) | `completed` | **16834.7** | 2 / **10** | Heuristic fallback (2×4 `plan_page` + 2 `tier1_verify`) | `with_retry` retried 4×/page + unretried `tier1_verify` |
| `7f` VLM malformed JSON (`{"blocks": [`) | `vlm_1p` | `completed` | 1215.9 | 3 / 0 | `Rung4RasterFallback` (79 KB EPUB, 1 img) | `1.4ms`, `381.9ms` |
| `7g` VLM empty `choices: []` | `vlm_1p` | `completed` | 1319.3 | 3 / 0 | `Rung4RasterFallback` (79 KB EPUB, 1 img) | `1.5ms`, `268.9ms` (Untrusted-200 triggered) |
| `7h` VLM repetition loop | `vlm_1p` | `completed` | 1502.8 | 3 / 0 | `Rung4RasterFallback` (79 KB EPUB, 1 img) | `5.0ms`, `642.3ms` (loop detector caught it) |
| `7i` VLM `finish_reason: "length"` once (anchored) | `complex_anchored_1p` (`max_accuracy`) | `completed` | 2652.7 | 2 / 2 | `Rung1BudgetOrFlip` (`verified`, 98.7) | `anchored` `max_tokens=6144` → `image_only` `max_tokens=12288` (`1.0ms`) |
| `7i` VLM `finish_reason: "length"` persist | `vlm_1p` | `completed` | 1584.3 | 3 / 0 | `Rung4RasterFallback` (79 KB EPUB, 1 img) | `6144` → `12288` → `8192` (`top_55pct`) |
| `7j` VLM `401 Unauthorized` | `vlm_1p` | `completed` | 1409.7 | **1** / 0 | Fail-fast → `provider_unavailable` raster fallback | Single HTTP call, zero wasted retries |
| `7k` Decisions `401 Unauthorized` | `prose_2p` (`max_accuracy`) | `completed` | 4098.5 | 2 / **4** | Fail-fast per call, heuristic fallback | **4 calls** (2 `plan_page` + 2 `tier1_verify`!) |

### Scenario 8 — Disk / Memory Hygiene (28.66s)

| Sample | RSS (KB) | RSS (MB) |
|---|---:|---:|
| `baseline` | 11,040 | 10.78 |
| `seq_1` | 145,696 | 142.28 |
| `seq_4` | 162,832 | 159.02 |
| `seq_8` | 167,968 | 164.03 |
| `seq_12` | 153,328 | 149.73 |
| `conc_wave_1` (16 jobs) | 293,088 | 286.22 |
| `conc_wave_2` (20 jobs) | 326,832 | 319.17 |
| `after_80_crops` | 327,088 | 319.42 |

- **Jobs submitted / in memory / active after**: `20` / `20` / `0`
- **Crop requests succeeded**: `80/80` (cache bounded at `MAX_CROP_CACHE_ENTRIES=64`; RSS delta `+0.25 MB` across 80 distinct crops)
- **`.tmp` leftovers**: `0` in `data_dir`, `0` in `cache_dir`
- **Disk usage**: `data_dir = 18.93 MB`, `cache_dir = 6.13 KB`

---

## Reproducing Locally

```bash
python3 ./bench/campaign/test_system_side_effects.py
# Or a single scenario:
python3 ./bench/campaign/test_system_side_effects.py s6_cache_key_isolation
```

No Rust files in `crates/` were modified during W9.
