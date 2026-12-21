#!/usr/bin/env python3
"""Reproducible builder for the Unspine Real-World Benchmark Corpus.

Assembles 24 diverse candidates across 8 real-world user categories (both PDFs
and single/multi-image sets, including 3 deliberate trap/control candidates):
  - 5 fresh, verified CC BY 4.0 public PDFs (Zenodo & arXiv, zero overlap with
    corpus/v1, corpus/campaign, and corpus/v2 dev/test)
  - 16 hyper-realistic synthetic user-scenario PDFs & image sets
    (smartphone-photographed book pages with real EXIF Orientation 6/8 tags,
    perspective warp, gutter shadows, warm lighting gradients; aged scans with
    bleed-through & 2-up spreads; dark/light Korean tech blog screenshots;
    lecture slides; financial dashboard; vertical Japanese tategaki with ruby;
    STEM math/code/rowspan-colspan tables; Korean literary essay & ops manual)
  - 3 deliberate trap/control candidates to verify the 2-Family Judge Curation
    Gate discriminates rather than rubber-stamping everything.

Outputs (gitignored binary assets under `corpus/realworld/assets/`):
  - corpus/realworld/assets/<id>/...
  - corpus/realworld/assets/_previews/<id>.png   (rendered preview for judges)
  - corpus/realworld/assets/candidates.json      (all 24 candidates + metadata)
"""

from __future__ import annotations

import datetime as dt
import hashlib
import io
import json
import math
import os
import random
import re
import subprocess
import sys
import tempfile
import urllib.parse
import urllib.request
from pathlib import Path
from typing import Any

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont, ImageOps
from pypdf import PdfReader, PdfWriter
from reportlab.lib import colors
from reportlab.lib.pagesizes import A4, landscape
from reportlab.lib.styles import ParagraphStyle
from reportlab.lib.units import mm
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfbase.ttfonts import TTFont
from reportlab.pdfgen import canvas as rl_canvas
from reportlab.platypus import (
    PageBreak,
    Paragraph,
    SimpleDocTemplate,
    Spacer,
    Table,
    TableStyle,
)

REPO_ROOT = Path(__file__).resolve().parents[2]
OUT_ROOT = REPO_ROOT / "corpus" / "realworld"
ASSETS_DIR = OUT_ROOT / "assets"
PREVIEW_DIR = ASSETS_DIR / "_previews"
CANDIDATES_JSON = ASSETS_DIR / "candidates.json"

UA = {"User-Agent": "UnspineRealWorldCorpus/1.0"}


# ---------------------------------------------------------------------------
# Font discovery (no hardcoded user home paths)
# ---------------------------------------------------------------------------

def _first_existing(candidates: list[str | Path]) -> Path | None:
    for c in candidates:
        p = Path(c).expanduser()
        if p.is_file():
            return p
    return None


def _discover_fonts() -> dict[str, tuple[Path | None, int]]:
    home_fonts = Path.home() / "Library" / "Fonts"
    return {
        "kr_serif_tt": (_first_existing([
            "/System/Library/Fonts/Supplemental/AppleMyungjo.ttf",
            "/usr/share/fonts/opentype/noto/NotoSerifCJK-Regular.ttc",
        ]), 0),
        "kr_sans_tt": (_first_existing([
            "/System/Library/Fonts/Supplemental/AppleGothic.ttf",
            "/Library/Fonts/Arial Unicode.ttf",
            "/usr/share/fonts/truetype/nanum/NanumGothic.ttf",
        ]), 0),
        "arial_uni": (_first_existing([
            "/Library/Fonts/Arial Unicode.ttf",
            "/System/Library/Fonts/Supplemental/AppleGothic.ttf",
        ]), 0),
        "en_serif_r": (_first_existing([
            "/System/Library/Fonts/Supplemental/Georgia.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf",
        ]), 0),
        "en_serif_b": (_first_existing([
            "/System/Library/Fonts/Supplemental/Georgia Bold.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSerif-Bold.ttf",
        ]), 0),
        "en_serif_i": (_first_existing([
            "/System/Library/Fonts/Supplemental/Georgia Italic.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSerif-Italic.ttf",
        ]), 0),
        "mono_r": (_first_existing([
            "/System/Library/Fonts/Supplemental/Courier New.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
        ]), 0),
        "mono_b": (_first_existing([
            "/System/Library/Fonts/Supplemental/Courier New Bold.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf",
        ]), 0),
        # Pillow-compatible OTF/TTC fonts for crisp raster typography
        "pil_kr_sans": (_first_existing([
            "/System/Library/Fonts/AppleSDGothicNeo.ttc",
            home_fonts / "NotoSansCJK.ttc",
            "/System/Library/Fonts/Supplemental/AppleGothic.ttf",
        ]), 0),
        "pil_kr_serif": (_first_existing([
            "/System/Library/Fonts/Supplemental/AppleMyungjo.ttf",
            "/System/Library/Fonts/AppleSDGothicNeo.ttc",
        ]), 0),
        "pil_ja_serif": (_first_existing([
            "/System/Library/Fonts/ヒラギノ明朝 ProN.ttc",
            "/System/Library/Fonts/Supplemental/AppleMyungjo.ttf",
            "/Library/Fonts/Arial Unicode.ttf",
        ]), 0),
        "pil_ja_sans": (_first_existing([
            "/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc",
            home_fonts / "NotoSansCJK.ttc",
            "/Library/Fonts/Arial Unicode.ttf",
        ]), 0),
        "pil_zh_sans": (_first_existing([
            "/System/Library/Fonts/Hiragino Sans GB.ttc",
            home_fonts / "NotoSansCJK.ttc",
            "/Library/Fonts/Arial Unicode.ttf",
        ]), 0),
        "pil_en_serif": (_first_existing([
            "/System/Library/Fonts/Supplemental/Georgia.ttf",
            "/System/Library/Fonts/Palatino.ttc",
        ]), 0),
        "pil_en_serif_b": (_first_existing([
            "/System/Library/Fonts/Supplemental/Georgia Bold.ttf",
            "/System/Library/Fonts/Supplemental/Georgia.ttf",
        ]), 0),
        "pil_en_serif_i": (_first_existing([
            "/System/Library/Fonts/Supplemental/Georgia Italic.ttf",
            "/System/Library/Fonts/Supplemental/Georgia.ttf",
        ]), 0),
        "pil_en_sans": (_first_existing([
            "/System/Library/Fonts/Avenir Next.ttc",
            "/System/Library/Fonts/HelveticaNeue.ttc",
            "/System/Library/Fonts/Supplemental/Georgia.ttf",
        ]), 0),
        "pil_en_sans_b": (_first_existing([
            "/System/Library/Fonts/Avenir Next.ttc",
            "/System/Library/Fonts/HelveticaNeue.ttc",
        ]), 0),
        "pil_mono": (_first_existing([
            "/System/Library/Fonts/Menlo.ttc",
            "/System/Library/Fonts/Supplemental/Courier New.ttf",
        ]), 0),
    }


FONTS = _discover_fonts()
_RL_REGISTERED = False


def register_rl_fonts() -> None:
    global _RL_REGISTERED
    if _RL_REGISTERED:
        return
    for key, rl_name in [
        ("kr_serif_tt", "KR_SERIF"),
        ("kr_sans_tt", "KR_SANS"),
        ("arial_uni", "CJK_UNI"),
        ("en_serif_r", "EN_SERIF"),
        ("en_serif_b", "EN_SERIF_B"),
        ("en_serif_i", "EN_SERIF_I"),
        ("mono_r", "MONO"),
        ("mono_b", "MONO_B"),
    ]:
        path, idx = FONTS[key]
        if path is None:
            raise RuntimeError(f"Required TrueType font missing for {key}")
        if path.suffix.lower() == ".ttc":
            pdfmetrics.registerFont(TTFont(rl_name, str(path), subfontIndex=idx))
        else:
            pdfmetrics.registerFont(TTFont(rl_name, str(path)))
    _RL_REGISTERED = True


def pil_font(key: str, size: int, index: int | None = None) -> ImageFont.FreeTypeFont:
    path, default_idx = FONTS[key]
    if path is None:
        return ImageFont.load_default()
    idx = default_idx if index is None else index
    try:
        return ImageFont.truetype(str(path), size, index=idx)
    except Exception:
        return ImageFont.truetype(str(path), size)


# ---------------------------------------------------------------------------
# Overlap guard & hashing
# ---------------------------------------------------------------------------

def load_excluded_tokens() -> set[str]:
    excl: set[str] = set()
    sys.path.insert(0, str(REPO_ROOT / "corpus" / "v2"))
    try:
        from real_public_specs import EXCLUDED_V1_AND_CAMPAIGN_TOKENS  # type: ignore
        excl.update(EXCLUDED_V1_AND_CAMPAIGN_TOKENS)
    except Exception:
        pass
    v2_m = REPO_ROOT / "corpus" / "v2" / "manifest.json"
    if v2_m.is_file():
        data = json.loads(v2_m.read_text(encoding="utf-8"))
        for b in data.get("books", []):
            u = b.get("landing_url") or ""
            if u:
                excl.add(u)
                m = re.search(r"zenodo\.(\d+)|arxiv\.org/abs/([\d.]+)", u)
                if m:
                    excl.add(m.group(0))
    return excl


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def fetch_bytes(url: str, timeout: int = 40) -> bytes:
    req = urllib.request.Request(url, headers=UA)
    with urllib.request.urlopen(req, timeout=timeout) as resp:
        return resp.read()


def slice_pdf_deterministic(src_bytes: bytes, max_pages: int, out_path: Path) -> int:
    reader = PdfReader(io.BytesIO(src_bytes))
    n = min(len(reader.pages), max_pages)
    writer = PdfWriter()
    for i in range(n):
        writer.add_page(reader.pages[i])
    writer.add_metadata({
        "/Producer": "unspine-realworld-builder",
        "/Creator": "unspine-realworld-builder",
        "/CreationDate": "D:20261221000000Z",
        "/ModDate": "D:20261221000000Z",
    })
    out_path.parent.mkdir(parents=True, exist_ok=True)
    with open(out_path, "wb") as f:
        writer.write(f)
    return n


def images_to_pdf_deterministic(images: list[Image.Image], out_path: Path, page_size_pt: tuple[float, float]) -> None:
    """Embed RGB Pillow images into a deterministic ReportLab PDF (zero native text)."""
    out_path.parent.mkdir(parents=True, exist_ok=True)
    c = rl_canvas.Canvas(str(out_path), pagesize=page_size_pt, invariant=1)
    c.setTitle(out_path.stem)
    c.setCreator("unspine-realworld-builder")
    pw, ph = page_size_pt
    for img in images:
        buf = io.BytesIO()
        img.convert("RGB").save(buf, format="JPEG", quality=86, subsampling=1)
        buf.seek(0)
        from reportlab.lib.utils import ImageReader
        c.drawImage(ImageReader(buf), 0, 0, width=pw, height=ph)
        c.showPage()
    c.save()


# ---------------------------------------------------------------------------
# Realistic camera / paper degradation helpers
# ---------------------------------------------------------------------------

def _find_perspective_coeffs(dst_pts: list[tuple[float, float]], src_pts: list[tuple[float, float]]) -> list[float]:
    matrix = []
    for (dx, dy), (sx, sy) in zip(dst_pts, src_pts):
        matrix.append([dx, dy, 1, 0, 0, 0, -sx * dx, -sx * dy])
        matrix.append([0, 0, 0, dx, dy, 1, -sy * dx, -sy * dy])
    a = np.asarray(matrix, dtype=np.float64)
    b = np.asarray([c for pt in src_pts for c in pt], dtype=np.float64)
    res = np.linalg.lstsq(a, b, rcond=None)[0]
    return res.tolist()


def apply_aged_scan(img: Image.Image, rng: random.Random, skew_deg: float, bleed_img: Image.Image | None = None) -> Image.Image:
    rgb = np.asarray(img.convert("RGB"), dtype=np.float32)
    h, w, _ = rgb.shape
    # Warm aged paper tint
    tint = np.array([244 / 255.0, 235 / 255.0, 212 / 255.0], dtype=np.float32)
    rgb = rgb * tint
    # Subtle faint bleed-through from mirrored reverse page
    if bleed_img is not None:
        rev = np.asarray(ImageOps.mirror(bleed_img.convert("RGB").resize((w, h))), dtype=np.float32)
        rev_gray = rev.mean(axis=2, keepdims=True)
        bleed_mask = (255.0 - rev_gray) * 0.055
        rgb = np.clip(rgb - bleed_mask, 0, 255)
    # Paper fiber noise & vignette
    np_rng = np.random.default_rng(rng.randint(1, 10_000_000))
    grain = np_rng.normal(0.0, 3.8, size=(h, w, 1)).astype(np.float32)
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
    nx = (xx / w - 0.5) * 2.0
    ny = (yy / h - 0.5) * 2.0
    vignette = 1.0 - 0.09 * (nx * nx + ny * ny)
    rgb = np.clip((rgb + grain) * vignette[..., None], 0, 255).astype(np.uint8)
    out = Image.fromarray(rgb)
    out = out.rotate(skew_deg, resample=Image.Resampling.BICUBIC, expand=False, fillcolor=(236, 226, 202))
    out = out.filter(ImageFilter.GaussianBlur(radius=0.35))
    return out


def make_smartphone_photo(
    page_img: Image.Image,
    rng: random.Random,
    *,
    desk_color: tuple[int, int, int] = (122, 92, 66),
    exif_orientation: int = 1,
    gutter_side: str = "left",
    warm_strength: float = 0.14,
) -> Image.Image:
    """Place a rendered book page on a wooden/matte desk with perspective warp,
    gutter page-curl shadow, warm indoor lighting gradient, and optional real
    EXIF Orientation tag (6 = 90 CW, 8 = 270 CW stored pixels)."""
    pw, ph = page_img.size
    margin_x = int(pw * 0.09)
    margin_y = int(ph * 0.07)
    cw, ch = pw + margin_x * 2, ph + margin_y * 2

    # Textured desk background
    bg_arr = np.zeros((ch, cw, 3), dtype=np.float32)
    bg_arr[:, :, 0] = desk_color[0]
    bg_arr[:, :, 1] = desk_color[1]
    bg_arr[:, :, 2] = desk_color[2]
    np_rng = np.random.default_rng(rng.randint(1, 10_000_000))
    # Subtle wood grain streaks
    row_var = np_rng.normal(0.0, 5.5, size=(ch, 1, 1)).astype(np.float32)
    pix_noise = np_rng.normal(0.0, 2.8, size=(ch, cw, 1)).astype(np.float32)
    bg_arr = np.clip(bg_arr + row_var + pix_noise, 0, 255).astype(np.uint8)
    canvas = Image.fromarray(bg_arr)

    # Thick subtle paper stack shadow behind page
    shadow = Image.new("RGBA", (cw, ch), (0, 0, 0, 0))
    sd = ImageDraw.Draw(shadow)
    sd.rectangle([margin_x + 8, margin_y + 10, margin_x + pw + 10, margin_y + ph + 12], fill=(20, 15, 10, 120))
    shadow = shadow.filter(ImageFilter.GaussianBlur(radius=14))
    canvas = Image.alpha_composite(canvas.convert("RGBA"), shadow).convert("RGB")

    # Apply subtle page curvature gutter shadow onto page itself
    pg = np.asarray(page_img.convert("RGB"), dtype=np.float32)
    yy, xx = np.mgrid[0:ph, 0:pw].astype(np.float32)
    if gutter_side == "left":
        dist = xx / max(1.0, pw)
        g_shade = 1.0 - 0.24 * np.exp(-dist / 0.055)
    else:
        dist = (pw - 1 - xx) / max(1.0, pw)
        g_shade = 1.0 - 0.24 * np.exp(-dist / 0.055)
    pg = np.clip(pg * g_shade[..., None], 0, 255).astype(np.uint8)
    canvas.paste(Image.fromarray(pg), (margin_x, margin_y))

    # Subtle perspective trapezoid warp (looks handheld from slight angle)
    dx_t = rng.uniform(0.015, 0.032) * cw
    dy_t = rng.uniform(0.008, 0.020) * ch
    dx_b = rng.uniform(0.005, 0.016) * cw
    src = [(0, 0), (cw, 0), (cw, ch), (0, ch)]
    if rng.random() < 0.5:
        dst = [(dx_t, dy_t), (cw - dx_t * 0.6, dy_t * 0.4), (cw - dx_b, ch - dy_t * 0.3), (dx_b * 0.5, ch - dy_t * 0.2)]
    else:
        dst = [(dx_t * 0.5, dy_t * 0.5), (cw - dx_t, dy_t), (cw - dx_b * 0.5, ch - dy_t * 0.2), (dx_b, ch - dy_t * 0.4)]
    coeffs = _find_perspective_coeffs(dst, src)
    warped = canvas.transform((cw, ch), Image.Transform.PERSPECTIVE, coeffs, Image.Resampling.BICUBIC, fillcolor=desk_color)

    # Warm indoor lamp illumination gradient + slight diagonal shadow
    arr = np.asarray(warped, dtype=np.float32)
    yy, xx = np.mgrid[0:ch, 0:cw].astype(np.float32)
    lx = rng.uniform(0.18, 0.82)
    ly = rng.uniform(0.12, 0.45)
    d2 = (xx / cw - lx) ** 2 + (yy / ch - ly) ** 2
    lamp = 1.04 - warm_strength * d2 * 1.4
    warm = np.array([1.02, 0.99, 0.94], dtype=np.float32)
    noise = np_rng.normal(0.0, 2.2, size=(ch, cw, 1)).astype(np.float32)
    arr = np.clip((arr * lamp[..., None] * warm) + noise, 0, 255).astype(np.uint8)
    final_img = Image.fromarray(arr)

    # Apply real EXIF rotation: physically rotate stored pixels inversely so
    # EXIF-aware viewers display upright while naive viewers show sideways!
    if exif_orientation == 6:
        # Viewer rotates 90 CW to display upright -> store rotated 90 CCW (270 CW)
        final_img = final_img.transpose(Image.Transpose.ROTATE_90)
    elif exif_orientation == 8:
        # Viewer rotates 270 CW (90 CCW) to display upright -> store rotated 90 CW
        final_img = final_img.transpose(Image.Transpose.ROTATE_270)
    return final_img


