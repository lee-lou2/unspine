#!/usr/bin/env python3
"""Run local 2026 PDF-parsing / PDF-to-EPUB baselines, unspine, and raw VLM ablation.

Pure Python stdlib (no extra dependencies). Writes sanitized provenance to:
  bench/results/<run_id>/manifest.json
  bench/results/<run_id>/runs.jsonl
  bench/results/<run_id>/outputs/<tool>/<split>/<doc_id>/...

Never prints, logs, or writes API keys or private endpoint URLs.
Never drops crashed, timed-out, or empty outputs from runs.jsonl.
"""

from __future__ import annotations

import argparse
import base64
import datetime as dt
import hashlib
import json
import os
import pathlib
import platform
import re
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.parse
import urllib.request
from typing import Any

SCRIPT_DIR = pathlib.Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parent
EPUBCHECK_JAR = SCRIPT_DIR / ".tools" / "epubcheck" / "epubcheck.jar"
USER_AGENT = "unspine-bench/0.1"

PUBLIC_HOSTS = {
    "api.openai.com",
    "api.meta.ai",
    "api.liquid.ai",
    "openrouter.ai",
    "generativelanguage.googleapis.com",
    "localhost",
    "127.0.0.1",
}

DEFAULT_TOOLS = [
    "pdftotext_pandoc",
    "pymupdf4llm",
    "marker",
    "docling",
    "mineru_flash",
    "mineru_standard",
    "unspine",
    "raw_vlm",
]

RAW_VLM_PROMPT = (
    "Convert this PDF page image into clean semantic Markdown (use HTML <table> only if "
    "rowspan/colspan is needed). Preserve reading order, headings, lists, footnotes, "
    "numbers, and exact Korean/English/Chinese/Japanese text. Omit running headers, "
    "footers, and page numbers. Return only the converted page content."
)


