#!/usr/bin/env python3
"""Production competitor runner for Corpus v2.2 sealed evaluation handoff.

Pure Python stdlib (no extra dependencies, zero LLM API calls).
Reads PDFs strictly from --pdf-dir (never copies PDFs into the repository) and
writes handoff-ready outputs into:
  <out-root>/<tool>/<book_id>.epub
  <out-root>/<tool>/RUN.md
  <out-root>/<tool>/manifest.json

Supports: calibre, docling, mineru (default: standard), mineru_standard,
mineru_flash, marker, pdf_craft (CUDA host or emitted Colab L4 worker script).

For Markdown-only tools (docling, mineru*, marker), wraps native Markdown into
EPUB 3.3 using Pandoc with extracted images embedded and Unicode-script language
detection derived strictly from the tool's own output (zero truth-file usage).
"""

from __future__ import annotations

import argparse
import datetime as dt
import hashlib
import json
import os
import pathlib
import platform
import py_compile
import re
import shutil
import subprocess
import sys
import tempfile
import textwrap
import time
import zipfile
from typing import Any

SCRIPT_DIR = pathlib.Path(__file__).resolve().parent
BENCH_DIR = SCRIPT_DIR.parent
REPO_ROOT = BENCH_DIR.parent
EPUBCHECK_JAR = BENCH_DIR / ".tools" / "epubcheck" / "epubcheck.jar"

CANONICAL_TOOLS = ["calibre", "docling", "mineru", "marker", "pdf_craft"]
TOOL_ALIASES = {
    "pdf-craft": "pdf_craft",
    "pdfcraft": "pdf_craft",
    "ebook-convert": "calibre",
    "mineru-standard": "mineru_standard",
    "mineru-flash": "mineru_flash",
}

ENV_SCRUB_KEYS = (
    "OPENAI_API_KEY",
    "ANTHROPIC_API_KEY",
    "GOOGLE_API_KEY",
    "GEMINI_API_KEY",
    "OPENROUTER_API_KEY",
    "LIQUID_API_KEY",
    "UNSPINE_VISION_API_KEY",
    "UNSPINE_VISION_API_BASE",
    "UNSPINE_DECISIONS_API_KEY",
    "UNSPINE_DECISIONS_API_BASE",
    "UNSPINE_SUPERVISOR_API_KEY",
    "UNSPINE_SUPERVISOR_API_BASE",
)

CONTROL_CHAR_RE = re.compile(r"[\x00-\x08\x0b\x0c\x0e-\x1f\x7f]")
HANGUL_RE = re.compile(r"[\uac00-\ud7af\u1100-\u11ff\u3130-\u318f]")
KANA_RE = re.compile(r"[\u3040-\u309f\u30a0-\u30ff]")
HAN_RE = re.compile(r"[\u4e00-\u9fff\u3400-\u4dbf]")
LATIN_RE = re.compile(r"[A-Za-z]")
IMAGE_EXTS = {".png", ".jpg", ".jpeg", ".gif", ".svg", ".webp", ".bmp", ".tif", ".tiff"}

LICENSES = {
    "calibre": "GPL-3.0",
    "docling": "MIT",
    "mineru": "LicenseRef-MinerU-Open-Source-License",
    "mineru_standard": "LicenseRef-MinerU-Open-Source-License",
    "mineru_flash": "LicenseRef-MinerU-Open-Source-License",
    "marker": "Apache-2.0 (code; check weight cards separately)",
    "pdf_craft": "MIT",
}

TOOL_VENV = {
    "docling": "docling",
    "mineru": "mineru",
    "mineru_standard": "mineru",
    "mineru_flash": "mineru",
    "marker": "marker",
    "pdf_craft": "pdfcraft",
}


def sha256_file(path: pathlib.Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def clean_env() -> dict[str, str]:
    env = os.environ.copy()
    for key in ENV_SCRUB_KEYS:
        env.pop(key, None)
    env["PYTORCH_ENABLE_MPS_FALLBACK"] = "1"
    env.setdefault("TOKENIZERS_PARALLELISM", "false")
    return env


def sysctl_str(name: str) -> str:
    if platform.system() != "Darwin":
        return "unknown"
    try:
        r = subprocess.run(["sysctl", "-n", name], capture_output=True, text=True, timeout=5, check=False)
        return r.stdout.strip() if r.returncode == 0 else "unknown"
    except OSError:
        return "unknown"


def host_info() -> dict[str, Any]:
    mem_raw = sysctl_str("hw.memsize")
    mem_gib = round(int(mem_raw) / (1024**3), 1) if mem_raw.isdigit() else None
    if mem_gib is None and pathlib.Path("/proc/meminfo").is_file():
        m = re.search(r"MemTotal:\s+(\d+)\s+kB", pathlib.Path("/proc/meminfo").read_text(encoding="utf-8", errors="ignore"))
        if m:
            mem_gib = round(int(m.group(1)) / (1024**2), 1)
    return {
        "os": platform.system(),
        "os_release": platform.release(),
        "mac_ver": platform.mac_ver()[0] or None,
        "arch": platform.machine(),
        "cpu": sysctl_str("machdep.cpu.brand_string"),
        "memory_gib": mem_gib,
        "python": platform.python_version(),
    }


def cmd_first_line(cmd: list[str], timeout_s: int = 20) -> str | None:
    try:
        r = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout_s, check=False)
        lines = (r.stdout or r.stderr).strip().splitlines()
        return lines[0][:160] if lines else None
    except (OSError, subprocess.TimeoutExpired):
        return None


def venv_dir(name: str) -> pathlib.Path:
    return BENCH_DIR / f".venv-{name}"


def venv_python(name: str) -> pathlib.Path:
    return venv_dir(name) / "bin" / "python"


def venv_bin(name: str, binary: str) -> pathlib.Path:
    return venv_dir(name) / "bin" / binary


def find_calibre_bin() -> pathlib.Path | None:
    hit = shutil.which("ebook-convert")
    if hit:
        return pathlib.Path(hit)
    mac_app = pathlib.Path("/Applications/calibre.app/Contents/MacOS/ebook-convert")
    if mac_app.is_file():
        return mac_app
    return None


def venv_versions(venv_name: str, pkgs: list[str]) -> dict[str, str]:
    py = venv_python(venv_name)
    if not py.is_file():
        return {}
    code = (
        "import importlib.metadata as m, json, sys; "
        "out={}; "
        "\nfor p in sys.argv[1:]:\n"
        "  try: out[p]=m.version(p)\n"
        "  except Exception: pass\n"
        "print(json.dumps(out))"
    )
    try:
        r = subprocess.run([str(py), "-c", code, *pkgs], capture_output=True, text=True, timeout=20, check=False)
        if r.returncode == 0 and r.stdout.strip():
            return dict(json.loads(r.stdout))
    except (OSError, json.JSONDecodeError, subprocess.TimeoutExpired):
        pass
    return {}