def save_jpeg_with_exif(img: Image.Image, path: Path, orientation: int = 1, quality: int = 84) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    exif = img.getexif()
    exif[274] = orientation  # Orientation tag
    exif[271] = "MobileCamera"
    exif[272] = "ReferencePhone"
    img.save(path, format="JPEG", quality=quality, exif=exif.tobytes(), subsampling=1)


# ---------------------------------------------------------------------------
# Text wrapping & page rendering helpers (Pillow)
# ---------------------------------------------------------------------------

def wrap_mixed_text(draw: ImageDraw.ImageDraw, text: str, font: ImageFont.FreeTypeFont, max_width: int) -> list[str]:
    """Wraps Korean/English/mixed text cleanly respecting spaces and CJK chars."""
    lines: list[str] = []
    for para in text.split("\n"):
        if not para.strip():
            lines.append("")
            continue
        cur = ""
        # Tokenize by spaces keeping delimiters for Latin while splitting CJK gracefully
        tokens = re.findall(r"\S+|\s+", para)
        for tok in tokens:
            cand = cur + tok
            w = draw.textlength(cand, font=font)
            if w <= max_width or not cur:
                if w <= max_width:
                    cur = cand
                else:
                    # Char-level wrap for long CJK/unspaced chunks
                    for ch in tok:
                        if draw.textlength(cur + ch, font=font) <= max_width or not cur:
                            cur += ch
                        else:
                            lines.append(cur.rstrip())
                            cur = ch
            else:
                lines.append(cur.rstrip())
                cur = tok.lstrip()
        if cur:
            lines.append(cur.rstrip())
    return lines


def render_book_page_pil(
    *,
    width: int,
    height: int,
    paper_rgb: tuple[int, int, int],
    header: str,
    folio: str,
    chapter_title: str | None,
    paragraphs: list[str],
    footnote: str | None = None,
    font_body_key: str = "pil_kr_serif",
    font_head_key: str = "pil_kr_sans",
    body_size: int = 30,
    line_gap: int = 18,
    margin_x: int = 110,
    margin_y: int = 120,
) -> Image.Image:
    img = Image.new("RGB", (width, height), paper_rgb)
    draw = ImageDraw.Draw(img)
    f_body = pil_font(font_body_key, body_size)
    f_head = pil_font(font_head_key, int(body_size * 1.45))
    f_hdr = pil_font(font_head_key, max(18, int(body_size * 0.66)))
    f_fn = pil_font(font_body_key, max(18, int(body_size * 0.72)))

    ink = (30, 28, 26)
    muted = (110, 105, 98)

    # Running header & subtle rule
    if header:
        draw.text((margin_x, margin_y - 52), header, font=f_hdr, fill=muted)
        draw.line([(margin_x, margin_y - 20), (width - margin_x, margin_y - 20)], fill=(205, 200, 190), width=2)

    y = margin_y + 18
    text_w = width - 2 * margin_x
    if chapter_title:
        y += 28
        for ln in wrap_mixed_text(draw, chapter_title, f_head, text_w):
            draw.text((margin_x, y), ln, font=f_head, fill=ink)
            y += int(body_size * 1.85)
        draw.line([(margin_x, y + 8), (margin_x + 120, y + 8)], fill=(120, 80, 50), width=3)
        y += 44

    for p in paragraphs:
        if p.startswith("> "):
            # Indented blockquote
            bx = margin_x + 36
            draw.line([(margin_x + 16, y + 4), (margin_x + 16, y + 82)], fill=(150, 145, 138), width=3)
            for ln in wrap_mixed_text(draw, p[2:], f_body, text_w - 44):
                draw.text((bx, y), ln, font=f_body, fill=(65, 62, 58))
                y += body_size + line_gap - 4
            y += 14
            continue
        lines = wrap_mixed_text(draw, p, f_body, text_w)
        for ln in lines:
            draw.text((margin_x, y), ln, font=f_body, fill=ink)
            y += body_size + line_gap
        y += 18

    if footnote:
        fy = height - margin_y - 108
        draw.line([(margin_x, fy - 14), (margin_x + 220, fy - 14)], fill=(160, 155, 148), width=2)
        for ln in wrap_mixed_text(draw, footnote, f_fn, text_w):
            draw.text((margin_x, fy), ln, font=f_fn, fill=muted)
            fy += int(body_size * 1.0)

    if folio:
        fw = draw.textlength(folio, font=f_hdr)
        draw.text(((width - fw) / 2, height - margin_y + 24), folio, font=f_hdr, fill=muted)

    return img


def render_ja_tategaki_page_pil(
    *,
    width: int,
    height: int,
    running_title: str,
    folio: str,
    columns: list[list[tuple[str, str]]],
    paper_rgb: tuple[int, int, int] = (252, 249, 241),
) -> Image.Image:
    """Render authentic Japanese vertical (tategaki) page with ruby furigana.
    Each column is a list of (base_text, ruby_text) segments."""
    img = Image.new("RGB", (width, height), paper_rgb)
    draw = ImageDraw.Draw(img)
    f_main = pil_font("pil_ja_serif", 34)
    f_ruby = pil_font("pil_ja_serif", 15)
    f_meta = pil_font("pil_ja_sans", 19)
    ink = (26, 24, 22)
    muted = (115, 110, 102)

    # Top running header (right-aligned)
    tw = draw.textlength(running_title, font=f_meta)
    draw.text((width - 100 - tw, 58), running_title, font=f_meta, fill=muted)
    draw.line([(100, 92), (width - 100, 92)], fill=(210, 205, 195), width=2)

    col_x = width - 140
    col_step = 82
    top_y = 135
    bottom_y = height - 125
    char_step = 41

    punct_quad = {"。": (14, -14), "、": (14, -14)}
    vert_swap = {"「": "﹁", "」": "﹂", "『": "﹃", "』": "﹄", "ー": "｜", "…": "⋮", "（": "︵", "）": "︶"}

    for col in columns:
        y = top_y
        for base, ruby in col:
            if base == "\n":
                y += char_step // 2
                continue
            start_y = y
            for ch in base:
                if y + char_step > bottom_y:
                    break
                disp = vert_swap.get(ch, ch)
                ox, oy = punct_quad.get(ch, (0, 0))
                draw.text((col_x + ox, y + oy), disp, font=f_main, fill=ink)
                y += char_step
            if ruby:
                ry = start_y + 2
                r_step = max(14, int((len(base) * char_step) / max(1, len(ruby))))
                for rch in ruby:
                    draw.text((col_x + 39, ry), rch, font=f_ruby, fill=(55, 50, 45))
                    ry += min(r_step, 18)
        col_x -= col_step

    fw = draw.textlength(folio, font=f_meta)
    draw.text(((width - fw) / 2, height - 80), folio, font=f_meta, fill=muted)
    return img


# ---------------------------------------------------------------------------
# 1. Real public CC BY 4.0 PDF downloaders (5 fresh docs)
# ---------------------------------------------------------------------------

def fetch_zenodo_pdf(record_id: int, out_path: Path, max_pages: int, excluded: set[str]) -> dict[str, Any]:
    token = f"zenodo.{record_id}"
    assert token not in excluded and not any(t in token for t in excluded), f"Excluded overlap: {token}"
    api_url = f"https://zenodo.org/api/records/{record_id}"
    meta = json.loads(fetch_bytes(api_url, 25).decode("utf-8"))
    md = meta.get("metadata") or {}
    lic_id = ((md.get("license") or {}).get("id") or "").lower()
    if lic_id not in ("cc-by-4.0", "cc0-1.0"):
        raise RuntimeError(f"Zenodo {record_id} license not commercial-safe CC-BY/CC0: {lic_id}")
    pdf_files = [f for f in (meta.get("files") or []) if f.get("key", "").lower().endswith(".pdf")]
    if not pdf_files:
        raise RuntimeError(f"Zenodo {record_id} has no PDF file")
    dl_url = pdf_files[0]["links"]["self"]
    if out_path.is_file() and out_path.read_bytes()[:4] == b"%PDF":
        existing_pages = len(PdfReader(str(out_path)).pages)
        creators = [c.get("name", "") for c in (md.get("creators") or [])][:3]
        return {
            "title": md.get("title", ""),
            "authors": creators,
            "license": lic_id.upper().replace("-", " "),
            "landing_url": f"https://doi.org/10.5281/zenodo.{record_id}",
            "download_url": dl_url,
            "pages": existing_pages,
            "total_source_pages": existing_pages,
        }
    raw_pdf = fetch_bytes(dl_url, 60)
    if not raw_pdf.startswith(b"%PDF"):
        raise RuntimeError(f"Zenodo {record_id} download is not a PDF")
    pages = slice_pdf_deterministic(raw_pdf, max_pages, out_path)
    creators = [c.get("name", "") for c in (md.get("creators") or [])][:3]
    return {
        "title": md.get("title", ""),
        "authors": creators,
        "license": lic_id.upper().replace("-", " "),
        "landing_url": f"https://doi.org/10.5281/zenodo.{record_id}",
        "download_url": dl_url,
        "pages": pages,
        "total_source_pages": len(PdfReader(io.BytesIO(raw_pdf)).pages),
    }


def fetch_arxiv_pdf(arxiv_id: str, out_path: Path, max_pages: int, excluded: set[str]) -> dict[str, Any]:
    assert arxiv_id not in excluded and not any(arxiv_id in t for t in excluded), f"Excluded overlap: {arxiv_id}"
    abs_url = f"https://arxiv.org/abs/{arxiv_id}"
    abs_html = fetch_bytes(abs_url, 25).decode("utf-8", errors="ignore")
    if "licenses/by/4.0" not in abs_html:
        raise RuntimeError(f"arXiv:{arxiv_id} is not verified CC BY 4.0")
    t_m = re.search(r'<h1 class="title[^"]*"><span class="descriptor">Title:</span>(.*?)</h1>', abs_html, re.S)
    title = re.sub(r"<[^>]+>|\s+", " ", t_m.group(1)).strip() if t_m else arxiv_id
    dl_url = f"https://arxiv.org/pdf/{arxiv_id}.pdf"
    if out_path.is_file() and out_path.read_bytes()[:4] == b"%PDF":
        existing_pages = len(PdfReader(str(out_path)).pages)
        return {
            "title": title,
            "authors": [],
            "license": "CC BY 4.0",
            "landing_url": abs_url,
            "download_url": dl_url,
            "pages": existing_pages,
            "total_source_pages": existing_pages,
        }
    raw_pdf = fetch_bytes(dl_url, 60)
    if not raw_pdf.startswith(b"%PDF"):
        raise RuntimeError(f"arXiv:{arxiv_id} download is not a PDF")
    pages = slice_pdf_deterministic(raw_pdf, max_pages, out_path)
    return {
        "title": title,
        "authors": [],
        "license": "CC BY 4.0",
        "landing_url": abs_url,
        "download_url": dl_url,
        "pages": pages,
        "total_source_pages": len(PdfReader(io.BytesIO(raw_pdf)).pages),
    }


# ---------------------------------------------------------------------------
# 2. Synthetic realistic PDF generators
# ---------------------------------------------------------------------------

def build_ko_essay_novel_pdf(out_path: Path) -> tuple[int, str, list[str]]:
    register_rl_fonts()
    out_path.parent.mkdir(parents=True, exist_ok=True)
    chapters = [
        ("제1장  새벽의 골목과 오래된 서점", "“좋은 문장은 천천히 읽을수록 숨소리가 들린다.” — 윤서하, 『종이의 온도』", [
            "겨울의 끝자락, 서울 종로의 좁은 골목에는 아직 찬 공기가 가라앉아 있었다. 셔터가 반쯤 올라간 서점 유리창 너머로 노란 스탠드 불빛이 번져 나왔고, 나무 선반 위에는 지난밤 먼지를 털어 낸 문고판들이 가지런히 누워 있었다. 나는 주머니 속에서 식어 버린 캔커피를 만지작거리며 문턱을 넘었다.",
            "주인장은 고개를 들지 않은 채 만년필로 납품 장부를 적고 있었다. “오늘은 바람이 매섭네요.” 내가 먼저 인사를 건네자, 그는 안경 너머로 웃으며 따뜻한 보리차를 한 잔 내밀었다. 책방 안에는 오래된 한지와 마른 잉크, 그리고 계피가 섞인 듯한 고요한 냄새가 배어 있었다.",
            "“요즘 사람들은 전자책 리더기에 수백 권을 넣고 다닌다고 하더군요.” 주인장이 말했다. “그런데 이상하게도, 스캔한 파일은 글자가 자꾸 뚝뚝 끊겨서 읽기가 피곤하대요. 여백이 무너지고 각주가 본문 한가운데 끼어들면 이야기의 리듬이 깨지니까요.”¹",
            "나는 창가 의자에 앉아 얇은 수필집을 펼쳤다. 페이지 모서리가 닳은 흔적마다 누군가 잠시 멈춰 생각했던 시간이 묻어 있었다. 종이 위에서는 단락과 단락 사이의 흰 공간마저도 목소리를 낸다. 호흡을 고르는 자리, 침묵이 내려앉는 자리, 그리고 다음 장으로 넘어가는 설렘까지 모두 활자가 품은 건축물이었다.",
            "해가 기와지붕 위로 두 뼘쯤 올라왔을 때, 우체부가 초록색 자전거를 세우고 두꺼운 소포를 내려놓았다. 겉봉에는 강원도 정선의 소도시에서 온 손글씨 주소가 적혀 있었다. 주인장은 조심스럽게 끈을 풀며 말했다. “절판된 시집을 구해 달라는 부탁이었어요. 누군가의 기억을 다시 책장에 올려 두는 일이죠.”",
        ], "¹ 각주: 판본 보존과 전자책 가독성의 관계는 한국출판연구소(2025), 『디지털 독서 환경 실태조사』 제3장 참고."),
        ("제2장  기차역 대합실의 편지", "떠나는 사람은 창밖을 보고, 남는 사람은 철길의 울림을 듣는다.", [
            "오후 네 시 반, 완행열차는 안동역 플랫폼으로 천천히 미끄러져 들어왔다. 비가 그친 뒤의 콘크리트 바닥에는 하늘빛 웅덩이가 군데군데 고여 있었고, 매점에서는 찐빵 김이 하얗게 피어올랐다. 나는 노란색 여행 가방을 벤치 옆에 내려놓고 코트 깃을 세웠다.",
            "“이 열차, 영주 지나서 제천까지 가지요?” 옆자리에 앉은 백발의 할머니가 보자기를 끌어안으며 물었다. “네, 두 시간쯤 걸릴 겁니다.” 내가 대답하자 할머니는 안심한 듯 미소를 지으며 보자기 안에서 낡은 수첩 하나를 꺼내 보였다.",
            "수첩의 겉장은 청록색 천으로 싸여 있었고, 모서리는 세월을 견디며 하얗게 바래 있었다. 안에는 연필로 쓴 짧은 일기와 영수증, 그리고 말린 은행잎 두 장이 끼워져 있었다. “큰아들이 대학 입학하던 해부터 적었어요. 이제 눈이 침침해서 딸아이가 큰 글씨 책으로 만들어 준다는데, 글씨만 옮기면 되나 모르겠네요.”",
            "우리는 열차가 출발한 뒤에도 나란히 앉아 차창 너머로 흘러가는 낙동강 줄기를 바라보았다. 강물 위에 붉은 노을이 부서질 때마다 산그림자가 길게 늘어졌고, 터널을 지날 때는 창문에 비친 얼굴들이 잠시 흔들렸다가 다시 선명해졌다. 철로가 내는 일정한 진동은 오래된 회상을 불러내는 메트로놈 같았다.",
            "“글이란 결국 마음의 결을 남기는 일 아닐까요.” 내가 조용히 말하자, 할머니는 고개를 끄덕이며 수첩을 무릎 위에 펼쳤다. “그럼요. 맞춤법이야 조금 틀려도, 그때 웃고 울던 숨결만 그대로 남아 있으면 충분하죠.”",
        ], "² 각주: 완행열차 중앙선 노선 개편 이전의 역간 소요 시간 기록을 바탕으로 재구성함."),
        ("제3장  밤의 책상, 다시 읽는 구절", "기록되지 않은 계절은 안개처럼 흩어지고, 문장은 닻처럼 남는다.", [
            "집으로 돌아와 스탠드를 켜자 책상 위에는 낮에 사 온 수필집과 메모지, 그리고 식은 머그잔이 놓여 있었다. 창밖의 가로등이 얇은 커튼 너머로 긴 그림자를 드리웠다. 나는 만년필 뚜껑을 열고 노트의 새 쪽을 펼쳤다.",
            "오늘 하루 만난 문장들은 하나같이 서두르지 않았다. 서점 주인장의 느긋한 농담도, 기차역 할머니의 보자기 속 수첩도, 빠른 속도를 요구하는 세상 한가운데서 천천히 발효되는 시간의 언어였다. 디지털 화면으로 옮겨질 때에도 그 온기와 간격이 훼손되지 않아야 한다고 생각했다.",
            "문득 어릴 적 할아버지가 보여 주던 목판본이 떠올랐다. 한지 위에 찍힌 먹 글자는 세월이 흘러도 날카롭게 번지지 않았고, 줄과 줄 사이의 여백은 넉넉했다. 기술이 달라지고 매체가 바뀌어도 좋은 책이 지켜야 할 미덕은 결국 읽기 편한 호흡과 정직한 짜임새였다.",
            "밤 열한 시가 지나자 골목의 발소리가 잦아들었다. 멀리서 마지막 시내버스가 정류장을 빠져나가는 소리가 들렸고, 나는 펼쳐 두었던 수필집의 갈피에 마른 잎사귀 대신 짧은 메모를 끼워 넣었다. ‘다음 주말에는 강릉 바닷가 헌책방에 들를 것.’",
            "창문을 조금 열자 밤공기가 선선하게 들어왔다. 작은 책상 위에서 오늘의 기억들이 한 줄씩 정돈되어 갔다. 그렇게 또 한 장의 밤이 조용히 넘어갔다.",
        ], "³ 각주: 초판 2026년 12월. 저자 후기는 전자책 편집 시 독립 챕터로 분리 권장."),
    ]
    full_gt_parts: list[str] = []
    crit_tokens = ["윤서하", "종이의 온도", "한국출판연구소", "안동역", "낙동강", "메트로놈", "목판본", "강릉 바닷가"]

    def draw_header_footer(c: rl_canvas.Canvas, doc: SimpleDocTemplate) -> None:
        c.saveState()
        c.setFont("KR_SANS", 8.5)
        c.setFillColor(colors.HexColor("#66625C"))
        if doc.page > 1:
            c.drawString(24 * mm, A4[1] - 16 * mm, "새벽의 골목과 종이의 기억")
            c.drawRightString(A4[0] - 24 * mm, A4[1] - 16 * mm, "윤서하 에세이")
            c.setStrokeColor(colors.HexColor("#D2CEC6"))
            c.line(24 * mm, A4[1] - 18.5 * mm, A4[0] - 24 * mm, A4[1] - 18.5 * mm)
        c.drawCentredString(A4[0] / 2, 13 * mm, f"— {doc.page} —")
        c.restoreState()

    doc = SimpleDocTemplate(
        str(out_path),
        pagesize=A4,
        leftMargin=26 * mm,
        rightMargin=26 * mm,
        topMargin=25 * mm,
        bottomMargin=24 * mm,
        title="새벽의 골목과 종이의 기억",
        author="윤서하",
        invariant=1,
    )
    st_title = ParagraphStyle("title", fontName="KR_SERIF", fontSize=24, leading=34, spaceAfter=14, alignment=1, textColor=colors.HexColor("#22201E"))
    st_sub = ParagraphStyle("sub", fontName="KR_SANS", fontSize=11, leading=17, spaceAfter=28, alignment=1, textColor=colors.HexColor("#6B655D"))
    st_ch = ParagraphStyle("ch", fontName="KR_SANS", fontSize=16, leading=24, spaceBefore=6, spaceAfter=10, textColor=colors.HexColor("#24221F"))
    st_epi = ParagraphStyle("epi", fontName="KR_SERIF", fontSize=10, leading=16, leftIndent=14, spaceAfter=16, textColor=colors.HexColor("#5C564E"))
    st_body = ParagraphStyle("body", fontName="KR_SERIF", fontSize=11.2, leading=20.5, spaceAfter=11, textColor=colors.HexColor("#22201E"))
    st_fn = ParagraphStyle("fn", fontName="KR_SANS", fontSize=8.5, leading=13, spaceBefore=22, textColor=colors.HexColor("#635E57"))

    story: list[Any] = [Spacer(1, 55 * mm), Paragraph("새벽의 골목과 종이의 기억", st_title), Paragraph("윤서하 산문집  |  초판 2026", st_sub), PageBreak()]
    full_gt_parts.append("새벽의 골목과 종이의 기억\n윤서하 산문집")
    for ch_title, epi, paras, fn in chapters:
        story.append(Paragraph(ch_title, st_ch))
        story.append(Paragraph(epi, st_epi))
        full_gt_parts.append(ch_title)
        full_gt_parts.append(epi)
        for p in paras:
            story.append(Paragraph(p, st_body))
            full_gt_parts.append(p)
        story.append(Paragraph(fn, st_fn))
        full_gt_parts.append(fn)
        story.append(PageBreak())
    # Remove trailing page break
    story.pop()
    doc.build(story, onFirstPage=draw_header_footer, onLaterPages=draw_header_footer)
    return len(PdfReader(str(out_path)).pages), "\n".join(full_gt_parts), crit_tokens


