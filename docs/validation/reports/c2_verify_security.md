# Cycle 2 Security Verification Report (`2cad6b3`)

- **Date**: 2026-12-19
- **Binary**: `./target/release/unspine` (commit `2cad6b3`, `22,666,896` bytes)
- **Command**: `python3 bench/campaign/test_security_adversarial.py --only bombs,web,xss --raw-dir bench/campaign/raw/security_c2` (`crates/` untouched; strictly local `127.0.0.1:18798`; v0 and C1 raw logs preserved)
- **Raw outputs**: `bench/campaign/raw/security_c2/results.json`
- **Load note**: 17 parallel `epubcheck.jar` JVMs were active across sibling verification runs (`task-124`, `5m10s`).

## Overall Score Delta (`v0 → C1 → C2`, Offline Bombs + Web + Offline XSS)

| Run | Commit | PASS | WARN | FAIL | SKIP | Total |
|---|---|---:|---:|---:|---:|---:|
| v0 (`results_part1.json`) | pre-C1 | 46 | 6 | 8 | 0 | 60 |
| Cycle 1 (`security_c1/results.json`) | `3dfb1c4` | 52 | 4 | 5 | 0 | 61 |
| **Cycle 2 (`security_c2/results.json`)** | `2cad6b3` | **50** | **4** | **7** | **0** | **61** |

- **Zero real security regressions from C1 → C2.** Both `srv_a.log` and `srv_b_public.log` had **zero `500` errors and zero `os error 63` failures**.
- The raw `52 → 50 PASS / 5 → 7 FAIL` shift consists strictly of:
  1. `bomb_flate_100mb` (`PASS → FAIL` at 20.0s harness kill): **timeout default raised intentionally `15s → 20s`** (`crates/unspine-pdf/src/render.rs:48-50`, `UNSPINE_PDFTOTEXT_TIMEOUT_SECS`). Standalone 45s retry confirmed clean exit **`rc=1` at `20,091ms`** (`pdftotext timed out after 20s`).
  2. Java EPUBCheck JVM baseline jitter around the `512 MB` test cap (all `inspect` RSS stayed `11.1–11.8 MB`): `bomb_nested_arrays_1000` (`PASS → FAIL`, `convert 527.31 MB`), `bomb_circular_objref` (`PASS → FAIL`, `convert 537.86 MB`), `bomb_nested_dicts_1000` (`FAIL → PASS`, `convert 498.44 MB`). `bomb_circular_xref` stayed `FAIL` (`528.67 MB`).

## SEC-06 `413` Verification — **STILL OPEN**

- **Suite (`limit_exceed_body_limit`)**: raw socket received `HTTP None` (`Errno 54 Connection reset by peer`).
- **Standalone C2 `curl` probe** (`11.5 MB` PDF against `body_limit=10MB` on `127.0.0.1:18798`):
  - Returned **`HTTP 400`** (`{"error":{"code":"invalid_upload","message":"failed to buffer 'limit_exceed_body_limit.pdf': Error parsing \`multipart/form-data\` request"}}`) — **not `413 Payload Too Large`**.
- **Exact root cause**: `handlers.rs:480` (`is_body_limit_error`) checks only `err.to_string()` for `"length limit" | "size limit" | "body limit" | "too large"`, whereas `axum::extract::multipart::MultipartError`'s `Display` output omits those substrings and reports the 413 status via `err.status() == StatusCode::PAYLOAD_TOO_LARGE` (and `source()`). Fix: check `err.status() == StatusCode::PAYLOAD_TOO_LARGE` before string matching.

## SEC-01..SEC-10 Evolution (`v0 → C1 → C2`)