def check_cuda_in_venv(venv_name: str) -> tuple[bool, str | None]:
    py = venv_python(venv_name)
    if not py.is_file():
        return False, None
    code = (
        "import json\n"
        "try:\n"
        "  import torch\n"
        "  ok = bool(torch.cuda.is_available())\n"
        "  name = torch.cuda.get_device_name(0) if ok else None\n"
        "  print(json.dumps({'cuda': ok, 'gpu': name}))\n"
        "except Exception as exc:\n"
        "  print(json.dumps({'cuda': False, 'gpu': None, 'err': str(exc)[:120]}))\n"
    )
    try:
        r = subprocess.run([str(py), "-c", code], capture_output=True, text=True, timeout=30, check=False)
        if r.returncode == 0 and r.stdout.strip():
            data = json.loads(r.stdout.strip().splitlines()[-1])
            return bool(data.get("cuda")), data.get("gpu")
    except (OSError, json.JSONDecodeError, subprocess.TimeoutExpired):
        pass
    return False, None


def detect_tool(tool: str, args: argparse.Namespace) -> dict[str, Any]:
    pandoc_ver = cmd_first_line(["pandoc", "--version"]) if shutil.which("pandoc") else None
    epubcheck_ver = (
        cmd_first_line(["java", "-Duser.language=en", "-jar", str(EPUBCHECK_JAR), "--version"])
        if EPUBCHECK_JAR.is_file() and shutil.which("java")
        else None
    )

    if tool == "calibre":
        eb = find_calibre_bin()
        ver = cmd_first_line([str(eb), "--version"]) if eb else None
        return {
            "tool": tool,
            "installed": eb is not None,
            "bin": str(eb) if eb else None,
            "version": ver or "missing",
            "sub_versions": {},
            "license": LICENSES[tool],
            "device": "cpu",
            "pandoc_wrapped": False,
            "pandoc_version": None,
            "epubcheck_version": epubcheck_ver,
            "blocked_reason": None if eb else "calibre (ebook-convert) not installed; install via `brew install --cask calibre`",
        }

    if tool == "docling":
        cli = venv_bin("docling", "docling")
        subs = venv_versions("docling", ["docling", "docling-core", "docling-parse", "ocrmac", "torch", "transformers", "pypdfium2"])
        blocked = None
        if not cli.is_file():
            blocked = "missing bench/.venv-docling/bin/docling"
        elif pandoc_ver is None:
            blocked = "missing pandoc for EPUB 3.3 wrapping"
        ocr_desc = args.docling_ocr_engine
        if args.docling_ocr_lang:
            ocr_desc = f"{ocr_desc}:{args.docling_ocr_lang}"
        return {
            "tool": tool,
            "installed": cli.is_file(),
            "bin": str(cli) if cli.is_file() else None,
            "version": subs.get("docling", "missing"),
            "sub_versions": subs,
            "license": LICENSES[tool],
            "device": f"{args.docling_device} (ocr={ocr_desc})",
            "pandoc_wrapped": True,
            "pandoc_version": pandoc_ver,
            "epubcheck_version": epubcheck_ver,
            "blocked_reason": blocked,
        }

    if tool in {"mineru", "mineru_standard", "mineru_flash"}:
        tier = "flash" if tool == "mineru_flash" else args.mineru_tier
        if tool == "mineru_standard":
            tier = "standard"
        cli = venv_bin("mineru", "mineru-kit")
        subs = venv_versions("mineru", ["mineru", "docvortex", "mineru-llama-cpp", "mineru-vl-utils", "torch", "transformers", "pypdfium2"])
        gguf_dir = pathlib.Path.home() / ".mineru" / "models" / "MinerU2.5-Pro-2605-1.2B-GGUF"
        models_ok = True if tier == "flash" else gguf_dir.is_dir()
        blocked = None
        if not cli.is_file():
            blocked = "missing bench/.venv-mineru/bin/mineru-kit"
        elif not models_ok:
            blocked = f"missing MinerU standard model directory ({gguf_dir.name}); run mineru-kit models download --tier standard"
        elif pandoc_ver is None:
            blocked = "missing pandoc for EPUB 3.3 wrapping"
        return {
            "tool": tool,
            "tier": tier,
            "installed": cli.is_file() and models_ok,
            "bin": str(cli) if cli.is_file() else None,
            "version": subs.get("mineru", "missing"),
            "sub_versions": subs,
            "license": LICENSES[tool],
            "device": "mps_torch" if tier == "flash" else "mps_torch+metal_llamacpp",
            "pandoc_wrapped": True,
            "pandoc_version": pandoc_ver,
            "epubcheck_version": epubcheck_ver,
            "blocked_reason": blocked,
        }

    if tool == "marker":
        cli = venv_bin("marker", "marker_single")
        subs = venv_versions("marker", ["marker-pdf", "indra-ocr", "surya-ocr", "torch", "transformers", "pypdfium2"])
        blocked = None
        if not cli.is_file():
            blocked = "missing bench/.venv-marker/bin/marker_single"
        elif pandoc_ver is None:
            blocked = "missing pandoc for EPUB 3.3 wrapping"
        return {
            "tool": tool,
            "installed": cli.is_file(),
            "bin": str(cli) if cli.is_file() else None,
            "version": subs.get("marker-pdf", "missing"),
            "sub_versions": subs,
            "license": LICENSES[tool],
            "device": f"mode={args.marker_mode}",
            "pandoc_wrapped": True,
            "pandoc_version": pandoc_ver,
            "epubcheck_version": epubcheck_ver,
            "blocked_reason": blocked,
        }

    if tool == "pdf_craft":
        py = venv_python("pdfcraft")
        subs = venv_versions("pdfcraft", ["pdf-craft", "doc-page-extractor", "epub-generator", "torch", "transformers", "pypdf", "pdf2image"])
        has_cuda, gpu_name = check_cuda_in_venv("pdfcraft") if py.is_file() else (False, None)
        blocked = None
        if not py.is_file():
            blocked = "missing bench/.venv-pdfcraft"
        elif not has_cuda:
            blocked = "requires CUDA GPU (doc-page-extractor local OCR refuses macOS/CPU); run on Google Colab NVIDIA L4 via --emit-colab-script"
        return {
            "tool": tool,
            "installed": py.is_file(),
            "bin": str(py) if py.is_file() else None,
            "version": subs.get("pdf-craft", "missing"),
            "sub_versions": subs,
            "license": LICENSES[tool],
            "device": f"cuda:{gpu_name}" if has_cuda and gpu_name else ("cuda" if has_cuda else "cuda_required_missing"),
            "pandoc_wrapped": False,
            "pandoc_version": None,
            "epubcheck_version": epubcheck_ver,
            "blocked_reason": blocked,
        }

    raise ValueError(f"unknown tool: {tool}")


def get_pdf_page_count(pdf_path: pathlib.Path) -> int | None:
    if shutil.which("pdfinfo"):
        try:
            r = subprocess.run(["pdfinfo", str(pdf_path)], capture_output=True, text=True, timeout=15, check=False)
            if r.returncode == 0:
                m = re.search(r"^Pages:\s*(\d+)", r.stdout, re.MULTILINE)
                if m:
                    return int(m.group(1))
        except (OSError, subprocess.TimeoutExpired):
            pass
    return None


def detect_script_lang(text: str, default_lang: str = "en") -> str:
    """Detect BCP-47 primary language tag strictly from competitor output text."""
    sample = text[:50_000]
    hangul = len(HANGUL_RE.findall(sample))
    kana = len(KANA_RE.findall(sample))
    han = len(HAN_RE.findall(sample))
    latin = len(LATIN_RE.findall(sample))
    cjk_total = hangul + kana + han
    if cjk_total >= 20 or (cjk_total > 0 and cjk_total >= latin * 0.15):
        if hangul >= kana and hangul >= max(10, int(han * 0.2)):
            return "ko"
        if kana >= 10:
            return "ja"
        if han >= 20:
            return "zh"
    if latin >= 20:
        return "en"
    return default_lang