def build_ko_ops_manual_pdf(out_path: Path) -> tuple[int, str, list[str]]:
    register_rl_fonts()
    out_path.parent.mkdir(parents=True, exist_ok=True)
    c = rl_canvas.Canvas(str(out_path), pagesize=A4, invariant=1)
    c.setTitle("스마트 허브 운영 매뉴얼 v2.4")
    W, H = A4
    gt: list[str] = []

    def hf(pg: int) -> None:
        c.setFont("KR_SANS", 8)
        c.setFillColor(colors.HexColor("#667085"))
        c.drawString(20 * mm, H - 13 * mm, "운영 매뉴얼 | HANBIT-GW400 산업용 게이트웨이")
        c.drawRightString(W - 20 * mm, H - 13 * mm, "v2.4 (2026-12)")
        c.setStrokeColor(colors.HexColor("#D0D5DD"))
        c.line(20 * mm, H - 15.5 * mm, W - 20 * mm, H - 15.5 * mm)
        c.drawCentredString(W / 2, 11 * mm, f"{pg} / 4")

    # Page 1: Cover + TOC
    c.setFillColor(colors.HexColor("#0F2942"))
    c.rect(0, H - 95 * mm, W, 95 * mm, fill=1, stroke=0)
    c.setFillColor(colors.white)
    c.setFont("KR_SANS", 11)
    c.drawString(22 * mm, H - 30 * mm, "HARDWARE OPERATIONS MANUAL")
    c.setFont("KR_SANS", 26)
    c.drawString(22 * mm, H - 52 * mm, "HANBIT-GW400")
    c.setFont("KR_SANS", 16)
    c.drawString(22 * mm, H - 66 * mm, "현장 설치·운영 및 장애 대응 매뉴얼")
    c.setFont("KR_SANS", 10)
    c.drawString(22 * mm, H - 80 * mm, "문서 번호: OP-GW400-2026-04  |  개정판 v2.4")
    gt.extend(["HANBIT-GW400 현장 설치·운영 및 장애 대응 매뉴얼", "OP-GW400-2026-04"])

    c.setFillColor(colors.HexColor("#101828"))
    c.setFont("KR_SANS", 15)
    c.drawString(22 * mm, H - 120 * mm, "목차 (Contents)")
    toc = [
        ("1. 시스템 개요 및 안전 수칙", "2"),
        ("  1.1 구성품 점검", "2"),
        ("  1.2 전원·접지 요구 사항", "2"),
        ("2. 네트워크 연결 및 아키텍처", "3"),
        ("  2.1 이중화 구성도", "3"),
        ("3. 장애 코드 및 조치 표", "4"),
    ]
    y = H - 134 * mm
    c.setFont("KR_SANS", 11)
    for label, pg in toc:
        c.drawString(24 * mm, y, label)
        c.drawRightString(W - 24 * mm, y, pg)
        c.setStrokeColor(colors.HexColor("#EAECF0"))
        c.line(24 * mm, y - 3, W - 24 * mm, y - 3)
        y -= 11 * mm
    hf(1)
    c.showPage()

    # Page 2: Section 1 + Callouts
    hf(2)
    c.setFillColor(colors.HexColor("#0F2942"))
    c.setFont("KR_SANS", 17)
    c.drawString(20 * mm, H - 30 * mm, "1. 시스템 개요 및 안전 수칙")
    c.setFont("KR_SANS", 12)
    c.drawString(20 * mm, H - 44 * mm, "1.1 구성품 점검")
    c.setFillColor(colors.HexColor("#1D2939"))
    c.setFont("KR_SERIF", 10.5)
    lines = [
        "HANBIT-GW400은 공장 설비의 RS-485, Modbus TCP 및 MQTT 데이터를 수집하여 중앙 관제",
        "서버로 안전하게 전송하는 산업용 엣지 게이트웨이입니다. 설치 전 본체 1대, 24V DC 어댑터,",
        "DIN 레일 브래킷, 외장 LTE 안테나 2개 및 안전 가이드를 모두 확인하십시오.",
    ]
    y = H - 56 * mm
    for ln in lines:
        c.drawString(20 * mm, y, ln)
        y -= 6.5 * mm
    gt.append(" ".join(lines))

    # Warning box
    c.setFillColor(colors.HexColor("#FEF3F2"))
    c.setStrokeColor(colors.HexColor("#F04438"))
    c.rect(20 * mm, H - 106 * mm, W - 40 * mm, 24 * mm, fill=1, stroke=1)
    c.setFillColor(colors.HexColor("#B42318"))
    c.setFont("KR_SANS", 10.5)
    c.drawString(25 * mm, H - 90 * mm, "⚠ 주의: 활선 작업 금지")
    c.setFillColor(colors.HexColor("#7A271A"))
    c.setFont("KR_SERIF", 9.8)
    c.drawString(25 * mm, H - 99 * mm, "전원 단자 결선 전 반드시 차단기를 내리고 24V DC 극성(+, -)을 확인한 뒤 투입하십시오.")
    gt.append("주의: 활선 작업 금지. 전원 단자 결선 전 반드시 차단기를 내리고 24V DC 극성(+, -)을 확인하십시오.")

    c.setFillColor(colors.HexColor("#0F2942"))
    c.setFont("KR_SANS", 12)
    c.drawString(20 * mm, H - 122 * mm, "1.2 전원·접지 요구 사항")
    c.setFillColor(colors.HexColor("#1D2939"))
    c.setFont("KR_SERIF", 10.5)
    reqs = [
        "• 정격 입력 전압: 24V DC (±10%), 최대 소비 전력 18W",
        "• 접지 저항: 100Ω 이하 독립 접지 권장 (FG 단자 직결)",
        "• 동작 온도: -20°C ~ +65°C, 상대 습도 5% ~ 90% (비결로)",
        "• 권장 케이블: 1.5mm² 차폐 트위스트 페어 (STP)",
    ]
    y = H - 134 * mm
    for r in reqs:
        c.drawString(24 * mm, y, r)
        y -= 7.5 * mm
        gt.append(r)

    # Tip box
    c.setFillColor(colors.HexColor("#ECFDF3"))
    c.setStrokeColor(colors.HexColor("#12B76A"))
    c.rect(20 * mm, H - 196 * mm, W - 40 * mm, 20 * mm, fill=1, stroke=1)
    c.setFillColor(colors.HexColor("#027A48"))
    c.setFont("KR_SANS", 10.5)
    c.drawString(25 * mm, H - 183 * mm, "TIP: 펌웨어 백업")
    c.setFont("KR_SERIF", 9.6)
    c.drawString(25 * mm, H - 191 * mm, "초기 설정 완료 후 웹 콘솔 [시스템 > 백업]에서 암호화된 설정 파일(.cfg)을 별도 보관하십시오.")
    c.showPage()

    # Page 3: Vector architecture diagram
    hf(3)
    c.setFillColor(colors.HexColor("#0F2942"))
    c.setFont("KR_SANS", 17)
    c.drawString(20 * mm, H - 30 * mm, "2. 네트워크 연결 및 아키텍처")
    c.setFont("KR_SANS", 12)
    c.drawString(20 * mm, H - 44 * mm, "2.1 이중화 구성도")

    boxes = [
        (22 * mm, H - 108 * mm, 42 * mm, 28 * mm, "#E0F2FE", "#026AA2", "현장 PLC / 센서", "RS-485 · Modbus"),
        (84 * mm, H - 108 * mm, 42 * mm, 28 * mm, "#DCFCE7", "#067647", "HANBIT-GW400", "TLS 1.3 · 버퍼 8GB"),
        (146 * mm, H - 90 * mm, 42 * mm, 22 * mm, "#EDE9FE", "#5925DC", "주 관제 서버", "ETH1 광링크"),
        (146 * mm, H - 122 * mm, 42 * mm, 22 * mm, "#FEF0C7", "#B54708", "예비 LTE 백홀", "자동 페일오버"),
    ]
    for bx, by, bw, bh, bg, bd, t1, t2 in boxes:
        c.setFillColor(colors.HexColor(bg))
        c.setStrokeColor(colors.HexColor(bd))
        c.roundRect(bx, by, bw, bh, 4, fill=1, stroke=1)
        c.setFillColor(colors.HexColor("#101828"))
        c.setFont("KR_SANS", 10)
        c.drawCentredString(bx + bw / 2, by + bh * 0.58, t1)
        c.setFont("KR_SANS", 8)
        c.setFillColor(colors.HexColor("#475467"))
        c.drawCentredString(bx + bw / 2, by + bh * 0.25, t2)
    c.setStrokeColor(colors.HexColor("#344054"))
    c.setLineWidth(1.5)
    c.line(64 * mm, H - 94 * mm, 84 * mm, H - 94 * mm)
    c.line(126 * mm, H - 88 * mm, 146 * mm, H - 79 * mm)
    c.line(126 * mm, H - 98 * mm, 146 * mm, H - 111 * mm)
    c.setLineWidth(1)
    c.setFillColor(colors.HexColor("#344054"))
    c.setFont("KR_SERIF", 9.5)
    c.drawCentredString(W / 2, H - 134 * mm, "그림 2-1. HANBIT-GW400 유선(ETH1) 및 무선(LTE) 이중화 토폴로지")
    gt.append("그림 2-1. HANBIT-GW400 유선(ETH1) 및 무선(LTE) 이중화 토폴로지")

    c.setFillColor(colors.HexColor("#1D2939"))
    c.setFont("KR_SERIF", 10.5)
    p3_lines = [
        "1단계: 기본 링크(ETH1)에서 ICMP 헬스체크가 3회 연속 실패하면 5초 이내에 LTE 백홀로 전환합니다.",
        "2단계: 네트워크 단절 기간 중 수집된 텔레메트리는 내장 8GB eMMC 링버퍼에 순차 저장됩니다.",
        "3단계: 복구 후 FIFO 방식으로 누락 없이 재전송하며, 중복 제거를 위해 단조 증가 시퀀스 번호를 부여합니다.",
    ]
    y = H - 156 * mm
    for ln in p3_lines:
        c.drawString(20 * mm, y, ln)
        y -= 10 * mm
        gt.append(ln)
    c.showPage()

    # Page 4: Complex rowspan/colspan troubleshooting table
    hf(4)
    c.setFillColor(colors.HexColor("#0F2942"))
    c.setFont("KR_SANS", 17)
    c.drawString(20 * mm, H - 30 * mm, "3. 장애 코드 및 조치 표")
    tdata = [
        ["대분류", "코드", "증상", "권장 조치", "심각도"],
        ["전원/하드웨어", "E101", "입력 전압 저하 (< 20V)", "어댑터 출력 및 단자 압착 점검", "높음"],
        ["전원/하드웨어", "E104", "내부 온도 초과 (> 70°C)", "함체 환기팬 및 직사광선 차단", "높음"],
        ["네트워크", "E201", "ETH1 링크 다운", "LAN 케이블 및 스위치 포트 교체", "중간"],
        ["네트워크", "E207", "TLS 핸드셰이크 실패", "NTP 시각 동기화 및 인증서 확인", "높음"],
        ["네트워크", "E215", "LTE 신호 약함 (-110dBm)", "외장 안테나 위치 상향 조정", "낮음"],
        ["수집/버퍼", "E302", "RS-485 응답 타임아웃", "종단 저항(120Ω) 및 보드레이트 확인", "중간"],
        ["수집/버퍼", "E309", "eMMC 사용률 90% 초과", "장기 미전송 큐 백업 후 로그 순환", "중간"],
    ]
    tbl = Table(tdata, colWidths=[30 * mm, 16 * mm, 44 * mm, 60 * mm, 18 * mm])
    tbl.setStyle(TableStyle([
        ("FONTNAME", (0, 0), (-1, -1), "KR_SANS"),
        ("FONTSIZE", (0, 0), (-1, 0), 9.2),
        ("FONTSIZE", (0, 1), (-1, -1), 8.6),
        ("BACKGROUND", (0, 0), (-1, 0), colors.HexColor("#0F2942")),
        ("TEXTCOLOR", (0, 0), (-1, 0), colors.white),
        ("SPAN", (0, 1), (0, 2)),
        ("SPAN", (0, 3), (0, 5)),
        ("SPAN", (0, 6), (0, 7)),
        ("VALIGN", (0, 0), (-1, -1), "MIDDLE"),
        ("ALIGN", (0, 0), (1, -1), "CENTER"),
        ("ALIGN", (4, 0), (4, -1), "CENTER"),
        ("GRID", (0, 0), (-1, -1), 0.6, colors.HexColor("#CBD5E1")),
        ("ROWBACKGROUNDS", (1, 1), (-1, -1), [colors.white, colors.HexColor("#F8FAFC")]),
        ("TOPPADDING", (0, 0), (-1, -1), 7),
        ("BOTTOMPADDING", (0, 0), (-1, -1), 7),
    ]))
    tbl.wrapOn(c, W - 40 * mm, 120 * mm)
    tbl.drawOn(c, 20 * mm, H - 150 * mm)
    gt.extend(["E101", "E104", "E201", "E207", "E215", "E302", "E309", "종단 저항(120Ω)"])
    c.save()
    return 4, "\n".join(gt), ["HANBIT-GW400", "OP-GW400-2026-04", "RS-485", "TLS 1.3", "E207", "E302", "120Ω"]


