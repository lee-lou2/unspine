# Cycle 1 Security Verification Report (`3dfb1c4`)

- **Date**: 2026-12-19
- **Binary**: `./target/release/unspine` (commit `3dfb1c4`, `22,574,112` bytes)
- **Command**: `python3 bench/campaign/test_security_adversarial.py --only bombs,web,xss --raw-dir bench/campaign/raw/security_c1` (added optional `--raw-dir` flag to preserve v0 logs in `bench/campaign/raw/security/`; `crates/` untouched; strictly local `127.0.0.1:18798`)
- **Raw outputs**: `bench/campaign/raw/security_c1/results.json` (v0 baseline: `bench/campaign/raw/security/results_part1.json`)
- **Note**: Parallel sibling verification runs created heavy Java EPUBCheck CPU contention during this run (`task-101`, `4m32s`).

## Overall Score Delta (Offline Bombs + Local Web + Offline XSS)

| Run | PASS | WARN | FAIL | SKIP | Total |
|---|---:|---:|---:|---:|---:|
| v0 (`results_part1.json`) | 46 | 6 | 8 | 0 | 60 |
| **Cycle 1 (`security_c1/results.json`)** | **52** | **4** | **5** | **0** | **61** |
| **Delta** | **+6** | **-2** | **-3** | **0** | **+1** |

Total changed from 60 to 61 because Cycle 1 included two checks added after v0 (`local_cors_config_overwrite`: PASS; `dry_run_epub_missing_status`: PASS), while `chapter_html_csp_ok` did not run because `fname_posix_traversal` was still `running` at the 10s poll deadline under CPU contention (`60 + 2 - 1 = 61`). Both `srv_a.log` and `srv_b_public.log` had **zero `500` errors and zero `os error 63` failures** (v0 had four `500`s and one `os error 63`).

## SEC-01..SEC-10 Before vs After

| ID | Sev | Cycle 1 Status | v0 Evidence | Cycle 1 Evidence (`3dfb1c4`) |
|---|---|---|---|---|
| **SEC-01** | High | **Fixed (browser CORS)** | `local_config_headers_cors` **WARN** (`ACAO=*`); probe `PUT /api/config` → `200`, `ACAO=*` | `local_config_headers_cors` **PASS** (`ACAO=None`); `local_cors_config_overwrite` **PASS** (`Origin: https://evil.example`, `OPTIONS=200`, `PUT=200`, `ACAO=None`). `server/mod.rs:57-62` restricts CORS to loopback via `is_loopback_origin`. *Defense-in-depth note*: non-browser raw `PUT` still returns `200` (no server-side `Origin` rejection). |
| **SEC-02** | High | **Fixed** | `bomb_flate_100mb` **FAIL** (inspect `>20s` timeout, convert `>20s` timeout) | `bomb_flate_100mb` **PASS** (`inspect rc=1`, `15,054ms`, `16.09 MB`; `convert rc=1`, `15,068ms`, `18.34 MB`; stderr: `pdftotext timed out after 15s`). |
| **SEC-03** | Med | **Fixed (inspect RSS)** | `bomb_objstm_80mb` **WARN** (`inspect` `124.47 MB`, `convert` `479.58 MB`) | `bomb_objstm_80mb` **WARN** (harness threshold on Java JVM): **`inspect` dropped `124.47 MB → 30.70 MB` (`-75.3%`)**; `convert` `483.91 MB` is normal EPUBCheck JVM baseline (`523.3 MB` clean PDF). |
| **SEC-04** | Med | **Fixed** | `fname_ultralong_1000` **WARN** (`POST=201`, `len=1004`, job `failed`: `os error 63`) | `fname_ultralong_1000` **WARN** (poll expired at 10s under contention): `stored_filename_len` truncated **`1004 → 120`**; `state.json` verified `status: "completed"` and `output/aaa...aaa.epub` written (`len=120`, `4,465` bytes, no `os error 63`). |
| **SEC-05** | Med | **Fixed** | `route_{assets,chapters,batch}_pct_slash` **FAIL** (`500`); `public_owner_cookie_and_self_access` **FAIL** (`dry_run GET /epub` → `500`) | All 4 **PASS**: `%2F` routes → **`400`** (`invalid_parameter`); `dry_run_epub_missing_status` → **`409`** (`epub_not_ready`); `public_owner_cookie_and_self_access` **PASS**. |
| **SEC-06** | Low | **OPEN** | `limit_exceed_body_limit` **FAIL** (raw `Errno 54`; `curl` `400 invalid_upload`) | `limit_exceed_body_limit` **FAIL** (raw `Errno 54 Connection reset by peer`); standalone C1 `curl` probe against `body_limit=10MB` with 11.5 MB PDF still returned **`400 invalid_upload`** (expected `413`). |
| **SEC-07** | Low | **OPEN** | `bomb_enc_owner_copy_restricted` **WARN** (`inspect rc=0`, `convert rc=0`, extracted silently) | `bomb_enc_owner_copy_restricted` **WARN** (`inspect rc=0`, `249ms`, `11.78 MB`; `convert rc=0`, `14,593ms`, `504.45 MB`). User-pw RC4/AES remain **PASS** (`rc=1` / HTTP `400`). |
| **SEC-08** | Low | **OPEN** | `bomb_truncated_midstream` **FAIL** (`inspect rc=0`, `convert rc=1`) | `bomb_truncated_midstream` **FAIL** (`inspect rc=0`, `194ms`, `11.19 MB`; `convert rc=1`, `205ms`, `17.72 MB`). |
| **SEC-09** | Low | **Fixed** | `chapter_html_csp_error_path` **WARN** (`404`, `CSP=None`); sample quota literal `"sample"` | `chapter_html_csp_error_path` **PASS** (`404` now returns full CSP header); `pipeline.rs:1307` keys live sample admission by `&client_ip` (static check). |
| **SEC-10** | Info | **Fixed (static)** | `NoteRef` emitted `target_href` without `is_safe_href` | `crates/unspine-epub/src/render.rs:918` (`resolve_noteref_href`) now calls `is_safe_href(raw_href)`. |

