#!/usr/bin/env bash
set -euo pipefail

# Installs isolated Python baselines (via uv) and W3C EPUBCheck 5.4.0 locally.
# Everything lives under bench/.tools/ and bench/.venv-*/ (gitignored).
# Usage:
#   ./bench/setup_baselines.sh                # default core set (epubcheck pymupdf docling marker pdfcraft)
#   ./bench/setup_baselines.sh all            # includes mineru (larger torch + llama.cpp download)
#   ./bench/setup_baselines.sh epubcheck docling

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TOOLS_DIR="${SCRIPT_DIR}/.tools"
EPUBCHECK_DIR="${TOOLS_DIR}/epubcheck"
EPUBCHECK_VER="5.4.0"
EPUBCHECK_URL="https://github.com/w3c/epubcheck/releases/download/v${EPUBCHECK_VER}/epubcheck-${EPUBCHECK_VER}.zip"
EPUBCHECK_SHA256="33350c61038e71dfb3d45a76aed04bf5481e6d5500cb780f6e98db8bbd15a28c"
PYTHON_VER="${UNSPINE_BENCH_PYTHON:-3.12}"

PYMUPDF4LLM_SPEC="pymupdf4llm==2.3"
DOCLING_SPEC="docling[ocrmac]==2.159.1"
MARKER_SPEC="marker-pdf==2.2.1"
PDFCRAFT_SPEC="pdf-craft[local]==2.7.1"
MINERU_SPEC="mineru==4.4.6"

if ! command -v uv >/dev/null 2>&1; then
  echo "error: uv is required (https://docs.astral.sh/uv/)" >&2
  exit 1
fi

install_epubcheck() {
  if [[ -f "${EPUBCHECK_DIR}/epubcheck.jar" ]]; then
    echo "[epubcheck] already installed: $(java -jar "${EPUBCHECK_DIR}/epubcheck.jar" --version 2>&1 | head -n1)"
    return 0
  fi
  if ! command -v java >/dev/null 2>&1; then
    echo "error: java (OpenJDK 17+) is required for EPUBCheck" >&2
    return 1
  fi
  mkdir -p "${EPUBCHECK_DIR}"
  local tmp_zip
  tmp_zip="$(mktemp -t epubcheck.XXXXXX.zip)"
  trap 'rm -f "${tmp_zip}"' RETURN
  echo "[epubcheck] downloading v${EPUBCHECK_VER}..."
  curl -fsSL -A "unspine-bench-setup/0.1" -o "${tmp_zip}" "${EPUBCHECK_URL}"
  local got_sha
  if command -v shasum >/dev/null 2>&1; then
    got_sha="$(shasum -a 256 "${tmp_zip}" | awk '{print $1}')"
  else
    got_sha="$(sha256sum "${tmp_zip}" | awk '{print $1}')"
  fi
  if [[ "${got_sha}" != "${EPUBCHECK_SHA256}" ]]; then
    echo "error: epubcheck sha256 mismatch: expected ${EPUBCHECK_SHA256}, got ${got_sha}" >&2
    return 1
  fi
  unzip -q -o "${tmp_zip}" -d "${EPUBCHECK_DIR}"
  mv "${EPUBCHECK_DIR}/epubcheck-${EPUBCHECK_VER}"/* "${EPUBCHECK_DIR}/"
  rmdir "${EPUBCHECK_DIR}/epubcheck-${EPUBCHECK_VER}"
  echo "[epubcheck] ready: $(java -jar "${EPUBCHECK_DIR}/epubcheck.jar" --version 2>&1 | head -n1)"
}

install_venv() {
  local name="$1"
  local spec="$2"
  local venv_dir="${SCRIPT_DIR}/.venv-${name}"
  echo "[${name}] setting up ${venv_dir} with ${spec}"
  if [[ ! -x "${venv_dir}/bin/python" ]]; then
    uv venv --python "${PYTHON_VER}" "${venv_dir}"
  fi
  uv pip install --python "${venv_dir}/bin/python" "${spec}"
  "${venv_dir}/bin/python" -c "
import importlib.metadata as m
pkg = '${spec}'.split('[')[0].split('==')[0]
print(f'[${name}] installed {pkg}=={m.version(pkg)}')
"
}

targets=("$@")
if [[ ${#targets[@]} -eq 0 ]]; then
  targets=(epubcheck pymupdf docling marker pdfcraft)
elif [[ "${targets[0]}" == "all" ]]; then
  targets=(epubcheck pymupdf docling marker pdfcraft mineru)
fi

for target in "${targets[@]}"; do
  case "${target}" in
    epubcheck) install_epubcheck ;;
    pymupdf)   install_venv "pymupdf"  "${PYMUPDF4LLM_SPEC}" ;;
    docling)   install_venv "docling"  "${DOCLING_SPEC}" ;;
    marker)    install_venv "marker"   "${MARKER_SPEC}" ;;
    pdfcraft)  install_venv "pdfcraft" "${PDFCRAFT_SPEC}" ;;
    mineru)    install_venv "mineru"   "${MINERU_SPEC}" ;;
    *)
      echo "error: unknown target '${target}' (choose: epubcheck pymupdf docling marker pdfcraft mineru all)" >&2
      exit 1
      ;;
  esac
done

echo "[done] targets installed: ${targets[*]}"