def build_ko_annual_report_pdf(out_path: Path) -> tuple[int, str, list[str]]:
    register_rl_fonts()
    out_path.parent.mkdir(parents=True, exist_ok=True)
    c = rl_canvas.Canvas(str(out_path), pagesize=A4, invariant=1)
    c.setTitle("2026 지속가능경영 연차보고서")
    W, H = A4
    gt: list[str] = []

    def draw_hf(pg: int) -> None:
        c.setFont("KR_SANS", 8)
        c.setFillColor(colors.HexColor("#4B5563"))
        c.drawString(20 * mm, H - 13 * mm, "청람에너지  |  2026 지속가능경영 연차보고서")
        c.drawRightString(W - 20 * mm, H - 13 * mm, f"Page {pg}")
        c.setStrokeColor(colors.HexColor("#D1D5DB"))
        c.line(20 * mm, H - 15.5 * mm, W - 20 * mm, H - 15.5 * mm)

    # Page 1: Executive Summary + KPI Cards
    draw_hf(1)
    c.setFillColor(colors.HexColor("#065F46"))
    c.setFont("KR_SANS", 22)
    c.drawString(20 * mm, H - 36 * mm, "2026 지속가능경영 요약 보고서")
    c.setFillColor(colors.HexColor("#374151"))
    c.setFont("KR_SERIF", 10.5)
    intro = "청람에너지는 2026년 한 해 동안 재생에너지 비중 확대, 사업장 탄소배출 절감, 공급망 ESG 실사 강화를 통해 중장기 탄소중립 로드맵을 차질 없이 이행했습니다."
    c.drawString(20 * mm, H - 50 * mm, intro[:56])
    c.drawString(20 * mm, H - 57 * mm, intro[56:])
    gt.append(intro)

    kpis = [
        ("온실가스 절감률", "-28.4%", "2021년 기준 대비"),
        ("재생에너지 전환율", "64.2%", "전년 대비 +11.8%p"),
        ("매출액 (연결)", "₩4,812억", "친환경 부문 58%"),
        ("안전사고율 (LTIR)", "0.14", "업계 평균 0.42"),
    ]
    kx = 20 * mm
    for label, val, sub in kpis:
        c.setFillColor(colors.HexColor("#ECFDF5"))
        c.setStrokeColor(colors.HexColor("#6EE7B7"))
        c.roundRect(kx, H - 96 * mm, 40 * mm, 28 * mm, 4, fill=1, stroke=1)
        c.setFillColor(colors.HexColor("#047857"))
        c.setFont("KR_SANS", 8.5)
        c.drawString(kx + 3 * mm, H - 75 * mm, label)
        c.setFillColor(colors.HexColor("#064E3B"))
        c.setFont("KR_SANS", 15)
        c.drawString(kx + 3 * mm, H - 85 * mm, val)
        c.setFillColor(colors.HexColor("#4B5563"))
        c.setFont("KR_SANS", 7.8)
        c.drawString(kx + 3 * mm, H - 92 * mm, sub)
        kx += 43.3 * mm

    # Bar chart: Annual GHG Emissions (ktCO2e)
    c.setFillColor(colors.HexColor("#111827"))
    c.setFont("KR_SANS", 12)
    c.drawString(20 * mm, H - 115 * mm, "그림 1. 연도별 온실가스 배출량 추이 (단위: ktCO2e)")
    years = ["2022", "2023", "2024", "2025", "2026"]
    scope12 = [412, 386, 355, 322, 295]
    cx, cy, cw, ch = 26 * mm, H - 188 * mm, 155 * mm, 62 * mm
    c.setStrokeColor(colors.HexColor("#9CA3AF"))
    c.line(cx, cy, cx + cw, cy)
    c.line(cx, cy, cx, cy + ch)
    for g in [100, 200, 300, 400]:
        gy = cy + (g / 450.0) * ch
        c.setStrokeColor(colors.HexColor("#E5E7EB"))
        c.line(cx, gy, cx + cw, gy)
        c.setFillColor(colors.HexColor("#6B7280"))
        c.setFont("KR_SANS", 7.5)
        c.drawRightString(cx - 2 * mm, gy - 2, str(g))
    for i, (yr, v) in enumerate(zip(years, scope12)):
        bx = cx + 10 * mm + i * 28 * mm
        bh = (v / 450.0) * ch
        c.setFillColor(colors.HexColor("#10B981") if i == 4 else colors.HexColor("#047857"))
        c.rect(bx, cy, 16 * mm, bh, fill=1, stroke=0)
        c.setFillColor(colors.HexColor("#111827"))
        c.setFont("KR_SANS", 8)
        c.drawCentredString(bx + 8 * mm, cy + bh + 3, str(v))
        c.drawCentredString(bx + 8 * mm, cy - 10, yr)
    gt.append("연도별 온실가스 배출량 2022:412 2023:386 2024:355 2025:322 2026:295 ktCO2e")
    c.showPage()

    # Page 2: Detailed multi-row emissions table
    draw_hf(2)
    c.setFillColor(colors.HexColor("#065F46"))
    c.setFont("KR_SANS", 15)
    c.drawString(20 * mm, H - 30 * mm, "표 1. 사업장별 에너지 사용 및 배출 현황 (2025–2026)")
    tdata = [
        ["구분", "사업장", "전력 사용량 (GWh)", "", "Scope 1+2 (ktCO2e)", ""],
        ["", "", "2025", "2026", "2025", "2026"],
        ["제조", "울산 1공장", "184.2", "171.6", "98.4", "86.1"],
        ["제조", "군산 2공장", "142.8", "139.0", "81.2", "74.3"],
        ["발전", "영광 태양광", "68.5", "92.4", "1.4", "1.1"],
        ["합계", "전사 합계", "395.5", "403.0", "181.0", "161.5"],
    ]
    tbl = Table(tdata, colWidths=[24 * mm, 36 * mm, 27 * mm, 27 * mm, 27 * mm, 27 * mm])
    tbl.setStyle(TableStyle([
        ("FONTNAME", (0, 0), (-1, -1), "KR_SANS"),
        ("FONTSIZE", (0, 0), (-1, -1), 9),
        ("SPAN", (0, 0), (0, 1)),
        ("SPAN", (1, 0), (1, 1)),
        ("SPAN", (2, 0), (3, 0)),
        ("SPAN", (4, 0), (5, 0)),
        ("SPAN", (0, 2), (0, 3)),
        ("BACKGROUND", (0, 0), (-1, 1), colors.HexColor("#065F46")),
        ("TEXTCOLOR", (0, 0), (-1, 1), colors.white),
        ("BACKGROUND", (0, 5), (-1, 5), colors.HexColor("#ECFDF5")),
        ("ALIGN", (0, 0), (-1, -1), "CENTER"),
        ("VALIGN", (0, 0), (-1, -1), "MIDDLE"),
        ("GRID", (0, 0), (-1, -1), 0.6, colors.HexColor("#9CA3AF")),
        ("TOPPADDING", (0, 0), (-1, -1), 7),
        ("BOTTOMPADDING", (0, 0), (-1, -1), 7),
    ]))
    tbl.wrapOn(c, W - 40 * mm, 90 * mm)
    tbl.drawOn(c, 20 * mm, H - 102 * mm)
    c.setFillColor(colors.HexColor("#4B5563"))
    c.setFont("KR_SANS", 8)
    c.drawString(20 * mm, H - 110 * mm, "주: 온실가스 배출량은 환경부 검증 지침(ISO 14064-1)에 따라 외부 제3자 검증을 완료함.")

    c.setFillColor(colors.HexColor("#111827"))
    c.setFont("KR_SANS", 12)
    c.drawString(20 * mm, H - 132 * mm, "2. 향후 중장기 투자 계획 (2027–2029)")
    c.setFont("KR_SERIF", 10.2)
    notes = [
        "• 해상풍력 연계 에너지저장장치(ESS) 증설: 총 1,240억 원 투자 예정",
        "• 폐배터리 재활용 파일럿 라인 가동: 군산 2공장 내 연간 8,000톤 처리 규모",
        "• 협력사 탄소배출 공시 지원: 1차 협력사 120개사 대상 Scope 3 측정 도구 무상 보급",
    ]
    y = H - 144 * mm
    for n in notes:
        c.drawString(22 * mm, y, n)
        y -= 8.5 * mm
        gt.append(n)
    c.showPage()
    c.save()
    return 2, "\n".join(gt), ["청람에너지", "-28.4%", "64.2%", "4,812억", "ISO 14064-1", "1,240억 원", "161.5"]


def build_en_math_code_pdf(out_path: Path) -> tuple[int, str, list[str]]:
    register_rl_fonts()
    out_path.parent.mkdir(parents=True, exist_ok=True)
    c = rl_canvas.Canvas(str(out_path), pagesize=A4, invariant=1)
    c.setTitle("Lecture 7: Variational Inference & Sparse Attention")
    W, H = A4
    gt: list[str] = []

    def hf(pg: int) -> None:
        c.setFont("EN_SERIF_I", 8.5)
        c.setFillColor(colors.HexColor("#555555"))
        c.drawString(22 * mm, H - 13 * mm, "CS 284 — Probabilistic Sequence Models")
        c.drawRightString(W - 22 * mm, H - 13 * mm, "Lecture Notes · Autumn 2026")
        c.setStrokeColor(colors.HexColor("#CCCCCC"))
        c.line(22 * mm, H - 15 * mm, W - 22 * mm, H - 15 * mm)
        c.drawCentredString(W / 2, 12 * mm, f"{pg}")

    # Page 1: Equations & derivation
    hf(1)
    c.setFillColor(colors.black)
    c.setFont("EN_SERIF_B", 18)
    c.drawString(22 * mm, H - 30 * mm, "Lecture 7: Variational Inference & Sparse Attention")
    c.setFont("EN_SERIF_B", 12)
    c.drawString(22 * mm, H - 46 * mm, "7.1 Evidence Lower Bound (ELBO)")
    c.setFont("EN_SERIF", 10.6)
    p1 = [
        "Given observed sequence x and latent variables z, direct marginalization is intractable.",
        "We introduce a variational posterior q_φ(z | x) and maximize the Evidence Lower Bound:",
    ]
    y = H - 56 * mm
    for ln in p1:
        c.drawString(22 * mm, y, ln)
        y -= 6 * mm
    gt.extend(p1)

    # Display equation box 1
    c.setFillColor(colors.HexColor("#F8FAFC"))
    c.setStrokeColor(colors.HexColor("#CBD5E1"))
    c.roundRect(24 * mm, H - 90 * mm, W - 48 * mm, 20 * mm, 3, fill=1, stroke=1)
    c.setFillColor(colors.HexColor("#0F172A"))
    c.setFont("CJK_UNI", 12)
    c.drawCentredString(W / 2 - 8 * mm, H - 82 * mm, "L(θ, φ; x) = E_q[ log p_θ(x | z) ] − D_KL( q_φ(z | x) ∥ p(z) )")
    c.setFont("EN_SERIF", 10)
    c.drawRightString(W - 28 * mm, H - 82 * mm, "(1)")

    c.setFillColor(colors.black)
    c.setFont("EN_SERIF_B", 12)
    c.drawString(22 * mm, H - 106 * mm, "7.2 Scaled Dot-Product Attention with Block Masking")
    c.setFont("EN_SERIF", 10.5)
    c.drawString(22 * mm, H - 116 * mm, "For queries Q, keys K, and values V of dimension d_k with block sparsity mask M:")

    c.setFillColor(colors.HexColor("#F8FAFC"))
    c.roundRect(24 * mm, H - 146 * mm, W - 48 * mm, 24 * mm, 3, fill=1, stroke=1)
    c.setFillColor(colors.HexColor("#0F172A"))
    c.setFont("CJK_UNI", 12)
    c.drawString(42 * mm, H - 135 * mm, "Attn(Q, K, V) = softmax(")
    c.drawString(104 * mm, H - 130 * mm, "Q K")
    c.setFont("EN_SERIF", 8)
    c.drawString(113 * mm, H - 127.5 * mm, "T")
    c.setFont("CJK_UNI", 12)
    c.line(98 * mm, H - 133 * mm, 122 * mm, H - 133 * mm)
    c.drawString(103 * mm, H - 141 * mm, "√d_k")
    c.drawString(126 * mm, H - 135 * mm, "+ M ) V")
    c.setFont("EN_SERIF", 10)
    c.drawRightString(W - 28 * mm, H - 135 * mm, "(2)")

    # Code listing
    c.setFillColor(colors.black)
    c.setFont("EN_SERIF_B", 12)
    c.drawString(22 * mm, H - 162 * mm, "7.3 Reference Implementation")
    c.setFillColor(colors.HexColor("#1E293B"))
    c.roundRect(22 * mm, H - 228 * mm, W - 44 * mm, 60 * mm, 4, fill=1, stroke=0)
    code_lines = [
        "def block_sparse_attention(q, k, v, mask):",
        "    scale = q.shape[-1] ** -0.5",
        "    logits = (q @ k.transpose(-1, -2)) * scale",
        "    logits = logits.masked_fill(mask == 0, -1e9)",
        "    weights = softmax(logits, axis=-1)",
        "    return weights @ v",
    ]
    c.setFillColor(colors.HexColor("#E2E8F0"))
    c.setFont("MONO", 9.5)
    cy = H - 177 * mm
    for cl in code_lines:
        c.drawString(27 * mm, cy, cl)
        cy -= 8 * mm
    gt.extend(["ELBO", "D_KL", "Attn(Q, K, V)", "block_sparse_attention", "softmax"])
    c.showPage()

    # Page 2: Complex rowspan/colspan benchmark table
    hf(2)
    c.setFillColor(colors.black)
    c.setFont("EN_SERIF_B", 14)
    c.drawString(22 * mm, H - 30 * mm, "Table 7.1: Latency & Accuracy Across Context Lengths")
    tdata = [
        ["Method", "Block Size", "L = 8,192", "", "L = 32,768", ""],
        ["", "", "PPL (low)", "ms/tok (low)", "PPL (low)", "ms/tok (low)"],
        ["Dense Flash", "—", "11.42", "1.84", "10.91", "7.62"],
        ["Local Window", "512", "12.88", "0.91", "12.64", "1.18"],
        ["Local Window", "1024", "12.11", "1.15", "11.90", "1.64"],
        ["Block-Sparse*", "512", "11.53", "0.97", "11.08", "1.42"],
    ]
    tbl = Table(tdata, colWidths=[38 * mm, 24 * mm, 24 * mm, 26 * mm, 24 * mm, 26 * mm])
    tbl.setStyle(TableStyle([
        ("FONTNAME", (0, 0), (-1, 1), "EN_SERIF_B"),
        ("FONTNAME", (0, 2), (-1, -1), "EN_SERIF"),
        ("FONTSIZE", (0, 0), (-1, -1), 9.5),
        ("SPAN", (0, 0), (0, 1)),
        ("SPAN", (1, 0), (1, 1)),
        ("SPAN", (2, 0), (3, 0)),
        ("SPAN", (4, 0), (5, 0)),
        ("SPAN", (0, 3), (0, 4)),
        ("BACKGROUND", (0, 0), (-1, 1), colors.HexColor("#1E3A8A")),
        ("TEXTCOLOR", (0, 0), (-1, 1), colors.white),
        ("ALIGN", (0, 0), (-1, -1), "CENTER"),
        ("VALIGN", (0, 0), (-1, -1), "MIDDLE"),
        ("GRID", (0, 0), (-1, -1), 0.6, colors.HexColor("#94A3B8")),
        ("TOPPADDING", (0, 0), (-1, -1), 7),
        ("BOTTOMPADDING", (0, 0), (-1, -1), 7),
    ]))
    tbl.wrapOn(c, W - 44 * mm, 80 * mm)
    tbl.drawOn(c, 22 * mm, H - 96 * mm)
    c.setFont("EN_SERIF_I", 9)
    c.setFillColor(colors.HexColor("#475569"))
    c.drawString(22 * mm, H - 104 * mm, "*Measured on single accelerator node with BF16 activations; lower is better for both metrics.")

    c.setFillColor(colors.black)
    c.setFont("EN_SERIF_B", 12)
    c.drawString(22 * mm, H - 124 * mm, "7.4 Summary & Exercise")
    c.setFont("EN_SERIF", 10.5)
    ex = [
        "Exercise 7.1: Show that when M = 0 everywhere, Eq. (2) reduces to standard scaled dot-product",
        "attention with O(L^2 d) time complexity. Prove that causal + strided sparsity achieves O(L √L d).",
    ]
    y = H - 135 * mm
    for ln in ex:
        c.drawString(22 * mm, y, ln)
        y -= 6.5 * mm
    gt.extend(["Dense Flash", "Block-Sparse", "10.91", "1.42", "Exercise 7.1"])
    c.save()
    return 2, "\n".join(gt), ["ELBO", "softmax", "block_sparse_attention", "11.42", "1.42", "Exercise 7.1"]


def build_en_spec_protocol_pdf(out_path: Path) -> tuple[int, str, list[str]]:
    register_rl_fonts()
    out_path.parent.mkdir(parents=True, exist_ok=True)
    c = rl_canvas.Canvas(str(out_path), pagesize=A4, invariant=1)
    c.setTitle("Draft-RFC: Lightweight Frame Sync Protocol (LFSP/1.2)")
    W, H = A4
    gt: list[str] = []

    c.setFont("MONO", 9)
    c.setFillColor(colors.HexColor("#374151"))
    c.drawString(22 * mm, H - 18 * mm, "Network Engineering Working Group                               D. Patel")
    c.drawString(22 * mm, H - 23 * mm, "Specification Draft 04                                     December 2026")
    c.setFont("MONO_B", 14)
    c.setFillColor(colors.black)
    c.drawString(22 * mm, H - 38 * mm, "Lightweight Frame Sync Protocol (LFSP/1.2)")

    c.setFont("MONO_B", 10.5)
    c.drawString(22 * mm, H - 54 * mm, "1. Introduction")
    c.setFont("MONO", 9)
    intro = [
        "LFSP/1.2 provides deterministic, low-overhead frame synchronization across",
        "edge telemetry nodes over lossy UDP links. Each frame carries a fixed 8-byte",
        "header followed by a length-prefixed payload and a CRC-32C trailer.",
    ]
    y = H - 62 * mm
    for ln in intro:
        c.drawString(25 * mm, y, ln)
        y -= 5.2 * mm
    gt.extend(intro)

    c.setFont("MONO_B", 10.5)
    c.drawString(22 * mm, H - 84 * mm, "2. Packet Header Format")
    hdr_art = [
        " 0                   1                   2                   3",
        " 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1",
        "+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+",
        "|  Ver=1  | Type  |    Flags      |        Payload Length       |",
        "+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+",
        "|                         Sequence Number                       |",
        "+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+",
    ]
    c.setFillColor(colors.HexColor("#F3F4F6"))
    c.rect(22 * mm, H - 129 * mm, W - 44 * mm, 41 * mm, fill=1, stroke=1)
    c.setFillColor(colors.black)
    c.setFont("MONO", 8.2)
    hy = H - 96 * mm
    for al in hdr_art:
        c.drawString(25 * mm, hy, al)
        hy -= 5.0 * mm

    c.setFont("MONO_B", 10.5)
    c.drawString(22 * mm, H - 144 * mm, "3. Handshake Sequence")
    # Vector sequence diagram
    sx_l, sx_r = 55 * mm, 155 * mm
    c.drawCentredString(sx_l, H - 154 * mm, "Client Node")
    c.drawCentredString(sx_r, H - 154 * mm, "Collector")
    c.setStrokeColor(colors.HexColor("#6B7280"))
    c.line(sx_l, H - 157 * mm, sx_l, H - 208 * mm)
    c.line(sx_r, H - 157 * mm, sx_r, H - 208 * mm)
    msgs = [
        (H - 168 * mm, True, "HELLO (Ver=1, Nonce=0xA4F1)"),
        (H - 181 * mm, False, "ACK (Epoch=42, Window=64)"),
        (H - 194 * mm, True, "DATA (Seq=1001, CRC-32C)"),
        (H - 204 * mm, False, "SACK (Acked=1001)"),
    ]
    c.setStrokeColor(colors.HexColor("#111827"))
    c.setFont("MONO", 8.2)
    for my, right, label in msgs:
        c.line(sx_l, my, sx_r, my)
        c.drawCentredString((sx_l + sx_r) / 2, my + 2.5, label)
        if right:
            c.line(sx_r - 3 * mm, my + 1.5 * mm, sx_r, my)
            c.line(sx_r - 3 * mm, my - 1.5 * mm, sx_r, my)
        else:
            c.line(sx_l + 3 * mm, my + 1.5 * mm, sx_l, my)
            c.line(sx_l + 3 * mm, my - 1.5 * mm, sx_l, my)
    c.showPage()

    # Page 2: Field Table
    c.setFont("MONO_B", 10.5)
    c.drawString(22 * mm, H - 24 * mm, "4. Header Field Definitions")
    tdata = [
        ["Field", "Bits", "Description"],
        ["Ver", "4", "Protocol version; MUST equal 1 for LFSP/1.2."],
        ["Type", "4", "0x1 HELLO, 0x2 ACK, 0x3 DATA, 0x4 SACK, 0xF RESET."],
        ["Flags", "8", "Bit 0: COMPRESSED; Bit 1: KEYFRAME; others MUST be 0."],
        ["Payload Length", "16", "Unsigned big-endian byte length excluding trailer."],
        ["Sequence Number", "32", "Monotonic counter wrapping modulo 2^32."],
    ]
    tbl = Table(tdata, colWidths=[38 * mm, 16 * mm, 110 * mm])
    tbl.setStyle(TableStyle([
        ("FONTNAME", (0, 0), (-1, 0), "MONO_B"),
        ("FONTNAME", (0, 1), (-1, -1), "MONO"),
        ("FONTSIZE", (0, 0), (-1, -1), 8.5),
        ("BACKGROUND", (0, 0), (-1, 0), colors.HexColor("#111827")),
        ("TEXTCOLOR", (0, 0), (-1, 0), colors.white),
        ("GRID", (0, 0), (-1, -1), 0.5, colors.HexColor("#9CA3AF")),
        ("TOPPADDING", (0, 0), (-1, -1), 6),
        ("BOTTOMPADDING", (0, 0), (-1, -1), 6),
    ]))
    tbl.wrapOn(c, W - 44 * mm, 80 * mm)
    tbl.drawOn(c, 22 * mm, H - 80 * mm)
    c.save()
    return 2, "\n".join(gt), ["LFSP/1.2", "CRC-32C", "HELLO", "SACK", "0xA4F1", "KEYFRAME"]