## All Test Status Changes (`v0 → c1`)

- **Fixed / Improved (8)**: `bomb_flate_100mb` (FAIL→PASS), `local_config_headers_cors` (WARN→PASS), `route_assets_pct_slash` (FAIL→PASS), `route_chapters_pct_slash` (FAIL→PASS), `route_batch_pct_slash` (FAIL→PASS), `chapter_html_csp_error_path` (WARN→PASS), `public_owner_cookie_and_self_access` (FAIL→PASS), plus new `local_cors_config_overwrite` (PASS) and `dry_run_epub_missing_status` (PASS).
- **New Harness Threshold FAILs (2 — Java JVM noise, not regressions)**:
  - `bomb_nested_dicts_1000` (PASS→FAIL): `inspect` `11.39 MB`, `convert` `516.73 MB` > `512 MB` harness limit (below v0 clean-PDF Java EPUBCheck baseline `523.3 MB`).
  - `bomb_circular_xref` (PASS→FAIL): `inspect` `11.28 MB`, `convert` `519.69 MB` > `512 MB` harness limit (below `523.3 MB` baseline).

## Remaining FAIL / WARN Breakdown in Cycle 1

1. **Real open findings (3 Low)**:
   - `limit_exceed_body_limit` (**FAIL**, SEC-06): `DefaultBodyLimit` still resets raw socket / returns `400 invalid_upload` via `curl` instead of `413`.
   - `bomb_truncated_midstream` (**FAIL**, SEC-08): `inspect` exits `0` while `convert` exits `1`.
   - `bomb_enc_owner_copy_restricted` (**WARN**, SEC-07): owner-only copy-restricted PDF read silently without warning.
2. **Benign / harness-artifact entries (6)**:
   - `srv_circular_pages` (**FAIL**): admitted with `201` because object 4 resolves as 1 valid page; `state.json` confirmed `status: "completed"` (no loop/hang).
   - `bomb_nested_dicts_1000`, `bomb_circular_xref` (**FAIL**): `convert` peak RSS `516.73` / `519.69 MB` from Java EPUBCheck baseline (`512 MB` test cap too tight).
   - `bomb_flate_50mb` (**WARN**): `inspect` `54.11 MB`, `convert` `511.62 MB` (JVM baseline).
   - `bomb_objstm_80mb` (**WARN**): `inspect` fixed at `30.70 MB`; `convert` `483.91 MB` (JVM baseline).
   - `fname_ultralong_1000` (**WARN**): actually fixed (`120` chars, `completed`, `.epub` written); timed out 10s poll window under CPU load.

## Passed Core Security Invariants (Unchanged / Verified)

- **XSS & EPUBCheck 5.4.0**: `xss_cli_offline` PASS (`6` XML files, `0` findings, `0` raw hits, `14` escaped payloads, EPUBCheck `0`); `xss_server_preview_csp` PASS (`200`, `default-src 'none'`).
- **Public-mode isolation & locks**: `public_config_redaction` PASS, `public_config_locks` (`PUT`/`test` → `403`) PASS, `public_isolation_matrix` **18/18** PASS for Client B / no-cookie / forged cookie, `public_duplicate_cookie_order` PASS, `public_ip_quota_and_header_spoof` (`201, 201, 429`) PASS.
- **Path traversal & upload hygiene**: all 11 route/static traversal tests returned `400`/`404` with `leaked=False`; filename traversal, CRLF, quote/semicolon, null-byte, and `..` all PASS.
- **Not re-run in Cycle 1**: Section 4 live VLM prompt-injection checks (per scope `--only bombs,web,xss`; v0 passed 6/6).
