#!/usr/bin/env python3
"""End-to-End Poppler DoS & OOM Resilience Proof for P1-4 against the REAL
compiled `./target/release/unspine serve` binary (public mode).

Synthesizes and uploads all 4 attack PDFs to `POST /api/jobs` (both `dry_run=true`
and normal mode):
  - Attack 1: `q\\n` x 16,777,216 (~33 KB compressed, 32 MiB decompressed)
  - Attack 2: 4096-byte font key + `() Tj` x 499,000 (~9 KB compressed)
  - Attack 3: Giant `/MediaBox [0 0 1000000 1000000]` (Poppler pixel explosion)
  - Attack 4a: 32-deep nested Form XObject chain (`F1 -> F2 -> ... -> F32`)
  - Attack 4b: Cyclic self-referencing Form XObject (`F1 -> F1`)

Verifies for every attack:
  1. Server process stays ALIVE (identical PID, zero crash/OOM, bounded RSS).
  2. Attack upload is cleanly rejected (`HTTP 400`, `error.code == "invalid_file"`)
     before entering the job queue or spawning runaway Poppler.
  3. `GET /api/health` returns `200 OK` immediately after all attacks.
  4. Uploading a normal real PDF (`dry_run=true`) AND converting a normal PDF to
     EPUB via `--replay` (plus live server sample replay) succeed immediately after
     all attacks, with EPUBCheck 0 errors (when epubcheck jar/CLI is provided).

Zero LLM API calls (`$0.00`).
"""

from __future__ import annotations

import argparse
import http.client
import json
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import urllib.parse
import zlib
from pathlib import Path
from typing import Any

REPO_ROOT = Path(__file__).resolve().parents[2]
DEFAULT_BIN = REPO_ROOT / "target" / "release" / "unspine"


def make_raw_pdf(objects: list[bytes]) -> bytes:
    out = bytearray(b"%PDF-1.4\n")
    offs = [0]
    for idx, body in enumerate(objects, start=1):
        offs.append(len(out))
        out.extend(f"{idx} 0 obj\n".encode("ascii"))
        out.extend(body)
        out.extend(b"\nendobj\n")
    xref_off = len(out)
    out.extend(f"xref\n0 {len(objects) + 1}\n0000000000 65535 f \n".encode("ascii"))
    for off in offs[1:]:
        out.extend(f"{off:010d} 00000 n \n".encode("ascii"))
    out.extend(
        f"trailer\n<< /Size {len(objects) + 1} /Root 1 0 R >>\n"
        f"startxref\n{xref_off}\n%%EOF\n".encode("ascii")
    )
    return bytes(out)


def build_attack_pdfs() -> list[tuple[str, str, bytes]]:
    attacks: list[tuple[str, str, bytes]] = []

    # Attack 1: q\n x 16,777,216 (~33 KB compressed, 32 MiB decompressed content stream bomb)
    raw_q = b"q\n" * (16 * 1024 * 1024)
    assert len(raw_q) == 32 * 1024 * 1024
    z_q = zlib.compress(raw_q, level=9)
    pdf_q = make_raw_pdf([
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>",
        f"<< /Length {len(z_q)} /Filter /FlateDecode >>\nstream\n".encode("ascii")
        + z_q
        + b"\nendstream",
    ])
    attacks.append(("attack1_q_16m_32mib", "q_bomb.pdf", pdf_q))

    # Attack 2: 4096-byte font key + () Tj x 499,000 (~9 KB compressed text-op flood)
    font_key = b"F" * 4096
    raw_tj = b"BT\n/" + font_key + b" 12 Tf\n" + (b"() Tj\n" * 499_000) + b"ET\n"
    z_tj = zlib.compress(raw_tj, level=9)
    pdf_tj = make_raw_pdf([
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R "
        b"/Resources << /Font << /" + font_key + b" 5 0 R >> >> >>",
        f"<< /Length {len(z_tj)} /Filter /FlateDecode >>\nstream\n".encode("ascii")
        + z_tj
        + b"\nendstream",
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    ])
    attacks.append(("attack2_font4kb_499k_tj", "font_tj_flood.pdf", pdf_tj))

    # Attack 3: Giant /MediaBox [0 0 1000000 1000000] (Poppler render pixel explosion)
    pdf_mbox = make_raw_pdf([
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 1000000 1000000] "
        b"/Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>",
        b"<< /Length 42 >>\nstream\nBT /F1 24 Tf 100 100 Td (Huge page) Tj ET\nendstream",
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    ])
    attacks.append(("attack3_giant_mediabox_1m", "giant_mediabox.pdf", pdf_mbox))

    # Attack 4a: 32-deep nested Form XObject chain
    deep_objs: list[bytes] = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] "
        b"/Resources << /XObject << /F1 5 0 R >> >> /Contents 4 0 R >>",
        b"<< /Length 6 >>\nstream\n/F1 Do\nendstream",
    ]
    for i in range(1, 33):
        if i < 32:
            body = f"/F{i + 1} Do".encode("ascii")
            deep_objs.append(
                f"<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] "
                f"/Resources << /XObject << /F{i + 1} {5 + i} 0 R >> >> "
                f"/Length {len(body)} >>\nstream\n".encode("ascii")
                + body
                + b"\nendstream"
            )
        else:
            body = b"0 0 10 10 re f"
            deep_objs.append(
                f"<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] "
                f"/Length {len(body)} >>\nstream\n".encode("ascii")
                + body
                + b"\nendstream"
            )
    attacks.append(("attack4a_nested_form_32", "nested_form_32.pdf", make_raw_pdf(deep_objs)))

    # Attack 4b: Cyclic self-referencing Form XObject
    pdf_cyc = make_raw_pdf([
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] "
        b"/Resources << /XObject << /F1 5 0 R >> >> /Contents 4 0 R >>",
        b"<< /Length 6 >>\nstream\n/F1 Do\nendstream",
        b"<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] "
        b"/Resources << /XObject << /F1 5 0 R >> >> /Length 6 >>\nstream\n/F1 Do\nendstream",
    ])
    attacks.append(("attack4b_cyclic_form_self", "cyclic_form.pdf", pdf_cyc))

    return attacks