def build_ja_tategaki_ruby_pdf(out_path: Path) -> tuple[int, str, list[str]]:
    pages_cols = [
        [
            [("第一章　", ""), ("夕暮", "ゆうぐ"), ("れの", ""), ("古書店", "こしょてん"), ("で", "")],
            [("「", ""), ("静", "しず"), ("かな", ""), ("紙", "かみ"), ("の", ""), ("匂", "にお"), ("いは、", ""), ("記憶", "きおく"), ("を", ""), ("呼", "よ"), ("び", ""), ("戻", "もど"), ("す」", "")],
            [("雨", "あめ"), ("あがりの", ""), ("石畳", "いしだたみ"), ("を", ""), ("歩", "ある"), ("くと、", ""), ("軒先", "のきさき"), ("から", ""), ("滴", "しずく"), ("が", ""), ("落", "お"), ("ちた。", "")],
            [("硝子戸", "がらすど"), ("の", ""), ("向", "む"), ("こうに", ""), ("柔", "やわ"), ("らかな", ""), ("灯", "あか"), ("りが", ""), ("見", "み"), ("えていた。", "")],
            [("店主", "てんしゅ"), ("は", ""), ("眼鏡", "めがね"), ("を", ""), ("直", "なお"), ("しながら、", ""), ("古", "ふる"), ("い", ""), ("文庫本", "ぶんこぼん"), ("を", ""), ("閉", "と"), ("じた。", "")],
            [("「この", ""), ("本", "ほん"), ("は", ""), ("縦組", "たてぐ"), ("みの", ""), ("美", "うつく"), ("しさが", ""), ("命", "いのち"), ("なのですよ」", "")],
        ],
        [
            [("僕", "ぼく"), ("は", ""), ("茶", "ちゃ"), ("を", ""), ("一口", "ひとくち"), ("飲", "の"), ("み、", ""), ("傍", "かたわ"), ("らの", ""), ("窓", "まど"), ("から", ""), ("空", "そら"), ("を", ""), ("眺", "なが"), ("めた。", "")],
            [("雲", "くも"), ("の", ""), ("間", "あいだ"), ("から", ""), ("薄", "うす"), ("い", ""), ("茜色", "あかねいろ"), ("の", ""), ("光", "ひかり"), ("が", ""), ("差", "さ"), ("し", ""), ("込", "こ"), ("んでいる。", "")],
            [("電子書籍", "でんししょせき"), ("に", ""), ("移", "うつ"), ("しても、", ""), ("振", "ふ"), ("り", ""), ("仮名", "がな"), ("と", ""), ("行間", "ぎょうかん"), ("の", ""), ("余韻", "よいん"), ("だけは", "")],
            [("決", "けっ"), ("して", ""), ("損", "そこ"), ("なっては", ""), ("ならないと、", ""), ("店主", "てんしゅ"), ("は", ""), ("穏", "おだ"), ("やかに", ""), ("笑", "わら"), ("った。", "")],
            [("時計", "とけい"), ("の", ""), ("針", "はり"), ("が", ""), ("六時", "ろくじ"), ("を", ""), ("指", "さ"), ("すと、", ""), ("街", "まち"), ("に", ""), ("青", "あお"), ("い", ""), ("夜", "よる"), ("が", ""), ("訪", "おとず"), ("れた。", "")],
        ],
    ]
    imgs = [
        render_ja_tategaki_page_pil(width=1240, height=1754, running_title="夕暮れの古書店　佐藤悠", folio=f"― {i+1} ―", columns=cols)
        for i, cols in enumerate(pages_cols)
    ]
    images_to_pdf_deterministic(imgs, out_path, A4)
    gt = "\n".join("".join(b for b, _ in col) for page in pages_cols for col in page)
    return 2, gt, ["古書店", "石畳", "文庫本", "縦組", "電子書籍", "茜色", "振り仮名"]


def build_ko_en_bilingual_pdf(out_path: Path) -> tuple[int, str, list[str]]:
    register_rl_fonts()
    out_path.parent.mkdir(parents=True, exist_ok=True)
    c = rl_canvas.Canvas(str(out_path), pagesize=A4, invariant=1)
    c.setTitle("한영 병기 전시 도록 | Korean–English Exhibition Guide")
    W, H = A4
    gt: list[str] = []

    c.setFillColor(colors.HexColor("#1F2937"))
    c.setFont("KR_SANS", 17)
    c.drawString(20 * mm, H - 28 * mm, "빛의 정원: 동아시아 판화 특별전")
    c.setFont("EN_SERIF_I", 12)
    c.setFillColor(colors.HexColor("#4B5563"))
    c.drawString(20 * mm, H - 36 * mm, "Garden of Light: Special Exhibition of East Asian Prints")
    c.setStrokeColor(colors.HexColor("#1F2937"))
    c.line(20 * mm, H - 40 * mm, W - 20 * mm, H - 40 * mm)

    # Parallel 2-column KO (left) | EN (right)
    ko_p = [
        "1. 기획 의도",
        "이번 전시는 19세기 후반부터 20세기 중반까지",
        "한국과 동아시아 각지에서 제작된 목판화와",
        "석판화 48점을 한자리에 모았습니다. 자연의",
        "계절감과 일상 풍경을 담은 선과 색의 조화를",
        "통해 동시대 미감의 뿌리를 되짚어 봅니다.",
        "",
        "2. 관람 안내",
        "• 장소: 서울 시립 판화미술관 제2전시실",
        "• 기간: 2026년 11월 12일 ~ 2027년 2월 28일",
        "• 휴관: 매주 월요일 및 1월 1일",
    ]
    en_p = [
        "1. Curatorial Note",
        "This exhibition brings together 48 woodblock",
        "and lithograph prints produced across Korea",
        "and East Asia from the late 19th to mid-20th",
        "century. By tracing harmony in line and color,",
        "it revisits the roots of modern visual taste.",
        "",
        "2. Visitor Information",
        "• Venue: Gallery 2, Seoul Printmaking Museum",
        "• Dates: Nov 12, 2026 – Feb 28, 2027",
        "• Closed: Mondays and January 1",
    ]
    y = H - 54 * mm
    for kl, el in zip(ko_p, en_p):
        c.setFont("KR_SANS" if kl.startswith(("1.", "2.")) else "KR_SERIF", 9.8)
        c.setFillColor(colors.HexColor("#111827"))
        c.drawString(20 * mm, y, kl)
        c.setFont("EN_SERIF_B" if el.startswith(("1.", "2.")) else "EN_SERIF", 9.5)
        c.drawString(110 * mm, y, el)
        y -= 7.2 * mm
    c.setStrokeColor(colors.HexColor("#D1D5DB"))
    c.line(105 * mm, H - 48 * mm, 105 * mm, H - 134 * mm)

    c.setFont("KR_SANS", 12)
    c.setFillColor(colors.HexColor("#111827"))
    c.drawString(20 * mm, H - 150 * mm, "주요 용어 해설  /  Selected Glossary")
    tdata = [
        ["용어 (KO)", "Term (EN)", "설명 / Definition"],
        ["목판화", "Woodblock print", "나무판에 도안을 새겨 찍는 전통 판화 기법 / Relief print carved on wood."],
        ["석판화", "Lithograph", "석회석과 유성 잉크의 반발력을 이용 / Planographic print using oil & water."],
        ["낙관", "Artist seal", "작가의 서명과 인장 / Signature and red stamp identifying the maker."],
    ]
    tbl = Table(tdata, colWidths=[24 * mm, 32 * mm, 114 * mm])
    tbl.setStyle(TableStyle([
        ("FONTNAME", (0, 0), (-1, -1), "KR_SANS"),
        ("FONTSIZE", (0, 0), (-1, -1), 7.6),
        ("BACKGROUND", (0, 0), (-1, 0), colors.HexColor("#1F2937")),
        ("TEXTCOLOR", (0, 0), (-1, 0), colors.white),
        ("GRID", (0, 0), (-1, -1), 0.5, colors.HexColor("#9CA3AF")),
        ("TOPPADDING", (0, 0), (-1, -1), 6),
        ("BOTTOMPADDING", (0, 0), (-1, -1), 6),
    ]))
    tbl.wrapOn(c, W - 40 * mm, 60 * mm)
    tbl.drawOn(c, 20 * mm, H - 196 * mm)
    c.showPage()
    c.save()
    gt.extend(ko_p + en_p)
    return 1, "\n".join(gt), ["빛의 정원", "Garden of Light", "목판화", "Lithograph", "낙관", "Seoul Printmaking Museum"]


def build_ko_aged_scan_pdf(out_path: Path) -> tuple[int, str, list[str]]:
    rng = random.Random(20261221)
    pages_txt = [
        ("제4장  오래된 도서관의 기록", [
            "1978년 가을, 시립 도서관의 지하 서고에서는 낡은 신문 철과 지방 사료들을 정리하는 작업이 시작되었다. 습기를 머금은 종이에서는 특유의 묵직한 향기가 났고, 연필로 표시한 대출 날짜들이 책장 귀퉁이에 남아 있었다.",
            "사서들은 돋보기를 들고 빛바랜 활자를 하나씩 판독하여 목록 카드에 옮겨 적었다. 어떤 문장은 인쇄 상태가 흐릿하여 앞뒤 맥락으로 짐작해야 했고, 뒷면의 잉크가 얇은 한지 너머로 비쳐 보이기도 했다.",
            "> “기록은 사라지기 직전에 가장 선명한 가치를 드러낸다.”",
        ], "¹ 1978년 시립 도서관 연차 일지 제14쪽에서 재인용."),
        ("제5장  목록 카드에서 디지털 서가로", [
            "세월이 흘러 수기 목록 카드는 전산 데이터베이스로 옮겨졌다. 검색어 몇 글자만 입력해도 수십 년 전의 지방 기사를 찾을 수 있는 시대가 되었지만, 정작 원본 스캔 이미지를 읽기 편한 전자책으로 변환하는 일은 여전히 까다롭다.",
            "기울어진 스캔면, 누렇게 변색된 바탕, 그리고 페이지 가장자리의 그림자는 OCR 모델에게 큰 시험대가 된다. 그러나 정성스레 보정하고 검수한 한 권의 디지털 책은 또 다른 반세기 동안 독자들과 호흡하게 된다.",
        ], "² 디지털 아카이빙 실무 지침(개정판) 요약."),
        ("제6장  다시 펼치는 독서", [
            "기술은 눈부시게 발전했지만, 결국 독자가 바라는 것은 단순하다. 눈이 피로하지 않은 글줄과 정확한 띄어쓰기, 그리고 다음 쪽으로 자연스럽게 이어지는 이야기의 흐름이다.",
            "나는 서고의 작은 창 너머로 스며드는 오후의 햇빛을 바라보며 오늘 정리한 마지막 상자의 뚜껑을 닫았다.",
        ], None),
    ]
    raw_imgs = [
        render_book_page_pil(
            width=1240, height=1754, paper_rgb=(250, 248, 242),
            header="도서관과 기억의 기록", folio=str(112 + i),
            chapter_title=t, paragraphs=ps, footnote=fn,
            font_body_key="pil_kr_serif", font_head_key="pil_kr_serif", body_size=34, line_gap=20,
        )
        for i, (t, ps, fn) in enumerate(pages_txt)
    ]
    aged = [
        apply_aged_scan(im, rng, skew_deg=[1.6, -1.9, 1.4][i], bleed_img=raw_imgs[(i + 1) % len(raw_imgs)])
        for i, im in enumerate(raw_imgs)
    ]
    images_to_pdf_deterministic(aged, out_path, A4)
    gt = "\n".join(f"{t}\n" + "\n".join(ps) for t, ps, _ in pages_txt)
    return 3, gt, ["1978년", "시립 도서관", "목록 카드", "OCR", "아카이빙", "띄어쓰기"]


def build_en_twoup_spread_pdf(out_path: Path) -> tuple[int, str, list[str]]:
    rng = random.Random(20261222)
    spreads = [
        (
            ("42", "NORTHERN RAILWAYS", "Chapter 3  Bridges of Stone", [
                "By the spring of 1884, engineers surveyed the narrow granite gorge above the river bend. Timber trestles had served the early quarry carts well, yet winter floods repeatedly swept away the lower pilings.",
                "A masonry arch offered permanence at a higher initial cost. Quarried blocks arrived by barge, numbered in white chalk so each mason could lay the voussoirs strictly in sequence from both banks toward the keystone.",
            ]),
            ("43", "A HISTORY OF BRIDGES", None, [
                "When the centering timber was lowered in October, the chief surveyor climbed beneath the vault with a brass plumb line. Measurements showed a settlement of barely three millimeters across the forty-meter span.",
                "> “A well-fitted arch asks nothing of mortar beyond keeping the winter rain out of the joints.”",
                "Local farmers crossed on opening morning carrying baskets of apples to the market town, pausing midway to stare down into the rushing gorge.",
            ]),
        ),
        (
            ("44", "NORTHERN RAILWAYS", "Chapter 4  Signals & Telegraph", [
                "With heavier freight trains climbing the eastern grade, visual flags no longer ensured safe spacing between departures. Dispatchers turned to copper telegraph lines strung beside the embankment.",
                "Every signal box recorded passing locomotives in a cloth-bound register. If a train failed to acknowledge within six minutes, the upstream semaphore dropped automatically to danger.",
            ]),
            ("45", "A HISTORY OF BRIDGES", None, [
                "Late-night operators listened to the rhythmic click of the sounder through fog and sleet. Accuracy mattered far more than speed: a misread digit could hold a milk express at the siding until dawn.",
                "Even after electric interlocking replaced the mechanical levers, the old wooden desk remained nailed to the signal-box floor as a quiet tribute to precision.",
            ]),
        ),
    ]
    spread_imgs: list[Image.Image] = []
    gt: list[str] = []
    for (fl, hl, tl, pl), (fr, hr, tr, pr) in spreads:
        left_p = render_book_page_pil(width=1000, height=1400, paper_rgb=(249, 244, 232), header=hl, folio=fl, chapter_title=tl, paragraphs=pl, font_body_key="pil_en_serif", font_head_key="pil_en_serif_b", body_size=30, line_gap=18, margin_x=90, margin_y=110)
        right_p = render_book_page_pil(width=1000, height=1400, paper_rgb=(249, 244, 232), header=hr, folio=fr, chapter_title=tr, paragraphs=pr, font_body_key="pil_en_serif", font_head_key="pil_en_serif_b", body_size=30, line_gap=18, margin_x=90, margin_y=110)
        sp = Image.new("RGB", (2000, 1400), (242, 236, 222))
        sp.paste(left_p, (0, 0))
        sp.paste(right_p, (1000, 0))
        # Dark curved center spine gutter shadow
        arr = np.asarray(sp, dtype=np.float32)
        xx = np.arange(2000, dtype=np.float32)
        dist = np.abs(xx - 1000.0)
        gutter = 1.0 - 0.34 * np.exp(-dist / 36.0)
        arr = np.clip(arr * gutter[None, :, None], 0, 255).astype(np.uint8)
        sp = apply_aged_scan(Image.fromarray(arr), rng, skew_deg=rng.choice([-0.8, 0.9]))
        spread_imgs.append(sp)
        gt.extend(pl + pr)
    images_to_pdf_deterministic(spread_imgs, out_path, landscape(A4))
    return len(spread_imgs), "\n".join(gt), ["1884", "masonry arch", "keystone", "forty-meter span", "telegraph", "semaphore"]


# ---------------------------------------------------------------------------
# 3. Smartphone-photographed book page IMAGE sets (EXIF 6 & 8!)
# ---------------------------------------------------------------------------

