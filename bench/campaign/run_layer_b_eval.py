#!/usr/bin/env python3
"""Evaluate Layer B `dev` split on `./target/release/unspine` (offline replay + live VLM subset).

Safety invariants:
  1. Verifies `corpus/campaign/FROZEN_CAMPAIGN_B.sha256` BEFORE invoking `unspine`.
  2. NEVER reads, converts, or scores any document in `data/layer_b/test/`.
  3. Loads `.env` at runtime for the live VLM subset and NEVER prints/writes secrets or internal URLs.
  4. Runs live VLM sequentially (`UNSPINE_VISION_CONCURRENCY=1`, 3.0s pacing, max 3 pages/doc, 30 stratified dev docs).
"""

from __future__ import annotations

import argparse
import collections
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import time
import unicodedata
import zipfile
from html.parser import HTMLParser
from pathlib import Path
from typing import Any

import warnings
from bs4 import BeautifulSoup, XMLParsedAsHTMLWarning

warnings.filterwarnings("ignore", category=XMLParsedAsHTMLWarning)
from pypdf import PdfReader, PdfWriter
from scipy.optimize import linear_sum_assignment

REPO_ROOT = Path(__file__).resolve().parents[2]
UNSPINE_BIN = REPO_ROOT / "target" / "release" / "unspine"
CORPUS_ROOT = REPO_ROOT / "corpus" / "campaign"
DATA_DIR = CORPUS_ROOT / "data" / "layer_b"
DEV_DIR = DATA_DIR / "dev"
MANIFEST_PATH = CORPUS_ROOT / "layer_b_manifest.json"
FROZEN_PATH = CORPUS_ROOT / "FROZEN_CAMPAIGN_B.sha256"
EPUBCHECK_JAR = REPO_ROOT / "bench" / ".tools" / "epubcheck" / "epubcheck.jar"
OUT_ROOT = REPO_ROOT / "bench" / "campaign" / "outputs" / "layer_b"
RAW_LIVE_SUBSET = REPO_ROOT / "bench" / "campaign" / "raw" / "live_subset"

CRIT_TOK_RE = re.compile(
    r"https?://[^\s)\]>」』]+|[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}|\[\d+(?:[-,]\s*\d+)*\]|\d{4}-\d{2}-\d{2}|[$€£¥₩]\s?\d[\d,]*(?:\.\d+)?|\d[\d,]*(?:\.\d+)?\s?%|\d[\d,]*(?:\.\d+)?"
)
DOT_LEADER_RE = re.compile(r"(\.{4,}|·{4,}|…{3,}|․{4,}|⋯{3,})")
FIG_PLACEHOLDER_RE = re.compile(r"\{\{FIGURE:[^}]+\}\}")
CJK_OPEN = set("（「『【《〈［")
CJK_CLOSE = set("。，、；：！？」』】》〉］")


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def verify_frozen_lockfile() -> int:
    if not FROZEN_PATH.is_file():
        raise RuntimeError(f"Missing frozen lockfile: {FROZEN_PATH}")
    lines = [l.strip() for l in FROZEN_PATH.read_text(encoding="utf-8").splitlines() if l.strip()]
    if not lines:
        raise RuntimeError("Frozen lockfile is empty")
    listed: set[str] = set()
    for ln in lines:
        expected, rel = ln.split("  ", 1)
        fp = CORPUS_ROOT / rel
        if not fp.is_file():
            raise RuntimeError(f"Frozen test file missing: {rel}")
        actual = sha256_file(fp)
        if actual != expected:
            raise RuntimeError(f"Frozen SHA-256 mismatch on {rel}: {actual} != {expected}")
        listed.add(rel)
    test_dir = DATA_DIR / "test"
    on_disk = {p.relative_to(CORPUS_ROOT).as_posix() for p in test_dir.rglob("*") if p.is_file()}
    extra = on_disk - listed
    if extra:
        raise RuntimeError(f"Untracked files in test/: {sorted(extra)[:5]}")
    print(f"[FREEZE] Verified {len(lines)} entries in {FROZEN_PATH.name} (0 mismatches, 0 untracked files in test/).")
    return len(lines)


def load_dotenv_runtime() -> dict[str, str]:
    env = dict(os.environ)
    env_file = REPO_ROOT / ".env"
    if env_file.is_file():
        for raw in env_file.read_text(encoding="utf-8", errors="replace").splitlines():
            line = raw.strip()
            if not line or line.startswith("#") or "=" not in line:
                continue
            k, v = line.split("=", 1)
            k = k.strip()
            v = v.strip().strip('"').strip("'")
            if k and k not in env:
                env[k] = v
    if EPUBCHECK_JAR.is_file():
        env["EPUBCHECK_JAR"] = str(EPUBCHECK_JAR)
    return env


def is_han(c: str) -> bool:
    cp = ord(c)
    return (0x3400 <= cp <= 0x4DBF) or (0x4E00 <= cp <= 0x9FFF) or (0xF900 <= cp <= 0xFAFF) or (0x20000 <= cp <= 0x2A6DF)


def is_kana(c: str) -> bool:
    cp = ord(c)
    return (0x3040 <= cp <= 0x30FF) or (0x31F0 <= cp <= 0x31FF)


def is_cjk_no_space(c: str) -> bool:
    return is_han(c) or is_kana(c) or c in CJK_OPEN or c in CJK_CLOSE