def build_clean_normal_pdf() -> bytes:
    stream = (
        b"BT\n/F1 18 Tf\n72 720 Td\n(Chapter 1: Post-Attack Verification) Tj\n"
        b"/F1 12 Tf\n0 -28 Td\n(This normal document verifies the server remains healthy.) Tj\n"
        b"0 -18 Td\n(Poppler limits and structural preflight leave valid PDFs intact.) Tj\nET\n"
    )
    return make_raw_pdf([
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] "
        b"/Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>",
        f"<< /Length {len(stream)} >>\nstream\n".encode("ascii") + stream + b"\nendstream",
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    ])


def pick_ephemeral_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        return int(s.getsockname()[1])


def get_rss_mib(pid: int) -> float:
    try:
        out = subprocess.check_output(
            ["ps", "-o", "rss=", "-p", str(pid)],
            stderr=subprocess.DEVNULL,
            timeout=5,
        )
        kib = int(out.decode().strip())
        return round(kib / 1024.0, 2)
    except Exception:
        return -1.0


def count_child_poppler_procs(parent_pid: int) -> int:
    try:
        out = subprocess.check_output(
            ["ps", "-o", "pid=,ppid=,comm="],
            stderr=subprocess.DEVNULL,
            timeout=5,
        ).decode(errors="ignore")
        cnt = 0
        for line in out.splitlines():
            parts = line.split(None, 2)
            if len(parts) == 3 and int(parts[1]) == parent_pid:
                comm = parts[2].lower()
                if any(p in comm for p in ("pdftotext", "pdftoppm", "pdfinfo", "pdfimages")):
                    cnt += 1
        return cnt
    except Exception:
        return 0


def http_request(
    port: int,
    method: str,
    path: str,
    body: bytes | None = None,
    headers: dict[str, str] | None = None,
    timeout: float = 20.0,
) -> tuple[int, dict[str, str], bytes]:
    conn = http.client.HTTPConnection("127.0.0.1", port, timeout=timeout)
    try:
        conn.request(method, path, body=body, headers=headers or {})
        resp = conn.getresponse()
        data = resp.read()
        hdrs = {k.lower(): v for k, v in resp.getheaders()}
        return resp.status, hdrs, data
    finally:
        conn.close()