def count_epub_images(epub_path: pathlib.Path) -> int:
    try:
        with zipfile.ZipFile(epub_path, "r") as zf:
            return sum(
                1
                for info in zf.infolist()
                if not info.is_dir() and pathlib.Path(info.filename).suffix.lower() in IMAGE_EXTS
            )
    except (OSError, zipfile.BadZipFile):
        return 0


def run_timed(cmd: list[str], timeout_s: int, env: dict[str, str], cwd: pathlib.Path | None = None) -> tuple[int, bool, int, float | None, str]:
    use_mac_time = platform.system() == "Darwin" and pathlib.Path("/usr/bin/time").is_file()
    wrapped = ["/usr/bin/time", "-l", *cmd] if use_mac_time else cmd
    effective_timeout = None if timeout_s <= 0 else timeout_s
    t0 = time.perf_counter()
    try:
        proc = subprocess.run(
            wrapped,
            capture_output=True,
            text=True,
            timeout=effective_timeout,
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
        tail = (proc.stdout[-500:] + "\n" + stderr[-900:]).strip()
        return proc.returncode, False, elapsed_ms, peak_mb, tail
    except subprocess.TimeoutExpired:
        elapsed_ms = int((time.perf_counter() - t0) * 1000)
        return -1, True, elapsed_ms, None, f"timed out after {timeout_s}s"
    except OSError as exc:
        elapsed_ms = int((time.perf_counter() - t0) * 1000)
        return -2, False, elapsed_ms, None, str(exc)


def run_epubcheck(epub_path: pathlib.Path) -> dict[str, Any] | None:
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
            timeout=120,
            check=False,
        )
        data = json.loads(jpath.read_text(encoding="utf-8"))
        c = data.get("checker", {})
        fatal = int(c.get("nFatal", 0))
        error = int(c.get("nError", 0))
        warning = int(c.get("nWarning", 0))
        msgs = data.get("messages") or []
        first_err = next((f"{m.get('ID')}: {m.get('message', '')}"[:160] for m in msgs if m.get("severity") in {"FATAL", "ERROR"}), None)
        return {
            "fatal": fatal,
            "error": error,
            "warning": warning,
            "passed": fatal == 0 and error == 0,
            "first_error": first_err,
        }
    except (OSError, json.JSONDecodeError, subprocess.TimeoutExpired):
        return None
    finally:
        jpath.unlink(missing_ok=True)


def collect_resource_paths(md_path: pathlib.Path, work_dir: pathlib.Path) -> list[str]:
    seen: list[str] = []

    def _add(p: pathlib.Path) -> None:
        s = str(p.resolve())
        if p.is_dir() and s not in seen:
            seen.append(s)

    _add(md_path.parent)
    for sub in ("images", "img", "assets", "figures"):
        _add(md_path.parent / sub)
    _add(work_dir)
    for p in sorted(work_dir.rglob("*")):
        if p.is_file() and p.suffix.lower() in IMAGE_EXTS:
            _add(p.parent)
    return seen


ATX_HEADING_RE = re.compile(r"^(#{1,6})[ \t]+\S")
FENCE_RE = re.compile(r"^[ \t]{0,3}(`{3,}|~{3,})")


def detect_min_heading_level(md_text: str) -> int | None:
    """Return minimum ATX heading level (1..6) outside fenced code blocks."""
    in_fence = False
    fence_char = ""
    min_level: int | None = None
    for line in md_text.splitlines():
        m_fence = FENCE_RE.match(line)
        if m_fence:
            ch = m_fence.group(1)[0]
            if not in_fence:
                in_fence = True
                fence_char = ch
            elif ch == fence_char:
                in_fence = False
                fence_char = ""
            continue
        if in_fence:
            continue
        m_h = ATX_HEADING_RE.match(line)
        if m_h:
            lvl = len(m_h.group(1))
            if min_level is None or lvl < min_level:
                min_level = lvl
                if min_level == 1:
                    return 1
    return min_level


def wrap_markdown_to_epub(
    md_path: pathlib.Path,
    work_dir: pathlib.Path,
    out_epub: pathlib.Path,
    book_id: str,
    default_lang: str,
    timeout_s: int,
    env: dict[str, str],
) -> tuple[int, bool, int, float | None, str, str, list[str]]:
    raw_md = md_path.read_text(encoding="utf-8", errors="replace")
    cleaned_md = CONTROL_CHAR_RE.sub("", raw_md)
    lang = detect_script_lang(cleaned_md, default_lang=default_lang)
    min_h = detect_min_heading_level(cleaned_md)
    shift_by = -(min_h - 1) if (min_h is not None and min_h > 1) else 0
    sanitized_md = work_dir / f"{book_id}.sanitized.md"
    sanitized_md.write_text(cleaned_md, encoding="utf-8")

    res_dirs = collect_resource_paths(md_path, work_dir)
    resource_path = os.pathsep.join(res_dirs)
    out_epub.parent.mkdir(parents=True, exist_ok=True)
    if out_epub.exists():
        out_epub.unlink()

    base_args = [
        str(sanitized_md),
        "-o",
        str(out_epub),
        "--resource-path",
        resource_path,
        "--metadata",
        f"title={book_id}",
        "--metadata",
        f"lang={lang}",
        "--toc",
    ]
    if shift_by != 0:
        base_args.extend(["--shift-heading-level-by", str(shift_by)])
    p_timeout = 180 if timeout_s <= 0 else min(timeout_s, 180)
    fmt_used = "markdown-yaml_metadata_block"
    cmd = ["pandoc", "-f", fmt_used, "-t", "epub3", *base_args]
    rc, to, ms, rss, err = run_timed(cmd, p_timeout, env)
    if rc != 0 or not out_epub.is_file() or out_epub.stat().st_size == 0:
        fmt_used = "gfm-yaml_metadata_block"
        cmd_fb = ["pandoc", "-f", fmt_used, "-t", "epub3", *base_args]
        rc, to, ms2, rss2, err = run_timed(cmd_fb, p_timeout, env)
        ms += ms2
        if rss2 is not None:
            rss = max(rss or 0.0, rss2)
    cli_template = [
        "pandoc",
        "-f",
        fmt_used,
        "-t",
        "epub3",
        "--resource-path",
        "<md_dir:image_dirs>",
        "--metadata",
        f"title={book_id}",
        "--metadata",
        f"lang={lang}",
        "--toc",
    ]
    if shift_by != 0:
        cli_template.extend(["--shift-heading-level-by", str(shift_by)])
    return rc, to, ms, rss, lang, err, cli_template


def select_best_md(work_dir: pathlib.Path, book_id: str) -> pathlib.Path | None:
    cands = [p for p in sorted(work_dir.rglob("*.md")) if not p.name.endswith(".sanitized.md")]
    if not cands:
        return None
    exact = [p for p in cands if p.stem == book_id]
    pool = exact or cands
    return max(pool, key=lambda p: p.stat().st_size)