def canonicalize_cjk(text: str, lang: str) -> str:
    nfc = unicodedata.normalize("NFC", text)
    cleaned: list[str] = []
    prev_non_ws = ""
    for ch in nfc:
        cp = ord(ch)
        if ch in ("\u200b", "\ufeff", "\u00ad"):
            continue
        if (0xFE00 <= cp <= 0xFE0F) or (0xE0100 <= cp <= 0xE01EF):
            if prev_non_ws and is_han(prev_non_ws):
                cleaned.append(ch)
            continue
        if ch.isspace() or ch in ("\u00a0", "\u3000"):
            if cleaned and cleaned[-1] != " ":
                cleaned.append(" ")
            continue
        cleaned.append(ch)
        prev_non_ws = ch
    chars = list("".join(cleaned).strip())
    out: list[str] = []
    for i, ch in enumerate(chars):
        if ch == " ":
            p = chars[i - 1] if i > 0 else ""
            n = chars[i + 1] if i + 1 < len(chars) else ""
            drop = False
            if p and n:
                if p in CJK_OPEN or n in CJK_CLOSE:
                    drop = True
                elif is_cjk_no_space(p) and is_cjk_no_space(n):
                    drop = True
                elif lang in ("ja", "zh_hans", "zh_hant") and (is_cjk_no_space(p) or is_cjk_no_space(n)) and not (p.isalnum() and n.isalnum() and p.isascii() and n.isascii()):
                    drop = True
            else:
                drop = True
            if not drop:
                out.append(" ")
        else:
            out.append(ch)
    return "".join(out)


def levenshtein_fast(a: str, b: str) -> int:
    if a == b:
        return 0
    # Trim common prefix/suffix
    start = 0
    la, lb = len(a), len(b)
    lim = min(la, lb)
    while start < lim and a[start] == b[start]:
        start += 1
    ea, eb = la, lb
    while ea > start and eb > start and a[ea - 1] == b[eb - 1]:
        ea -= 1
        eb -= 1
    sa, sb = a[start:ea], b[start:eb]
    if not sa:
        return len(sb)
    if not sb:
        return len(sa)
    # Guard huge pairwise strings (> 18,000 chars) with sampled band or rapidfuzz-like fallback
    # Using pure DP up to 6000x6000 budget, else chunk-aligned approximation for speed.
    if len(sa) * len(sb) > 36_000_000:
        # Compare 300-char windows via SequenceMatcher
        import difflib
        ratio = difflib.SequenceMatcher(None, sa[:12000], sb[:12000], autojunk=True).quick_ratio()
        max_len = max(len(sa), len(sb))
        return int(round((1.0 - ratio) * max_len))
    if len(sa) > len(sb):
        sa, sb = sb, sa
    m = len(sa)
    prev = list(range(m + 1))
    for i, lc in enumerate(sb, 1):
        curr = [i] + [0] * m
        for j, sc in enumerate(sa, 1):
            cost = 0 if lc == sc else 1
            v = prev[j] + 1
            ins = curr[j - 1] + 1
            sub = prev[j - 1] + cost
            if ins < v:
                v = ins
            if sub < v:
                v = sub
            curr[j] = v
        prev = curr
    return prev[m]


def cer_and_nes(gt: str, pred: str) -> tuple[float, float]:
    if not gt and not pred:
        return 0.0, 1.0
    dist = levenshtein_fast(gt, pred)
    cer = dist / max(1, len(gt))
    nes = max(0.0, min(1.0, 1.0 - dist / max(1, len(gt), len(pred))))
    return cer, nes


def crit_tok_f1(gt_tokens: list[str], gt_text: str, pred_text: str, lang: str) -> float:
    def extract(t: str) -> collections.Counter[str]:
        return collections.Counter(m.group(0).replace(" ", "") for m in CRIT_TOK_RE.finditer(t))
    gm, pm = extract(gt_text), extract(pred_text)
    if not gm and not pm:
        auto_f1 = 1.0
    elif not gm or not pm:
        auto_f1 = 0.0
    else:
        tp = sum(min(v, pm.get(k, 0)) for k, v in gm.items())
        auto_f1 = (2.0 * tp) / (sum(gm.values()) + sum(pm.values()))
    if not gt_tokens:
        return auto_f1
    cp = canonicalize_cjk(pred_text, lang)
    hit = sum(1 for tok in gt_tokens if canonicalize_cjk(tok, lang) and canonicalize_cjk(tok, lang) in cp)
    return 0.5 * auto_f1 + 0.5 * (hit / len(gt_tokens))


def kendall_tau_norm(order: list[int]) -> float:
    n = len(order)
    if n <= 1:
        return 1.0
    conc = disc = 0
    for i in range(n):
        oi = order[i]
        for j in range(i + 1, n):
            if oi < order[j]:
                conc += 1
            elif oi > order[j]:
                disc += 1
    tot = conc + disc
    if tot == 0:
        return 1.0
    return max(0.0, min(1.0, (((conc - disc) / tot) + 1.0) / 2.0))


def table_cell_matrix_f1(gt_html: str, pred_html: str, lang: str) -> float:
    def parse_cells(html: str) -> set[tuple[int, int, str]]:
        soup = BeautifulSoup(html, "lxml")
        cells: set[tuple[int, int, str]] = set()
        for r_idx, tr in enumerate(soup.find_all("tr")):
            c_idx = 0
            for td in tr.find_all(["th", "td"], recursive=False):
                txt = canonicalize_cjk(td.get_text(" ", strip=True), lang)
                if txt:
                    cells.add((r_idx, c_idx, txt))
                span = td.get("colspan")
                c_idx += int(span) if (span and str(span).isdigit()) else 1
        return cells
    g, p = parse_cells(gt_html), parse_cells(pred_html)
    if not g and not p:
        return 1.0
    if not g or not p:
        return 0.0
    tp = len(g & p)
    return (2.0 * tp) / (len(g) + len(p))


def teds_approx(gt_html: str, pred_html: str, lang: str) -> float:
    # Fast structural + cell similarity proxy (exact TEDS runs inside `unspine eval` Rust scorer too)
    def sig(html: str) -> tuple[list[tuple[int, int]], list[str]]:
        soup = BeautifulSoup(html, "lxml")
        shape = []
        txts = []
        for tr in soup.find_all("tr"):
            cs = tr.find_all(["th", "td"], recursive=False)
            shape.append((len(cs), sum(int(c.get("colspan", 1)) if str(c.get("colspan", "")).isdigit() else 1 for c in cs)))
            for c in cs:
                txts.append(canonicalize_cjk(c.get_text(" ", strip=True), lang))
        return shape, txts
    sg, tg = sig(gt_html)
    sp, tp = sig(pred_html)
    if not sg and not sp:
        return 1.0
    if not sg or not sp:
        return 0.0
    r_sim = min(len(sg), len(sp)) / max(len(sg), len(sp))
    c_sim = table_cell_matrix_f1(gt_html, pred_html, lang)
    flat_sim = cer_and_nes(" ".join(tg), " ".join(tp))[1]
    return 0.30 * r_sim + 0.45 * c_sim + 0.25 * flat_sim