def upload_multipart_pdf(
    port: int,
    path: str,
    filename: str,
    pdf_bytes: bytes,
    cookie: str | None = None,
) -> tuple[int, dict[str, str], dict[str, Any], float]:
    boundary = "----UnspineP14E2EBoundary"
    body = (
        f"--{boundary}\r\n"
        f'Content-Disposition: form-data; name="files[]"; filename="{filename}"\r\n'
        f"Content-Type: application/pdf\r\n\r\n"
    ).encode("utf-8") + pdf_bytes + f"\r\n--{boundary}--\r\n".encode("utf-8")
    headers = {
        "Content-Type": f"multipart/form-data; boundary={boundary}",
        "Content-Length": str(len(body)),
    }
    if cookie:
        headers["Cookie"] = cookie
    t0 = time.monotonic()
    status, resp_hdrs, raw = http_request(port, "POST", path, body=body, headers=headers)
    elapsed_ms = round((time.monotonic() - t0) * 1000.0, 1)
    try:
        parsed = json.loads(raw.decode("utf-8"))
    except Exception:
        parsed = {"raw": raw.decode("utf-8", errors="replace")[:300]}
    return status, resp_hdrs, parsed, elapsed_ms


def run_epubcheck(epub_path: Path, jar_path: Path | None) -> tuple[bool, str]:
    if jar_path and jar_path.is_file():
        cmd = ["java", "-jar", str(jar_path), str(epub_path)]
    elif shutil.which("epubcheck"):
        cmd = ["epubcheck", str(epub_path)]
    else:
        return False, "epubcheck not found"
    proc = subprocess.run(cmd, capture_output=True, text=True, timeout=60)
    combined = (proc.stdout + "\n" + proc.stderr).strip()
    return proc.returncode == 0, combined


def wait_for_job_terminal(
    port: int,
    job_id: str,
    cookie: str | None,
    timeout_s: float = 30.0,
) -> dict[str, Any]:
    headers = {"Cookie": cookie} if cookie else {}
    deadline = time.monotonic() + timeout_s
    last: dict[str, Any] = {}
    while time.monotonic() < deadline:
        status, _, raw = http_request(port, "GET", f"/api/jobs/{job_id}", headers=headers)
        if status == 200:
            last = json.loads(raw.decode("utf-8"))
            if last.get("status") in ("completed", "failed", "cancelled"):
                return last
        time.sleep(0.1)
    return last