def run_book(
    tool: str,
    info: dict[str, Any],
    pdf_path: pathlib.Path,
    out_epub: pathlib.Path,
    work_dir: pathlib.Path,
    args: argparse.Namespace,
    env: dict[str, str],
) -> dict[str, Any]:
    book_id = pdf_path.stem
    pages = get_pdf_page_count(pdf_path)
    pdf_sha = sha256_file(pdf_path)
    work_dir.mkdir(parents=True, exist_ok=True)
    out_epub.parent.mkdir(parents=True, exist_ok=True)

    t0_total = time.perf_counter()
    extract_ms = 0
    wrap_ms = 0
    peak_rss_mb: float | None = None
    cli_cmd: list[str] = []
    pandoc_cmd: list[str] | None = None
    lang_detected: str | None = None
    err_tail = ""
    rc = 0
    timed_out = False

    if tool == "calibre":
        eb = str(info["bin"])
        cmd = [eb, str(pdf_path), str(out_epub)]
        cli_cmd = ["ebook-convert", "<pdf>", "<epub>"]
        rc, timed_out, extract_ms, peak_rss_mb, err_tail = run_timed(cmd, args.timeout_s, env)
        lang_detected = None

    elif tool == "docling":
        cli = str(info["bin"])
        ocr_flags = ["--ocr-engine", args.docling_ocr_engine]
        if args.docling_ocr_lang:
            ocr_flags.extend(["--ocr-lang", args.docling_ocr_lang])
        cmd = [
            cli,
            "convert",
            "--to",
            "md",
            "--image-export-mode",
            "referenced",
            "--device",
            args.docling_device,
            *ocr_flags,
            "--output",
            str(work_dir),
            str(pdf_path),
        ]
        cli_cmd = [
            "docling",
            "convert",
            "--to",
            "md",
            "--image-export-mode",
            "referenced",
            "--device",
            args.docling_device,
            *ocr_flags,
            "--output",
            "<work_dir>",
            "<pdf>",
        ]
        rc, timed_out, extract_ms, peak_rss_mb, err_tail = run_timed(cmd, args.timeout_s, env)
        if rc == 0 and not timed_out:
            md_path = select_best_md(work_dir, book_id)
            if md_path is None:
                rc, err_tail = 3, "docling exited 0 but produced no .md output"
            else:
                w_rc, w_to, wrap_ms, w_rss, lang_detected, w_err, pandoc_cmd = wrap_markdown_to_epub(
                    md_path, work_dir, out_epub, book_id, args.default_lang, args.timeout_s, env
                )
                if w_rss is not None:
                    peak_rss_mb = max(peak_rss_mb or 0.0, w_rss)
                if w_rc != 0 or w_to:
                    rc, timed_out, err_tail = w_rc, w_to, f"pandoc wrap failed: {w_err}"

    elif tool in {"mineru", "mineru_standard", "mineru_flash"}:
        tier = str(info.get("tier", "standard"))
        cli = str(info["bin"])
        cmd = [
            cli,
            "parse",
            str(pdf_path),
            "-o",
            str(work_dir),
            "--tier",
            tier,
            "-f",
            "markdown",
        ]
        cli_cmd = ["mineru-kit", "parse", "<pdf>", "-o", "<work_dir>", "--tier", tier, "-f", "markdown"]
        rc, timed_out, extract_ms, peak_rss_mb, err_tail = run_timed(cmd, args.timeout_s, env)
        if rc == 0 and not timed_out:
            md_path = select_best_md(work_dir, book_id)
            if md_path is None:
                rc, err_tail = 3, "mineru-kit exited 0 but produced no .md output"
            else:
                w_rc, w_to, wrap_ms, w_rss, lang_detected, w_err, pandoc_cmd = wrap_markdown_to_epub(
                    md_path, work_dir, out_epub, book_id, args.default_lang, args.timeout_s, env
                )
                if w_rss is not None:
                    peak_rss_mb = max(peak_rss_mb or 0.0, w_rss)
                if w_rc != 0 or w_to:
                    rc, timed_out, err_tail = w_rc, w_to, f"pandoc wrap failed: {w_err}"

    elif tool == "marker":
        cli = str(info["bin"])
        cmd = [
            cli,
            str(pdf_path),
            "--output_dir",
            str(work_dir),
            "--output_format",
            "markdown",
            "--mode",
            args.marker_mode,
        ]
        cli_cmd = ["marker_single", "<pdf>", "--output_dir", "<work_dir>", "--output_format", "markdown", "--mode", args.marker_mode]
        rc, timed_out, extract_ms, peak_rss_mb, err_tail = run_timed(cmd, args.timeout_s, env)
        if rc == 0 and not timed_out:
            md_path = select_best_md(work_dir, book_id)
            if md_path is None:
                rc, err_tail = 3, "marker_single exited 0 but produced no .md output"
            else:
                w_rc, w_to, wrap_ms, w_rss, lang_detected, w_err, pandoc_cmd = wrap_markdown_to_epub(
                    md_path, work_dir, out_epub, book_id, args.default_lang, args.timeout_s, env
                )
                if w_rss is not None:
                    peak_rss_mb = max(peak_rss_mb or 0.0, w_rss)
                if w_rc != 0 or w_to:
                    rc, timed_out, err_tail = w_rc, w_to, f"pandoc wrap failed: {w_err}"

    elif tool == "pdf_craft":
        py = str(info["bin"])
        analysing_dir = work_dir / "analysing"
        pcex_path = work_dir / f"{book_id}.pcex"
        driver = (
            "from pathlib import Path\n"
            "import sys\n"
            "from pdf_craft import PDFCraft, BookMeta\n"
            "src, dst, adir, pcex, bid = sys.argv[1:6]\n"
            "craft = PDFCraft()\n"
            "craft.convert_pdf_to_epub(\n"
            "    source=Path(src),\n"
            "    output=Path(dst),\n"
            "    analysing_path=Path(adir),\n"
            "    extraction_path=Path(pcex),\n"
            "    book_meta=BookMeta(title=bid),\n"
            ")\n"
        )
        cmd = [py, "-c", driver, str(pdf_path), str(out_epub), str(analysing_dir), str(pcex_path), book_id]
        cli_cmd = ["python", "-c", "PDFCraft().convert_pdf_to_epub(source=<pdf>, output=<epub>, extraction_path=<.pcex>)"]
        rc, timed_out, extract_ms, peak_rss_mb, err_tail = run_timed(cmd, args.timeout_s, env)

    else:
        raise ValueError(f"unsupported tool: {tool}")

    total_ms = int((time.perf_counter() - t0_total) * 1000)
    epub_bytes = out_epub.stat().st_size if out_epub.is_file() else 0
    if timed_out:
        status = "timeout"
    elif rc != 0:
        status = "error"
    elif epub_bytes == 0:
        status = "empty"
    else:
        status = "ok"

    ec = run_epubcheck(out_epub) if (status == "ok" and not args.no_epubcheck) else None
    imgs = count_epub_images(out_epub) if status == "ok" else 0
    sec_per_page = round((total_ms / 1000.0) / pages, 3) if pages and pages > 0 else None
    return {
        "book_id": book_id,
        "pages": pages,
        "pdf_sha256": pdf_sha,
        "status": status,
        "exit_code": rc,
        "timed_out": timed_out,
        "extract_ms": extract_ms,
        "wrap_ms": wrap_ms,
        "elapsed_ms": total_ms,
        "elapsed_s": round(total_ms / 1000.0, 2),
        "sec_per_page": sec_per_page,
        "peak_rss_mb": peak_rss_mb,
        "epub_bytes": epub_bytes,
        "epub_sha256": sha256_file(out_epub) if status == "ok" else None,
        "epub_path": out_epub.name if status == "ok" else None,
        "lang_detected": lang_detected,
        "images_embedded": imgs,
        "epubcheck": ec,
        "command": cli_cmd,
        "pandoc_command": pandoc_cmd,
        "error": err_tail[-400:] if status != "ok" and err_tail else None,
    }