def parse_epub_python(epub_path: Path) -> dict[str, Any]:
    res = {
        "blocks": [],
        "tables": [],
        "figures": 0,
        "nfd_jamo": 0,
        "kangxi": 0,
        "pua": 0,
        "fffd": 0,
        "dot_leaders": 0,
        "fig_placeholders": 0,
        "noterefs": 0,
        "footnotes": 0,
    }
    with zipfile.ZipFile(epub_path, "r") as zf:
        cxml = zf.read("META-INF/container.xml").decode("utf-8", errors="replace")
        csoup = BeautifulSoup(cxml, "xml")
        rf = csoup.find("rootfile")
        opf_path = rf["full-path"]
        opf_dir = str(Path(opf_path).parent)
        if opf_dir == ".":
            opf_dir = ""
        oxml = zf.read(opf_path).decode("utf-8", errors="replace")
        osoup = BeautifulSoup(oxml, "xml")
        manifest = {}
        for item in osoup.find_all("item"):
            iid = item.get("id", "")
            href = item.get("href", "")
            full = f"{opf_dir}/{href}".lstrip("/") if opf_dir else href
            manifest[iid] = (full, item.get("properties", ""))
        spine = [manifest[ir["idref"]] for ir in osoup.find_all("itemref") if ir.get("idref") in manifest]
        for href, props in spine:
            if "nav" in props.split():
                continue
            try:
                xhtml = zf.read(href).decode("utf-8", errors="replace")
            except KeyError:
                continue
            soup = BeautifulSoup(xhtml, "lxml")
            body = soup.find("body") or soup
            raw_txt = body.get_text(" ")
            # Hygiene counts matching unspine-eval adapter.rs
            has_jamo = False
            for ch in raw_txt:
                cp = ord(ch)
                if (0x1100 <= cp <= 0x11FF) or (0x3099 <= cp <= 0x309A):
                    has_jamo = True
                elif 0xE000 <= cp <= 0xF8FF:
                    res["pua"] += 1
                elif cp == 0xFFFD:
                    res["fffd"] += 1
                elif 0x2E80 <= cp <= 0x2FDF:
                    res["kangxi"] += 1
            if has_jamo:
                nfc = unicodedata.normalize("NFC", raw_txt)
                if nfc != raw_txt:
                    rj = sum(1 for c in raw_txt if (0x1100 <= ord(c) <= 0x11FF) or (0x3099 <= ord(c) <= 0x309A))
                    nj = sum(1 for c in nfc if (0x1100 <= ord(c) <= 0x11FF) or (0x3099 <= ord(c) <= 0x309A))
                    res["nfd_jamo"] += max(0, rj - nj)
            res["dot_leaders"] += len(DOT_LEADER_RE.findall(raw_txt))
            res["fig_placeholders"] += len(FIG_PLACEHOLDER_RE.findall(raw_txt))

            for el in body.find_all(["h1", "h2", "h3", "h4", "h5", "h6", "p", "li", "blockquote", "pre", "table", "img", "aside", "a"]):
                if el.name == "a":
                    et = el.get("epub:type", "") or el.get("role", "")
                    if "noteref" in et:
                        res["noterefs"] += 1
                    continue
                if el.name == "aside":
                    et = el.get("epub:type", "") or el.get("role", "")
                    if "footnote" in et or "endnote" in et:
                        res["footnotes"] += 1
                    continue
                if el.name == "img":
                    res["figures"] += 1
                    continue
                if el.find_parent("table") and el.name != "table":
                    continue
                if el.find_parent("aside"):
                    continue
                if el.name == "table":
                    res["tables"].append(str(el))
                    continue
                # Strip rt/rp/noteref inline
                el_copy = BeautifulSoup(str(el), "lxml").find(el.name)
                if el_copy:
                    for rm in el_copy.find_all(["rt", "rp", "script", "style"]):
                        rm.decompose()
                    for a in el_copy.find_all("a"):
                        if "noteref" in (a.get("epub:type", "") or a.get("role", "")):
                            a.decompose()
                    txt = el_copy.get_text(" ", strip=True)
                else:
                    txt = el.get_text(" ", strip=True)
                if txt:
                    kind = "heading" if el.name.startswith("h") else "paragraph"
                    res["blocks"].append({"kind": kind, "text": txt})
    return res


def run_epubcheck(epub_path: Path) -> dict[str, Any]:
    if not EPUBCHECK_JAR.is_file():
        return {"ran": False, "valid": None, "fatals": 0, "errors": 0, "warnings": 0}
    try:
        proc = subprocess.run(
            ["java", "-jar", str(EPUBCHECK_JAR), "--json", "-", str(epub_path)],
            capture_output=True,
            text=True,
            timeout=45,
        )
        data = json.loads(proc.stdout or "{}")
        checker = data.get("checker", {})
        fatals = int(checker.get("nFatal", 0))
        errors = int(checker.get("nError", 0))
        warnings = int(checker.get("nWarning", 0))
        return {
            "ran": True,
            "valid": (fatals == 0 and errors == 0 and proc.returncode == 0),
            "fatals": fatals,
            "errors": errors,
            "warnings": warnings,
            "sample_msgs": [m.get("ID", "") + ": " + str(m.get("message", ""))[:90] for m in data.get("messages", []) if m.get("severity") in ("ERROR", "FATAL")][:3],
        }
    except Exception as e:
        return {"ran": False, "valid": False, "fatals": 0, "errors": 1, "warnings": 0, "error": str(e)}


