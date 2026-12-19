# Cycle 1 Verification Report: System Side-Effects (`c1_verify_system_se`)

- **Date**: 2026-12-19 (KST)
- **Binary**: `./target/release/unspine` (commit `3dfb1c4`)
- **Harness**: [test_system_side_effects.py](../../../bench/campaign/test_system_side_effects.py) (only change: bumped `7e_vlm_timeout_hang` wait timeout `70s -> 140s` to capture the full retry×rung cascade)
- **Raw Logs Preserved**:
  - v0 baseline: `bench/campaign/raw/system_se_v0/` (`results.json`, `results_s6_cache_key_isolation.json`)
  - Cycle 1: `bench/campaign/raw/system_se/results.json`
- **Scope**: Local `127.0.0.1:18799` + mock `127.0.0.1:18801`, zero remote calls, zero edits to `crates/`. Total runtime: `259s` (`4m19s`, exit `0`).

---

## Before vs. After Summary (All 8 Scenarios)

| # | Scenario | Metric | v0 Baseline | Cycle 1 (`3dfb1c4`) | Delta / Verdict |
|---|---|---|---:|---:|---|
| 1a | Admission (`ip_max_conc=1`, 8 uploads) | `201 / 429` | `2 / 6` | `1 / 7` | **IMPROVED** (`active_jobs_after: 0`) |
| 1b | Admission (`max_conc=2, ip_conc=2, daily=5`) | Wave 1 `201 / 429` (`active_mid`) | `2 / 6` (`2`) | **`3 / 5` (`3`)** | **REGRESSION / TOCTOU RACE** (see Remaining Bug #1) |
| 1b | Admission daily quota (`5/day`) | Seq wave statuses | `[201,201,201,429]` | `[201,201,429,429]` | Total daily cap `5` still held; `active_jobs_final: 0` |
| 1c | Slot release after VLM `401` | `active_jobs` / next upload | `0` / `201` | `0` / `201` | **PASS** |
| 1d | Env var `UNSPINE_MAX_JOBS_PER_IP_PER_DAY=5` | Observed limit | `10` (ignored) | **`5`** | **FIXED** |
| 2a | Pause/Resume (`conc=1`, `vlm_4p`) | `completed_while_paused` / VLM calls | `1` / `1 -> 1` | **`0`** / `1 -> 1` | **FIXED** (resumed `4/4`, `active_jobs: 0`) |
| 2a | Cancel (`conc=1`, `vlm_4p`) | Status / `job_failed` emitted | `cancelled` / `true` | `completed`* / `false` | *Hit VLM `DiskCache` from Job A before `/cancel` (unexercised mid-flight; see #5) |
| 2b | Pause race (`conc=6`, `vlm_4p`) | Calls completed while paused | **`4 / 4`** | **`0 / 4`** | **FIXED** (intra-page checkpoints work) |
| 3 | `SIGKILL` mid-job + restart | JSON/events/budget/tmp/`daily_spent` | valid / `0` corrupt / `0` tmp / `$0.00005` | valid / `0` corrupt / `0` tmp / `$0.00005` | **PASS** (crash-safe) |
| 3 | `SIGKILL` restart job visibility | `/api/jobs` len / killed GET | `0` / `404` | `0` / `404` | **Unchanged** (no reload on startup; orphan now reaped by TTL) |
| 4 | Daily budget exhaustion HTTP | Status / `error.code` | `429` / `rate_limited` | **`402` / `budget_cap_hit`** | **FIXED** (persists across restart) |
| 4 | Small budget formatting | Error message amount | `$0.00 USD` | **`$0.0012 / cap $0.0010 USD`** | **FIXED** |
| 4 | Concurrent budget overshoot (`conc=4`) | VLM calls / spend (vs `$0.0005` / `$0.001`) | `4` / `$0.0024` (4.8× / 2.4×) | **`1` / `$0.0006` (1.2× / 0.6×)** | **FIXED** (atomic pre-reservation) |
| 5 | TTL reaper (`UNSPINE_JOB_TTL_SECS=3`) | Reaped at (since server start) | `60.11s` | **`9.24s`** | **FIXED** (6.5× faster; `404` after reap) |
| 5 | Orphaned pre-restart dir reaping | `orphan_dir_reaped` | `false` | **`true`** | **FIXED** |
| 6a | `preset=fast` on `prose_2p.pdf` | Dec / VLM calls / cost | `2` / `2` / `$0.0013` | **`0` / `0` / `$0.0000`** | **FIXED** (local fast-path now fires) |
| 6a | `preset=max_accuracy` repeat | Dec / VLM calls / cost | `0` / `2` / `$0.0012` | **`0` / `0` / `$0.0000`** | **FIXED** (6/6 cache hits) |
| 6b | `reader_profile` run 2 | Dec / VLM delta (CSS/OPF differ) | `0` / `2` (`true`/`true`) | **`0` / `0`** (`true`/`true`) | **FIXED** |
| 6c | `horizontalize_vertical` run 2 | Dec / VLM delta (OPF/CSS differ) | `0` / `1` (`true`/`true`) | **`0` / `0`** (`true`/`true`) | **FIXED** |
| 6d | VLM model cache & isolation | `model-a` repeat / `model-b` delta | `1` / `1` (uncached) | **`0` / `1`** (`vlm_is_cached: true`) | **FIXED** |
| 6e | `PUT /api/config` `"openai"` | HTTP status | **`422`** | **`200`** | **FIXED** |
| 6e | Decisions `base_url` cache isolation | `/alt/decisions/v1` calls delta | **`0`** (collision) | **`4`** (isolated) | **FIXED** (42 cache files) |
| 6e | `gpt-6-luna` / `d1.3` isolation | First / repeat / `d1.3` delta | `6` / `0` / `4` | `6` / `0` / `4` | **PASS** |
| 7a | VLM `429×2` (`Retry-After: 1`) → `200` | Calls / elapsed / gaps / backoff | `4` / `733ms` / `1.1ms` / `false` | **`3` / `3487ms` / `1005, 1003ms` / `true`** | **FIXED** (zero Rung 2 tile cascade!) |
| 7b | Decisions `429×2` (`Retry-After: 1`) → `200` | Calls / elapsed / backoff | `4` / `3633ms` / `true` | `4` / `3864ms` / `true` | **PASS** (`1004.5ms` gap) |
| 7c | VLM `500×2` → `200` | Calls / gaps / repair event | `4` / `1.4ms` / `Rung2` | **`3` / `481, 1152ms` / none** | **FIXED** |
| 7c | VLM `502×2` → `200` | Calls / gaps / repair event | `4` / `1.0ms` / `Rung2` | **`3` / `577, 1209ms` / none** | **FIXED** |
| 7c | VLM `503×2` → `200` | Calls / gaps / backoff / repair | `4` / `1.0ms` / `false` / `Rung2` | **`3` / `423, 887ms` / `true` / none** | **FIXED** |
| 7d | VLM `503` persist (anchored / img-only) | Calls / elapsed | `3` / `2.24s` · `1.16s` | **`9` / `10.93s` · `9.60s`** | Fallback intact; **3× retry amplification** (#2) |
| 7e | VLM hang (`12s > 10s` timeout) | Calls / elapsed | `3` / `31.01s` | **`9` / `95.89s`** | Fallback intact; **3× retry amplification** (#2) |
| 7e | Decisions hang (`4s > 2s` timeout) | Calls / elapsed | `10` / `16.83s` | `10` / `14.82s` | **Unchanged** (4×2 `plan_page` + 2 `tier1`) |
| 7f | VLM malformed JSON persist | Calls / elapsed | `3` / `1.22s` | **`9` / `4.91s`** | Fallback intact; **3× retry amplification** (#2) |
| 7g | VLM empty `choices: []` persist | Calls / elapsed | `3` / `1.32s` | `3` / `0.97s` | **PASS** (non-retryable `TokenBudgetExhausted`) |
| 7h | VLM repetition loop persist | Calls / elapsed | `3` / `1.50s` | **`9` / `5.19s`** | Fallback intact; **3× retry amplification** (#2) |
| 7i | VLM `finish_reason: "length"` once / persist | Calls | `2` / `3` | `2` / `3` | **PASS** (`Rung1` bump+flip / `Rung4`) |
| 7j | VLM `401 Unauthorized` | Calls / elapsed | `1` / `1.41s` | `1` / `0.81s` | **PASS** (fail-fast) |
| 7k | Decisions `401 Unauthorized` | Calls / elapsed | `4` / `4.10s` | **`2` / `1.60s`** | **FIXED** (`tier1_verify` skipped!) |
| 8 | Hygiene (20 jobs + 80 crops) | `.tmp` / `active_jobs` / crops | `0` / `0` / `80/80` | `0` / `0` / `80/80` | **PASS** |
| 8 | Disk usage | `data_dir` / `cache_dir` | `18.93 MB` / `6.13 KB` | **`7.45 MB` / `4.65 KB`** | **IMPROVED** (-60.6% disk) |
| 8 | Memory (RSS) | `baseline -> seq_1 -> seq_12 -> peak` | `10.8 -> 142.3 -> 149.7 -> 319.4 MB` | **`11.1 -> 32.4 -> 132.6 -> 417.3 MB`** | Sequential improved (-77% at `seq_1`); concurrent peak higher (#3) |

---

## Remaining Bugs & Follow-Up Items

1. **P1 — Admission Control TOCTOU Race (`s1b`)**
   - `submit_files_for_client` checks `AdmissionGuard::check_admission`, writes `input.pdf` to disk (`create_job_with_config`), and only afterward calls `register_active_job`. Under 8 simultaneous uploads with `max_concurrent_jobs=2` and `ip_max_concurrent_jobs=2`, **`3` requests returned `201`** (`active_jobs_during_wave1: 3`) instead of `2`. Daily cap (`5`) still held (`[201, 201, 429, 429]` in seq wave).
   - **Fix**: Make check + slot reservation atomic under a single `AdmissionGuard` mutex lock (rollback slot if job creation fails).

2. **P2 — VLM Retry × Recovery Rung Amplification (`7d`, `7e_vlm`, `7f`, `7h`)**
   - Wrapping `transcribe_page` in `with_retry` (`max_attempts: 3`) inside every rung of `transcribe_with_recovery` turned persistent failures into `3 × 3 = 9` calls: `7e_vlm_timeout_hang` climbed from **`31.01s -> 95.89s`**, `7d_503_persist` from `1.16–2.24s -> 9.60–10.93s`, and `7f`/`7h` (malformed JSON / repetition loop, classified as `Transient`) from `3 -> 9` calls (`4.91–5.19s`).
   - **Fix**: Apply `with_retry` strictly on Attempt 0 (or skip retries for Rung 1/2 and non-network parse/loop errors); keep `429`/`503` backoff.

3. **P2 — High Concurrent RSS Peak (`s8`)**
   - While sequential `seq_1` dropped sharply (`142.3 -> 32.4 MB`) and `seq_12` improved (`149.7 -> 132.6 MB`), concurrent waves of 4 jobs spiked RSS to **`417.3 MB`** (vs `319.4 MB` in v0; `+0.2 MB` across 80 crops confirmed `crop_cache` stays capped at 64). Likely allocator retention from 4 simultaneous full-resolution PNG/job structs (`ir`, `drafts`, `plans`, `events`) remaining in `self.jobs` until TTL reap.

4. **P2/P3 — Unchanged from v0**
   - **S3 `SIGKILL` job reload**: `PipelineEngine::new` still does not reload persisted jobs (`/api/jobs` returns `[]`, killed job returns `404`), though expired orphaned dirs are now reaped by TTL (`s5`).
   - **S7 `7e_decisions_timeout_hang`**: Still `10` calls (`14.82s`), because `plan_page` retries `4×/page` and `tier1_verify` runs `1×/page` with no timeout circuit-breaker.
   - **S7 `proxy_score: 100.0` on raster fallback**: `fallback_raster` / `degraded` pages (`7d_image_only`, `7e_vlm`, `7f`, `7g`, `7h`, `7i_persist`, `7j`) still report `proxy_score: 100.0`.
   - **Poppler `26.04.0` `pdftotext -bbox-layout` `std::out_of_range`**: Still logged in `DEBUG` on `s1b`/`s2a` (no longer misroutes `prose_2p.pdf` in `s6a`).

5. **Test-Harness Gap (`s2a` Cancel)**
   - In Cycle 1, Job A populated the new VLM `DiskCache`, so Job B (`vlm_4p.pdf`) finished via cache hit in milliseconds before `POST /api/jobs/{id}/cancel` arrived (`cancel_status: "completed"`, `job_b_emitted_job_failed_on_cancel: false`). Clear `cache_dir` before Job B in `test_system_side_effects.py` to re-exercise mid-flight cancellation end-to-end.