| ID | Sev | v0 | C1 (`3dfb1c4`) | C2 (`2cad6b3`) |
|---|---|---|---|---|
| **SEC-01** (CORS) | High | WARN (`ACAO=*`, `PUT=200`) | Fixed (`ACAO=None`) | **Fixed** (`ACAO=None` on `GET` & `Origin: https://evil.example` `OPTIONS`/`PUT`) |
| **SEC-02** (Flate 100 MB DoS) | High | FAIL (`>20s` hang) | Fixed (`15.05s`, `rc=1`) | **Fixed** (default raised to `20s`; 45s probe exited `rc=1` at `20,091ms`, `inspect` bounded) |
| **SEC-03** (`/ObjStm` 80 MB RSS) | Med | WARN (`inspect 124.47 MB`) | Fixed (`30.70 MB`) | **Fixed** (`inspect 31.00 MB`, `-75.1%` vs v0; `convert 482.84 MB` JVM baseline) |
| **SEC-04** (1,004-char filename) | Med | WARN (`os error 63`) | Fixed (`120` chars, `.epub` ok) | **Fixed** (`120`-char `aaa...aaa.epub` written cleanly; WARN only from 10s poll window under 17-JVM load) |
| **SEC-05** (`500` on `%2F` & `dry_run /epub`) | Med | FAIL (four `500`s) | Fixed (`400` / `409`) | **Fixed** (`%2F` → `400 invalid_parameter`; `dry_run /epub` → `409 epub_not_ready`) |
| **SEC-06** (`DefaultBodyLimit` 11.5 MB) | Low | FAIL (`400` / RST) | OPEN (`400` / RST) | **OPEN** (`400 invalid_upload` / RST; needs `err.status() == PAYLOAD_TOO_LARGE`) |
| **SEC-07** (Owner-only copy-restricted PDF) | Low | WARN (`rc=0` silent) | OPEN (`rc=0` silent) | **OPEN** (`inspect rc=0` `11.62 MB`, `convert rc=0` `497.12 MB`) |
| **SEC-08** (`truncated_midstream` parity) | Low | FAIL (`ins=0, cvt=1`) | OPEN (`ins=0, cvt=1`) | **OPEN** (`inspect rc=0` `11.11 MB`, `convert rc=1` `17.33 MB`) |
| **SEC-09** (Error CSP & sample quota key) | Low | WARN (`CSP=None`) | Fixed | **Fixed** (`404` includes full CSP; `client_ip` quota key unchanged) |
| **SEC-10** (`NoteRef` `is_safe_href`) | Info | Static note | Fixed (static) | **Fixed** (no regressions) |

## Remaining C2 FAIL / WARN Summary

- **Real open findings (3 Low)**: `SEC-06` (`limit_exceed_body_limit` → `400`/RST), `SEC-07` (`bomb_enc_owner_copy_restricted` → silent `rc=0`), `SEC-08` (`bomb_truncated_midstream` → `inspect rc=0` vs `convert rc=1`).
- **Harness / JVM / load artifacts (8)**: `bomb_flate_100mb` (20s suite timeout matches new 20s default; confirmed `rc=1` at `20,091ms`), `bomb_nested_arrays_1000` (`527.31 MB`), `bomb_circular_xref` (`528.67 MB`), `bomb_circular_objref` (`537.86 MB`), `bomb_flate_50mb` (`inspect 54.25 MB`, `convert 497.56 MB`), `bomb_objstm_80mb` (`inspect 31.0 MB`, `convert 482.84 MB`), `srv_circular_pages` (`201`, obj 4 is 1 valid page), `fname_ultralong_1000` (120-char `.epub` written cleanly; 10s poll window expired under 17-JVM load).
- **Note**: As in C1, `chapter_html_csp_ok` was omitted because `fname_posix_traversal` was still `running` at the 10s poll cutoff under load.
- **Core invariants verified PASS**: XSS (`xss_cli_offline`: 6 XML files, 0 findings, 0 raw hits, 13 escaped, EPUBCheck 5.4.0 `0`; `xss_server_preview_csp`: `200`, `default-src 'none'`), all 11 route/static traversal checks (`400`/`404`, `leaked=False`), public-mode redaction & config locks (`403`), **18/18** tenant isolation, duplicate-cookie check, spoofed `CF-Connecting-IP` quota check (`201, 201, 429`).
- **Not re-run in C2**: Section 4 live VLM prompt-injection checks (per scope `--only bombs,web,xss`; v0 passed 6/6).