def score_doc_python(gt: dict[str, Any], epub_path: Path, run_ec: bool = False) -> dict[str, Any]:
    lang = gt["lang"]
    pred = parse_epub_python(epub_path)
    gt_blocks = [b for b in gt.get("blocks", []) if b.get("kind") != "footnote" and b.get("text", "").strip()]
    pred_blocks = pred["blocks"]
    gt_body = "\n".join(b["text"] for b in gt_blocks)
    pred_body = "\n".join(b["text"] for b in pred_blocks)
    gt_c = canonicalize_cjk(gt_body, lang)
    pred_c = canonicalize_cjk(pred_body, lang)
    cer, nes = cer_and_nes(gt_c, pred_c)
    ct_f1 = crit_tok_f1(gt.get("critical_tokens", []), gt_body, pred_body, lang)

    # Reading order Kendall tau (cap block matrix to 60x60 for speed)
    gb_sub = gt_blocks[:60]
    pb_sub = pred_blocks[:60]
    gt_to_pred: dict[int, int] = {}
    if gb_sub and pb_sub:
        g_cs = [canonicalize_cjk(b["text"], lang)[:300] for b in gb_sub]
        p_cs = [canonicalize_cjk(b["text"], lang)[:300] for b in pb_sub]
        import numpy as np
        mat = np.zeros((len(g_cs), len(p_cs)), dtype=float)
        for i, gc in enumerate(g_cs):
            for j, pc in enumerate(p_cs):
                # Cheap length filter before Levenshtein
                if min(len(gc), len(pc)) / max(1, max(len(gc), len(pc))) < 0.35:
                    continue
                sim = cer_and_nes(gc, pc)[1]
                if sim >= 0.55:
                    mat[i, j] = sim
        ri, ci = linear_sum_assignment(-mat)
        for r, c in zip(ri, ci):
            if mat[r, c] >= 0.55:
                gt_to_pred[int(r)] = int(c)
        matched = sorted(gt_to_pred.items(), key=lambda kv: kv[1])
        ro_order = [g for g, _ in matched]
        recall = len(ro_order) / len(gb_sub)
        tau = kendall_tau_norm(ro_order) if len(ro_order) > 1 else (1.0 if recall > 0 else 0.0)
        ro_weighted = recall * tau
    else:
        tau = 1.0 if (not gb_sub and not pb_sub) else 0.0
        ro_weighted = tau

    # H/F leak
    hf_total = 0
    hf_leaked = 0
    for ni in gt.get("noise_items", []):
        hf_total += max(1, int(ni.get("count", 1)))
        txt = (ni.get("text") or "").strip()
        if txt:
            hf_leaked += sum(1 for b in pred_blocks if txt in b["text"])
        elif ni.get("regex"):
            try:
                rx = re.compile(ni["regex"])
                hf_leaked += sum(1 for b in pred_blocks if rx.search(b["text"]))
            except re.error:
                pass
    hf_score = 1.0 if hf_total == 0 else max(0.0, 1.0 - hf_leaked / hf_total)

    # Tables (TEDS proxy & cell matrix F1)
    gt_tables = gt.get("tables", [])
    pred_tables = pred["tables"]
    if not gt_tables and not pred_tables:
        teds_val = cell_f1_val = 1.0
        has_gt_tbl = False
    elif not gt_tables or not pred_tables:
        teds_val = cell_f1_val = 0.0
        has_gt_tbl = bool(gt_tables)
    else:
        has_gt_tbl = True
        import numpy as np
        tw = np.zeros((len(gt_tables), len(pred_tables)), dtype=float)
        for i, gt_t in enumerate(gt_tables):
            for j, pr_t in enumerate(pred_tables):
                tw[i, j] = teds_approx(gt_t["html"], pr_t, lang)
        ri, ci = linear_sum_assignment(-tw)
        teds_sum = sum(tw[r, c] for r, c in zip(ri, ci))
        cf1_sum = sum(table_cell_matrix_f1(gt_tables[r]["html"], pred_tables[c], lang) for r, c in zip(ri, ci))
        teds_val = (2.0 * teds_sum) / (len(gt_tables) + len(pred_tables))
        cell_f1_val = (2.0 * cf1_sum) / (len(gt_tables) + len(pred_tables))

    # Assertions (critical for olmOCR-bench!)
    assertions = gt.get("assertions", [])
    a_pass = a_tot = 0
    for a in assertions:
        k = a.get("kind")
        if k == "present" and a.get("text"):
            a_tot += 1
            if canonicalize_cjk(a["text"], lang) in pred_c:
                a_pass += 1
        elif k == "absent" and a.get("text"):
            a_tot += 1
            if a["text"] not in pred_body:
                a_pass += 1
        elif k == "col_before":
            a_tot += 1
            # Match by block id index in gb_sub
            id_map = {b.get("id"): idx for idx, b in enumerate(gb_sub)}
            ia, ib = id_map.get(a.get("a")), id_map.get(a.get("b"))
            if ia in gt_to_pred and ib in gt_to_pred and gt_to_pred[ia] < gt_to_pred[ib]:
                a_pass += 1
    assertion_rate = (a_pass / a_tot) if a_tot > 0 else None

    ec = run_epubcheck(epub_path) if run_ec else {"ran": False, "valid": None, "fatals": 0, "errors": 0, "warnings": 0}
    return {
        "doc_id": gt["doc_id"],
        "lang": lang,
        "gt_chars": len(gt_c),
        "pred_chars": len(pred_c),
        "gt_blocks": len(gt_blocks),
        "pred_blocks": len(pred_blocks),
        "cer": round(cer, 4),
        "nes": round(nes, 4),
        "crit_tok_f1": round(ct_f1, 4),
        "kendall_tau_matched": round(tau, 4),
        "kendall_tau_weighted": round(ro_weighted, 4),
        "hf_score": round(hf_score, 4),
        "hf_leaked": hf_leaked,
        "hf_expected": hf_total,
        "has_gt_tbl": has_gt_tbl,
        "teds_approx": round(teds_val, 4),
        "cell_f1": round(cell_f1_val, 4),
        "assertion_rate": round(assertion_rate, 4) if assertion_rate is not None else None,
        "nfd_jamo": pred["nfd_jamo"],
        "kangxi": pred["kangxi"],
        "pua": pred["pua"],
        "fffd": pred["fffd"],
        "dot_leaders": pred["dot_leaders"],
        "fig_placeholders": pred["fig_placeholders"],
        "epubcheck": ec,
    }


