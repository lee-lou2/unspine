# Cycle 2 Verification Report: System Side-Effects (`c2_verify_system_se`)

- **Date**: 2026-12-19 (KST)
- **Binary**: `./target/release/unspine` (HEAD commit `2cad6b3`)
- **Harness**: [test_system_side_effects.py](../../../bench/campaign/test_system_side_effects.py) (Cycle 2 change: cleared `base / "cache"` before submitting Job B in `s2a` so mid-flight `/cancel` exercises VLM calls instead of hitting Job A's `DiskCache`; Cycle 1 change retained: `7e_vlm_timeout_hang` wait timeout `140s`)
- **Raw Logs Preserved**:
  - v0 baseline: `bench/campaign/raw/system_se_v0/` (`results.json`, `results_s6_cache_key_isolation.json`)
  - Cycle 1 (`3dfb1c4`): `bench/campaign/raw/system_se_c1/results.json`
  - Cycle 2 (`2cad6b3`): `bench/campaign/raw/system_se/results.json`
- **Scope**: Local `127.0.0.1:18799` + mock `127.0.0.1:18801`, zero remote calls, zero edits to `crates/`. Total scenario elapsed: `195.65s (v0) -> 258.16s (C1) -> 173.37s (C2)` (exit `0`, `-32.8%` vs C1).

---

## Cycle 2 Gate Verdicts

| Gate | Target | v0 | Cycle 1 (`3dfb1c4`) | Cycle 2 (`2cad6b3`) | Verdict |
|---|---|---:|---:|---:|---|
| TOCTOU admission (`s1b`) | `<= 2 / 8` admitted (`active_mid <= 2`) | `2 / 6` (`active_mid=2`) | `3 / 5` (`active_mid=3`, **FAIL**) | **`2 / 6` (`active_mid=2`, `pass: true`)** | **PASS (FIXED)** |
| Timeout short-circuit (`7e_vlm`) | No `3×3=9` amplification | `3` calls / `31.01s` | `9` calls / `95.89s` | **`3` calls / `32.82s`** (all `max_tokens=6144`) | **PASS (FIXED)** |
| Persistent 503 short-circuit (`7d`) | No `3×3=9` amplification | `3` / `2.24s · 1.16s` | `9` / `10.93s · 9.60s` | **`3` / `4.56s · 3.30s`** (`short_circuit=upstream_unavailable`) | **PASS (FIXED)** |
| Degraded raster `proxy_score` | `<= 50.0` on all 7 raster/degraded cases | `100.0` (7/7) | `100.0` (7/7) | **`50.0` (7/7)** | **PASS (FIXED)** |

> Note: `7f` (malformed JSON) and `7h` (repetition loop) are classified as transient errors rather than `upstream_unavailable`, so they **still amplify to `3×3=9` VLM calls** (see Remaining Bugs #1).

---

## Full `v0 -> C1 -> C2` Matrix (All 8 Scenarios)

| # | Scenario | Metric | v0 | Cycle 1 (`3dfb1c4`) | Cycle 2 (`2cad6b3`) | Status |
|---|---|---|---:|---:|---:|---|
| 1a | Admission (`ip_max_conc=1`, 8 uploads) | `201 / 429` (`active_after`) | `2 / 6` (`0`) | `1 / 7` (`0`) | `1 / 7` (`0`) | PASS |
| 1b | Admission (`max_conc=2, ip_conc=2, daily=5`) | Wave 1 `201 / 429` (`active_mid`) | `2 / 6` (`2`) | `3 / 5` (`3`) | **`2 / 6` (`2`)** | **FIXED** |
| 1b | Daily quota (`5/day`) | Seq statuses (`active_final`) | `[201,201,201,429]` (`0`) | `[201,201,429,429]` (`0`) | `[201,201,201,429]` (`0`) | PASS |
| 1c | Slot release after VLM `401` | `active_after` / next upload | `0` / `201` | `0` / `201` | `0` / `201` | PASS |
| 1d | Env `UNSPINE_MAX_JOBS_PER_IP_PER_DAY=5` | Observed limit | `10` (ignored) | `5` | `5` | PASS |
| 2a | Pause/Resume (`conc=1`, `vlm_4p`) | `completed_while_paused` / VLM | `1` / `1 -> 1` | `0` / `1 -> 1` | `0` / `1 -> 1` (resumed `4/4`) | PASS |
| 2a | Cancel Job B (`conc=1`, `vlm_4p`) | Final status / pages / calls / `job_failed` | `cancelled` / `1` / `1->1` / `true` | `completed`\* / `4` / cache / `false` | **`cancelled` / `0` / `1->1` / `false`** | **FIXED** |
| 2b | Pause race (`conc=6`, `vlm_4p`) | Calls / pages while paused | `4` / `4` | `0` / `0` | `0` / `0` (resumed `completed`) | PASS |
| 3 | `SIGKILL` crash + restart | `state`/`events`/`budget`/`.tmp`/`spent` | valid / `7/7` / valid / `0` / `$0.00005` | valid / `7/7` / valid / `0` / `$0.00005` | valid / `7/7` / valid / `0` / `$0.00005` | PASS |
| 3 | `SIGKILL` startup visibility | `/api/jobs` len / killed GET / orphan on disk | `0` / `404` / `true` | `0` / `404` / `true` | `0` / `404` / `true` | Unchanged (#3) |
| 4 | Budget cap exhausted (incl. restart) | HTTP / `code` / msg | `429` / `rate_limited` / `$0.00` | `402` / `budget_cap_hit` / `$0.0012/$0.0010` | `402` / `budget_cap_hit` / `$0.0012/$0.0010` | PASS |
| 4 | Budget overshoot (`conc=4`) | VLM calls / spend (vs `$0.0005` / `$0.001`) | `4` / `$0.0024` (4.8× / 2.4×) | `1` / `$0.0006` (1.2× / 0.6×) | `1` / `$0.0006` (1.2× / 0.6×) | PASS |
| 5 | TTL reaper (`UNSPINE_JOB_TTL_SECS=3`) | Reaped at / `GET` / `orphan_reaped` | `60.11s` / `404` / `false` | `9.24s` / `404` / `true` | **`8.59s` / `404` / `true`** | PASS |
| 6a | `preset=fast` (`prose_2p.pdf`) | Dec / VLM / cost | `2` / `2` / `$0.0013` | `0` / `0` / `$0.0` | `0` / `0` / `$0.0` | PASS |
| 6a | `preset=max_accuracy` run1 / run2 | Dec / VLM / cost | `2/2/$0.0013` · `0/2/$0.0012` | `4/2/$0.0014` · `0/0/$0.0` | `4/2/$0.0014` · `0/0/$0.0` | PASS |
| 6b | `reader_profile` run 2 | Dec / VLM delta (CSS/OPF differ) | `0` / `2` (`true`/`true`) | `0` / `0` (`true`/`true`) | `0` / `0` (`true`/`true`, `4704`/`4613B`) | PASS |
| 6c | `horizontalize_vertical` run 2 | Dec / VLM delta (OPF/CSS differ) | `0` / `1` (`true`/`true`) | `0` / `0` (`true`/`true`) | `0` / `0` (`true`/`true`) | PASS |
| 6d | VLM model isolation | `model-a` repeat / `model-b` delta | `1` / `1` (uncached) | `0` / `1` (cached) | `0` / `1` (cached) | PASS |
| 6e | `PUT /api/config` `"openai"` / `open_ai` | HTTP status | `422` / `200` | `200` / `200` | `200` / `200` | PASS |
| 6e | Decisions `base_url` / model isolation | `/alt` delta / `gpt-6-luna` / repeat / `d1.3` | `0` (collision) / `6` / `0` / `4` | `4` / `6` / `0` / `4` (42 files) | `4` / `6` / `0` / `4` (42 files) | PASS |
| 7a | VLM `429×2` (`Retry-After: 1`) → `200` | Calls / ms / gaps / backoff | `4` / `733` / `1.1ms` / `false` | `3` / `3487` / `1005, 1003ms` / `true` | `3` / `3263` / `1005, 1004ms` / `true` | PASS |
| 7b | Decisions `429×2` (`Retry-After: 1`) → `200` | Calls (VLM/Dec) / ms / backoff | `2/4` / `3633` / `true` | `2/4` / `3864` / `true` | `2/4` / `4695` / `true` (`1004.7ms` gap) | PASS |
| 7c | VLM `500×2` → `200` | Calls / ms / gaps | `4` / `993` / `1.4ms` | `3` / `2534` / `481, 1152ms` | `3` / `2761` / `557, 945ms` | PASS |
| 7c | VLM `502×2` → `200` | Calls / ms / gaps | `4` / `1214` / `1.0ms` | `3` / `2731` / `577, 1209ms` | `3` / `2704` / `581, 782ms` | PASS |
| 7c | VLM `503×2` → `200` | Calls / ms / gaps / backoff | `4` / `1073` / `1.0ms` / `false` | `3` / `2474` / `423, 887ms` / `true` | `3` / `2857` / `510, 807ms` / `true` | PASS |
| 7d | VLM `503` persist (anchored) | Calls / ms / `xhtml` len / score | `3` / `2239` / `1439` / `98.82` | `9` / `10932` / `1439` / `98.82` | **`3` / `4557` / `1594` / `98.82`** | **FIXED** |
| 7d | VLM `503` persist (image-only) | Calls / ms / score | `3` / `1165` / `100.0` | `9` / `9602` / `100.0` | **`3` / `3300` / `50.0`** | **FIXED** |
| 7e | VLM hang (`12s > 10s`) | Calls / ms / score | `3` / `31007` / `100.0` | `9` / `95887` / `100.0` | **`3` / `32825` / `50.0`** | **FIXED** |
| 7e | Decisions hang (`4s > 2s`) | Calls (VLM/Dec) / ms | `2/10` / `16835` | `2/10` / `14819` | `2/10` / `16406` | Unchanged (#2) |
| 7f | VLM malformed JSON persist | Calls / ms / score | `3` / `1216` / `100.0` | `9` / `4914` / `100.0` | **`9` / `5626` / `50.0`** | Score FIXED; **`3×3` remains** (#1) |
| 7g | VLM empty `choices: []` persist | Calls / ms / score | `3` / `1319` / `100.0` | `3` / `973` / `100.0` | **`3` / `1876` / `50.0`** | **FIXED** |
| 7h | VLM repetition loop persist | Calls / ms / score | `3` / `1503` / `100.0` | `9` / `5185` / `100.0` | **`9` / `5782` / `50.0`** | Score FIXED; **`3×3` remains** (#1) |
| 7i | VLM `length` once (anchored) | Calls / ms / Rung 1 `max_tokens` / score | `2` / `2653` / `12288` / `98.70` | `2` / `1901` / `12288` / `98.70` | `2` / `3382` / **`14336`** / `98.70` | PASS |
| 7i | VLM `length` persist (image-only) | Calls / ms / Rung 1 `max_tokens` / score | `3` / `1584` / `12288` / `100.0` | `3` / `976` / `12288` / `100.0` | **`3` / `1772` / `14336` / `50.0`** | **FIXED** |
| 7j | VLM `401 Unauthorized` | Calls / ms / score | `1` / `1410` / `100.0` | `1` / `807` / `100.0` | **`1` / `1278` / `50.0`** | **FIXED** |
| 7k | Decisions `401 Unauthorized` | Calls (VLM/Dec) / ms | `2/4` / `4099` | `2/2` / `1600` | `2/2` / `3066` | PASS |
| 8 | Hygiene (20 jobs + 80 crops) | `.tmp` / `active_jobs` / crops | `0` / `0` / `80/80` | `0` / `0` / `80/80` | `0` / `0` / `80/80` | PASS |
| 8 | Disk usage | `data_dir` / `cache_dir` | `18.93 MB` / `6.13 KB` | `7.45 MB` / `4.65 KB` | `7.45 MB` / `4.65 KB` | PASS |
| 8 | Memory (RSS) | `base -> seq_1 -> seq_12 -> conc_w2 -> peak` | `10.8 -> 142.3 -> 149.7 -> 319.2 -> 319.4 MB` | `11.1 -> 32.4 -> 132.6 -> 417.1 -> 417.3 MB` | **`11.1 -> 32.4 -> 133.1 -> 245.2 -> 245.4 MB`** | **IMPROVED** (`-41.2%` vs C1) |

\*In Cycle 1, `s2a` Job B hit Job A's newly cached VLM entry before `/cancel` landed; Cycle 2 cleared `cache/` before Job B, confirming end-to-end mid-flight cancellation (`job_b_event_kinds` ends at `page_transcribed`, zero `job_failed` emitted, `active_jobs_after_b: 0`).

**Scenario timings (`s1..s8`)**: `s1 5.05s` · `s2 12.26s` · `s3 1.79s` · `s4 4.59s` · `s5 8.60s` · `s6 25.35s` · `s7 96.38s` · `s8 19.35s`.

**Notable secondary Cycle 2 observations**:
- `7d_vlm_503_persist_anchored` native fallback EPUB XHTML length grew `1439 -> 1594` chars (`proxy_score: 98.82`), preserving more anchored text.
- Rung 1 retry `max_tokens` bump changed from `12288` (v0/C1) to `14336` (C2) across `7f`, `7g`, `7h`, and `7i`.
- `s8` RSS across 80 crop requests grew only `+0.23 MB` (`251072 -> 251312 KB`), and `rss_growth_per_job_kb` dropped `20795.2 -> 11997.6 KB` (`-42.3%` vs C1, `-24.1%` vs v0).

---

## Remaining Bugs & Open Items

1. **P2 — `7f` (malformed JSON) & `7h` (repetition loop) still amplify `3×3=9` VLM calls**
   - `7f_vlm_malformed_json_persist`: `9` calls (`5625.6ms`, `max_tokens: [6144×3, 14336×3, 8192×3]`) vs v0 `3` calls (`1215.9ms`).
   - `7h_vlm_repetition_loop_persist`: `9` calls (`5781.5ms`, `max_tokens: [6144×3, 14336×3, 8192×3]`) vs v0 `3` calls (`1502.8ms`).
   - Cause: both errors are classified as `transient network or upstream error` and are not short-circuited by `short_circuit=upstream_unavailable`.
   - Fix: distinguish parse/loop failures from network/5xx errors or disable `with_retry` inside recovery rungs 1/2.

2. **P2 — `7e_decisions_timeout_hang` unchanged (`10` calls / `16.41s`)**
   - Still executes `4×2` `plan_page` attempts plus `2` `tier1_verify` calls with no timeout circuit-breaker.

3. **P2/P3 — `s3` `SIGKILL` startup job reload unchanged**
   - `PipelineEngine::new` still starts with `/api/jobs` empty and returns `404` for the killed job (`orphaned_job_dir_still_on_disk: true` immediately after restart), though expired orphaned dirs are reaped by TTL (`s5`).

4. **P3 — Poppler `26.04.0` `pdftotext -bbox-layout` `std::out_of_range` in `DEBUG` logs**
   - Still logged in `s1_default_ip_conc`, `s1_global_conc_2`, `s2_default_conc`, and `s4_budget_overshoot` (does not affect `s6a` `prose_2p.pdf` fast-path routing).