def build_img_ko_novel_phone(out_dir: Path) -> tuple[list[str], str, list[str], dict[str, Any]]:
    rng = random.Random(20261231)
    pages = [
        ("제2장  바닷마을의 편지", ["오월의 남해는 짙은 청록빛으로 물들어 있었다. 버스 정류장 앞 편의점에서 아이스 아메리카노를 들고 방파제 쪽으로 걸어가자, 비린내 대신 솔잎 향이 섞인 바람이 얼굴을 스쳤다.", "나는 오래된 등대 아래 계단에 걸터앉아 어제 받은 편지 봉투를 뜯었다. 봉투 안에는 접힌 엽서 한 장과 둥근 조개껍질이 들어 있었다."], "48", "left", 1),
        (None, ["“바다가 조용한 날에는 수평선이 공책 줄처럼 반듯해져요. 이곳에서 일주일만 머물다 보면 서두를 일이 하나도 없다는 걸 알게 돼요.”", "지연의 글씨는 여전히 동글동글하고 단정했다. 나는 엽서 뒷면에 적힌 작은 커피숍 이름을 수첩에 옮겨 적었다. 언젠가 이 골목을 지나게 되면 꼭 들러 보고 싶었다."], "49", "right", 6),
        (None, ["오후가 되자 고깃배 두 척이 느릿한 엔진 소리를 내며 항구로 들어왔다. 갈매기들은 부두 위를 빙글빙글 돌다가 방파제 난간에 나란히 내려앉았다.", "수첩을 덮고 일어설 즈음, 휴대폰 화면에 짧은 메시지가 떠 있었다. ‘오늘 저녁 파도가 잔잔해요. 내려오면 국수 한 그릇 살게요.’"], "50", "left", 1),
        (None, ["나는 웃으며 답장을 보냈다. ‘다음 달 첫째 주말에 갈게요. 읽다만 책 두 권도 챙겨서요.’", "돌아오는 버스 창가에서 멀어지는 바다를 바라보는 동안, 가방 속 엽서가 책갈피처럼 마음을 단단히 붙들어 주었다."], "51", "right", 8),
    ]
    files: list[str] = []
    gt: list[str] = []
    exif_map: dict[str, int] = {}
    for idx, (title, paras, folio, gside, exif_ori) in enumerate(pages, 1):
        pg = render_book_page_pil(
            width=1100, height=1560, paper_rgb=(251, 247, 239),
            header="남해에서 온 엽서", folio=folio,
            chapter_title=title, paragraphs=paras,
            font_body_key="pil_kr_serif", font_head_key="pil_kr_serif",
            body_size=34, line_gap=20, margin_x=105, margin_y=120,
        )
        photo = make_smartphone_photo(pg, rng, desk_color=(126, 92, 62), exif_orientation=exif_ori, gutter_side=gside)
        fname = f"p{idx:02d}.jpg"
        save_jpeg_with_exif(photo, out_dir / fname, orientation=exif_ori, quality=84)
        files.append(fname)
        exif_map[fname] = exif_ori
        if title:
            gt.append(title)
        gt.extend(paras)
    return files, "\n".join(gt), ["남해", "방파제", "지연", "고깃배", "국수", "책갈피"], {"exif_orientations": exif_map}


def build_img_en_book_phone(out_dir: Path) -> tuple[list[str], str, list[str], dict[str, Any]]:
    rng = random.Random(20261232)
    pages = [
        ("Chapter 5  Maps Without Borders", ["Every old atlas tells two stories at once: the coastline as surveyors measured it, and the ambitions of the merchants who financed the voyage.", "When Clara unrolled the parchment chart across the oak table, tiny compass roses bloomed in the corners like pressed flowers."], "112", "left", 6),
        (None, ["“Look at the river delta,” she said, tracing the faint blue ink with the back of her pencil. “Three islands vanished after the storm of 1912, yet the printer kept copying them for another decade.”", "Errors in print survive longer than anyone expects, passed quietly from edition to edition."], "113", "right", 1),
        (None, ["Outside the library window, rain traced diagonal streaks across the courtyard stones. Clara carefully weighted the corners of the map with two brass paperweights and began sketching the updated shoreline in her notebook."], "114", "left", 1),
    ]
    files: list[str] = []
    gt: list[str] = []
    exif_map: dict[str, int] = {}
    for idx, (title, paras, folio, gside, exif_ori) in enumerate(pages, 1):
        pg = render_book_page_pil(
            width=1080, height=1520, paper_rgb=(248, 243, 232),
            header="THE CARTOGRAPHER'S NOTEBOOK", folio=folio,
            chapter_title=title, paragraphs=paras,
            font_body_key="pil_en_serif", font_head_key="pil_en_serif_b",
            body_size=32, line_gap=18, margin_x=100, margin_y=120,
        )
        photo = make_smartphone_photo(pg, rng, desk_color=(98, 102, 106), exif_orientation=exif_ori, gutter_side=gside, warm_strength=0.16)
        fname = f"p{idx:02d}.jpg"
        save_jpeg_with_exif(photo, out_dir / fname, orientation=exif_ori, quality=83)
        files.append(fname)
        exif_map[fname] = exif_ori
        if title:
            gt.append(title)
        gt.extend(paras)
    return files, "\n".join(gt), ["Clara", "parchment", "1912", "compass roses", "brass paperweights"], {"exif_orientations": exif_map}


def build_img_ja_tategaki_phone(out_dir: Path) -> tuple[list[str], str, list[str], dict[str, Any]]:
    rng = random.Random(20261233)
    pages_cols = [
        [
            [("第三章　", ""), ("朝霧", "あさぎり"), ("の", ""), ("駅", "えき")],
            [("始発", "しはつ"), ("列車", "れっしゃ"), ("を", ""), ("待", "ま"), ("つ", ""), ("ホーム", ""), ("は、", ""), ("白", "しろ"), ("い", ""), ("霧", "きり"), ("に", ""), ("包", "つつ"), ("まれていた。", "")],
            [("缶", "かん"), ("コーヒー", ""), ("の", ""), ("温", "ぬく"), ("もりが、", ""), ("かじかんだ", ""), ("指先", "ゆびさき"), ("に", ""), ("伝", "つた"), ("わる。", "")],
            [("改札", "かいさつ"), ("の", ""), ("鐘", "かね"), ("が", ""), ("鳴", "な"), ("り、", ""), ("遠", "とお"), ("くから", ""), ("光", "ひかり"), ("が", ""), ("近", "ちか"), ("づいて", ""), ("きた。", "")],
        ],
        [
            [("窓側", "まどがわ"), ("の", ""), ("席", "せき"), ("に", ""), ("座", "すわ"), ("り、", ""), ("鞄", "かばん"), ("から", ""), ("手帳", "てちょう"), ("を", ""), ("取", "と"), ("り", ""), ("出", "だ"), ("した。", "")],
            [("旅", "たび"), ("の", ""), ("記録", "きろく"), ("は", ""), ("いつだって、", ""), ("小", "ちい"), ("さな", ""), ("風景", "ふうけい"), ("の", ""), ("断片", "だんぺん"), ("から", ""), ("始", "はじ"), ("まる。", "")],
            [("山並", "やまな"), ("み", ""), ("の", ""), ("向", "む"), ("こうに", ""), ("朝陽", "あさひ"), ("が", ""), ("昇", "のぼ"), ("ると、", ""), ("車内", "しゃない"), ("が", ""), ("金色", "きんいろ"), ("に", ""), ("染", "そ"), ("まった。", "")],
        ],
    ]
    files: list[str] = []
    gt: list[str] = []
    for idx, cols in enumerate(pages_cols, 1):
        pg = render_ja_tategaki_page_pil(width=1100, height=1540, running_title="朝霧の旅　高橋蓮", folio=f"― {86 + idx} ―", columns=cols, paper_rgb=(250, 246, 236))
        photo = make_smartphone_photo(pg, rng, desk_color=(140, 108, 78), exif_orientation=1, gutter_side="right" if idx == 1 else "left", warm_strength=0.18)
        fname = f"p{idx:02d}.jpg"
        save_jpeg_with_exif(photo, out_dir / fname, orientation=1, quality=84)
        files.append(fname)
        gt.append("\n".join("".join(b for b, _ in col) for col in cols))
    return files, "\n".join(gt), ["朝霧", "始発列車", "ホーム", "手帳", "朝陽"], {}