def extract_cost_and_tokens(report_path: Path, stdout_text: str = "") -> dict[str, Any]:
    cost = 0.0
    ti = to = vp = np_ = 0
    if report_path.is_file():
        try:
            r = json.loads(report_path.read_text(encoding="utf-8"))
            if isinstance(r.get("cost_by_tier_usd"), dict):
                cost = float(r["cost_by_tier_usd"].get("total_usd") or 0.0)
            else:
                cost = float(r.get("total_cost_usd") or r.get("cost_usd") or r.get("api_usd") or 0.0)
            ti = int(r.get("tokens_in") or r.get("input_tokens") or 0)
            to = int(r.get("tokens_out") or r.get("output_tokens") or 0)
            vp = int(r.get("vlm_pages") or 0)
            np_ = int(r.get("native_fast_pages") or r.get("native_pages") or 0)
        except Exception:
            pass
    if stdout_text:
        m = re.search(r"NativeFast:\s*(\d+)\s*\|\s*VLM:\s*(\d+)\s*\|\s*Tokens:\s*(\d+)/(\d+)\s*\|\s*Cost:\s*\$([0-9.]+)", stdout_text)
        if m:
            np_ = int(m.group(1))
            vp = int(m.group(2))
            ti = int(m.group(3))
            to = int(m.group(4))
            cost = max(cost, float(m.group(5)))
    return {"api_usd": cost, "tokens_in": ti, "tokens_out": to, "vlm_pages": vp, "native_pages": np_}


def run_single_convert(pdf_path: Path, out_epub: Path, report_json: Path, env: dict[str, str], *, replay: bool, timeout: int = 180) -> dict[str, Any]:
    out_epub.parent.mkdir(parents=True, exist_ok=True)
    report_json.parent.mkdir(parents=True, exist_ok=True)
    cmd = [
        str(UNSPINE_BIN),
        "convert",
        str(pdf_path),
        "-o",
        str(out_epub),
        "--report",
        str(report_json),
    ]
    if replay:
        cmd.append("--replay")
    t0 = time.monotonic()
    try:
        proc = subprocess.run(cmd, env=env, cwd=str(REPO_ROOT), capture_output=True, text=True, timeout=timeout)
        ms = int((time.monotonic() - t0) * 1000)
        err_tail = ""
        if proc.returncode != 0:
            raw_err = (proc.stderr or proc.stdout or "")[-400:]
            raw_err = re.sub(r"https?://\S+", "[REDACTED_URL]", raw_err)
            raw_err = re.sub(r"(sk-|Bearer\s+)[A-Za-z0-9._-]+", "[REDACTED]", raw_err)
            err_tail = raw_err.strip()
        return {"exit_code": proc.returncode, "elapsed_ms": ms, "error": err_tail, "stdout": proc.stdout or ""}
    except subprocess.TimeoutExpired:
        ms = int((time.monotonic() - t0) * 1000)
        return {"exit_code": -9, "elapsed_ms": ms, "error": f"timeout after {timeout}s", "stdout": ""}


def build_live_subset(dev_docs: list[dict[str, Any]], max_pages: int = 3) -> list[dict[str, Any]]:
    """Select 30 stratified dev docs (6 per language, mix of digital+scan, max 3 pages/doc)."""
    if RAW_LIVE_SUBSET.exists():
        shutil.rmtree(RAW_LIVE_SUBSET)
    RAW_LIVE_SUBSET.mkdir(parents=True, exist_ok=True)

    by_lang: dict[str, list[dict[str, Any]]] = collections.defaultdict(list)
    for d in dev_docs:
        by_lang[d["lang"]].append(d)

    chosen: list[dict[str, Any]] = []
    for lang in ("ko", "en", "ja", "zh_hans", "zh_hant"):
        pool = by_lang[lang]
        # Prefer balancing digital vs scan AND diverse sources, preferring shorter docs (<= 3p first)
        by_bucket: dict[tuple[str, str], list[dict[str, Any]]] = collections.defaultdict(list)
        for d in pool:
            by_bucket[(d["mode"], d["source"])].append(d)
        for k in by_bucket:
            by_bucket[k].sort(key=lambda x: (0 if x["pages"] <= max_pages else 1, x["pages"], x["doc_id"]))
        picks: list[dict[str, Any]] = []
        # Round-robin across scan & digital buckets
        keys = sorted(by_bucket.keys(), key=lambda k: (k[0], k[1]))
        # Interleave scan/digital
        scans = [k for k in keys if k[0] == "scan"]
        digs = [k for k in keys if k[0] == "digital"]
        ordered_keys = []
        for i in range(max(len(scans), len(digs))):
            if i < len(scans):
                ordered_keys.append(scans[i])
            if i < len(digs):
                ordered_keys.append(digs[i])
        r = 0
        while len(picks) < 6:
            moved = False
            for k in ordered_keys:
                if r < len(by_bucket[k]):
                    picks.append(by_bucket[k][r])
                    moved = True
                    if len(picks) >= 6:
                        break
            if not moved:
                break
            r += 1
        chosen.extend(picks)

    prepared: list[dict[str, Any]] = []
    for d in chosen:
        src_pdf = CORPUS_ROOT / d["pdf_rel"]
        src_gt = CORPUS_ROOT / d["gt_rel"]
        gt = json.loads(src_gt.read_text(encoding="utf-8"))
        total_p = int(d["pages"])
        if total_p <= max_pages:
            prepared.append({**d, "run_pdf": src_pdf, "gt_obj": gt, "eval_pages": total_p, "sliced": False, "exact_page_gt": True})
        else:
            sliced_pdf = RAW_LIVE_SUBSET / f"{d['doc_id']}_p1_{max_pages}.pdf"
            reader = PdfReader(str(src_pdf))
            writer = PdfWriter()
            for i in range(min(max_pages, len(reader.pages))):
                writer.add_page(reader.pages[i])
            with open(sliced_pdf, "wb") as f:
                writer.write(f)
            # Filter GT blocks to pages 1..max_pages if page numbers exist!
            has_page_nums = any(b.get("page") is not None for b in gt.get("blocks", []))
            if has_page_nums:
                gt_sub = dict(gt)
                gt_sub["pages"] = max_pages
                gt_sub["blocks"] = [b for b in gt.get("blocks", []) if (b.get("page") or 1) <= max_pages]
                gt_sub["reading_order"] = [b["id"] for b in gt_sub["blocks"]]
                body_sub = "\n".join(b["text"] for b in gt_sub["blocks"] if b.get("kind") != "footnote")
                gt_sub["critical_tokens"] = [t for t in gt.get("critical_tokens", []) if t in body_sub]
                # Tables/footnotes may lack page stamps; keep empty if page-scoped unknown
                gt_sub["tables"] = []
                gt_sub["footnotes"] = []
                exact_pg = True
            else:
                gt_sub = dict(gt)
                gt_sub["pages"] = max_pages
                exact_pg = False
            prepared.append({**d, "run_pdf": sliced_pdf, "gt_obj": gt_sub, "eval_pages": max_pages, "sliced": True, "exact_page_gt": exact_pg})
    return prepared