def sha256_file(path: pathlib.Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def load_env_file(path: pathlib.Path | None) -> dict[str, str]:
    values: dict[str, str] = {}
    if path is None or not path.is_file():
        return values
    for raw_line in path.read_text(encoding="utf-8", errors="ignore").splitlines():
        line = raw_line.strip()
        if not line or line.startswith("#") or "=" not in line:
            continue
        k, v = line.split("=", 1)
        k = k.strip()
        v = v.strip().strip('"').strip("'")
        values[k] = v
    return values


def get_cfg(key: str, env_file_vals: dict[str, str], default: str = "") -> str:
    return os.environ.get(key) or env_file_vals.get(key) or default


def sanitize_provider(base_url: str) -> str:
    if not base_url:
        return "unset"
    host = (urllib.parse.urlparse(base_url).hostname or "").lower()
    if host in PUBLIC_HOSTS:
        return host
    return "custom-openai-compat"


def redact_text(text: str, secrets: list[str]) -> str:
    out = text
    for s in secrets:
        if s and len(s) >= 6:
            out = out.replace(s, "[REDACTED]")
    return out


def sysctl_str(name: str) -> str:
    try:
        r = subprocess.run(
            ["sysctl", "-n", name],
            capture_output=True,
            text=True,
            timeout=5,
            check=False,
        )
        return r.stdout.strip() if r.returncode == 0 else "unknown"
    except OSError:
        return "unknown"


def host_info() -> dict[str, Any]:
    mem_bytes = sysctl_str("hw.memsize")
    mem_gib = round(int(mem_bytes) / (1024**3), 1) if mem_bytes.isdigit() else None
    return {
        "os": platform.system(),
        "os_release": platform.release(),
        "mac_ver": platform.mac_ver()[0] or None,
        "arch": platform.machine(),
        "cpu": sysctl_str("machdep.cpu.brand_string"),
        "memory_gib": mem_gib,
        "python": platform.python_version(),
    }


def cmd_version(cmd: list[str]) -> str | None:
    try:
        r = subprocess.run(cmd, capture_output=True, text=True, timeout=15, check=False)
        txt = (r.stdout or r.stderr).strip().splitlines()
        return txt[0][:120] if txt else None
    except (OSError, subprocess.TimeoutExpired):
        return None


def venv_python(name: str) -> pathlib.Path:
    return SCRIPT_DIR / f".venv-{name}" / "bin" / "python"


def venv_pkg_version(name: str, pkg: str) -> str | None:
    py = venv_python(name)
    if not py.is_file():
        return None
    return cmd_version(
        [str(py), "-c", f"import importlib.metadata as m; print(m.version('{pkg}'))"]
    )


def detect_tool_versions(
    unspine_bin: pathlib.Path | None,
    env_vals: dict[str, str],
) -> dict[str, dict[str, Any]]:
    epubcheck_ver = (
        cmd_version(["java", "-Duser.language=en", "-jar", str(EPUBCHECK_JAR), "--version"])
        if EPUBCHECK_JAR.is_file() and shutil.which("java")
        else None
    )
    mineru_ver = venv_pkg_version("mineru", "mineru")
    mineru_std_ok = (
        mineru_ver is not None
        and (pathlib.Path.home() / ".mineru" / "models" / "MinerU2.5-Pro-2605-1.2B-GGUF").is_dir()
    )
    unspine_ver = (
        cmd_version([str(unspine_bin), "--version"])
        if unspine_bin and unspine_bin.is_file()
        else None
    )
    vlm_base = get_cfg("UNSPINE_VISION_API_BASE", env_vals)
    vlm_key = get_cfg("UNSPINE_VISION_API_KEY", env_vals)
    vlm_model = get_cfg("UNSPINE_VISION_MODEL", env_vals, "muse-ember-1.1")
    return {
        "pdftotext_pandoc": {
            "installed": bool(shutil.which("pdftotext") and shutil.which("pandoc")),
            "version": f"{cmd_version(['pdftotext', '-v']) or 'missing'} | {cmd_version(['pandoc', '--version']) or 'missing'}",
            "license": "GPL-2.0/3.0",
            "device": "cpu",
            "output_kind": "epub3",
            "pandoc_wrapped": True,
        },
        "pymupdf4llm": {
            "installed": venv_pkg_version("pymupdf", "pymupdf4llm") is not None,
            "version": venv_pkg_version("pymupdf", "pymupdf4llm"),
            "license": "AGPL-3.0",
            "device": "cpu_onnx",
            "output_kind": "markdown",
            "pandoc_wrapped": False,
        },
        "marker": {
            "installed": (SCRIPT_DIR / ".venv-marker" / "bin" / "marker_single").is_file(),
            "version": venv_pkg_version("marker", "marker-pdf"),
            "model_id": "indra-ocr-1.3.1",
            "license": "Apache-2.0 (code) / check weight card",
            "device": "onnx_cpu_indra",
            "output_kind": "markdown",
            "pandoc_wrapped": False,
        },
        "docling": {
            "installed": (SCRIPT_DIR / ".venv-docling" / "bin" / "docling").is_file(),
            "version": venv_pkg_version("docling", "docling"),
            "model_id": "docling-layout-heron+docling-models-v2.3.0",
            "license": "MIT",
            "device": "mps_or_cpu",
            "output_kind": "markdown",
            "pandoc_wrapped": False,
        },
        "mineru_flash": {
            "installed": (SCRIPT_DIR / ".venv-mineru" / "bin" / "mineru-kit").is_file(),
            "version": mineru_ver,
            "model_id": "mineru-4.4.6-flash",
            "license": "MinerU-Open-Source-License",
            "device": "mps_torch",
            "output_kind": "markdown",
            "pandoc_wrapped": False,
        },
        "mineru_standard": {
            "installed": mineru_std_ok,
            "version": mineru_ver,
            "model_id": "MinerU2.5-Pro-2605-1.2B-GGUF",
            "license": "MinerU-Open-Source-License",
            "device": "mps_torch+metal_llamacpp",
            "output_kind": "markdown",
            "pandoc_wrapped": False,
        },
        "calibre": {
            "installed": bool(shutil.which("ebook-convert")),
            "version": cmd_version(["ebook-convert", "--version"]),
            "license": "GPL-3.0",
            "device": "cpu",
            "output_kind": "epub3",
            "pandoc_wrapped": False,
        },
        "unspine": {
            "installed": bool(unspine_bin and unspine_bin.is_file()),
            "version": unspine_ver,
            "license": "MIT",
            "device": "rust+api",
            "output_kind": "epub3",
            "pandoc_wrapped": False,
        },
        "raw_vlm": {
            "installed": bool(vlm_base and vlm_key and shutil.which("pdftoppm")),
            "version": vlm_model,
            "provider": sanitize_provider(vlm_base),
            "license": "api-ablation",
            "device": "api",
            "output_kind": "markdown",
            "pandoc_wrapped": False,
        },
        "_epubcheck": {
            "installed": epubcheck_ver is not None,
            "version": epubcheck_ver,
            "license": "BSD-3-Clause",
        },
    }


def discover_docs(corpus_dir: pathlib.Path, splits: list[str]) -> list[tuple[str, str, pathlib.Path, str]]:
    """Returns list of (split, doc_id, pdf_path, lang)."""
    docs: list[tuple[str, str, pathlib.Path, str]] = []
    for split in splits:
        sdir = corpus_dir / split
        if not sdir.is_dir():
            continue
        for entry in sorted(sdir.iterdir()):
            if entry.is_file() and entry.suffix.lower() == ".pdf":
                docs.append((split, entry.stem, entry, infer_lang(entry.stem)))
            elif entry.is_dir():
                meta = entry / "meta.json"
                lang = infer_lang(entry.name)
                if meta.is_file():
                    try:
                        m = json.loads(meta.read_text(encoding="utf-8"))
                        if isinstance(m.get("lang"), str) and m["lang"]:
                            lang = m["lang"].split("-")[0]
                    except (OSError, json.JSONDecodeError):
                        pass
                cand = entry / "source.pdf"
                if not cand.is_file():
                    pdfs = sorted(entry.glob("*.pdf"))
                    cand = pdfs[0] if pdfs else cand
                if cand.is_file():
                    docs.append((split, entry.name, cand, lang))
    return docs


def infer_lang(doc_id: str) -> str:
    prefix = doc_id.split("_", 1)[0].lower()
    if prefix in {"ko", "en", "ja", "zh"}:
        return prefix
    return "en"


def run_timed(
    cmd: list[str],
    timeout_s: int,
    env: dict[str, str] | None = None,
    cwd: pathlib.Path | None = None,
) -> tuple[int, bool, int, float | None, str]:
    """Run command with /usr/bin/time -l on macOS for exact per-process peak RSS."""
    use_mac_time = platform.system() == "Darwin" and pathlib.Path("/usr/bin/time").is_file()
    wrapped = ["/usr/bin/time", "-l", *cmd] if use_mac_time else cmd
    t0 = time.perf_counter()
    try:
        proc = subprocess.run(
            wrapped,
            capture_output=True,
            text=True,
            timeout=timeout_s,
            env=env,
            cwd=str(cwd) if cwd else None,
            check=False,
        )
        elapsed_ms = int((time.perf_counter() - t0) * 1000)
        stderr = proc.stderr or ""
        peak_mb: float | None = None
        if use_mac_time:
            m = re.search(r"(\d+)\s+maximum resident set size", stderr)
            if m:
                peak_mb = round(int(m.group(1)) / (1024 * 1024), 1)
        tail = (proc.stdout[-400:] + "\n" + stderr[-800:]).strip()
        return proc.returncode, False, elapsed_ms, peak_mb, tail
    except subprocess.TimeoutExpired:
        elapsed_ms = int((time.perf_counter() - t0) * 1000)
        return -1, True, elapsed_ms, None, f"timed out after {timeout_s}s"
    except OSError as exc:
        elapsed_ms = int((time.perf_counter() - t0) * 1000)
        return -2, False, elapsed_ms, None, str(exc)


def run_epubcheck(epub_path: pathlib.Path) -> dict[str, int] | None:
    if not EPUBCHECK_JAR.is_file() or not shutil.which("java") or not epub_path.is_file():
        return None
    with tempfile.NamedTemporaryFile(suffix=".json", delete=False) as tf:
        jpath = pathlib.Path(tf.name)
    try:
        subprocess.run(
            [
                "java",
                "-Duser.language=en",
                "-jar",
                str(EPUBCHECK_JAR),
                str(epub_path),
                "--json",
                str(jpath),
            ],
            capture_output=True,
            text=True,
            timeout=60,
            check=False,
        )
        data = json.loads(jpath.read_text(encoding="utf-8"))
        c = data.get("checker", {})
        return {
            "fatal": int(c.get("nFatal", 0)),
            "error": int(c.get("nError", 0)),
            "warning": int(c.get("nWarning", 0)),
        }
    except (OSError, json.JSONDecodeError, subprocess.TimeoutExpired):
        return None
    finally:
        jpath.unlink(missing_ok=True)


def run_raw_vlm(
    pdf_path: pathlib.Path,
    out_dir: pathlib.Path,
    env_vals: dict[str, str],
    timeout_s: int,
) -> tuple[int, bool, int, dict[str, Any], str]:
    base_url = get_cfg("UNSPINE_VISION_API_BASE", env_vals).rstrip("/")
    api_key = get_cfg("UNSPINE_VISION_API_KEY", env_vals)
    model = get_cfg("UNSPINE_VISION_MODEL", env_vals, "muse-ember-1.1")
    effort = get_cfg("UNSPINE_VISION_REASONING_EFFORT", env_vals)
    max_tokens = int(get_cfg("UNSPINE_VISION_MAX_TOKENS", env_vals, "6144"))
    t0 = time.perf_counter()
    stats: dict[str, Any] = {
        "model_id": model,
        "provider": sanitize_provider(base_url),
        "tokens_in": 0,
        "tokens_out": 0,
        "reasoning_tokens": 0,
        "finish_reasons": [],
    }
    if not base_url or not api_key:
        return 2, False, 0, stats, "UNSPINE_VISION_API_BASE or UNSPINE_VISION_API_KEY unset"
    img_dir = out_dir / "pages"
    img_dir.mkdir(parents=True, exist_ok=True)
    r = subprocess.run(
        ["pdftoppm", "-png", "-r", "150", str(pdf_path), str(img_dir / "page")],
        capture_output=True,
        text=True,
        timeout=min(timeout_s, 120),
        check=False,
    )
    if r.returncode != 0:
        return r.returncode, False, int((time.perf_counter() - t0) * 1000), stats, r.stderr[-400:]
    pages = sorted(img_dir.glob("page-*.png"))
    parts: list[str] = []
    endpoint = f"{base_url}/chat/completions"
    for idx, page_png in enumerate(pages, start=1):
        remaining = timeout_s - (time.perf_counter() - t0)
        if remaining <= 1:
            return -1, True, int((time.perf_counter() - t0) * 1000), stats, f"timeout before page {idx}"
        b64 = base64.b64encode(page_png.read_bytes()).decode("ascii")
        payload: dict[str, Any] = {
            "model": model,
            "max_tokens": max_tokens,
            "temperature": 0.0,
            "messages": [
                {
                    "role": "user",
                    "content": [
                        {"type": "text", "text": RAW_VLM_PROMPT},
                        {"type": "image_url", "image_url": {"url": f"data:image/png;base64,{b64}"}},
                    ],
                }
            ],
        }
        if effort:
            payload["reasoning_effort"] = effort
        req = urllib.request.Request(
            endpoint,
            data=json.dumps(payload).encode("utf-8"),
            headers={
                "Content-Type": "application/json",
                "Authorization": f"Bearer {api_key}",
                "User-Agent": USER_AGENT,
            },
            method="POST",
        )
        try:
            with urllib.request.urlopen(req, timeout=max(5, int(remaining))) as resp:
                body = json.loads(resp.read().decode("utf-8"))
        except urllib.error.HTTPError as exc:
            msg = redact_text(exc.read().decode("utf-8", errors="ignore")[:300], [api_key, base_url])
            return exc.code, False, int((time.perf_counter() - t0) * 1000), stats, f"HTTP {exc.code}: {msg}"
        except Exception as exc:  # noqa: BLE001
            msg = redact_text(str(exc), [api_key, base_url])
            return 1, False, int((time.perf_counter() - t0) * 1000), stats, msg
        usage = body.get("usage") or {}
        stats["tokens_in"] += int(usage.get("prompt_tokens") or 0)
        stats["tokens_out"] += int(usage.get("completion_tokens") or 0)
        details = usage.get("completion_tokens_details") or {}
        stats["reasoning_tokens"] += int(details.get("reasoning_tokens") or 0)
        choice = (body.get("choices") or [{}])[0]
        stats["finish_reasons"].append(choice.get("finish_reason"))
        content = (choice.get("message") or {}).get("content") or ""
        parts.append(content.strip())
    md_out = out_dir / "out.md"
    md_out.write_text("\n\n".join(parts), encoding="utf-8")
    elapsed_ms = int((time.perf_counter() - t0) * 1000)
    return 0, False, elapsed_ms, stats, ""


def run_one(
    tool: str,
    meta: dict[str, Any],
    pdf_path: pathlib.Path,
    lang: str,
    out_dir: pathlib.Path,
    timeout_s: int,
    unspine_bin: pathlib.Path | None,
    env_vals: dict[str, str],
) -> tuple[int, bool, int, float | None, pathlib.Path | None, list[str], dict[str, Any], str]:
    out_dir.mkdir(parents=True, exist_ok=True)
    extra: dict[str, Any] = {}
    base_env = os.environ.copy()
    base_env["PYTORCH_ENABLE_MPS_FALLBACK"] = "1"

    if tool == "pdftotext_pandoc":
        out_epub = out_dir / "out.epub"
        tmp_txt = out_dir / "raw.txt"
        cmd_args = ["pdftotext", "-layout", str(pdf_path), str(tmp_txt)]
        t0 = time.perf_counter()
        rc, to, _, rss, err = run_timed(cmd_args, timeout_s, base_env)
        if rc == 0 and not to:
            cleaned = tmp_txt.read_text(encoding="utf-8", errors="replace").replace("\x0c", "\n\n")
            tmp_md = out_dir / "raw.md"
            tmp_md.write_text(cleaned, encoding="utf-8")
            p_cmd = [
                "pandoc",
                "-f",
                "markdown",
                "-t",
                "epub3",
                str(tmp_md),
                "-o",
                str(out_epub),
                "--metadata",
                f"title={pdf_path.stem}",
                "--metadata",
                f"lang={lang}",
            ]
            rc, to, _, rss2, err2 = run_timed(p_cmd, timeout_s, base_env)
            rss = max(x for x in (rss, rss2) if x is not None) if (rss or rss2) else None
            err = err2
            cmd_args = p_cmd
        ms = int((time.perf_counter() - t0) * 1000)
        return rc, to, ms, rss, (out_epub if out_epub.is_file() else None), cmd_args, extra, err

    if tool == "pymupdf4llm":
        out_md = out_dir / "out.md"
        img_dir = out_dir / "images"
        code = (
            "import pathlib, pymupdf4llm; "
            f"md=pymupdf4llm.to_markdown({str(pdf_path)!r}, write_images=True, image_path={str(img_dir)!r}); "
            f"pathlib.Path({str(out_md)!r}).write_text(md, encoding='utf-8')"
        )
        cmd = [str(venv_python("pymupdf")), "-c", code]
        rc, to, ms, rss, err = run_timed(cmd, timeout_s, base_env)
        return rc, to, ms, rss, (out_md if out_md.is_file() else None), ["pymupdf4llm.to_markdown", "--write-images"], extra, err

    if tool == "marker":
        cmd = [
            str(SCRIPT_DIR / ".venv-marker" / "bin" / "marker_single"),
            str(pdf_path),
            "--output_dir",
            str(out_dir),
            "--output_format",
            "markdown",
        ]
        rc, to, ms, rss, err = run_timed(cmd, timeout_s, base_env)
        mds = sorted(out_dir.rglob("*.md"))
        return rc, to, ms, rss, (mds[0] if mds else None), ["marker_single", "--output_format", "markdown"], extra, err

    if tool == "docling":
        cmd = [
            str(SCRIPT_DIR / ".venv-docling" / "bin" / "docling"),
            "convert",
            "--to",
            "md",
            "--to",
            "html",
            "--image-export-mode",
            "referenced",
            "--output",
            str(out_dir),
            str(pdf_path),
        ]
        rc, to, ms, rss, err = run_timed(cmd, timeout_s, base_env)
        mds = sorted(out_dir.rglob("*.md"))
        return rc, to, ms, rss, (mds[0] if mds else None), ["docling", "convert", "--to", "md", "--to", "html", "--image-export-mode", "referenced"], extra, err

    if tool in {"mineru_flash", "mineru_standard"}:
        tier = "flash" if tool == "mineru_flash" else "standard"
        cmd = [
            str(SCRIPT_DIR / ".venv-mineru" / "bin" / "mineru-kit"),
            "parse",
            str(pdf_path),
            "-o",
            str(out_dir),
            "--tier",
            tier,
            "-f",
            "markdown",
        ]
        rc, to, ms, rss, err = run_timed(cmd, timeout_s, base_env)
        mds = sorted(out_dir.rglob("*.md"))
        return rc, to, ms, rss, (mds[0] if mds else None), ["mineru-kit", "parse", "--tier", tier, "-f", "markdown"], extra, err

    if tool == "calibre":
        out_epub = out_dir / "out.epub"
        cmd = ["ebook-convert", str(pdf_path), str(out_epub)]
        rc, to, ms, rss, err = run_timed(cmd, timeout_s, base_env)
        return rc, to, ms, rss, (out_epub if out_epub.is_file() else None), ["ebook-convert"], extra, err

    if tool == "unspine":
        assert unspine_bin is not None
        out_epub = out_dir / "out.epub"
        for k, v in env_vals.items():
            base_env.setdefault(k, v)
        cmd = [str(unspine_bin), "convert", str(pdf_path), "-o", str(out_epub)]
        rc, to, ms, rss, err = run_timed(cmd, timeout_s, base_env)
        extra["provider"] = sanitize_provider(get_cfg("UNSPINE_VISION_API_BASE", env_vals))
        extra["model_id"] = get_cfg("UNSPINE_VISION_MODEL", env_vals, "muse-ember-1.1")
        return rc, to, ms, rss, (out_epub if out_epub.is_file() else None), ["unspine", "convert"], extra, err

    if tool == "raw_vlm":
        rc, to, ms, vstats, err = run_raw_vlm(pdf_path, out_dir, env_vals, timeout_s)
        extra.update(vstats)
        md = out_dir / "out.md"
        return rc, to, ms, None, (md if md.is_file() else None), ["raw_vlm_single_pass"], extra, err

    return 127, False, 0, None, None, [tool], extra, f"unknown tool: {tool}"


def find_unspine_bin(explicit: str | None) -> pathlib.Path | None:
    if explicit:
        p = pathlib.Path(explicit)
        return p if p.is_file() else None
    for cand in (REPO_ROOT / "target" / "release" / "unspine", REPO_ROOT / "target" / "debug" / "unspine"):
        if cand.is_file():
            return cand
    return None


def main() -> int:
    ap = argparse.ArgumentParser(description="Run unspine benchmark baselines.")
    ap.add_argument("--corpus", default=str(REPO_ROOT / "corpus" / "v1"))
    ap.add_argument("--splits", default="dev,test")
    ap.add_argument("--tools", default="all")
    ap.add_argument("--smoke", default=None, help="Run against a single PDF path instead of corpus.")
    ap.add_argument("--run-id", default=dt.datetime.now(dt.timezone.utc).strftime("%Y%m%d-%H%M%SZ"))
    ap.add_argument("--out", default=None)
    ap.add_argument("--timeout", type=int, default=300)
    ap.add_argument("--unspine-bin", default=None)
    ap.add_argument("--env-file", default=str(REPO_ROOT / ".env"))
    args = ap.parse_args()

    env_vals = load_env_file(pathlib.Path(args.env_file))
    secrets = [
        get_cfg("UNSPINE_VISION_API_KEY", env_vals),
        get_cfg("UNSPINE_DECISIONS_API_KEY", env_vals),
        get_cfg("UNSPINE_SUPERVISOR_API_KEY", env_vals),
        get_cfg("UNSPINE_VISION_API_BASE", env_vals),
        get_cfg("UNSPINE_DECISIONS_API_BASE", env_vals),
    ]
    unspine_bin = find_unspine_bin(args.unspine_bin)
    tool_meta = detect_tool_versions(unspine_bin, env_vals)

    requested = DEFAULT_TOOLS if args.tools == "all" else [t.strip() for t in args.tools.split(",") if t.strip()]
    out_root = pathlib.Path(args.out) if args.out else SCRIPT_DIR / "results" / args.run_id
    out_root.mkdir(parents=True, exist_ok=True)

    splits = [s.strip() for s in args.splits.split(",") if s.strip()]
    if args.smoke:
        p = pathlib.Path(args.smoke).resolve()
        docs = [("smoke", p.stem, p, infer_lang(p.stem))]
    else:
        docs = discover_docs(pathlib.Path(args.corpus), splits)

    if not docs:
        print(f"error: no PDFs found (corpus={args.corpus}, splits={splits}, smoke={args.smoke})", file=sys.stderr)
        return 1

    active_tools: list[str] = []
    skipped_tools: dict[str, str] = {}
    for t in requested:
        info = tool_meta.get(t)
        if not info or not info.get("installed"):
            skipped_tools[t] = "not installed or missing runtime credentials"
            if args.tools != "all":
                print(f"warn: requested tool '{t}' unavailable; recording skip", file=sys.stderr)
            continue
        active_tools.append(t)

    manifest = {
        "run_id": args.run_id,
        "timestamp_utc": dt.datetime.now(dt.timezone.utc).isoformat(),
        "host": host_info(),
        "corpus": str(args.smoke or args.corpus),
        "splits": ["smoke"] if args.smoke else splits,
        "doc_count": len(docs),
        "active_tools": active_tools,
        "skipped_tools": skipped_tools,
        "tools": tool_meta,
    }
    (out_root / "manifest.json").write_text(json.dumps(manifest, indent=2, ensure_ascii=False), encoding="utf-8")

    runs_path = out_root / "runs.jsonl"
    first_seen: set[str] = set()
    with runs_path.open("w", encoding="utf-8") as jf:
        for tool in active_tools:
            info = tool_meta[tool]
            for split, doc_id, pdf_path, lang in docs:
                is_cold = tool not in first_seen
                first_seen.add(tool)
                doc_out = out_root / "outputs" / tool / split / doc_id
                rc, timed_out, elapsed_ms, peak_rss_mb, out_file, cli_args, extra, err = run_one(
                    tool, info, pdf_path, lang, doc_out, args.timeout, unspine_bin, env_vals
                )
                out_bytes = out_file.stat().st_size if out_file and out_file.is_file() else 0
                status = "ok"
                if timed_out:
                    status = "timeout"
                elif rc != 0:
                    status = "error"
                elif out_bytes == 0:
                    status = "empty"

                epubcheck = (
                    run_epubcheck(out_file)
                    if out_file and out_file.suffix.lower() == ".epub" and status == "ok"
                    else None
                )
                rec = {
                    "run_id": args.run_id,
                    "tool": tool,
                    "tool_version": info.get("version"),
                    "model_id": extra.get("model_id", info.get("model_id", info.get("version"))),
                    "provider": extra.get("provider", info.get("provider", "local")),
                    "device": info.get("device"),
                    "output_kind": info.get("output_kind"),
                    "pandoc_wrapped": bool(info.get("pandoc_wrapped", False)),
                    "cli_args": cli_args,
                    "split": split,
                    "doc_id": doc_id,
                    "pdf_sha256": sha256_file(pdf_path),
                    "output_path": str(out_file.relative_to(out_root)) if out_file and out_file.is_file() else None,
                    "output_sha256": sha256_file(out_file) if out_file and out_file.is_file() and out_bytes > 0 else None,
                    "output_bytes": out_bytes,
                    "status": status,
                    "exit_code": rc,
                    "timed_out": timed_out,
                    "is_cold": is_cold,
                    "cold_ms": elapsed_ms if is_cold else None,
                    "warm_ms": None if is_cold else elapsed_ms,
                    "elapsed_ms": elapsed_ms,
                    "peak_rss_mb": peak_rss_mb,
                    "epubcheck": epubcheck,
                    "tokens_in": extra.get("tokens_in", 0),
                    "tokens_out": extra.get("tokens_out", 0),
                    "reasoning_tokens": extra.get("reasoning_tokens", 0),
                    "finish_reasons": extra.get("finish_reasons"),
                    "error": redact_text(err, secrets)[:500] if status != "ok" and err else None,
                }
                jf.write(json.dumps(rec, ensure_ascii=False) + "\n")
                jf.flush()
                print(
                    f"[{tool:16s}] {split}/{doc_id:24s} status={status:7s} "
                    f"{'cold' if is_cold else 'warm'}={elapsed_ms:6d}ms rss={peak_rss_mb}MB bytes={out_bytes}"
                )
    print(f"wrote {out_root / 'manifest.json'} and {runs_path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