def cli_template_for_tool(tool: str, info: dict[str, Any], args: argparse.Namespace) -> str:
    if tool == "calibre":
        return "ebook-convert <pdf> <epub>"
    if tool == "docling":
        ocr_part = f"--ocr-engine {args.docling_ocr_engine}"
        if args.docling_ocr_lang:
            ocr_part += f" --ocr-lang {args.docling_ocr_lang}"
        return (
            f"docling convert --to md --image-export-mode referenced --device {args.docling_device} {ocr_part} "
            f"--output <work_dir> <pdf>  &&  pandoc -f markdown-yaml_metadata_block -t epub3 "
            f"--resource-path <md_dir:image_dirs> --metadata title=<book_id> --metadata lang=<auto_script> --toc"
        )
    if tool in {"mineru", "mineru_standard", "mineru_flash"}:
        tier = info.get("tier", "standard")
        return (
            f"mineru-kit parse <pdf> -o <work_dir> --tier {tier} -f markdown  &&  "
            f"pandoc -f markdown-yaml_metadata_block -t epub3 --resource-path <md_dir:image_dirs> "
            f"--metadata title=<book_id> --metadata lang=<auto_script> --toc"
        )
    if tool == "marker":
        return (
            f"marker_single <pdf> --output_dir <work_dir> --output_format markdown --mode {args.marker_mode}  &&  "
            f"pandoc -f markdown-yaml_metadata_block -t epub3 --resource-path <md_dir:image_dirs> "
            f"--metadata title=<book_id> --metadata lang=<auto_script> --toc"
        )
    if tool == "pdf_craft":
        return "PDFCraft().convert_pdf_to_epub(source=<pdf>, output=<epub>, analysing_path=<dir>, extraction_path=<.pcex>, book_meta=BookMeta(title=<book_id>))"
    return tool