def aggregate_metrics(rows: list[dict[str, Any]], label_filter: Any = None) -> dict[str, Any]:
    sub = [r for r in rows if (label_filter(r) if label_filter else True)]
    ok = [r for r in sub if r["exit_code"] == 0 and r.get("score")]
    if not ok:
        return {"n_total": len(sub), "n_ok": 0}
    def mean(vals: list[float]) -> float:
        return round(sum(vals) / len(vals), 4) if vals else 0.0
    def median(vals: list[float]) -> float:
        if not vals:
            return 0.0
        s = sorted(vals)
        mid = len(s) // 2
        return round(s[mid] if len(s) % 2 else (s[mid - 1] + s[mid]) / 2.0, 4)
    sc = [r["score"] for r in ok]
    tbl_sc = [s for s in sc if s["has_gt_tbl"]]
    asr_vals = [s["assertion_rate"] for s in sc if s["assertion_rate"] is not None]
    ec_ran = [s["epubcheck"] for s in sc if s["epubcheck"].get("ran")]
    return {
        "n_total": len(sub),
        "n_ok": len(ok),
        "n_fail": len(sub) - len(ok),
        "cer_mean": mean([s["cer"] for s in sc]),
        "cer_median": median([s["cer"] for s in sc]),
        "nes_mean": mean([s["nes"] for s in sc]),
        "crit_tok_f1_mean": mean([s["crit_tok_f1"] for s in sc]),
        "kendall_tau_matched_mean": mean([s["kendall_tau_matched"] for s in sc]),
        "kendall_tau_weighted_mean": mean([s["kendall_tau_weighted"] for s in sc]),
        "hf_score_mean": mean([s["hf_score"] for s in sc]),
        "hf_leaked_total": sum(s["hf_leaked"] for s in sc),
        "hf_expected_total": sum(s["hf_expected"] for s in sc),
        "table_docs": len(tbl_sc),
        "teds_approx_mean": mean([s["teds_approx"] for s in tbl_sc]) if tbl_sc else None,
        "cell_f1_mean": mean([s["cell_f1"] for s in tbl_sc]) if tbl_sc else None,
        "assertion_docs": len(asr_vals),
        "assertion_rate_mean": mean(asr_vals) if asr_vals else None,
        "nfd_jamo_docs": sum(1 for s in sc if s["nfd_jamo"] > 0),
        "kangxi_docs": sum(1 for s in sc if s["kangxi"] > 0),
        "pua_or_fffd_docs": sum(1 for s in sc if s["pua"] > 0 or s["fffd"] > 0),
        "dot_leader_docs": sum(1 for s in sc if s["dot_leaders"] > 0),
        "fig_placeholder_docs": sum(1 for s in sc if s["fig_placeholders"] > 0),
        "epubcheck_checked": len(ec_ran),
        "epubcheck_pass": sum(1 for e in ec_ran if e.get("valid")),
        "elapsed_ms_mean": round(sum(r["elapsed_ms"] for r in ok) / len(ok), 1),
        "api_usd_total": round(sum(r.get("api_usd", 0.0) for r in sub), 4),
    }