def main() -> int:
    parser = argparse.ArgumentParser(description="P1-4 Poppler DoS E2E proof against real unspine serve binary")
    parser.add_argument("--bin", type=Path, default=DEFAULT_BIN, help="Path to compiled release unspine binary")
    parser.add_argument("--real-pdf", type=Path, default=None, help="Optional path to a real PDF for post-attack dry_run/replay")
    parser.add_argument("--epubcheck-jar", type=Path, default=None, help="Optional path to epubcheck.jar")
    args = parser.parse_args()

    bin_path: Path = args.bin
    if not bin_path.is_file():
        print(f"ERROR: compiled binary not found at {bin_path}; run `cargo build --release` first", file=sys.stderr)
        return 2

    epubcheck_jar = args.epubcheck_jar
    if epubcheck_jar is None:
        env_jar = os.environ.get("EPUBCHECK_JAR")
        if env_jar:
            epubcheck_jar = Path(env_jar)
        else:
            cand = REPO_ROOT / "bench" / ".tools" / "epubcheck" / "epubcheck.jar"
            if cand.is_file():
                epubcheck_jar = cand

    port = pick_ephemeral_port()
    with tempfile.TemporaryDirectory(prefix="unspine_p1_4_e2e_") as td:
        work = Path(td)
        data_dir = work / "jobs"
        cache_dir = work / "cache"
        data_dir.mkdir()
        cache_dir.mkdir()

        env = {
            k: v
            for k, v in os.environ.items()
            if not k.startswith("UNSPINE_")
            and k not in ("OPENAI_API_KEY", "LIQUID_API_KEY", "ANTHROPIC_API_KEY")
        }
        env.update({
            "UNSPINE_PUBLIC_MODE": "true",
            "UNSPINE_DATA_DIR": str(data_dir),
            "UNSPINE_CACHE_DIR": str(cache_dir),
            "UNSPINE_DECISIONS_PROVIDER": "none",
            "UNSPINE_HITL_MODE": "auto",
            "UNSPINE_POPPLER_MAX_MEM_MB": "768",
            "UNSPINE_MAX_POPPLER_PROCS": "2",
            "UNSPINE_MAX_PAGES_PER_PDF": "80",
            "UNSPINE_IP_MAX_JOBS_PER_DAY": "10",
            "UNSPINE_MAX_FREE_JOBS_PER_IP_PER_DAY": "20",
        })

        server_log = work / "server.log"
        log_fh = server_log.open("wb")
        proc = subprocess.Popen(
            [str(bin_path), "serve", "--host", "127.0.0.1", "--port", str(port)],
            env=env,
            stdout=log_fh,
            stderr=subprocess.STDOUT,
        )
        server_pid = proc.pid
        peak_rss_mib = 0.0

        def sample_rss() -> float:
            nonlocal peak_rss_mib
            cur = get_rss_mib(server_pid)
            if cur > peak_rss_mib:
                peak_rss_mib = cur
            return cur

        try:
            # Wait for /api/health
            ready = False
            for _ in range(100):
                if proc.poll() is not None:
                    log_fh.flush()
                    tail = server_log.read_text(errors="ignore")[-400:]
                    raise RuntimeError(f"server exited early rc={proc.returncode}: {tail}")
                try:
                    st, _, _ = http_request(port, "GET", "/api/health", timeout=2.0)
                    if st == 200:
                        ready = True
                        break
                except Exception:
                    pass
                time.sleep(0.05)
            if not ready:
                raise RuntimeError("server failed to become healthy within 5s")

            start_rss = sample_rss()
            print(f"[SERVER] Started REAL binary {bin_path} | PID={server_pid} | port={port} | initial RSS={start_rss:.2f} MiB")

            attacks = build_attack_pdfs()
            results: list[dict[str, Any]] = []
            failures: list[str] = []

            for attack_id, filename, pdf_bytes in attacks:
                for mode_label, query_path in (("dry_run", "/api/jobs?dry_run=true"), ("normal", "/api/jobs")):
                    status, _, payload, elapsed_ms = upload_multipart_pdf(port, query_path, filename, pdf_bytes)
                    alive = proc.poll() is None
                    rss = sample_rss()
                    poppler_children = count_child_poppler_procs(server_pid)
                    err_code = payload.get("error", {}).get("code")
                    err_msg = payload.get("error", {}).get("message", "")
                    ok = alive and status == 400 and err_code == "invalid_file" and poppler_children == 0
                    row = {
                        "attack": attack_id,
                        "mode": mode_label,
                        "pdf_bytes": len(pdf_bytes),
                        "http_status": status,
                        "error_code": err_code,
                        "elapsed_ms": elapsed_ms,
                        "server_pid": server_pid,
                        "server_alive": alive,
                        "server_rss_mib": rss,
                        "poppler_children": poppler_children,
                        "ok": ok,
                    }
                    results.append(row)
                    print(
                        f"  [{('PASS' if ok else 'FAIL')}] {attack_id:<26} ({mode_label:<7}) "
                        f"size={len(pdf_bytes):>6}B -> HTTP {status} code={err_code} "
                        f"in {elapsed_ms:>6.1f}ms | PID={server_pid} alive={alive} RSS={rss:.2f}MiB poppler={poppler_children}"
                    )
                    if not ok:
                        failures.append(f"{attack_id} ({mode_label}): HTTP {status}, code={err_code}, alive={alive}, msg={err_msg[:120]}")

            # Health check immediately after all attacks
            h_status, _, h_body = http_request(port, "GET", "/api/health")
            h_alive = proc.poll() is None
            h_rss = sample_rss()
            print(f"[HEALTH] Post-attack GET /api/health -> HTTP {h_status} | PID={server_pid} alive={h_alive} | RSS={h_rss:.2f} MiB | body={h_body.decode(errors='ignore')}")
            if h_status != 200 or not h_alive:
                failures.append(f"post-attack health failed: HTTP {h_status}, alive={h_alive}")

            # Normal real PDF dry_run upload right after all 4 attacks
            if args.real_pdf and args.real_pdf.is_file():
                normal_pdf_path = args.real_pdf
                normal_bytes = normal_pdf_path.read_bytes()
                normal_name = normal_pdf_path.name
            else:
                normal_pdf_path = work / "normal_post_attack.pdf"
                normal_bytes = build_clean_normal_pdf()
                normal_pdf_path.write_bytes(normal_bytes)
                normal_name = normal_pdf_path.name

            st_ok, hdrs_ok, body_ok, ms_ok = upload_multipart_pdf(
                port, "/api/jobs?dry_run=true", normal_name, normal_bytes
            )
            cookie_val = hdrs_ok.get("set-cookie", "").split(";", 1)[0] or None
            if st_ok != 201:
                failures.append(f"post-attack normal PDF dry_run upload failed: HTTP {st_ok} {body_ok}")
                print(f"  [FAIL] normal dry_run upload: HTTP {st_ok} {body_ok}")
            else:
                job_id = body_ok["jobs"][0]["job_id"]
                snap = wait_for_job_terminal(port, job_id, cookie_val, timeout_s=30.0)
                n_rss = sample_rss()
                dry_ok = snap.get("status") == "completed" and snap.get("total_pages", 0) >= 1
                print(
                    f"  [{('PASS' if dry_ok else 'FAIL')}] post-attack normal PDF dry_run ({normal_name}): "
                    f"HTTP {st_ok} ({ms_ok:.1f}ms) -> status={snap.get('status')} pages={snap.get('total_pages')} RSS={n_rss:.2f}MiB"
                )
                if not dry_ok:
                    failures.append(f"post-attack normal PDF dry_run did not complete: {snap}")

            # Full replay EPUB conversion + EPUBCheck 0 errors right after all attacks
            st_smp, _, raw_smp = http_request(port, "GET", "/api/samples")
            samples = json.loads(raw_smp.decode("utf-8")) if st_smp == 200 else []
            epub_path = work / "post_attack_replay.epub"
            epub_source = ""
            if samples:
                sid = samples[0]["id"]
                req_body = json.dumps({"sample_id": sid, "mode": "replay"}).encode("utf-8")
                hdrs = {"Content-Type": "application/json"}
                if cookie_val:
                    hdrs["Cookie"] = cookie_val
                st_sub, sub_hdrs, raw_sub = http_request(port, "POST", "/api/samples", body=req_body, headers=hdrs)
                if not cookie_val and "set-cookie" in sub_hdrs:
                    cookie_val = sub_hdrs["set-cookie"].split(";", 1)[0]
                if st_sub == 201:
                    s_job = json.loads(raw_sub.decode("utf-8"))["job_id"]
                    s_snap = wait_for_job_terminal(port, s_job, cookie_val, timeout_s=30.0)
                    if s_snap.get("status") == "completed":
                        dl_hdrs = {"Cookie": cookie_val} if cookie_val else {}
                        st_ep, _, ep_bytes = http_request(port, "GET", f"/api/jobs/{s_job}/epub", headers=dl_hdrs)
                        if st_ep == 200 and ep_bytes[:2] == b"PK":
                            epub_path.write_bytes(ep_bytes)
                            epub_source = f"server sample replay ({sid})"
            if not epub_path.is_file():
                # Fallback to CLI convert --replay on the normal PDF
                cvt = subprocess.run(
                    [str(bin_path), "convert", str(normal_pdf_path), "-o", str(epub_path), "--replay"],
                    env=env,
                    capture_output=True,
                    text=True,
                    timeout=30,
                )
                if cvt.returncode != 0 or not epub_path.is_file():
                    failures.append(f"post-attack replay EPUB conversion failed: rc={cvt.returncode} {cvt.stderr[:200]}")
                else:
                    epub_source = f"CLI convert --replay ({normal_name})"

            if epub_path.is_file():
                ep_size = epub_path.stat().st_size
                ec_ok, ec_out = run_epubcheck(epub_path, epubcheck_jar)
                print(
                    f"  [{('PASS' if ec_ok else 'WARN')}] post-attack EPUB ({epub_source}, {ep_size} bytes) "
                    f"| EPUBCheck: {'0 errors (PASS)' if ec_ok else ec_out[:120]}"
                )
                if not ec_ok and (epubcheck_jar is not None or shutil.which("epubcheck")):
                    failures.append(f"EPUBCheck failed: {ec_out[:200]}")

            final_alive = proc.poll() is None
            sample_rss()
            print(
                f"[SUMMARY] PID={server_pid} alive={final_alive} | "
                f"peak_server_RSS={peak_rss_mib:.2f} MiB | "
                f"attacks_checked={len(results)} | failures={len(failures)}"
            )
            if not final_alive:
                failures.append(f"server died with rc={proc.returncode}")
            if peak_rss_mib > 256.0:
                failures.append(f"server peak RSS {peak_rss_mib:.2f} MiB exceeded 256 MiB bound")

            if failures:
                print("FAILURES:", file=sys.stderr)
                for f in failures:
                    print(f"  - {f}", file=sys.stderr)
                return 1
            return 0
        finally:
            if proc.poll() is None:
                proc.terminate()
                try:
                    proc.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    proc.kill()
                    proc.wait(timeout=5)
            log_fh.close()


if __name__ == "__main__":
    raise SystemExit(main())