def render_run_md(manifest: dict[str, Any]) -> str:
    tool = manifest["tool"]
    host = manifest["host"]
    books: list[dict[str, Any]] = manifest["books"]
    ok = [b for b in books if b["status"] == "ok"]
    failed = [b for b in books if b["status"] in {"error", "empty"}]
    timeouts = [b for b in books if b["status"] == "timeout"]
    skipped = [b for b in books if b["status"] == "skipped_existing"]
    blocked = manifest.get("blocked_reason")

    total_pages = sum(b["pages"] or 0 for b in ok)
    total_s = round(sum(b["elapsed_s"] for b in ok), 2)
    spp_vals = sorted(b["sec_per_page"] for b in ok if b.get("sec_per_page") is not None)
    mean_spp = round(total_s / total_pages, 3) if total_pages > 0 else None
    med_spp = spp_vals[len(spp_vals) // 2] if spp_vals else None
    est_519_min = round((mean_spp * 519.0) / 60.0, 1) if mean_spp is not None else None

    ec_checked = [b for b in ok if b.get("epubcheck") is not None]
    ec_pass = sum(1 for b in ec_checked if b["epubcheck"]["passed"])
    ec_str = f"{ec_pass}/{len(ec_checked)}" if ec_checked else "N/A"

    lines = [
        f"# Competitor Run Report: `{tool}`",
        "",
        f"- **Generated (UTC):** `{manifest['timestamp_utc']}`",
        f"- **Tool Version:** `{manifest['tool_version']}`",
        f"- **License:** `{manifest['license']}`",
        f"- **Device / Mode:** `{manifest['device']}`",
        f"- **Pandoc EPUB 3.3 Wrap:** `{'yes (' + str(manifest.get('pandoc_version')) + ')' if manifest.get('pandoc_wrapped') else 'no (native EPUB)'}`",
        f"- **EPUBCheck:** `{manifest.get('epubcheck_version') or 'not run'}`",
        f"- **Host:** `{host['os']} {host['mac_ver'] or host['os_release']} / {host['arch']} / {host['cpu']} / {host['memory_gib']} GiB RAM`",
        f"- **Timeout / Book:** `{manifest['timeout_s']}s` (`0` = unlimited)",
        f"- **CLI Template:** `{manifest['cli_template']}`",
        "",
    ]

    if manifest.get("sub_versions"):
        subs_txt = ", ".join(f"`{k}=={v}`" for k, v in sorted(manifest["sub_versions"].items()))
        lines.extend([f"- **Key Sub-Packages:** {subs_txt}", ""])

    if blocked:
        lines.extend(
            [
                "## Status: BLOCKED",
                "",
                f"> {blocked}",
                "",
            ]
        )

    lines.extend(
        [
            "## Summary",
            "",
            "| Books | OK | Failed | Timeout | Skipped | Total Pages (OK) | Total Wall (s) | Mean s/p | Median s/p | Est. 519p (min) | EPUBCheck Pass |",
            "|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|",
            f"| {len(books)} | {len(ok)} | {len(failed)} | {len(timeouts)} | {len(skipped)} | {total_pages} | {total_s:.2f} | "
            f"{mean_spp if mean_spp is not None else 'N/A'} | {med_spp if med_spp is not None else 'N/A'} | "
            f"{est_519_min if est_519_min is not None else 'N/A'} | {ec_str} |",
            "",
            "## Per-Book Results",
            "",
            "| Book ID | Pages | Status | Exit | Extract (s) | Wrap (s) | Total (s) | s/p | RSS (MB) | EPUB Bytes | Imgs | Lang | EPUBCheck (F/E/W) |",
            "|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---|",
        ]
    )

    for b in books:
        ec = b.get("epubcheck")
        ec_cell = (
            f"{'PASS' if ec['passed'] else 'FAIL'} ({ec['fatal']}/{ec['error']}/{ec['warning']})"
            if ec is not None
            else ("N/A" if b["status"] != "ok" else "skipped")
        )
        rss = f"{b['peak_rss_mb']:.1f}" if b.get("peak_rss_mb") is not None else "N/A"
        lines.append(
            f"| `{b['book_id']}` | {b['pages'] if b.get('pages') is not None else 'N/A'} | `{b['status']}` | "
            f"{b['exit_code']} | {b.get('extract_ms', 0) / 1000.0:.2f} | {b.get('wrap_ms', 0) / 1000.0:.2f} | "
            f"{b['elapsed_s']:.2f} | {b['sec_per_page'] if b.get('sec_per_page') is not None else 'N/A'} | "
            f"{rss} | {b.get('epub_bytes', 0)} | {b.get('images_embedded', 0)} | `{b.get('lang_detected') or 'auto'}` | {ec_cell} |"
        )

    issues = [b for b in books if b.get("error") or (b.get("epubcheck") and not b["epubcheck"]["passed"])]
    if issues:
        lines.extend(["", "## Failures & EPUBCheck Diagnostics", ""])
        for b in issues:
            if b.get("error"):
                clean_err = b["error"].replace("\n", " ").strip()[:240]
                lines.append(f"- `{b['book_id']}` (`{b['status']}`, exit={b['exit_code']}): `{clean_err}`")
            elif b.get("epubcheck") and not b["epubcheck"]["passed"]:
                lines.append(f"- `{b['book_id']}` (EPUBCheck FAIL): `{b['epubcheck'].get('first_error') or 'see epubcheck JSON'}`")

    lines.append("")
    return "\n".join(lines)


def shard_pdfs(pdfs: list[pathlib.Path], shard_spec: str) -> list[pathlib.Path]:
    """LPT page-balanced deterministic shard assignment (`K/N`, 0-indexed)."""
    if not shard_spec:
        return pdfs
    parts = shard_spec.split("/")
    if len(parts) != 2 or not parts[0].isdigit() or not parts[1].isdigit():
        raise SystemExit(f"FATAL: invalid --shard '{shard_spec}', expected K/N (0-indexed)")
    k, n = int(parts[0]), int(parts[1])
    if n <= 0 or not (0 <= k < n):
        raise SystemExit(f"FATAL: invalid --shard '{shard_spec}', require 0 <= K < N")
    weighted = [(get_pdf_page_count(p) or 1, p.stem, p) for p in pdfs]
    weighted.sort(key=lambda t: (-t[0], t[1]))
    bucket_pages = [0] * n
    buckets: list[list[pathlib.Path]] = [[] for _ in range(n)]
    for pg, _, p in weighted:
        idx = min(range(n), key=lambda i: (bucket_pages[i], i))
        buckets[idx].append(p)
        bucket_pages[idx] += pg
    return sorted(buckets[k], key=lambda p: p.stem)


def colab_worker_source() -> str:
    return textwrap.dedent(
        '''\
        #!/usr/bin/env python3
        """Standalone CUDA worker for pdf-craft 2.7.1 on Google Colab NVIDIA L4.

        Upload this script + a tarball of PDFs (NO truth files!) to /content/, then run:
          colab new -s pdfcraft-l4 --gpu L4
          colab ssh -s pdfcraft-l4 -- 'apt-get update -qq && apt-get install -y -qq poppler-utils libpoppler-glib8' </dev/null
          colab install -s pdfcraft-l4 'pdf-craft[local]==2.7.1'
          colab upload -s pdfcraft-l4 ./pdfs.tar /content/pdfs.tar
          colab upload -s pdfcraft-l4 ./colab_pdfcraft_worker.py /content/colab_pdfcraft_worker.py
          colab exec -s pdfcraft-l4 --timeout 0 -f ./colab_pdfcraft_worker.py
          colab download -s pdfcraft-l4 /content/pdf_craft_out.tar.gz ./pdf_craft_out.tar.gz
          colab stop -s pdfcraft-l4
        """

        from __future__ import annotations

        import asyncio
        import datetime as dt
        import hashlib
        import importlib.metadata as meta
        import json
        import os
        import pathlib
        import platform
        import shutil
        import subprocess
        import tarfile
        import tempfile
        import time
        import traceback

        import torch
        from pdf_craft import BookMeta, PDFCraft, PDFOptions, predownload_models

        PDF_TAR = pathlib.Path(os.environ.get("PDF_TAR", "/content/pdfs.tar"))
        PDF_DIR = pathlib.Path(os.environ.get("PDF_DIR", "/content/pdfs"))
        OUT_DIR = pathlib.Path(os.environ.get("OUT_DIR", "/content/pdf_craft_out"))
        WORK_DIR = pathlib.Path(os.environ.get("WORK_DIR", "/content/pdf_craft_work"))
        OUT_TAR = pathlib.Path(os.environ.get("OUT_TAR", "/content/pdf_craft_out.tar.gz"))
        TIMEOUT_S = int(os.environ.get("BOOK_TIMEOUT_S", "0"))
        SHARD = os.environ.get("SHARD", "")  # optional "K/N"


        def sha256_file(path: pathlib.Path) -> str:
            h = hashlib.sha256()
            with path.open("rb") as f:
                for chunk in iter(lambda: f.read(65536), b""):
                    h.update(chunk)
            return h.hexdigest()


        def pdf_pages(path: pathlib.Path) -> int | None:
            try:
                from pypdf import PdfReader
                return len(PdfReader(str(path)).pages)
            except Exception:
                return None


        def select_shard(pdfs: list[pathlib.Path], spec: str) -> list[pathlib.Path]:
            if not spec:
                return pdfs
            k_s, n_s = spec.split("/")
            k, n = int(k_s), int(n_s)
            weighted = sorted(((pdf_pages(p) or 1, p.stem, p) for p in pdfs), key=lambda t: (-t[0], t[1]))
            totals = [0] * n
            buckets: list[list[pathlib.Path]] = [[] for _ in range(n)]
            for pg, _, p in weighted:
                i = min(range(n), key=lambda j: (totals[j], j))
                buckets[i].append(p)
                totals[i] += pg
            return sorted(buckets[k], key=lambda p: p.stem)


        def main() -> None:
            assert torch.cuda.is_available(), "CUDA required! Allocate --gpu L4 (do NOT use T4: 12 GiB host RAM OOMs DeepSeek-OCR)."
            gpu_name = torch.cuda.get_device_name(0)
            vram_mib = round(torch.cuda.get_device_properties(0).total_memory / (1024**2), 1)
            mem_kb = 0
            for line in pathlib.Path("/proc/meminfo").read_text().splitlines():
                if line.startswith("MemTotal:"):
                    mem_kb = int(line.split()[1])
                    break
            host_gib = round(mem_kb / (1024**2), 1)
            print(f"[env] GPU={gpu_name} VRAM={vram_mib}MiB HostRAM={host_gib}GiB PyTorch={torch.__version__}", flush=True)
            if host_gib < 24:
                print(f"[warn] HostRAM={host_gib}GiB < 24GiB; DeepSeek-OCR peaks ~30-32GiB RSS!", flush=True)

            if PDF_TAR.is_file() and not PDF_DIR.is_dir():
                PDF_DIR.mkdir(parents=True, exist_ok=True)
                with tarfile.open(PDF_TAR, "r:*") as tf:
                    tf.extractall(PDF_DIR)

            OUT_DIR.mkdir(parents=True, exist_ok=True)
            WORK_DIR.mkdir(parents=True, exist_ok=True)

            t_dl = time.perf_counter()
            import concurrent.futures, inspect
            dl_res = predownload_models()
            if inspect.isawaitable(dl_res):
                with concurrent.futures.ThreadPoolExecutor(1) as ex:
                    ex.submit(asyncio.run, dl_res).result()
            dl_ms = int((time.perf_counter() - t_dl) * 1000)
            print(f"[models] predownload_models done in {dl_ms}ms", flush=True)

            pdfs = sorted(p for p in PDF_DIR.rglob("*.pdf") if p.is_file() and not p.name.startswith("._"))
            pdfs = select_shard(pdfs, SHARD)
            print(f"[run] {len(pdfs)} PDFs (shard={SHARD or 'all'})", flush=True)

            subs = {}
            for pkg in ["pdf-craft", "doc-page-extractor", "epub-generator", "torch", "transformers", "pypdf", "pdf2image"]:
                try:
                    subs[pkg] = meta.version(pkg)
                except Exception:
                    pass

            craft = PDFCraft(pdf=PDFOptions())
            books = []
            for idx, pdf in enumerate(pdfs, start=1):
                bid = pdf.stem
                pages = pdf_pages(pdf)
                out_epub = OUT_DIR / f"{bid}.epub"
                if out_epub.is_file() and out_epub.stat().st_size > 0:
                    print(f"[{idx}/{len(pdfs)}] skip existing {bid}", flush=True)
                    books.append({"book_id": bid, "pages": pages, "status": "skipped_existing", "exit_code": 0, "elapsed_ms": 0, "elapsed_s": 0.0, "sec_per_page": None, "epub_bytes": out_epub.stat().st_size, "epub_path": out_epub.name})
                    continue

                bwork = WORK_DIR / bid
                bwork.mkdir(parents=True, exist_ok=True)
                adir = bwork / "analysing"
                pcex = bwork / f"{bid}.pcex"
                t0 = time.perf_counter()
                status, rc, err = "ok", 0, None
                try:
                    with concurrent.futures.ThreadPoolExecutor(1) as _ex:
                        _ex.submit(
                            craft.convert_pdf_to_epub,
                            source=pdf,
                            output=out_epub,
                            analysing_path=adir,
                            extraction_path=pcex,
                            book_meta=BookMeta(title=bid),
                        ).result()
                    if not out_epub.is_file() or out_epub.stat().st_size == 0:
                        status, rc, err = "empty", 3, "epub missing or empty"
                except Exception as exc:
                    status, rc = "error", 1
                    err = f"{type(exc).__name__}: {exc}"
                    traceback.print_exc()
                elapsed_ms = int((time.perf_counter() - t0) * 1000)
                spp = round((elapsed_ms / 1000.0) / pages, 3) if pages else None
                b_bytes = out_epub.stat().st_size if out_epub.is_file() else 0
                print(f"[{idx}/{len(pdfs)}] {bid} pages={pages} status={status} elapsed={elapsed_ms/1000:.1f}s ({spp} s/p) bytes={b_bytes}", flush=True)
                books.append({
                    "book_id": bid,
                    "pages": pages,
                    "pdf_sha256": sha256_file(pdf),
                    "status": status,
                    "exit_code": rc,
                    "timed_out": False,
                    "extract_ms": elapsed_ms,
                    "wrap_ms": 0,
                    "elapsed_ms": elapsed_ms,
                    "elapsed_s": round(elapsed_ms / 1000.0, 2),
                    "sec_per_page": spp,
                    "peak_rss_mb": None,
                    "epub_bytes": b_bytes,
                    "epub_sha256": sha256_file(out_epub) if status == "ok" else None,
                    "epub_path": out_epub.name if status == "ok" else None,
                    "lang_detected": None,
                    "images_embedded": None,
                    "epubcheck": None,
                    "command": ["PDFCraft().convert_pdf_to_epub(extraction_path=<.pcex>)"],
                    "error": err[:400] if err else None,
                })
                shutil.rmtree(bwork, ignore_errors=True)

            manifest = {
                "tool": "pdf_craft",
                "timestamp_utc": dt.datetime.now(dt.timezone.utc).isoformat(),
                "tool_version": subs.get("pdf-craft", "unknown"),
                "sub_versions": subs,
                "license": "MIT",
                "device": f"cuda:{gpu_name} (VRAM {vram_mib} MiB, HostRAM {host_gib} GiB)",
                "pandoc_wrapped": False,
                "pandoc_version": None,
                "epubcheck_version": None,
                "timeout_s": TIMEOUT_S,
                "shard": SHARD or None,
                "predownload_ms": dl_ms,
                "host": {"os": platform.system(), "os_release": platform.release(), "mac_ver": None, "arch": platform.machine(), "cpu": gpu_name, "memory_gib": host_gib, "python": platform.python_version()},
                "cli_template": "PDFCraft().convert_pdf_to_epub(source=<pdf>, output=<epub>, analysing_path=<dir>, extraction_path=<.pcex>, book_meta=BookMeta(title=<book_id>))",
                "books": books,
            }
            (OUT_DIR / "manifest.json").write_text(json.dumps(manifest, indent=2, ensure_ascii=False), encoding="utf-8")
            with tarfile.open(OUT_TAR, "w:gz") as tf:
                for p in sorted(OUT_DIR.iterdir()):
                    tf.add(p, arcname=p.name)
            print(f"[done] wrote {OUT_TAR} ({OUT_TAR.stat().st_size} bytes)", flush=True)


        if __name__ == "__main__":
            main()
        '''
    )


def emit_colab_script(path: pathlib.Path) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(colab_worker_source(), encoding="utf-8")
    path.chmod(0o755)
    py_compile.compile(str(path), doraise=True)
    print(f"[colab] emitted and syntax-checked {path}")


def normalize_tools(raw: str) -> list[str]:
    if raw.strip().lower() == "all":
        return list(CANONICAL_TOOLS)
    out: list[str] = []
    for item in raw.split(","):
        t = item.strip().lower()
        if not t:
            continue
        t = TOOL_ALIASES.get(t, t)
        if t not in {"calibre", "docling", "mineru", "mineru_standard", "mineru_flash", "marker", "pdf_craft"}:
            raise SystemExit(f"FATAL: unknown tool '{item}'. Choose from: calibre,docling,mineru,mineru_standard,mineru_flash,marker,pdf_craft,all")
        if t not in out:
            out.append(t)
    return out


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description="Run unspine v2.2 competitors into handoff-ready EPUBs + RUN.md.")
    ap.add_argument("--pdf-dir", default="", help="Directory of input *.pdf files (read-only; never copied into repo).")
    ap.add_argument("--out-root", default="", help="Root directory for <tool>/<book_id>.epub + RUN.md + manifest.json.")
    ap.add_argument("--tools", default="calibre,docling,mineru,marker,pdf_craft", help="Comma-separated tools or 'all'.")
    ap.add_argument("--timeout-s", type=int, default=600, help="Per-book timeout in seconds (0 = unlimited).")
    ap.add_argument("--skip-existing", action="store_true", help="Skip books that already have a non-empty <book_id>.epub.")
    ap.add_argument("--max-books", type=int, default=0, help="Limit number of books (0 = all; for rehearsal).")
    ap.add_argument("--only-books", default="", help="Comma-separated book_ids (PDF stems) to run.")
    ap.add_argument("--shard", default="", help="Optional LPT page-balanced shard K/N (0-indexed).")
    ap.add_argument("--marker-mode", default="auto", choices=["auto", "no_ocr", "fast", "balanced", "vllm", "indra", "surya", "accurate"])
    ap.add_argument("--mineru-tier", default="standard", choices=["flash", "basic", "standard", "advanced"])
    ap.add_argument("--docling-device", default="auto", choices=["auto", "cpu", "cuda", "mps", "xpu"])
    ap.add_argument(
        "--docling-ocr-engine",
        default=("ocrmac" if platform.system() == "Darwin" else "auto"),
        help="Docling OCR engine (default: ocrmac on macOS, auto elsewhere).",
    )
    ap.add_argument(
        "--docling-ocr-lang",
        default=("ko-KR,ja-JP,zh-Hans,zh-Hant,en-US" if platform.system() == "Darwin" else ""),
        help="Docling fixed multilingual OCR languages (zero truth leakage; empty for engine default).",
    )
    ap.add_argument("--default-lang", default="en", help="Fallback BCP-47 lang when script detection is inconclusive.")
    ap.add_argument("--no-epubcheck", action="store_true", help="Skip EPUBCheck validation (default: ON when installed).")
    ap.add_argument("--keep-work", action="store_true", help="Keep intermediate Markdown/assets under work dir.")
    ap.add_argument("--work-dir", default="", help="Optional work directory (default: temporary dir outside out-root).")
    ap.add_argument("--emit-colab-script", default="", help="Write standalone CUDA pdf-craft Colab L4 worker script to PATH.")
    args = ap.parse_args(argv)

    if args.emit_colab_script:
        emit_colab_script(pathlib.Path(args.emit_colab_script).resolve())
        if not args.pdf_dir and not args.out_root:
            return 0

    if not args.pdf_dir or not args.out_root:
        raise SystemExit("FATAL: --pdf-dir and --out-root are required (unless running standalone --emit-colab-script)")

    pdf_dir = pathlib.Path(args.pdf_dir).resolve()
    out_root = pathlib.Path(args.out_root).resolve()
    if not pdf_dir.is_dir():
        raise SystemExit(f"FATAL: --pdf-dir not found: {pdf_dir}")

    pdfs = sorted(p for p in pdf_dir.iterdir() if p.is_file() and p.suffix.lower() == ".pdf")
    if args.only_books:
        wanted = {x.strip() for x in args.only_books.split(",") if x.strip()}
        pdfs = [p for p in pdfs if p.stem in wanted]
    if args.shard:
        pdfs = shard_pdfs(pdfs, args.shard)
    if args.max_books > 0:
        pdfs = pdfs[: args.max_books]
    if not pdfs:
        raise SystemExit(f"FATAL: no matching *.pdf files in {pdf_dir}")

    tools = normalize_tools(args.tools)
    env = clean_env()
    host = host_info()
    out_root.mkdir(parents=True, exist_ok=True)
    tmp_ctx: tempfile.TemporaryDirectory[str] | None = None
    if args.work_dir:
        base_work = pathlib.Path(args.work_dir).resolve()
        base_work.mkdir(parents=True, exist_ok=True)
    else:
        tmp_ctx = tempfile.TemporaryDirectory(prefix="unspine_comp_work_")
        base_work = pathlib.Path(tmp_ctx.name)

    try:
        for tool in tools:
            info = detect_tool(tool, args)
            tool_out = out_root / tool
            tool_out.mkdir(parents=True, exist_ok=True)
            manifest_path = tool_out / "manifest.json"
            prev_by_id: dict[str, dict[str, Any]] = {}
            if args.skip_existing and manifest_path.is_file():
                try:
                    prev = json.loads(manifest_path.read_text(encoding="utf-8"))
                    for row in prev.get("books", []):
                        if isinstance(row, dict) and row.get("book_id"):
                            prev_by_id[str(row["book_id"])] = row
                except (OSError, json.JSONDecodeError):
                    pass

            books: list[dict[str, Any]] = []
            blocked = info.get("blocked_reason")
            if blocked:
                print(f"[{tool:15s}] BLOCKED: {blocked}", flush=True)
                for pdf in pdfs:
                    books.append(
                        {
                            "book_id": pdf.stem,
                            "pages": get_pdf_page_count(pdf),
                            "status": "blocked",
                            "exit_code": 127,
                            "timed_out": False,
                            "extract_ms": 0,
                            "wrap_ms": 0,
                            "elapsed_ms": 0,
                            "elapsed_s": 0.0,
                            "sec_per_page": None,
                            "peak_rss_mb": None,
                            "epub_bytes": 0,
                            "epub_sha256": None,
                            "epub_path": None,
                            "lang_detected": None,
                            "images_embedded": 0,
                            "epubcheck": None,
                            "command": [],
                            "error": blocked,
                        }
                    )
            else:
                print(f"[{tool:15s}] version={info['version']} books={len(pdfs)} timeout={args.timeout_s}s", flush=True)
                for idx, pdf in enumerate(pdfs, start=1):
                    bid = pdf.stem
                    out_epub = tool_out / f"{bid}.epub"
                    if args.skip_existing and out_epub.is_file() and out_epub.stat().st_size > 0:
                        if bid in prev_by_id and prev_by_id[bid].get("status") == "ok":
                            books.append(prev_by_id[bid])
                        else:
                            books.append(
                                {
                                    "book_id": bid,
                                    "pages": get_pdf_page_count(pdf),
                                    "status": "skipped_existing",
                                    "exit_code": 0,
                                    "timed_out": False,
                                    "extract_ms": 0,
                                    "wrap_ms": 0,
                                    "elapsed_ms": 0,
                                    "elapsed_s": 0.0,
                                    "sec_per_page": None,
                                    "peak_rss_mb": None,
                                    "epub_bytes": out_epub.stat().st_size,
                                    "epub_sha256": sha256_file(out_epub),
                                    "epub_path": out_epub.name,
                                    "lang_detected": None,
                                    "images_embedded": count_epub_images(out_epub),
                                    "epubcheck": run_epubcheck(out_epub) if not args.no_epubcheck else None,
                                    "command": [],
                                    "error": None,
                                }
                            )
                        print(f"[{tool:15s}] ({idx}/{len(pdfs)}) {bid} SKIP (existing {out_epub.stat().st_size}B)", flush=True)
                        continue

                    bwork = base_work / tool / bid
                    if bwork.exists():
                        shutil.rmtree(bwork, ignore_errors=True)
                    rec = run_book(tool, info, pdf, out_epub, bwork, args, env)
                    books.append(rec)
                    ec = rec.get("epubcheck")
                    ec_s = f"ec={'PASS' if ec['passed'] else 'FAIL'}({ec['fatal']}/{ec['error']}/{ec['warning']})" if ec else "ec=N/A"
                    print(
                        f"[{tool:15s}] ({idx}/{len(pdfs)}) {bid} status={rec['status']} "
                        f"pg={rec['pages']} t={rec['elapsed_s']:.2f}s ({rec['sec_per_page']} s/p) "
                        f"bytes={rec['epub_bytes']} imgs={rec['images_embedded']} lang={rec['lang_detected']} {ec_s}",
                        flush=True,
                    )
                    if not args.keep_work and bwork.exists():
                        shutil.rmtree(bwork, ignore_errors=True)

            manifest = {
                "tool": tool,
                "timestamp_utc": dt.datetime.now(dt.timezone.utc).isoformat(),
                "tool_version": info["version"],
                "sub_versions": info["sub_versions"],
                "license": info["license"],
                "device": info["device"],
                "pandoc_wrapped": info["pandoc_wrapped"],
                "pandoc_version": info["pandoc_version"],
                "epubcheck_version": None if args.no_epubcheck else info["epubcheck_version"],
                "timeout_s": args.timeout_s,
                "shard": args.shard or None,
                "blocked_reason": blocked,
                "host": host,
                "cli_template": cli_template_for_tool(tool, info, args),
                "books": books,
            }
            manifest_path.write_text(json.dumps(manifest, indent=2, ensure_ascii=False), encoding="utf-8")
            (tool_out / "RUN.md").write_text(render_run_md(manifest), encoding="utf-8")
            print(f"[{tool:15s}] wrote {tool_out / 'RUN.md'} and {manifest_path}", flush=True)
    finally:
        if tmp_ctx is not None and not args.keep_work:
            tmp_ctx.cleanup()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