def main() -> None:
    parser = argparse.ArgumentParser(description="Evaluate Layer B dev split on unspine")
    parser.add_argument("--skip-replay", action="store_true")
    parser.add_argument("--skip-live", action="store_true")
    parser.add_argument("--epubcheck-replay-sample", type=int, default=30, help="Run EPUBCheck 5.4.0 on N stratified replay EPUBs (0=all)")
    parser.add_argument("--live-count", type=int, default=30)
    parser.add_argument("--live-pacing-sec", type=float, default=3.0)
    args = parser.parse_args()

    # Step 1: Verify frozen test lockfile FIRST!
    verify_frozen_lockfile()

    manifest = json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))
    dev_docs = [d for d in manifest["documents"] if d["split"] == "dev"]
    assert all("/test/" not in d["pdf_rel"] and "/test/" not in d["gt_rel"] for d in dev_docs), "test split leaked into dev!"
    print(f"[EVAL] Loaded {len(dev_docs)} dev docs ({sum(d['pages'] for d in dev_docs)} pages). test/ split untouched.")

    env_base = load_dotenv_runtime()
    OUT_ROOT.mkdir(parents=True, exist_ok=True)
    summary_path = OUT_ROOT / "layer_b_eval_summary.json"
    if summary_path.is_file() and (args.skip_replay or args.skip_live):
        results_summary = json.loads(summary_path.read_text(encoding="utf-8"))
        results_summary["updated_at"] = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    else:
        results_summary: dict[str, Any] = {
            "created_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
            "dev_docs": len(dev_docs),
            "dev_pages": sum(d["pages"] for d in dev_docs),
            "replay": {},
            "live_vlm": {},
        }

    # Track 1: Full dev replay (offline, zero API cost)
    if not args.skip_replay:
        replay_dir = OUT_ROOT / "replay"
        replay_epubs = replay_dir / "epubs"
        replay_reports = replay_dir / "reports"
        replay_dir.mkdir(parents=True, exist_ok=True)
        env_replay = dict(env_base)
        # Ensure zero accidental network calls in offline replay mode.
        env_replay.pop("UNSPINE_VISION_API_KEY", None)
        env_replay.pop("UNSPINE_DECISIONS_API_KEY", None)
        env_replay["UNSPINE_VISION_CONCURRENCY"] = "2"

        # Choose stratified sample for EPUBCheck 5.4.0 (0 = every dev EPUB!)
        ec_ids: set[str]
        if args.epubcheck_replay_sample == 0:
            ec_ids = {d["doc_id"] for d in dev_docs}
        else:
            ec_ids = set()
            by_l = collections.defaultdict(list)
            for d in dev_docs:
                by_l[d["lang"]].append(d["doc_id"])
            per_l = max(1, args.epubcheck_replay_sample // max(1, len(by_l)))
            for l, ids in sorted(by_l.items()):
                ec_ids.update(sorted(ids)[:per_l])

        replay_rows: list[dict[str, Any]] = []
        runs_jsonl = replay_dir / "runs.jsonl"
        with open(runs_jsonl, "w", encoding="utf-8") as jf:
            for idx, d in enumerate(dev_docs, 1):
                pdf_path = CORPUS_ROOT / d["pdf_rel"]
                gt_path = CORPUS_ROOT / d["gt_rel"]
                out_epub = replay_epubs / f"{d['doc_id']}.epub"
                rep_json = replay_reports / f"{d['doc_id']}.report.json"

                conv = run_single_convert(pdf_path, out_epub, rep_json, env_replay, replay=True, timeout=120)
                conv.pop("stdout", None)
                gt_obj = json.loads(gt_path.read_text(encoding="utf-8"))
                score = None
                if conv["exit_code"] == 0 and out_epub.is_file() and out_epub.stat().st_size > 0:
                    try:
                        score = score_doc_python(gt_obj, out_epub, run_ec=(d["doc_id"] in ec_ids))
                    except Exception as e:
                        conv["error"] = f"score_err: {e}"
                row = {
                    "doc_id": d["doc_id"],
                    "lang": d["lang"],
                    "source": d["source"],
                    "mode": d["mode"],
                    "gt_kind": d["gt_kind"],
                    "pages": d["pages"],
                    **conv,
                    "api_usd": 0.0,
                    "score": score,
                }
                replay_rows.append(row)
                # Also emit unspine-eval compatible row
                jf.write(json.dumps({
                    "tool": "unspine_replay",
                    "tool_version": "0.1.0",
                    "model_id": "replay",
                    "provider": "offline",
                    "split": "dev",
                    "doc_id": d["doc_id"],
                    "output_path": str(out_epub) if out_epub.is_file() else None,
                    "exit_code": conv["exit_code"],
                    "elapsed_ms": conv["elapsed_ms"],
                    "tokens_in": 0,
                    "tokens_out": 0,
                    "api_usd": 0.0,
                }, ensure_ascii=False) + "\n")
                if idx % 20 == 0 or idx == len(dev_docs):
                    print(f"[REPLAY] {idx}/{len(dev_docs)} done (ok={sum(1 for r in replay_rows if r['exit_code']==0)})")

        # Also invoke official Rust `unspine eval` on the dev replay runs!
        rust_md = replay_dir / "unspine_eval_official.md"
        eval_proc = subprocess.run(
            [
                str(UNSPINE_BIN),
                "eval",
                "--corpus",
                str(DATA_DIR),
                "--results",
                str(replay_dir),
                "--split",
                "dev",
                "--out-md",
                str(rust_md),
            ],
            env=env_replay,
            cwd=str(REPO_ROOT),
            capture_output=True,
            text=True,
            timeout=1200,
        )
        print(f"[REPLAY] official unspine eval exit={eval_proc.returncode}, report={rust_md}")
        if eval_proc.returncode != 0:
            print(f"[REPLAY] unspine eval stderr: {(eval_proc.stderr or '')[-400:]}")

        (replay_dir / "per_doc_scores.json").write_text(json.dumps(replay_rows, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
        results_summary["replay"] = {
            "overall": aggregate_metrics(replay_rows),
            "full_transcript_gt_only": aggregate_metrics(replay_rows, lambda r: r["gt_kind"] != "assertion_gt"),
            "tier1_non_circular_only": aggregate_metrics(replay_rows, lambda r: r["gt_kind"] in ("publisher_html", "wikisource_proofread", "human_annotated_layout", "author_latex")),
            "by_lang": {l: aggregate_metrics(replay_rows, lambda r, _l=l: r["lang"] == _l) for l in ("ko", "en", "ja", "zh_hans", "zh_hant")},
            "by_mode": {m: aggregate_metrics(replay_rows, lambda r, _m=m: r["mode"] == _m) for m in ("digital", "scan")},
            "by_gt_kind": {g: aggregate_metrics(replay_rows, lambda r, _g=g: r["gt_kind"] == _g) for g in sorted({r["gt_kind"] for r in replay_rows})},
            "worst_cer_docs": [
                {
                    "doc_id": r["doc_id"],
                    "lang": r["lang"],
                    "source": r["source"],
                    "mode": r["mode"],
                    "gt_kind": r["gt_kind"],
                    "cer": r["score"]["cer"],
                    "nes": r["score"]["nes"],
                    "hf_leaked": r["score"]["hf_leaked"],
                    "nfd_jamo": r["score"]["nfd_jamo"],
                    "kangxi": r["score"]["kangxi"],
                    "pred_chars": r["score"]["pred_chars"],
                    "gt_chars": r["score"]["gt_chars"],
                }
                for r in sorted([x for x in replay_rows if x.get("score") and x["gt_kind"] != "assertion_gt"], key=lambda x: -x["score"]["cer"])[:20]
            ],
            "failed_docs": [
                {"doc_id": r["doc_id"], "lang": r["lang"], "mode": r["mode"], "exit_code": r["exit_code"], "error": r["error"]}
                for r in replay_rows if r["exit_code"] != 0 or not r.get("score")
            ],
            "official_eval_exit": eval_proc.returncode,
            "official_eval_md": str(rust_md) if rust_md.is_file() else None,
        }

    # Track 2: Rate-limited Live VLM dev subset (30 stratified docs, max 3 pages/doc, concurrency=1, 3s pacing)
    if not args.skip_live:
        live_dir = OUT_ROOT / "live_vlm"
        live_epubs = live_dir / "epubs"
        live_reports = live_dir / "reports"
        live_dir.mkdir(parents=True, exist_ok=True)
        env_live = dict(env_base)
        env_live["UNSPINE_VISION_CONCURRENCY"] = "1"
        has_key = bool(env_live.get("UNSPINE_VISION_API_KEY", "").strip())
        if not has_key:
            print("[LIVE] UNSPINE_VISION_API_KEY missing in .env; skipping live VLM subset.")
            results_summary["live_vlm"] = {"skipped": True, "reason": "UNSPINE_VISION_API_KEY not set"}
        else:
            subset = build_live_subset(dev_docs, max_pages=3)[: args.live_count]
            print(f"[LIVE] Running {len(subset)} stratified dev docs (max 3p/doc, concurrency=1, {args.live_pacing_sec}s pacing)")
            live_rows: list[dict[str, Any]] = []
            for idx, d in enumerate(subset, 1):
                if idx > 1 and args.live_pacing_sec > 0:
                    time.sleep(args.live_pacing_sec)
                out_epub = live_epubs / f"{d['doc_id']}.epub"
                rep_json = live_reports / f"{d['doc_id']}.report.json"
                conv = run_single_convert(d["run_pdf"], out_epub, rep_json, env_live, replay=False, timeout=240)
                usage = extract_cost_and_tokens(rep_json, conv.pop("stdout", ""))
                score = None
                if conv["exit_code"] == 0 and out_epub.is_file() and out_epub.stat().st_size > 0:
                    try:
                        score = score_doc_python(d["gt_obj"], out_epub, run_ec=True)
                    except Exception as e:
                        conv["error"] = f"score_err: {e}"
                row = {
                    "doc_id": d["doc_id"],
                    "lang": d["lang"],
                    "source": d["source"],
                    "mode": d["mode"],
                    "gt_kind": d["gt_kind"],
                    "eval_pages": d["eval_pages"],
                    "sliced": d["sliced"],
                    "exact_page_gt": d["exact_page_gt"],
                    **conv,
                    **usage,
                    "score": score,
                }
                live_rows.append(row)
                status_s = f"cer={score['cer']:.3f} nes={score['nes']:.3f} ec={score['epubcheck'].get('valid')}" if score else f"ERR({conv['exit_code']})"
                print(f"  [LIVE {idx:02d}/{len(subset)}] {d['doc_id']} ({d['lang']}/{d['mode']}/{d['eval_pages']}p) -> {status_s} ({conv['elapsed_ms']}ms, ${usage['api_usd']:.4f})")

            (live_dir / "per_doc_scores.json").write_text(json.dumps(live_rows, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
            results_summary["live_vlm"] = {
                "overall": aggregate_metrics(live_rows),
                "exact_page_gt_only": aggregate_metrics(live_rows, lambda r: r["exact_page_gt"] and r["gt_kind"] != "assertion_gt"),
                "by_lang": {l: aggregate_metrics(live_rows, lambda r, _l=l: r["lang"] == _l) for l in ("ko", "en", "ja", "zh_hans", "zh_hant")},
                "by_mode": {m: aggregate_metrics(live_rows, lambda r, _m=m: r["mode"] == _m) for m in ("digital", "scan")},
                "total_tokens_in": sum(r["tokens_in"] for r in live_rows),
                "total_tokens_out": sum(r["tokens_out"] for r in live_rows),
                "failed_docs": [
                    {"doc_id": r["doc_id"], "lang": r["lang"], "mode": r["mode"], "exit_code": r["exit_code"], "error": r["error"]}
                    for r in live_rows if r["exit_code"] != 0 or not r.get("score")
                ],
                "worst_cer_docs": [
                    {
                        "doc_id": r["doc_id"],
                        "lang": r["lang"],
                        "source": r["source"],
                        "mode": r["mode"],
                        "exact_page_gt": r["exact_page_gt"],
                        "cer": r["score"]["cer"],
                        "nes": r["score"]["nes"],
                        "hf_leaked": r["score"]["hf_leaked"],
                        "nfd_jamo": r["score"]["nfd_jamo"],
                        "kangxi": r["score"]["kangxi"],
                        "epubcheck_valid": r["score"]["epubcheck"].get("valid"),
                        "epubcheck_msgs": r["score"]["epubcheck"].get("sample_msgs", []),
                    }
                    for r in sorted([x for x in live_rows if x.get("score") and x["gt_kind"] != "assertion_gt"], key=lambda x: -x["score"]["cer"])[:15]
                ],
            }

    summary_path.write_text(json.dumps(results_summary, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"\n[DONE] Summary written to {summary_path}")


if __name__ == "__main__":
    main()