def build_img_zh_en_book_phone(out_dir: Path) -> tuple[list[str], str, list[str], dict[str, Any]]:
    rng = random.Random(20261234)
    out_dir.mkdir(parents=True, exist_ok=True)
    w, h = 1120, 1540
    img = Image.new("RGB", (w, h), (251, 249, 244))
    d = ImageDraw.Draw(img)
    f_zh_t = pil_font("pil_zh_sans", 42)
    f_zh = pil_font("pil_zh_sans", 29)
    f_en = pil_font("pil_en_serif", 26)
    d.text((95, 95), "双语阅读 · Bilingual Reading Note", font=pil_font("pil_zh_sans", 22), fill=(105, 102, 95))
    d.line([(95, 134), (w - 95, 134)], fill=(195, 190, 182), width=2)
    d.text((95, 175), "第三课：城市与书店", font=f_zh_t, fill=(28, 28, 30))
    d.text((95, 232), "Lesson 3: Cities and Bookshops", font=pil_font("pil_en_serif_i", 28), fill=(85, 82, 76))
    zh_txt = "在快节奏的现代都市里，独立书店像一处安静的港湾。人们走进门，暂时放下手机，翻阅散文、历史与摄影集，重新找回专注阅读的节奏。"
    y = 315
    for ln in wrap_mixed_text(d, zh_txt, f_zh, w - 190):
        d.text((95, y), ln, font=f_zh, fill=(32, 32, 34))
        y += 48
    y += 28
    en_txt = "In fast-paced modern cities, independent bookshops serve as quiet harbors. Visitors step inside, set aside their phones, and rediscover the steady rhythm of focused reading."
    for ln in wrap_mixed_text(d, en_txt, f_en, w - 190):
        d.text((95, y), ln, font=f_en, fill=(55, 55, 58))
        y += 42
    # Small bilingual vocabulary table
    y += 50
    rows = [("词汇 (ZH)", "English", "例句提示 / Hint"), ("港湾", "harbor", "安静的港湾 (quiet harbor)"), ("独立书店", "independent shop", "城市文化空间"), ("节奏", "rhythm", "阅读的节奏 (reading rhythm)")]
    col_x = [95, 360, 640]
    row_h = 62
    for ri, row in enumerate(rows):
        bg = (40, 58, 82) if ri == 0 else ((246, 244, 239) if ri % 2 == 0 else (255, 255, 255))
        fg = (255, 255, 255) if ri == 0 else (35, 35, 38)
        d.rectangle([95, y, w - 95, y + row_h], fill=bg, outline=(190, 186, 178), width=2)
        for ci, cell in enumerate(row):
            d.text((col_x[ci] + 16, y + 16), cell, font=pil_font("pil_zh_sans", 23), fill=fg)
        y += row_h
    d.text((w // 2 - 20, h - 90), "27", font=pil_font("pil_zh_sans", 22), fill=(110, 106, 100))
    photo = make_smartphone_photo(img, rng, desk_color=(115, 100, 86), exif_orientation=1, gutter_side="left")
    fname = "p01.webp"
    photo.save(out_dir / fname, format="WEBP", quality=86)
    gt = f"第三课：城市与书店\nLesson 3: Cities and Bookshops\n{zh_txt}\n{en_txt}\n港湾 harbor 独立书店 节奏"
    return [fname], gt, ["第三课", "独立书店", "quiet harbors", "港湾", "rhythm"], {"format": "webp"}


# ---------------------------------------------------------------------------
# 4. Screenshots / Web Articles / Study Notes / Slides (PNG)
# ---------------------------------------------------------------------------

def build_img_ko_blog_shots(out_dir: Path) -> tuple[list[str], str, list[str]]:
    out_dir.mkdir(parents=True, exist_ok=True)
    # Shot 1: Mobile light-mode Korean tech blog screenshot
    w1, h1 = 920, 1680
    im1 = Image.new("RGB", (w1, h1), (255, 255, 255))
    d1 = ImageDraw.Draw(im1)
    # Top browser/app bar
    d1.rectangle([0, 0, w1, 92], fill=(248, 250, 252), outline=(226, 232, 240))
    d1.rounded_rectangle([120, 22, w1 - 120, 70], radius=22, fill=(241, 245, 249))
    d1.text((160, 32), "tech-notes.example/posts/epub-layout", font=pil_font("pil_en_sans", 23), fill=(71, 85, 105))
    # Badge & title
    d1.rounded_rectangle([64, 140, 240, 184], radius=18, fill=(224, 242, 254))
    d1.text((88, 149), "엔지니어링 노트", font=pil_font("pil_kr_sans", 21), fill=(3, 105, 161))
    f_t = pil_font("pil_kr_sans", 48)
    f_b = pil_font("pil_kr_sans", 29)
    y = 218
    for ln in wrap_mixed_text(d1, "PDF를 전자책으로 바꿀 때 읽기 순서가 무너지는 3가지 이유", f_t, w1 - 128):
        d1.text((64, y), ln, font=f_t, fill=(15, 23, 42))
        y += 66
    d1.text((64, y + 10), "작성자: 김도현 · 2026년 12월 18일 · 읽는 시간 6분", font=pil_font("pil_kr_sans", 22), fill=(100, 116, 139))
    y += 74
    d1.line([(64, y), (w1 - 64, y)], fill=(226, 232, 240), width=2)
    y += 40
    p1 = "많은 문서는 겉보기엔 단순해 보여도 내부에는 2단 컬럼, 떠 있는 사이드바, 각주 영역이 얽혀 있습니다. 텍스트 스트림을 단순히 위에서 아래로 읽으면 왼쪽 단과 오른쪽 단이 섞여 문맥이 완전히 파괴됩니다."
    for ln in wrap_mixed_text(d1, p1, f_b, w1 - 128):
        d1.text((64, y), ln, font=f_b, fill=(30, 41, 59))
        y += 48
    y += 30
    # Callout box
    d1.rounded_rectangle([64, y, w1 - 64, y + 190], radius=14, fill=(240, 253, 244), outline=(134, 239, 172), width=2)
    d1.text((96, y + 26), "핵심 요약 (Key Takeaway)", font=pil_font("pil_kr_sans", 26), fill=(22, 101, 52))
    c_txt = "레이아웃 감지 → 읽기 순서 그래프 정렬 → 머리말·꼬리말 분리 순서로 파이프라인을 구성하면 오독률을 크게 줄일 수 있습니다."
    cy = y + 72
    for ln in wrap_mixed_text(d1, c_txt, pil_font("pil_kr_sans", 25), w1 - 190):
        d1.text((96, cy), ln, font=pil_font("pil_kr_sans", 25), fill=(20, 83, 45))
        cy += 40
    y += 238
    d1.text((64, y), "1. 머리말·쪽번호 패턴 제거", font=pil_font("pil_kr_sans", 34), fill=(15, 23, 42))
    y += 58
    p2 = "모든 페이지 상단·하단에 반복되는 러닝 헤더와 페이지 번호는 본문 문단을 끊어 버립니다. 문서 전체 통계를 활용해 반복 블록을 먼저 태깅해야 페이지 경계 문장을 매끄럽게 이어 붙일 수 있습니다."
    for ln in wrap_mixed_text(d1, p2, f_b, w1 - 128):
        d1.text((64, y), ln, font=f_b, fill=(30, 41, 59))
        y += 48
    im1.save(out_dir / "01_mobile_light.png")

    # Shot 2: Desktop dark-mode screenshot with code block
    w2, h2 = 1440, 960
    im2 = Image.new("RGB", (w2, h2), (15, 23, 42))
    d2 = ImageDraw.Draw(im2)
    d2.rectangle([0, 0, w2, 68], fill=(30, 41, 59))
    for i, col in enumerate([(248, 113, 113), (251, 191, 36), (74, 222, 128)]):
        d2.ellipse([28 + i * 28, 25, 44 + i * 28, 41], fill=col)
    d2.text((140, 22), "2. 페이지 경계 문장 병합 예제 (Rust)", font=pil_font("pil_kr_sans", 24), fill=(226, 232, 240))
    d2.text((88, 110), "끊어진 단락 감지 알고리즘", font=pil_font("pil_kr_sans", 38), fill=(248, 250, 252))
    desc = "이전 페이지의 마지막 문장이 마침표 없이 끝나고 다음 페이지 첫 문장이 들여쓰기 없이 시작하면 하나의 문단으로 합칩니다."
    dy = 175
    for ln in wrap_mixed_text(d2, desc, pil_font("pil_kr_sans", 26), w2 - 176):
        d2.text((88, dy), ln, font=pil_font("pil_kr_sans", 26), fill=(203, 213, 225))
        dy += 42
    d2.rounded_rectangle([88, 285, w2 - 88, 690], radius=14, fill=(2, 6, 23), outline=(51, 65, 85), width=2)
    code = [
        "fn should_stitch_seam(prev_tail: &str, next_head: &str) -> bool {",
        "    let end_open = !prev_tail.ends_with(['.', '。', '!', '?', '\"']);",
        "    let no_heading = !next_head.starts_with('#');",
        "    let continues = next_head.chars().next()",
        "        .is_some_and(|c| !c.is_whitespace());",
        "    end_open && no_heading && continues",
        "}",
    ]
    cy = 335
    for cl in code:
        d2.text((126, cy), cl, font=pil_font("pil_mono", 26), fill=(125, 211, 252) if "fn " in cl else (226, 232, 240))
        cy += 48
    d2.rounded_rectangle([88, 735, w2 - 88, 865], radius=12, fill=(30, 58, 138))
    d2.text((124, 762), "벤치마크 팁", font=pil_font("pil_kr_sans", 24), fill=(191, 219, 254))
    d2.text((124, 804), "다크 모드 스크린샷은 반전 대비가 높아 저조도 환경에서 OCR 문장 부호('。', '\"') 검증에 유리합니다.", font=pil_font("pil_kr_sans", 23), fill=(239, 246, 255))
    im2.save(out_dir / "02_desktop_dark.png")

    gt = f"PDF를 전자책으로 바꿀 때 읽기 순서가 무너지는 3가지 이유\n{p1}\n{c_txt}\n{p2}\n{desc}\nshould_stitch_seam"
    return ["01_mobile_light.png", "02_desktop_dark.png"], gt, ["김도현", "2단 컬럼", "러닝 헤더", "should_stitch_seam", "다크 모드"]


def build_img_lecture_slides(out_dir: Path) -> tuple[list[str], str, list[str]]:
    out_dir.mkdir(parents=True, exist_ok=True)
    W, H = 1600, 900
    # Slide 1: Title + Agenda
    s1 = Image.new("RGB", (W, H), (248, 250, 252))
    d1 = ImageDraw.Draw(s1)
    d1.rectangle([0, 0, 540, H], fill=(15, 23, 42))
    d1.text((64, 240), "SYSTEMS", font=pil_font("pil_en_sans", 26), fill=(56, 189, 248))
    d1.text((64, 290), "DOCUMENT\nINGESTION\nPIPELINES", font=pil_font("pil_en_sans_b", 56), fill=(255, 255, 255))
    d1.text((64, 590), "Lecture 09 · Study Notes", font=pil_font("pil_en_sans", 26), fill=(148, 163, 184))
    d1.text((620, 200), "Today's Agenda", font=pil_font("pil_en_sans_b", 44), fill=(15, 23, 42))
    agenda = ["01   End-to-End Ingestion Architecture", "02   Layout Detection vs. Native Text Streams", "03   Table Grid Validation & Span Integrity", "04   Latency, Memory & Cost Trade-offs"]
    y = 300
    for item in agenda:
        d1.text((620, y), item, font=pil_font("pil_en_sans", 32), fill=(51, 65, 85))
        d1.line([(620, y + 58), (1480, y + 58)], fill=(226, 232, 240), width=2)
        y += 100
    s1.save(out_dir / "slide_01.png")

    # Slide 2: Architecture Diagram + Bullets
    s2 = Image.new("RGB", (W, H), (255, 255, 255))
    d2 = ImageDraw.Draw(s2)
    d2.rectangle([0, 0, W, 110], fill=(15, 23, 42))
    d2.text((70, 32), "01 · Hybrid Ingestion Architecture", font=pil_font("pil_en_sans_b", 40), fill=(255, 255, 255))
    nodes = [
        (90, 210, 280, 140, (224, 242, 254), (3, 105, 161), "Input\nPDF / Photos"),
        (460, 210, 280, 140, (254, 243, 199), (180, 83, 9), "Preflight\nEXIF · CMap"),
        (830, 210, 280, 140, (220, 252, 231), (21, 128, 61), "Layout + OCR\nFusion Engine"),
        (1200, 210, 290, 140, (237, 233, 254), (109, 40, 217), "EPUB 3.3\nValidator"),
    ]
    for x, y0, bw, bh, bg, bd, label in nodes:
        d2.rounded_rectangle([x, y0, x + bw, y0 + bh], radius=18, fill=bg, outline=bd, width=4)
        d2.text((x + 36, y0 + 36), label, font=pil_font("pil_en_sans_b", 30), fill=(15, 23, 42))
    for ax in [370, 740, 1110]:
        d2.line([(ax, 280), (ax + 90, 280)], fill=(71, 85, 105), width=6)
        d2.polygon([(ax + 90, 280), (ax + 70, 266), (ax + 70, 294)], fill=(71, 85, 105))
    bullets = [
        "• Fast path routes clean born-digital pages directly via trusted text spans.",
        "• Scanned and photographed pages trigger EXIF normalization and deskew.",
        "• Fallback rasterization must ALWAYS be disclosed in the output report.",
    ]
    by = 450
    for b in bullets:
        d2.text((100, by), b, font=pil_font("pil_en_sans", 32), fill=(30, 41, 59))
        by += 80
    s2.save(out_dir / "slide_02.png")

    # Slide 3: Formula + Comparison Table
    s3 = Image.new("RGB", (W, H), (255, 255, 255))
    d3 = ImageDraw.Draw(s3)
    d3.rectangle([0, 0, W, 110], fill=(15, 23, 42))
    d3.text((70, 32), "02 · Scoring Metric & Mode Comparison", font=pil_font("pil_en_sans_b", 40), fill=(255, 255, 255))
    d3.rounded_rectangle([90, 175, W - 90, 295], radius=16, fill=(241, 245, 249), outline=(148, 163, 184), width=3)
    d3.text((150, 212), "NES(a, b) = 1 − Levenshtein(norm(a), norm(b)) / max(|norm(a)|, |norm(b)|)", font=pil_font("pil_mono", 30), fill=(15, 23, 42))
    rows = [
        ("Preset", "Latency / Page", "Cost / 100p", "Best For"),
        ("Fast", "0.9 s", "$0.04", "Clean digital prose & novels"),
        ("Balanced", "1.8 s", "$0.11", "Mixed reports, tables & phone photos"),
        ("Max Accuracy", "3.4 s", "$0.29", "Aged scans, dense math & archival CJK"),
    ]
    xs = [90, 390, 690, 990, W - 90]
    ry = 370
    for ri, row in enumerate(rows):
        bg = (30, 58, 138) if ri == 0 else ((248, 250, 252) if ri % 2 == 1 else (255, 255, 255))
        fg = (255, 255, 255) if ri == 0 else (30, 41, 59)
        d3.rectangle([xs[0], ry, xs[-1], ry + 86], fill=bg, outline=(203, 213, 225), width=2)
        for ci, cell in enumerate(row):
            d3.text((xs[ci] + 20, ry + 28), cell, font=pil_font("pil_en_sans", 22), fill=fg)
        ry += 86
    s3.save(out_dir / "slide_03.png")

    gt = "DOCUMENT INGESTION PIPELINES\nHybrid Ingestion Architecture\nPreflight EXIF CMap\nNES(a, b) = 1 - Levenshtein\nFast Balanced Max Accuracy"
    return ["slide_01.png", "slide_02.png", "slide_03.png"], gt, ["EXIF", "EPUB 3.3", "Levenshtein", "Balanced", "$0.29"]


def build_img_finance_dashboard(out_dir: Path) -> tuple[list[str], str, list[str]]:
    out_dir.mkdir(parents=True, exist_ok=True)
    W, H = 1480, 1080
    im = Image.new("RGB", (W, H), (255, 255, 255))
    d = ImageDraw.Draw(im)
    d.rectangle([0, 0, W, 94], fill=(17, 24, 39))
    d.text((54, 28), "Q3 2026 Financial Summary — Northbridge Cloud Corp. (USD Millions)", font=pil_font("pil_en_sans_b", 32), fill=(255, 255, 255))

    # Chart area (bar chart quarterly revenue)
    d.text((54, 130), "Quarterly Revenue ($M)", font=pil_font("pil_en_sans_b", 28), fill=(17, 24, 39))
    cx, cy, cw, ch = 120, 490, 760, 290
    d.line([(cx, cy), (cx + cw, cy)], fill=(107, 114, 128), width=3)
    d.line([(cx, cy), (cx, cy - ch)], fill=(107, 114, 128), width=3)
    quarters = [("Q3'25", 198.4), ("Q4'25", 214.9), ("Q1'26", 229.1), ("Q2'26", 246.8), ("Q3'26", 271.3)]
    for g in [100, 200, 300]:
        gy = cy - int((g / 300.0) * ch)
        d.line([(cx, gy), (cx + cw, gy)], fill=(229, 231, 235), width=2)
        d.text((cx - 60, gy - 12), f"${g}", font=pil_font("pil_en_sans", 20), fill=(107, 114, 128))
    for i, (ql, val) in enumerate(quarters):
        bx = cx + 45 + i * 140
        bh = int((val / 300.0) * ch)
        d.rectangle([bx, cy - bh, bx + 84, cy], fill=(37, 99, 235) if i == 4 else (96, 165, 250))
        d.text((bx + 6, cy - bh - 32), f"{val:.1f}", font=pil_font("pil_en_sans_b", 21), fill=(17, 24, 39))
        d.text((bx + 12, cy + 14), ql, font=pil_font("pil_en_sans", 22), fill=(55, 65, 81))

    # Right-side KPI stack
    kpis = [("Total Revenue", "$271.3M", "+36.7% YoY"), ("Gross Margin", "74.8%", "+190 bps"), ("Free Cash Flow", "$48.2M", "17.8% of rev")]
    ky = 185
    for lbl, val, delta in kpis:
        d.rounded_rectangle([960, ky, 1420, ky + 96], radius=14, fill=(249, 250, 251), outline=(209, 213, 219), width=2)
        d.text((990, ky + 16), lbl, font=pil_font("pil_en_sans", 22), fill=(107, 114, 128))
        d.text((990, ky + 48), val, font=pil_font("pil_en_sans_b", 34), fill=(17, 24, 39))
        d.text((1235, ky + 56), delta, font=pil_font("pil_en_sans", 22), fill=(5, 150, 105))
        ky += 116

    # Bottom dense table
    d.text((54, 560), "Segment Breakdown (Unaudited)", font=pil_font("pil_en_sans_b", 28), fill=(17, 24, 39))
    rows = [
        ("Segment", "Q3 2025", "Q2 2026", "Q3 2026", "YoY Δ", "Operating Income"),
        ("Core Infrastructure", "$124.0M", "$148.5M", "$161.2M", "+30.0%", "$44.9M"),
        ("Data Analytics", "$48.2M", "$66.1M", "$75.4M", "+56.4%", "$18.2M"),
        ("Enterprise Support", "$26.2M", "$32.2M", "$34.7M", "+32.4%", "-$1.8M"),
        ("Consolidated Total", "$198.4M", "$246.8M", "$271.3M", "+36.7%", "$61.3M"),
    ]
    xs = [54, 390, 580, 770, 960, 1120, 1420]
    ry = 616
    for ri, row in enumerate(rows):
        bg = (31, 41, 55) if ri == 0 else ((239, 246, 255) if ri == 4 else ((249, 250, 251) if ri % 2 == 1 else (255, 255, 255)))
        fg = (255, 255, 255) if ri == 0 else (17, 24, 39)
        d.rectangle([xs[0], ry, xs[-1], ry + 68], fill=bg, outline=(209, 213, 219), width=2)
        for ci, cell in enumerate(row):
            d.text((xs[ci] + 18, ry + 21), cell, font=pil_font("pil_en_sans", 22), fill=fg)
        ry += 68
    d.text((54, 985), "Note: Figures rounded to nearest $0.1M. Enterprise Support reflects one-time migration credit of -$3.1M in Q3 2026.", font=pil_font("pil_en_sans", 20), fill=(107, 114, 128))
    im.save(out_dir / "q3_earnings.png")
    gt = "Q3 2026 Financial Summary Northbridge Cloud Corp. $271.3M +36.7% 74.8% $48.2M -$1.8M $61.3M"
    return ["q3_earnings.png"], gt, ["$271.3M", "74.8%", "$48.2M", "-$1.8M", "+56.4%", "$61.3M"]


# ---------------------------------------------------------------------------
# 5. Deliberate Trap / Low-Realism Control Candidates (3 items)
# ---------------------------------------------------------------------------

def build_trap_abstract_art(out_dir: Path) -> list[str]:
    out_dir.mkdir(parents=True, exist_ok=True)
    im = Image.new("RGB", (1024, 1280), (244, 240, 232))
    d = ImageDraw.Draw(im)
    d.rectangle([80, 120, 560, 600], fill=(214, 64, 52))
    d.ellipse([380, 340, 920, 880], fill=(29, 78, 137))
    d.rectangle([160, 740, 860, 980], fill=(238, 186, 48))
    d.polygon([(120, 1180), (500, 920), (880, 1180)], fill=(28, 32, 36))
    d.line([(0, 640), (1024, 640)], fill=(28, 32, 36), width=18)
    d.line([(512, 0), (512, 1280)], fill=(28, 32, 36), width=14)
    im.save(out_dir / "abstract_poster.png")
    return ["abstract_poster.png"]


def build_trap_thermal_receipt(out_dir: Path) -> list[str]:
    rng = random.Random(20261299)
    out_dir.mkdir(parents=True, exist_ok=True)
    w, h = 640, 1180
    im = Image.new("RGB", (w, h), (235, 232, 224))
    d = ImageDraw.Draw(im)
    d.rectangle([80, 60, w - 80, h - 60], fill=(252, 251, 248))
    f = pil_font("pil_kr_sans", 22)
    lines = [
        "*** 편의점 영수증 ***",
        "거래일시: 2026-12-20 14:22",
        "----------------------------",
        "삼각김밥(참치)     1,500",
        "생수 500ml         1,000",
        "커피캔(라떼)       1,800",
        "봉투(소)             100",
        "----------------------------",
        "합계               4,400",
        "카드결제           4,400",
        "승인번호: 00192837",
        "교환/환불 7일 이내",
    ]
    y = 110
    for ln in lines:
        d.text((115, y), ln, font=f, fill=(72, 72, 74))
        y += 46
    # Draw crude barcode
    bx = 135
    for i in range(62):
        bw = rng.choice([2, 4, 6])
        if i % 2 == 0:
            d.rectangle([bx, 730, bx + bw, 870], fill=(45, 45, 48))
        bx += bw + rng.choice([1, 2])
    arr = np.asarray(im, dtype=np.float32)
    np_rng = np.random.default_rng(7)
    arr = np.clip(arr + np_rng.normal(0, 8.0, arr.shape), 0, 255).astype(np.uint8)
    Image.fromarray(arr).rotate(2.2, fillcolor=(220, 215, 205)).save(out_dir / "receipt.jpg", quality=68)
    return ["receipt.jpg"]


def build_trap_lorem_noise_pdf(out_path: Path) -> int:
    rng = random.Random(20261298)
    w, h = 1000, 1400
    im = Image.new("RGB", (w, h), (222, 222, 220))
    d = ImageDraw.Draw(im)
    d.text((40, 40), "DRAFT-WATERMARK-TEST", font=pil_font("pil_en_sans", 14), fill=(190, 190, 188))
    d.text((120, 620), "lorem ipsum xq7# zzz ... [corrupted scan test page]", font=pil_font("pil_mono", 12), fill=(175, 175, 173))
    arr = np.asarray(im, dtype=np.float32)
    np_rng = np.random.default_rng(99)
    arr = np.clip(arr + np_rng.normal(0, 24.0, arr.shape), 0, 255).astype(np.uint8)
    # Random dark scan streaks
    for _ in range(18):
        x = rng.randint(0, w - 1)
        arr[:, x : min(w, x + 2), :] = rng.randint(110, 165)
    images_to_pdf_deterministic([Image.fromarray(arr)], out_path, A4)
    return 1


# ---------------------------------------------------------------------------
# Preview sheet builder (renders identical visual sheet for BOTH judges)
# ---------------------------------------------------------------------------

def render_candidate_preview(files: list[Path], modality: str, out_png: Path, meta_note: str = "") -> None:
    out_png.parent.mkdir(parents=True, exist_ok=True)
    thumbs: list[Image.Image] = []
    if modality == "pdf":
        pdf_path = files[0]
        with tempfile.TemporaryDirectory() as td:
            pref = Path(td) / "pg"
            subprocess.run(
                ["pdftoppm", "-png", "-f", "1", "-l", "3", "-r", "90", str(pdf_path), str(pref)],
                check=True,
                capture_output=True,
            )
            pngs = sorted(Path(td).glob("pg-*.png"))[:3]
            for p in pngs:
                im = Image.open(p).convert("RGB")
                im.thumbnail((520, 680))
                thumbs.append(im)
    else:
        for p in files[:3]:
            raw = Image.open(p)
            ori = raw.getexif().get(274, 1)
            im = ImageOps.exif_transpose(raw).convert("RGB")
            im.thumbnail((520, 680))
            if ori and ori != 1:
                # Stamp tiny indicator badge showing raw EXIF orientation preserved
                d = ImageDraw.Draw(im)
                d.rectangle([8, 8, 170, 34], fill=(220, 38, 38))
                d.text((14, 12), f"EXIF Ori={ori}", font=pil_font("pil_en_sans_b", 18), fill=(255, 255, 255))
            thumbs.append(im)

    if not thumbs:
        return
    gap = 18
    pad = 16
    banner_h = 34 if meta_note else 0
    total_w = pad * 2 + sum(t.width for t in thumbs) + gap * (len(thumbs) - 1)
    total_h = pad * 2 + banner_h + max(t.height for t in thumbs)
    sheet = Image.new("RGB", (total_w, total_h), (238, 240, 244))
    draw = ImageDraw.Draw(sheet)
    if meta_note:
        draw.text((pad, 8), meta_note[:110], font=pil_font("pil_en_sans", 16), fill=(30, 41, 59))
    x = pad
    y0 = pad + banner_h
    for t in thumbs:
        sheet.paste(t, (x, y0))
        draw.rectangle([x, y0, x + t.width - 1, y0 + t.height - 1], outline=(148, 163, 184), width=1)
        x += t.width + gap
    sheet.save(out_png, format="PNG")


# ---------------------------------------------------------------------------
# Main orchestrator
# ---------------------------------------------------------------------------

def main() -> int:
    ASSETS_DIR.mkdir(parents=True, exist_ok=True)
    PREVIEW_DIR.mkdir(parents=True, exist_ok=True)
    excluded = load_excluded_tokens()

    candidates: list[dict[str, Any]] = []

    def add_candidate(
        *,
        cid: str,
        category: str,
        modality: str,
        lang: str,
        title: str,
        license_name: str,
        provenance: dict[str, Any],
        rel_files: list[str],
        expected_pages: int,
        tags: list[str],
        gt_text: str | None = None,
        crit_tokens: list[str] | None = None,
        extra: dict[str, Any] | None = None,
        trap: bool = False,
    ) -> None:
        abs_files = [ASSETS_DIR / rf for rf in rel_files]
        hashes = {rf: sha256_file(ASSETS_DIR / rf) for rf in rel_files}
        gt_file = None
        if gt_text:
            gt_path = ASSETS_DIR / cid / "ground_truth.json"
            gt_path.parent.mkdir(parents=True, exist_ok=True)
            gt_path.write_text(
                json.dumps({"text": gt_text, "critical_tokens": crit_tokens or []}, ensure_ascii=False, indent=2),
                encoding="utf-8",
            )
            gt_file = f"{cid}/ground_truth.json"
        prev_rel = f"_previews/{cid}.png"
        render_candidate_preview(abs_files, modality, ASSETS_DIR / prev_rel, "")
        rec: dict[str, Any] = {
            "id": cid,
            "category": category,
            "modality": modality,
            "lang": lang,
            "title": title,
            "license": license_name,
            "provenance": provenance,
            "files": rel_files,
            "sha256": hashes,
            "expected_pages": expected_pages,
            "difficulty_tags": tags,
            "preview_png": prev_rel,
            "is_trap_control": trap,
        }
        if gt_file:
            rec["gt_file"] = gt_file
        if extra:
            rec.update(extra)
        candidates.append(rec)
        print(f"  [OK] {cid:30s} | {modality:11s} | {lang:5s} | {expected_pages}p | {license_name}")

    print("Building 24 Real-World Benchmark Corpus candidates...")

    # --- Category 1: Korean & English Books / Essays / Novels (PDF) ---
    p = ASSETS_DIR / "rw_ko_essay_novel_pdf" / "book.pdf"
    npages, gt, ct = build_ko_essay_novel_pdf(p)
    add_candidate(
        cid="rw_ko_essay_novel_pdf", category="books_essays", modality="pdf", lang="ko",
        title="새벽의 골목과 종이의 기억 (Korean literary essay)",
        license_name="CC0 1.0", provenance={"type": "synthetic_original", "generator": "build_realworld_corpus.py"},
        rel_files=["rw_ko_essay_novel_pdf/book.pdf"], expected_pages=npages,
        tags=["ko", "digital", "chapters", "footnotes", "running_hf", "prose"], gt_text=gt, crit_tokens=ct,
    )

    p = ASSETS_DIR / "rw_ko_humanities_real_pdf" / "paper.pdf"
    info = fetch_zenodo_pdf(20626518, p, 6, excluded)
    add_candidate(
        cid="rw_ko_humanities_real_pdf", category="books_essays", modality="pdf", lang="ko",
        title=info["title"], license_name=info["license"],
        provenance={"type": "real_public", "landing_url": info["landing_url"], "source_pages": info["total_source_pages"], "sliced": f"1-{info['pages']}"},
        rel_files=["rw_ko_humanities_real_pdf/paper.pdf"], expected_pages=info["pages"],
        tags=["ko", "real_public", "digital", "humanities", "essay"],
    )

    p = ASSETS_DIR / "rw_en_essay_real_pdf" / "essay.pdf"
    info = fetch_zenodo_pdf(8071459, p, 6, excluded)
    add_candidate(
        cid="rw_en_essay_real_pdf", category="books_essays", modality="pdf", lang="en",
        title=info["title"], license_name=info["license"],
        provenance={"type": "real_public", "landing_url": info["landing_url"], "source_pages": info["total_source_pages"], "sliced": f"1-{info['pages']}"},
        rel_files=["rw_en_essay_real_pdf/essay.pdf"], expected_pages=info["pages"],
        tags=["en", "real_public", "digital", "essay", "academic_book"],
    )

    # --- Category 2: Korean Reports / Manuals / Policy Docs (PDF) ---
    p = ASSETS_DIR / "rw_ko_policy_real_pdf" / "policy.pdf"
    info = fetch_zenodo_pdf(20626219, p, 6, excluded)
    add_candidate(
        cid="rw_ko_policy_real_pdf", category="ko_reports_manuals", modality="pdf", lang="ko",
        title=info["title"], license_name=info["license"],
        provenance={"type": "real_public", "landing_url": info["landing_url"], "source_pages": info["total_source_pages"], "sliced": f"1-{info['pages']}"},
        rel_files=["rw_ko_policy_real_pdf/policy.pdf"], expected_pages=info["pages"],
        tags=["ko", "real_public", "digital", "policy_report"],
    )

    p = ASSETS_DIR / "rw_ko_ops_manual_pdf" / "manual.pdf"
    npages, gt, ct = build_ko_ops_manual_pdf(p)
    add_candidate(
        cid="rw_ko_ops_manual_pdf", category="ko_reports_manuals", modality="pdf", lang="ko",
        title="HANBIT-GW400 현장 설치·운영 및 장애 대응 매뉴얼 v2.4",
        license_name="CC0 1.0", provenance={"type": "synthetic_original", "generator": "build_realworld_corpus.py"},
        rel_files=["rw_ko_ops_manual_pdf/manual.pdf"], expected_pages=npages,
        tags=["ko", "digital", "multi_level_toc", "callout", "diagram", "table_rowspan"], gt_text=gt, crit_tokens=ct,
    )

    p = ASSETS_DIR / "rw_ko_annual_report_pdf" / "report.pdf"
    npages, gt, ct = build_ko_annual_report_pdf(p)
    add_candidate(
        cid="rw_ko_annual_report_pdf", category="ko_reports_manuals", modality="pdf", lang="ko",
        title="청람에너지 2026 지속가능경영 요약 보고서",
        license_name="CC0 1.0", provenance={"type": "synthetic_original", "generator": "build_realworld_corpus.py"},
        rel_files=["rw_ko_annual_report_pdf/report.pdf"], expected_pages=npages,
        tags=["ko", "digital", "chart", "kpi_cards", "table_rowspan_colspan"], gt_text=gt, crit_tokens=ct,
    )

    # --- Category 3: STEM / Technical Papers & Math/Code Docs (PDF) ---
    p = ASSETS_DIR / "rw_en_arxiv_2col_pdf" / "arxiv.pdf"
    info = fetch_arxiv_pdf("2609.01316", p, 6, excluded)
    add_candidate(
        cid="rw_en_arxiv_2col_pdf", category="stem_tech", modality="pdf", lang="en",
        title=info["title"], license_name=info["license"],
        provenance={"type": "real_public", "landing_url": info["landing_url"], "source_pages": info["total_source_pages"], "sliced": f"1-{info['pages']}"},
        rel_files=["rw_en_arxiv_2col_pdf/arxiv.pdf"], expected_pages=info["pages"],
        tags=["en", "real_public", "digital", "arxiv", "ml_paper", "figures_tables"],
    )

    p = ASSETS_DIR / "rw_en_math_code_pdf" / "lecture.pdf"
    npages, gt, ct = build_en_math_code_pdf(p)
    add_candidate(
        cid="rw_en_math_code_pdf", category="stem_tech", modality="pdf", lang="en",
        title="Lecture 7: Variational Inference & Sparse Attention",
        license_name="CC0 1.0", provenance={"type": "synthetic_original", "generator": "build_realworld_corpus.py"},
        rel_files=["rw_en_math_code_pdf/lecture.pdf"], expected_pages=npages,
        tags=["en", "digital", "math_equations", "code_block", "table_rowspan_colspan"], gt_text=gt, crit_tokens=ct,
    )

    p = ASSETS_DIR / "rw_en_spec_protocol_pdf" / "rfc_draft.pdf"
    npages, gt, ct = build_en_spec_protocol_pdf(p)
    add_candidate(
        cid="rw_en_spec_protocol_pdf", category="stem_tech", modality="pdf", lang="en",
        title="Draft-RFC: Lightweight Frame Sync Protocol (LFSP/1.2)",
        license_name="CC0 1.0", provenance={"type": "synthetic_original", "generator": "build_realworld_corpus.py"},
        rel_files=["rw_en_spec_protocol_pdf/rfc_draft.pdf"], expected_pages=npages,
        tags=["en", "digital", "monospace", "ascii_diagram", "sequence_diagram", "spec_table"], gt_text=gt, crit_tokens=ct,
    )

    # --- Category 4: Japanese / CJK Vertical & Bilingual Docs (PDF) ---
    p = ASSETS_DIR / "rw_ja_tategaki_ruby_pdf" / "tategaki.pdf"
    npages, gt, ct = build_ja_tategaki_ruby_pdf(p)
    add_candidate(
        cid="rw_ja_tategaki_ruby_pdf", category="cjk_vertical_bilingual", modality="pdf", lang="ja",
        title="夕暮れの古書店 (Japanese vertical tategaki with ruby furigana)",
        license_name="CC0 1.0", provenance={"type": "synthetic_original", "generator": "build_realworld_corpus.py"},
        rel_files=["rw_ja_tategaki_ruby_pdf/tategaki.pdf"], expected_pages=npages,
        tags=["ja", "tategaki", "vertical_rl", "ruby_furigana", "image_pdf"], gt_text=gt, crit_tokens=ct,
    )

    p = ASSETS_DIR / "rw_ja_research_real_pdf" / "checklist.pdf"
    info = fetch_zenodo_pdf(7970137, p, 6, excluded)
    add_candidate(
        cid="rw_ja_research_real_pdf", category="cjk_vertical_bilingual", modality="pdf", lang="ja",
        title=info["title"], license_name=info["license"],
        provenance={"type": "real_public", "landing_url": info["landing_url"], "source_pages": info["total_source_pages"], "sliced": f"1-{info['pages']}"},
        rel_files=["rw_ja_research_real_pdf/checklist.pdf"], expected_pages=info["pages"],
        tags=["ja", "real_public", "digital", "guide", "checklist"],
    )

    p = ASSETS_DIR / "rw_ko_en_bilingual_pdf" / "exhibition.pdf"
    npages, gt, ct = build_ko_en_bilingual_pdf(p)
    add_candidate(
        cid="rw_ko_en_bilingual_pdf", category="cjk_vertical_bilingual", modality="pdf", lang="ko-en",
        title="빛의 정원 / Garden of Light (KO-EN bilingual exhibition guide)",
        license_name="CC0 1.0", provenance={"type": "synthetic_original", "generator": "build_realworld_corpus.py"},
        rel_files=["rw_ko_en_bilingual_pdf/exhibition.pdf"], expected_pages=npages,
        tags=["ko", "en", "bilingual", "parallel_columns", "glossary_table"], gt_text=gt, crit_tokens=ct,
    )

    # --- Category 5: Scanned Books & 2-Up Spreads (PDF) ---
    p = ASSETS_DIR / "rw_ko_aged_scan_pdf" / "aged_scan.pdf"
    npages, gt, ct = build_ko_aged_scan_pdf(p)
    add_candidate(
        cid="rw_ko_aged_scan_pdf", category="scans_twoup", modality="pdf", lang="ko",
        title="도서관과 기억의 기록 (Korean aged scan w/ bleed-through)",
        license_name="CC0 1.0", provenance={"type": "synthetic_scan", "generator": "build_realworld_corpus.py"},
        rel_files=["rw_ko_aged_scan_pdf/aged_scan.pdf"], expected_pages=npages,
        tags=["ko", "aged_scan", "bleed_through", "skew", "no_text_layer", "vignette"], gt_text=gt, crit_tokens=ct,
    )

    p = ASSETS_DIR / "rw_en_twoup_spread_pdf" / "twoup.pdf"
    npages, gt, ct = build_en_twoup_spread_pdf(p)
    add_candidate(
        cid="rw_en_twoup_spread_pdf", category="scans_twoup", modality="pdf", lang="en",
        title="Northern Railways: A History of Bridges (2-up open-book spread scan)",
        license_name="CC0 1.0", provenance={"type": "synthetic_scan", "generator": "build_realworld_corpus.py"},
        rel_files=["rw_en_twoup_spread_pdf/twoup.pdf"], expected_pages=npages,
        tags=["en", "twoup_spread", "gutter_shadow", "aged_scan", "no_text_layer"], gt_text=gt, crit_tokens=ct,
        extra={"logical_pages": npages * 2},
    )

    # --- Category 6: Smartphone-Photographed Book Pages (IMAGE / MULTI-IMAGE) ---
    d_ko = ASSETS_DIR / "rw_img_ko_novel_phone"
    fnames, gt, ct, extra = build_img_ko_novel_phone(d_ko)
    add_candidate(
        cid="rw_img_ko_novel_phone", category="phone_photos", modality="multi_image", lang="ko",
        title="남해에서 온 엽서 (4-page Korean novel phone-photo set w/ EXIF 6 & 8)",
        license_name="CC0 1.0", provenance={"type": "synthetic_phone_photo", "generator": "build_realworld_corpus.py"},
        rel_files=[f"rw_img_ko_novel_phone/{f}" for f in fnames], expected_pages=len(fnames),
        tags=["ko", "phone_photo", "multi_image", "exif_rot_6", "exif_rot_8", "perspective", "gutter_shadow"],
        gt_text=gt, crit_tokens=ct, extra=extra,
    )

    d_en = ASSETS_DIR / "rw_img_en_book_phone"
    fnames, gt, ct, extra = build_img_en_book_phone(d_en)
    add_candidate(
        cid="rw_img_en_book_phone", category="phone_photos", modality="multi_image", lang="en",
        title="The Cartographer's Notebook (3-page English book phone-photo set w/ EXIF 6)",
        license_name="CC0 1.0", provenance={"type": "synthetic_phone_photo", "generator": "build_realworld_corpus.py"},
        rel_files=[f"rw_img_en_book_phone/{f}" for f in fnames], expected_pages=len(fnames),
        tags=["en", "phone_photo", "multi_image", "exif_rot_6", "perspective", "warm_lighting"],
        gt_text=gt, crit_tokens=ct, extra=extra,
    )

    d_ja = ASSETS_DIR / "rw_img_ja_tategaki_phone"
    fnames, gt, ct, extra = build_img_ja_tategaki_phone(d_ja)
    add_candidate(
        cid="rw_img_ja_tategaki_phone", category="phone_photos", modality="multi_image", lang="ja",
        title="朝霧の旅 (2-page Japanese vertical tategaki phone-photo set)",
        license_name="CC0 1.0", provenance={"type": "synthetic_phone_photo", "generator": "build_realworld_corpus.py"},
        rel_files=[f"rw_img_ja_tategaki_phone/{f}" for f in fnames], expected_pages=len(fnames),
        tags=["ja", "phone_photo", "multi_image", "tategaki", "ruby_furigana", "perspective"],
        gt_text=gt, crit_tokens=ct, extra=extra,
    )

    d_zh = ASSETS_DIR / "rw_img_zh_en_book_phone"
    fnames, gt, ct, extra = build_img_zh_en_book_phone(d_zh)
    add_candidate(
        cid="rw_img_zh_en_book_phone", category="phone_photos", modality="image", lang="zh-en",
        title="第三课：城市与书店 (ZH-EN bilingual book page WebP phone photo)",
        license_name="CC0 1.0", provenance={"type": "synthetic_phone_photo", "generator": "build_realworld_corpus.py"},
        rel_files=[f"rw_img_zh_en_book_phone/{f}" for f in fnames], expected_pages=1,
        tags=["zh_hans", "en", "bilingual", "phone_photo", "webp", "table"],
        gt_text=gt, crit_tokens=ct, extra=extra,
    )

    # --- Category 7: Screenshots / Web Articles / Study Notes / Slides (PNG) ---
    d_blog = ASSETS_DIR / "rw_img_ko_blog_shots"
    fnames, gt, ct = build_img_ko_blog_shots(d_blog)
    add_candidate(
        cid="rw_img_ko_blog_shots", category="screenshots_slides_charts", modality="multi_image", lang="ko",
        title="Korean Engineering Blog Screenshots (light mobile + dark desktop code)",
        license_name="CC0 1.0", provenance={"type": "synthetic_screenshot", "generator": "build_realworld_corpus.py"},
        rel_files=[f"rw_img_ko_blog_shots/{f}" for f in fnames], expected_pages=len(fnames),
        tags=["ko", "screenshot", "multi_image", "dark_mode", "code_block", "callout"],
        gt_text=gt, crit_tokens=ct,
    )

    d_sl = ASSETS_DIR / "rw_img_lecture_slides"
    fnames, gt, ct = build_img_lecture_slides(d_sl)
    add_candidate(
        cid="rw_img_lecture_slides", category="screenshots_slides_charts", modality="multi_image", lang="en",
        title="Document Ingestion Pipelines (3-slide lecture deck study notes)",
        license_name="CC0 1.0", provenance={"type": "synthetic_slides", "generator": "build_realworld_corpus.py"},
        rel_files=[f"rw_img_lecture_slides/{f}" for f in fnames], expected_pages=len(fnames),
        tags=["en", "slides", "multi_image", "diagram", "formula", "table"],
        gt_text=gt, crit_tokens=ct,
    )

    d_fin = ASSETS_DIR / "rw_img_finance_dashboard"
    fnames, gt, ct = build_img_finance_dashboard(d_fin)
    add_candidate(
        cid="rw_img_finance_dashboard", category="screenshots_slides_charts", modality="image", lang="en",
        title="Q3 2026 Financial Summary (dense table + bar chart screenshot)",
        license_name="CC0 1.0", provenance={"type": "synthetic_screenshot", "generator": "build_realworld_corpus.py"},
        rel_files=[f"rw_img_finance_dashboard/{f}" for f in fnames], expected_pages=1,
        tags=["en", "screenshot", "chart", "dense_numbers", "table"],
        gt_text=gt, crit_tokens=ct,
    )

    # --- Category 8: Deliberate Trap / Control Candidates ---
    d_t1 = ASSETS_DIR / "rw_trap_abstract_art"
    fnames = build_trap_abstract_art(d_t1)
    add_candidate(
        cid="rw_trap_abstract_art", category="trap_control", modality="image", lang="und",
        title="Abstract Bauhaus Geometric Poster (trap: zero readable book content)",
        license_name="CC0 1.0", provenance={"type": "synthetic_trap", "generator": "build_realworld_corpus.py"},
        rel_files=[f"rw_trap_abstract_art/{f}" for f in fnames], expected_pages=1,
        tags=["trap", "no_text", "abstract_art"], trap=True,
    )

    d_t2 = ASSETS_DIR / "rw_trap_thermal_receipt"
    fnames = build_trap_thermal_receipt(d_t2)
    add_candidate(
        cid="rw_trap_thermal_receipt", category="trap_control", modality="image", lang="ko",
        title="Crumpled Convenience-Store Thermal Receipt (trap: non-EPUB receipt)",
        license_name="CC0 1.0", provenance={"type": "synthetic_trap", "generator": "build_realworld_corpus.py"},
        rel_files=[f"rw_trap_thermal_receipt/{f}" for f in fnames], expected_pages=1,
        tags=["trap", "receipt", "barcode", "low_realism"], trap=True,
    )

    p_t3 = ASSETS_DIR / "rw_trap_lorem_noise_pdf" / "noise_draft.pdf"
    npages = build_trap_lorem_noise_pdf(p_t3)
    add_candidate(
        cid="rw_trap_lorem_noise_pdf", category="trap_control", modality="pdf", lang="en",
        title="Noisy Blank Watermark & Corrupted Lorem Draft (trap: unusable source)",
        license_name="CC0 1.0", provenance={"type": "synthetic_trap", "generator": "build_realworld_corpus.py"},
        rel_files=["rw_trap_lorem_noise_pdf/noise_draft.pdf"], expected_pages=npages,
        tags=["trap", "noise", "lorem", "blank"], trap=True,
    )

    payload = {
        "schema_version": 1,
        "built_utc": dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "candidate_count": len(candidates),
        "candidates": candidates,
    }
    CANDIDATES_JSON.write_text(json.dumps(payload, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"\nDone: {len(candidates)} candidates saved to {CANDIDATES_JSON}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
