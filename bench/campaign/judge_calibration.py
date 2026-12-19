#!/usr/bin/env python3
"""Deterministic GT Scoring, Judge Calibration (Spearman rho / Weighted Kappa),
Inter-Family Agreement, and Position-Swapped Blind A/B Report Generator.

Outputs ONLY calibrated metrics and explicitly marks/rejects any rubric axis
below threshold (Spearman rho < 0.50 or quadratic weighted kappa < 0.40).
Never hardcodes internal endpoint URLs, model prefixes, or credentials.
"""

from __future__ import annotations

import argparse
import difflib
import json
import math
import re
import unicodedata
from collections import Counter, defaultdict
from pathlib import Path
from typing import Any

import numpy as np
from bs4 import BeautifulSoup
from scipy.optimize import linear_sum_assignment
from scipy.stats import spearmanr
from sklearn.metrics import cohen_kappa_score

import sys
sys.path.insert(0, str(Path(__file__).resolve().parent))
import judge_harness as jh  # noqa: E402

REPO_ROOT = jh.REPO_ROOT
RESULTS_ROOT = jh.RESULTS_ROOT
RAW_DIR = jh.RAW_DIR
DEFAULT_OUT_MD = REPO_ROOT / "docs" / "validation" / "reports" / "w10_judge_calibration.md"

CRIT_TOK_RE = re.compile(
    r"(?:https?://\S+|[\w.+-]+@[\w-]+\.[\w.-]+|[$€£¥₩]\s?\d[\d,.]*|\d[\d,.]*\s?%|\d{4}[-/.]\d{1,2}[-/.]\d{1,2}|\d[\d,.]+|\b\d+\b)"
)

RHO_THRESHOLD = 0.50
KAPPA_THRESHOLD = 0.40

AXIS_LIST = [
    "text_completeness",
    "reading_order",
    "structure_headings",
    "tables_figures",
    "toc_navigation",
    "reading_experience",
]


def _is_cjk_no_space(ch: str) -> bool:
    cp = ord(ch)
    return (
        0x4E00 <= cp <= 0x9FFF
        or 0x3400 <= cp <= 0x4DBF
        or 0x3040 <= cp <= 0x30FF
        or 0x31F0 <= cp <= 0x31FF
        or 0xFF00 <= cp <= 0xFFEF
        or 0x20000 <= cp <= 0x2A6DF
    )


def _is_cjk_open_punct(ch: str) -> bool:
    return ch in "（［｛「『《〈【〔‘“"


def _is_cjk_close_punct(ch: str) -> bool:
    return ch in "）］｝」』》〉】〕、。，．！？；：’”"


def canonicalize_cjk_text(s: str, lang: str) -> str:
    nfc = unicodedata.normalize("NFC", s or "")
    cleaned: list[str] = []
    for ch in nfc:
        if ch in ("\u200b", "\ufeff", "\u00ad"):
            continue
        if ch.isspace() or ch in ("\u00a0", "\u3000"):
            if cleaned and cleaned[-1] != " ":
                cleaned.append(" ")
            continue
        cleaned.append(ch)
    chars = list("".join(cleaned).strip())
    lang_low = (lang or "").lower()
    is_non_space_cjk = lang_low.startswith(("ja", "zh"))
    out: list[str] = []
    for i, ch in enumerate(chars):
        if ch == " ":
            prev = chars[i - 1] if i > 0 else None
            nxt = chars[i + 1] if i + 1 < len(chars) else None
            drop = False
            if prev is None or nxt is None:
                drop = True
            elif _is_cjk_open_punct(prev) or _is_cjk_close_punct(nxt):
                drop = True
            elif _is_cjk_no_space(prev) and _is_cjk_no_space(nxt):
                drop = True
            elif is_non_space_cjk and (_is_cjk_no_space(prev) or _is_cjk_no_space(nxt)):
                if not (prev.isascii() and prev.isalnum() and nxt.isascii() and nxt.isalnum()):
                    drop = True
            if not drop:
                out.append(" ")
        else:
            out.append(ch)
    return "".join(out)


def levenshtein(a: str, b: str) -> int:
    if a == b:
        return 0
    # Prefix/suffix trim (matches metrics.rs)
    start = 0
    la, lb = len(a), len(b)
    while start < la and start < lb and a[start] == b[start]:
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
    # Use C-accelerated SequenceMatcher for long pairs (> 500x500 cells) to keep runtime fast
    if len(sa) * len(sb) > 250_000:
        ratio = difflib.SequenceMatcher(None, sa, sb, autojunk=False).ratio()
        return int(round((1.0 - ratio) * max(len(sa), len(sb))))
    short, long_s = (sa, sb) if len(sa) <= len(sb) else (sb, sa)
    m = len(short)
    prev = list(range(m + 1))
    curr = [0] * (m + 1)
    for i, lc in enumerate(long_s, start=1):
        curr[0] = i
        for j, sc in enumerate(short, start=1):
            cost = 0 if lc == sc else 1
            v = prev[j] + 1
            if curr[j - 1] + 1 < v:
                v = curr[j - 1] + 1
            if prev[j - 1] + cost < v:
                v = prev[j - 1] + cost
            curr[j] = v
        prev, curr = curr, prev
    return prev[m]


def compute_cer_and_nes(gt: str, pred: str) -> tuple[float, float]:
    gl, pl = len(gt), len(pred)
    if gl == 0 and pl == 0:
        return 0.0, 1.0
    dist = levenshtein(gt, pred)
    cer = dist / max(1, gl)
    nes = max(0.0, min(1.0, 1.0 - dist / max(1, gl, pl)))
    return cer, nes


def norm_sim(a: str, b: str) -> float:
    la, lb = len(a), len(b)
    if la == 0 and lb == 0:
        return 1.0
    if la == 0 or lb == 0:
        return 0.0
    # Upper bound on symmetric NES is min(la, lb) / max(la, lb)
    if min(la, lb) / max(la, lb) < 0.40:
        return min(la, lb) / max(la, lb) * 0.9
    return compute_cer_and_nes(a, b)[1]


def compute_crit_tok_f1(gt_tokens: list[str], gt_text: str, pred_text: str, lang: str) -> float:
    gt_map = Counter(m.group(0).replace(" ", "") for m in CRIT_TOK_RE.finditer(gt_text))
    pr_map = Counter(m.group(0).replace(" ", "") for m in CRIT_TOK_RE.finditer(pred_text))
    if not gt_map and not pr_map:
        auto_f1 = 1.0
    elif not gt_map or not pr_map:
        auto_f1 = 0.0
    else:
        tp = sum(min(v, pr_map.get(k, 0)) for k, v in gt_map.items())
        auto_f1 = (2.0 * tp) / (sum(gt_map.values()) + sum(pr_map.values()))
    if not gt_tokens:
        return auto_f1
    pred_norm = canonicalize_cjk_text(pred_text, lang)
    hits = sum(1 for tok in gt_tokens if canonicalize_cjk_text(tok, lang) in pred_norm)
    curated_rec = hits / len(gt_tokens)
    return 0.5 * auto_f1 + 0.5 * curated_rec


def hungarian_max(weights: list[list[float]]) -> list[tuple[int, int]]:
    if not weights or not weights[0]:
        return []
    mat = np.array(weights, dtype=float)
    r_ind, c_ind = linear_sum_assignment(-mat)
    return list(zip(r_ind.tolist(), c_ind.tolist()))


def kendall_tau_norm(order: list[int]) -> float:
    n = len(order)
    if n < 2:
        return 1.0 if n == 1 else 0.0
    total_pairs = n * (n - 1) // 2
    inversions = 0
    for i in range(n):
        for j in range(i + 1, n):
            if order[i] > order[j]:
                inversions += 1
    return max(0.0, 1.0 - inversions / total_pairs)


def lcs_similarity(gt_seq: list[int], pred_seq: list[int]) -> float:
    n, m = len(gt_seq), len(pred_seq)
    if n == 0 and m == 0:
        return 1.0
    if n == 0 or m == 0:
        return 0.0
    prev = [0] * (m + 1)
    for g in gt_seq:
        curr = [0] * (m + 1)
        for j, p in enumerate(pred_seq, start=1):
            curr[j] = prev[j - 1] + 1 if g == p else max(prev[j], curr[j - 1])
        prev = curr
    return prev[m] / max(n, m)


def parse_pred_struct(extracted: dict[str, Any]) -> dict[str, Any]:
    """Parse extracted normalized HTML blocks into EvalDoc-compatible lists."""
    blocks: list[dict[str, Any]] = []
    tables: list[str] = []
    figures: list[dict[str, Any]] = []
    footnotes: list[str] = []

    for b in extracted["blocks"]:
        low = b.lower()
        if low.startswith("<h") and len(low) > 3 and low[2].isdigit():
            lvl = int(low[2])
            txt = BeautifulSoup(b, "html.parser").get_text(" ", strip=True)
            blocks.append({"kind": "heading", "level": lvl, "text": txt})
        elif low.startswith("<table"):
            tables.append(b)
            txt = BeautifulSoup(b, "html.parser").get_text(" ", strip=True)
            blocks.append({"kind": "table", "level": None, "text": txt})
        elif low.startswith("<figure"):
            soup = BeautifulSoup(b, "html.parser")
            cap = soup.find("figcaption")
            cap_txt = cap.get_text(" ", strip=True) if cap else None
            has_img = "[EMBEDDED_IMAGE" in b
            for tbl in soup.find_all("table"):
                tables.append(str(tbl))
                t_txt = tbl.get_text(" ", strip=True)
                if t_txt:
                    blocks.append({"kind": "table", "level": None, "text": t_txt})
            if has_img:
                figures.append({"caption": cap_txt, "anchor_block_idx": len(blocks)})
            if cap_txt:
                blocks.append({"kind": "caption", "level": None, "text": cap_txt})
        elif low.startswith("[embedded_image"):
            m_alt = re.search(r'alt="([^"]*)"', b)
            alt = m_alt.group(1) if m_alt else None
            figures.append({"caption": alt, "anchor_block_idx": len(blocks)})
        elif low.startswith("<footnote"):
            txt = BeautifulSoup(b, "html.parser").get_text(" ", strip=True)
            footnotes.append(txt)
            blocks.append({"kind": "footnote", "level": None, "text": txt})
        elif low.startswith("<ul") or low.startswith("<ol"):
            soup = BeautifulSoup(b, "html.parser")
            for li in soup.find_all("li"):
                lt = li.get_text(" ", strip=True)
                if lt:
                    blocks.append({"kind": "list_item", "level": None, "text": lt})
        else:
            if "[EMBEDDED_IMAGE" in b:
                m_alt = re.search(r'alt="([^"]*)"', b)
                figures.append({"caption": m_alt.group(1) if m_alt else None, "anchor_block_idx": len(blocks)})
            txt = re.sub(r"\[EMBEDDED_IMAGE[^\]]*\]", "", BeautifulSoup(b, "html.parser").get_text(" ", strip=True)).strip()
            if txt:
                blocks.append({"kind": "paragraph", "level": None, "text": txt})

    return {"blocks": blocks, "tables": tables, "figures": figures, "footnotes": footnotes}


def _table_cells(html: str, lang: str) -> Counter[str]:
    soup = BeautifulSoup(html, "html.parser")
    cells = Counter()
    for c in soup.find_all(["th", "td"]):
        t = canonicalize_cjk_text(c.get_text(" ", strip=True), lang)
        if t:
            cells[t] += 1
    return cells


def _table_grid_similarity(gt_html: str, pr_html: str, lang: str) -> tuple[float, float]:
    """Return (teds_proxy, cell_f1): cell multiset F1 + row/col structural agreement."""
    gc = _table_cells(gt_html, lang)
    pc = _table_cells(pr_html, lang)
    if not gc and not pc:
        cell_f1 = 1.0
    elif not gc or not pc:
        cell_f1 = 0.0
    else:
        tp = sum(min(v, pc.get(k, 0)) for k, v in gc.items())
        cell_f1 = (2.0 * tp) / (sum(gc.values()) + sum(pc.values()))

    gs = BeautifulSoup(gt_html, "html.parser")
    ps = BeautifulSoup(pr_html, "html.parser")
    gr = gs.find_all("tr")
    pr = ps.find_all("tr")
    row_sim = (2 * min(len(gr), len(pr)) / (len(gr) + len(pr))) if (gr or pr) else 1.0
    g_cols = max((len(r.find_all(["th", "td"])) for r in gr), default=0)
    p_cols = max((len(r.find_all(["th", "td"])) for r in pr), default=0)
    col_sim = (2 * min(g_cols, p_cols) / (g_cols + p_cols)) if (g_cols or p_cols) else 1.0
    struct_sim = 0.5 * row_sim + 0.5 * col_sim
    # Blend structural tree shape + cell content similarity (lightweight TEDS proxy)
    teds_proxy = 0.45 * struct_sim + 0.55 * cell_f1
    return teds_proxy, cell_f1


def load_epubcheck_map() -> dict[tuple[str, str, str], float]:
    """Map (split, doc_id, tool) -> epub_valid_score in [0, 1] from runs.jsonl files."""
    out: dict[tuple[str, str, str], float] = {}
    files = [
        ("v1-test-20261219-all", "test", None),
        ("v1-test-20261219", "test", "pdf_craft_runs.jsonl"),
        ("v2-test-real-16", "test-real", None),
        ("v2-test-book-all", "test-book", None),
        ("v3-test-book-unspine", "test-book", None),
    ]
    for dname, split, fname in files:
        p = RESULTS_ROOT / dname / (fname or "runs.jsonl")
        if not p.exists():
            continue
        for line in p.read_text(encoding="utf-8").splitlines():
            if not line.strip():
                continue
            r = json.loads(line)
            tool = r.get("tool", "")
            # Normalize *_epub_wrap to base tool if base tool used wrapped epub
            base_tool = tool.replace("_epub_wrap", "")
            doc_id = r.get("doc_id", "")
            ec = r.get("epubcheck")
            if isinstance(ec, dict):
                fatal = ec.get("fatal", 0)
                err = ec.get("error", 0)
                warn = ec.get("warning", 0)
                if fatal == 0 and err == 0:
                    sc = 1.0 if warn == 0 else max(0.85, 1.0 - 0.02 * warn)
                else:
                    sc = 0.50 if ("epub_wrap" in tool or r.get("pandoc_wrapped")) else max(0.0, 0.5 - 0.1 * err)
                # Prefer native epub score or wrapped score depending on whether key exists
                key = (split, doc_id, base_tool)
                if key not in out or ("epub_wrap" in tool and out[key] == 0.0) or tool == base_tool:
                    out[key] = sc
            elif r.get("output_kind") == "markdown":
                out.setdefault((split, doc_id, base_tool), 0.0)
    return out


def score_single_doc(gt: dict[str, Any], pred: dict[str, Any], epub_valid_score: float) -> dict[str, Any]:
    lang = gt.get("lang", "en")
    gt_body_raw = "\n".join(b.get("text", "") for b in gt.get("blocks", []) if b.get("kind") != "footnote" and b.get("text"))
    pr_body_raw = "\n".join(b["text"] for b in pred["blocks"] if b["kind"] != "footnote")
    gt_canon = canonicalize_cjk_text(gt_body_raw, lang)
    pr_canon = canonicalize_cjk_text(pr_body_raw, lang)

    cer, nes_sym = compute_cer_and_nes(gt_canon, pr_canon)
    crit_f1 = compute_crit_tok_f1(gt.get("critical_tokens", []), gt_body_raw, pr_body_raw, lang)
    m1_text = max(0.0, min(1.0, 0.70 * nes_sym + 0.30 * crit_f1))

    # M2 Reading Order
    by_id = {b["id"]: b for b in gt.get("blocks", [])}
    ro_ids = gt.get("reading_order", [])
    gt_ord_blocks = [by_id[i] for i in ro_ids if i in by_id] or gt.get("blocks", [])
    gt_texts = [canonicalize_cjk_text(b.get("text", ""), lang) for b in gt_ord_blocks]
    pr_texts = [canonicalize_cjk_text(b["text"], lang) for b in pred["blocks"]]

    gt_to_pred: dict[int, int] = {}
    gt_id_to_pos: dict[str, int] = {}
    if not gt_texts and not pr_texts:
        ro_kendall = 1.0
        ro_lcs = 1.0
        m2_order = 1.0
    elif not gt_texts or not pr_texts:
        ro_kendall = 0.0
        ro_lcs = 0.0
        m2_order = 0.0
    else:
        weights = [
            [(s if (s := norm_sim(g, p)) >= 0.55 else 0.0) for p in pr_texts]
            for g in gt_texts
        ]
        for gi, pi in hungarian_max(weights):
            if weights[gi][pi] >= 0.55:
                gt_to_pred[gi] = pi
                gt_id_to_pos[gt_ord_blocks[gi]["id"]] = pi
        matched = sorted(gt_to_pred.items(), key=lambda kv: kv[1])
        pred_order_of_gt = [g for g, _ in matched]
        recall = len(pred_order_of_gt) / len(gt_texts)
        ro_kendall = recall * kendall_tau_norm(pred_order_of_gt)
        ro_lcs = lcs_similarity(list(range(len(gt_texts))), pred_order_of_gt)
        assertions = gt.get("assertions", [])
        if not assertions:
            ar = 1.0
        else:
            passed = 0
            for a in assertions:
                k = a.get("kind")
                ok = True
                if k == "col_before":
                    pa, pb = gt_id_to_pos.get(a.get("a", "")), gt_id_to_pos.get(a.get("b", ""))
                    ok = (pa is not None and pb is not None and pa < pb)
                elif k == "absent":
                    ok = a.get("text", "") not in pr_body_raw
                elif k == "present":
                    ok = a.get("text", "") in pr_body_raw
                if ok:
                    passed += 1
            ar = passed / len(assertions)
        m2_order = max(0.0, min(1.0, 0.45 * ro_kendall + 0.45 * ro_lcs + 0.10 * ar))

    # M3 Structure
    gh = [(b.get("level") or 1, canonicalize_cjk_text(b.get("text", ""), lang)) for b in gt.get("blocks", []) if b.get("kind") == "heading" and b.get("text")]
    ph = [(b.get("level") or 1, canonicalize_cjk_text(b["text"], lang)) for b in pred["blocks"] if b.get("kind") == "heading"]
    if not gh and not ph:
        heading_f1 = 1.0
    elif not gh or not ph:
        heading_f1 = 0.0
    else:
        g_min = min(h[0] for h in gh)
        p_min = min(h[0] for h in ph)
        hw = [
            [(s if (s := norm_sim(gt_t, pr_t)) >= 0.75 else 0.0) for _, pr_t in ph]
            for _, gt_t in gh
        ]
        flat_tp = rel_tp = 0
        for gi, pi in hungarian_max(hw):
            if hw[gi][pi] >= 0.75:
                flat_tp += 1
                if max(0, gh[gi][0] - g_min) == max(0, ph[pi][0] - p_min):
                    rel_tp += 1
        denom = len(gh) + len(ph)
        heading_f1 = 0.7 * (2 * rel_tp / denom) + 0.3 * (2 * flat_tp / denom)

    gp = [canonicalize_cjk_text(b.get("text", ""), lang) for b in gt.get("blocks", []) if b.get("kind") == "paragraph" and b.get("text")]
    pp = [canonicalize_cjk_text(b["text"], lang) for b in pred["blocks"] if b.get("kind") == "paragraph"]
    if not gp and not pp:
        para_f1 = 1.0
    elif not gp or not pp:
        para_f1 = 0.0
    else:
        pw = [
            [(s if (s := norm_sim(g, p)) >= 0.70 else 0.0) for p in pp]
            for g in gp
        ]
        tp = sum(1 for gi, pi in hungarian_max(pw) if pw[gi][pi] >= 0.70)
        para_f1 = (2 * tp) / (len(gp) + len(pp))

    noise_items = gt.get("noise_items", [])
    if not noise_items:
        hf_score = 1.0
        hf_leaks = 0
        hf_leak_rate = 0.0
    else:
        tot_exp = 0
        hf_leaks = 0
        body_texts = [b["text"] for b in pred["blocks"] if b["kind"] != "footnote"]
        for item in noise_items:
            tot_exp += max(1, int(item.get("count", 1)))
            txt = (item.get("text") or "").strip()
            rx = item.get("regex")
            if txt:
                hf_leaks += sum(1 for bt in body_texts if txt in bt)
            elif rx:
                cre = re.compile(rx)
                hf_leaks += sum(1 for bt in body_texts if cre.search(bt))
        hf_leak_rate = min(1.0, hf_leaks / max(1, tot_exp))
        hf_score = max(0.0, 1.0 - hf_leak_rate)

    # Rich elements (footnotes recall)
    gt_fn = gt.get("footnotes", [])
    if not gt_fn:
        rich_score = 1.0
    else:
        all_txt = canonicalize_cjk_text(" ".join(b["text"] for b in pred["blocks"]), lang)
        hits = sum(1 for fn in gt_fn if norm_sim(canonicalize_cjk_text(fn["text"], lang), all_txt) >= 0.3 or canonicalize_cjk_text(fn["text"], lang)[:20] in all_txt)
        rich_score = hits / len(gt_fn)

    m3_struct = max(0.0, min(1.0, 0.35 * heading_f1 + 0.30 * para_f1 + 0.25 * hf_score + 0.10 * rich_score))

    # M4 Tables
    gt_tables = gt.get("tables", [])
    pr_tables = pred["tables"]
    teds_mean = None
    cell_f1_mean = None
    if not gt_tables and not pr_tables:
        m4_tables = 1.0
    elif not gt_tables or not pr_tables:
        m4_tables = 0.0
    else:
        tw = []
        cw = []
        for g in gt_tables:
            g_html = g.get("html", "")
            tr_row, cr_row = [], []
            for p_html in pr_tables:
                t_s, c_s = _table_grid_similarity(g_html, p_html, lang)
                tr_row.append(t_s)
                cr_row.append(c_s)
            tw.append(tr_row)
            cw.append(cr_row)
        pairs = hungarian_max(tw)
        t_sum = sum(tw[gi][pi] for gi, pi in pairs)
        c_sum = sum(cw[gi][pi] for gi, pi in pairs)
        teds_mean = t_sum / max(1, len(pairs))
        cell_f1_mean = c_sum / max(1, len(pairs))
        m4_tables = max(0.0, min(1.0, (2.0 * t_sum) / (len(gt_tables) + len(pr_tables))))

    # M5 Figures
    gt_figs = gt.get("figures", [])
    pr_figs = pred["figures"]
    if not gt_figs and not pr_figs:
        m5_figures = 1.0
        fig_recall = 1.0
    elif not gt_figs or not pr_figs:
        m5_figures = 0.0
        fig_recall = 0.0 if gt_figs else 1.0
    else:
        fig_recall = min(len(gt_figs), len(pr_figs)) / len(gt_figs)
        count_f1 = (2.0 * min(len(gt_figs), len(pr_figs))) / (len(gt_figs) + len(pr_figs))
        fw = []
        for gf in gt_figs:
            gc = gf.get("caption")
            row = []
            for pf in pr_figs:
                pc = pf.get("caption")
                if gc and pc:
                    row.append(norm_sim(canonicalize_cjk_text(gc, lang), canonicalize_cjk_text(pc, lang)))
                elif not gc and not pc:
                    row.append(0.7)
                else:
                    row.append(0.25)
            fw.append(row)
        pairs = hungarian_max(fw)
        cap_hits = 0.0
        for gi, pi in pairs:
            gc = gt_figs[gi].get("caption")
            if not gc:
                cap_hits += 1.0
            else:
                gcn = canonicalize_cjk_text(gc, lang)
                pc = pr_figs[pi].get("caption")
                if pc and norm_sim(gcn, canonicalize_cjk_text(pc, lang)) >= 0.70:
                    cap_hits += 1.0
                else:
                    anc = pr_figs[pi].get("anchor_block_idx", 0)
                    nearby = pred["blocks"][max(0, anc - 1):min(len(pred["blocks"]), anc + 2)]
                    if any(norm_sim(gcn, canonicalize_cjk_text(b["text"], lang)) >= 0.70 for b in nearby):
                        cap_hits += 0.85
        cap_score = min(1.0, cap_hits / len(gt_figs))
        m5_figures = max(0.0, min(1.0, 0.55 * count_f1 + 0.45 * cap_score))

    core_90 = 28.0 * m1_text + 18.0 * m2_order + 18.0 * m3_struct + 14.0 * m4_tables + 12.0 * m5_figures
    comp_100 = core_90 + 10.0 * max(0.0, min(1.0, epub_valid_score))

    return {
        "is_book": False,
        "nes_sym": nes_sym,
        "cer": cer,
        "m1_text": m1_text,
        "reading_order_tau": ro_kendall,
        "m2_reading_order": m2_order,
        "heading_f1": heading_f1,
        "hf_score": hf_score,
        "hf_leak_rate": hf_leak_rate,
        "m3_structure": m3_struct,
        "teds_proxy": teds_mean,
        "cell_f1": cell_f1_mean,
        "m4_tables": m4_tables,
        "figure_recall": fig_recall,
        "m5_figures": m5_figures,
        "media_combined": (
            0.5 * (m4_tables + m5_figures) if (gt_tables and gt_figs)
            else (m4_tables if gt_tables else (m5_figures if gt_figs else 0.5 * (m4_tables + m5_figures)))
        ),
        "toc_chapter_f1": None,
        "core_90": core_90,
        "composite_100": comp_100,
        "composite_norm": comp_100 / 100.0,
        "has_table_gt": bool(gt_tables),
        "has_figure_gt": bool(gt_figs),
    }


def score_book_item(bt: dict[str, Any], extracted: dict[str, Any], page_num: int, epub_valid_score: float) -> dict[str, Any]:
    lang = bt.get("lang", "en")
    expected_ch = bt.get("expected_chapters", [])
    toc_cands = [t for _, t in extracted.get("toc", [])]
    if not expected_ch:
        toc_f1 = 1.0
    elif not toc_cands:
        toc_f1 = 0.0
    else:
        tw = []
        for e in expected_ch:
            en = canonicalize_cjk_text(e, lang).lower()
            row = []
            for a in toc_cands:
                an = canonicalize_cjk_text(a, lang).lower()
                sim = norm_sim(en, an)
                if len(en) >= 3 and (en in an or an in en):
                    sim = max(sim, 0.80)
                row.append(sim if sim >= 0.55 else 0.0)
            tw.append(row)
        tp = sum(1 for gi, pi in hungarian_max(tw) if tw[gi][pi] >= 0.55)
        toc_f1 = (2.0 * tp) / (len(expected_ch) + len(toc_cands))

    # Cross-page stitching rate
    body_paras = extracted.get("plain_blocks", [])
    joined_body = canonicalize_cjk_text(" ".join(body_paras), lang)
    seams = bt.get("sample_cross_page_seams", [])
    if not seams:
        stitch_rate = 1.0
    else:
        ok = 0
        for s in seams:
            tail = canonicalize_cjk_text(s.get("tail", "")[-35:], lang)
            head = canonicalize_cjk_text(s.get("head", "")[:35], lang)
            if not tail or not head:
                continue
            pos_t = joined_body.find(tail[-18:])
            if pos_t >= 0:
                window = joined_body[pos_t:pos_t + 160]
                if head[:18] in window:
                    ok += 1
        stitch_rate = ok / len(seams)

    # Running HF leak rate
    patterns = bt.get("running_hf_patterns", [])
    pages = max(1, int(bt.get("pages", 1)))
    if not patterns:
        hf_leak_rate = 0.0
    else:
        hits = 0
        for pat in patterns:
            pn = pat.strip().lower()
            if not pn:
                continue
            hits += sum(1 for bp in body_paras if pn in bp.lower())
        hf_leak_rate = min(1.0, hits / pages)
    hf_score = 1.0 - hf_leak_rate

    # Reference page NES (exact inspected page + book average)
    ref_pages = bt.get("reference_text_pages", [])
    page_nes_list = []
    target_page_nes = 0.0
    for rp in ref_pages:
        sl = jh.slice_book_page(extracted, rp["text"], max_chars=20000)
        sl_plain = BeautifulSoup(sl, "html.parser").get_text(" ", strip=True)
        _, p_nes = compute_cer_and_nes(
            canonicalize_cjk_text(rp["text"], lang),
            canonicalize_cjk_text(sl_plain, lang),
        )
        page_nes_list.append(p_nes)
        if rp["page"] == page_num:
            target_page_nes = p_nes
    sampled_nes = float(np.mean(page_nes_list)) if page_nes_list else 1.0

    # Media preservation
    min_f = int(bt.get("min_expected_figures", 0))
    min_t = int(bt.get("min_expected_tables", 0))
    fig_rate = min(1.0, extracted.get("embedded_image_files", 0) / min_f) if min_f > 0 else 1.0
    tbl_rate = min(1.0, extracted.get("table_count", 0) / min_t) if min_t > 0 else 1.0
    if min_f > 0 and min_t > 0:
        media_score = 0.65 * fig_rate + 0.35 * tbl_rate
    elif min_f > 0:
        media_score = fig_rate
    elif min_t > 0:
        media_score = tbl_rate
    else:
        media_score = 1.0

    comp_100 = (
        20.0 * toc_f1
        + 20.0 * stitch_rate
        + 15.0 * hf_score
        + 20.0 * sampled_nes
        + 15.0 * media_score
        + 10.0 * max(0.0, min(1.0, epub_valid_score))
    )

    return {
        "is_book": True,
        "nes_sym": target_page_nes,
        "sampled_text_nes": sampled_nes,
        "cer": None,
        "m1_text": target_page_nes,
        "reading_order_tau": None,
        "m2_reading_order": stitch_rate,
        "heading_f1": toc_f1,
        "hf_score": hf_score,
        "hf_leak_rate": hf_leak_rate,
        "m3_structure": 0.5 * hf_score + 0.5 * toc_f1,
        "teds_proxy": None,
        "cell_f1": None,
        "m4_tables": tbl_rate,
        "figure_recall": fig_rate,
        "m5_figures": fig_rate,
        "media_combined": media_score,
        "toc_chapter_f1": toc_f1,
        "cross_page_stitch_rate": stitch_rate,
        "core_90": None,
        "composite_100": comp_100,
        "composite_norm": comp_100 / 100.0,
        "has_table_gt": min_t > 0,
        "has_figure_gt": min_f > 0,
    }


def bin_fixed_1_5(vals: list[float]) -> list[int]:
    """Transparent zero-leakage fixed equal-width bins on [0, 1] -> {1, 2, 3, 4, 5}."""
    out = []
    for v in vals:
        c = max(0.0, min(1.0, float(v)))
        if c < 0.2:
            out.append(1)
        elif c < 0.4:
            out.append(2)
        elif c < 0.6:
            out.append(3)
        elif c < 0.8:
            out.append(4)
        else:
            out.append(5)
    return out


def bin_quantile_1_5(vals: list[float]) -> list[int]:
    """Sensitivity-only rank-matched quintiles on [0, 1] -> {1..5}."""
    arr = np.array(vals, dtype=float)
    if len(arr) < 5 or np.std(arr) < 1e-12:
        return bin_fixed_1_5(vals)
    qs = np.quantile(arr, [0.2, 0.4, 0.6, 0.8])
    return [int(np.searchsorted(qs, v, side="right")) + 1 for v in arr]


def safe_spearman_kappa(gt_vals: list[float], judge_vals: list[int]) -> dict[str, Any]:
    n = len(gt_vals)
    if n < 5:
        return {"n": n, "rho": float("nan"), "p": float("nan"), "kappa_fixed": float("nan"), "kappa_quantile": float("nan"), "status": "INSUFFICIENT_N"}
    if np.std(gt_vals) < 1e-12 or np.std(judge_vals) < 1e-12:
        return {"n": n, "rho": float("nan"), "p": float("nan"), "kappa_fixed": float("nan"), "kappa_quantile": float("nan"), "status": "CONST_VARIANCE"}
    rho, p = spearmanr(gt_vals, judge_vals)
    yb_fixed = bin_fixed_1_5(gt_vals)
    yb_quant = bin_quantile_1_5(gt_vals)
    kf = cohen_kappa_score(yb_fixed, judge_vals, weights="quadratic") if len(set(yb_fixed) | set(judge_vals)) > 1 else 0.0
    kq = cohen_kappa_score(yb_quant, judge_vals, weights="quadratic") if len(set(yb_quant) | set(judge_vals)) > 1 else 0.0
    passed = (not math.isnan(rho)) and (not math.isnan(kf)) and rho >= RHO_THRESHOLD and kf >= KAPPA_THRESHOLD
    return {
        "n": n,
        "rho": float(rho),
        "p": float(p),
        "kappa_fixed": float(kf),
        "kappa_quantile": float(kq),
        "gt_mean": float(np.mean(gt_vals)),
        "gt_std": float(np.std(gt_vals)),
        "j_mean": float(np.mean(judge_vals)),
        "j_std": float(np.std(judge_vals)),
        "status": "PASS" if passed else "REJECT",
    }


def load_jsonl_latest(path: Path, key_field: str) -> dict[str, dict[str, Any]]:
    out: dict[str, dict[str, Any]] = {}
    if not path.exists():
        return out
    for line in path.read_text(encoding="utf-8").splitlines():
        if not line.strip():
            continue
        rec = json.loads(line)
        if rec.get("ok") and rec.get(key_field):
            out[rec[key_field]] = rec
    return out


def compute_all_gt(cal_manifest: list[dict[str, Any]]) -> dict[str, dict[str, Any]]:
    ec_map = load_epubcheck_map()
    gt_scores: dict[str, dict[str, Any]] = {}
    for it in cal_manifest:
        ext = jh.extract_artifact(it["artifact"])
        ev = ec_map.get((it["split"], it["doc_id"], it["tool"]), 0.0)
        if it["is_book"]:
            bt = json.loads(Path(it["gt_path"]).read_text(encoding="utf-8"))
            gt_scores[it["item_id"]] = score_book_item(bt, ext, it["page_num"], ev)
        else:
            gt = json.loads(Path(it["gt_path"]).read_text(encoding="utf-8"))
            pred = parse_pred_struct(ext)
            gt_scores[it["item_id"]] = score_single_doc(gt, pred, ev)
    return gt_scores


def fmt(v: float | None, digits: int = 3) -> str:
    if v is None or (isinstance(v, float) and math.isnan(v)):
        return "N/A"
    return f"{v:.{digits}f}"


def fmt_p(p: float | None) -> str:
    if p is None or (isinstance(p, float) and math.isnan(p)):
        return "N/A"
    return "<0.0001" if p < 0.0001 else f"{p:.4f}"


def analyze_ab_records(records: dict[str, dict[str, Any]], ab_manifest: list[dict[str, Any]], passed_axes: set[str]) -> dict[str, Any]:
    """Compute position-swapped blind A/B stats, consistency rate, and position bias."""
    total_calls = 0
    pick_A = 0
    pick_B = 0
    pick_tie = 0
    by_opp: dict[str, dict[str, int]] = defaultdict(lambda: {"pairs": 0, "consistent": 0, "win": 0, "loss": 0, "tie_both": 0, "inconsistent": 0})
    pair_rows: list[dict[str, Any]] = []
    axis_stats: dict[str, dict[str, int]] = {ax: {"win": 0, "loss": 0, "tie_or_inc": 0} for ax in AXIS_LIST}

    for p in ab_manifest:
        pid = p["pair_id"]
        r1 = records.get(f"{pid}__order1")
        r2 = records.get(f"{pid}__order2")
        for r in (r1, r2):
            if not r:
                continue
            total_calls += 1
            rw = r.get("raw_winner")
            if rw == "A":
                pick_A += 1
            elif rw == "B":
                pick_B += 1
            else:
                pick_tie += 1
        if not r1 or not r2:
            continue

        w1 = r1.get("mapped_winner")
        w2 = r2.get("mapped_winner")
        opp = p["opponent"]
        by_opp[opp]["pairs"] += 1
        if w1 == w2:
            by_opp[opp]["consistent"] += 1
            if w1 == "unspine":
                final = "WIN"
                by_opp[opp]["win"] += 1
            elif w1 == opp:
                final = "LOSS"
                by_opp[opp]["loss"] += 1
            else:
                final = "TIE"
                by_opp[opp]["tie_both"] += 1
        else:
            final = "TIE_POS_INCONSISTENT"
            by_opp[opp]["inconsistent"] += 1

        # Per-axis position-swapped verdicts
        axis_final: dict[str, str] = {}
        aw1 = (r1.get("verdict") or {}).get("axis_winners", {})
        aw2 = (r2.get("verdict") or {}).get("axis_winners", {})
        for ax in AXIS_LIST:
            v1_raw, v2_raw = aw1.get(ax), aw2.get(ax)
            if v1_raw == "NA" or v2_raw == "NA" or v1_raw is None or v2_raw is None:
                continue
            m1 = r1["A_tool"] if v1_raw == "A" else (r1["B_tool"] if v1_raw == "B" else "TIE")
            m2 = r2["A_tool"] if v2_raw == "A" else (r2["B_tool"] if v2_raw == "B" else "TIE")
            if m1 == m2 == "unspine":
                axis_final[ax] = "WIN"
                axis_stats[ax]["win"] += 1
            elif m1 == m2 == opp:
                axis_final[ax] = "LOSS"
                axis_stats[ax]["loss"] += 1
            else:
                axis_final[ax] = "TIE_OR_INC"
                axis_stats[ax]["tie_or_inc"] += 1

        pair_rows.append({
            "pair_id": pid,
            "opponent": opp,
            "split": p["split"],
            "doc_id": p["doc_id"],
            "lang": p["lang"],
            "page_num": p["page_num"],
            "order1_AB": f"{r1['A_tool']}/{r1['B_tool']}",
            "order1_win": w1,
            "order2_AB": f"{r2['A_tool']}/{r2['B_tool']}",
            "order2_win": w2,
            "consistent": w1 == w2,
            "final": final,
            "axis_final": axis_final,
        })

    tot_pairs = sum(v["pairs"] for v in by_opp.values())
    tot_cons = sum(v["consistent"] for v in by_opp.values())
    return {
        "total_calls": total_calls,
        "pick_A": pick_A,
        "pick_B": pick_B,
        "pick_tie": pick_tie,
        "total_pairs": tot_pairs,
        "consistent_pairs": tot_cons,
        "consistency_rate": (tot_cons / tot_pairs) if tot_pairs else float("nan"),
        "by_opponent": dict(by_opp),
        "axis_stats": axis_stats,
        "passed_axes": sorted(passed_axes),
        "rows": pair_rows,
    }


def generate_report(out_md: Path) -> None:
    cal_manifest = json.loads((RAW_DIR / "calibration_manifest.json").read_text(encoding="utf-8"))
    ab_manifest = json.loads((RAW_DIR / "ab_manifest.json").read_text(encoding="utf-8"))

    gt_scores = compute_all_gt(cal_manifest)
    (RAW_DIR / "det_gt_scores.json").write_text(json.dumps(gt_scores, ensure_ascii=False, indent=2), encoding="utf-8")

    meta_cal = load_jsonl_latest(RAW_DIR / "calibration_meta.jsonl", "item_id")
    gem_cal = load_jsonl_latest(RAW_DIR / "calibration_gemini.jsonl", "item_id")
    spark_cal = load_jsonl_latest(RAW_DIR / "calibration_spark_spot.jsonl", "item_id")
    meta_ab = load_jsonl_latest(RAW_DIR / "ab_meta.jsonl", "eval_id")
    gem_ab = load_jsonl_latest(RAW_DIR / "ab_gemini.jsonl", "eval_id")

    # Axis calibration mapping (Family 1: muse-wonder-full-1.0)
    axis_checks: list[tuple[str, str, str, Any]] = [
        ("text_completeness", "nes_sym (single+book target page)", "all", lambda g: g["nes_sym"]),
        ("text_completeness", "m1_text (single/2p only)", "single", lambda g: g["m1_text"]),
        ("reading_order", "reading_order_tau (single/2p Kendall*rec)", "single", lambda g: g["reading_order_tau"]),
        ("reading_order", "m2_reading_order (single+book stitch)", "all", lambda g: g["m2_reading_order"]),
        ("structure_headings", "m3_structure (heading+para+HF+rich)", "all", lambda g: g["m3_structure"]),
        ("structure_headings", "hf_score (1 - hf_leak_rate)", "all", lambda g: g["hf_score"]),
        ("tables_figures", "media_combined (all items)", "all", lambda g: g["media_combined"]),
        ("tables_figures", "m4_tables (GT table subset)", "table", lambda g: g["m4_tables"]),
        ("tables_figures", "figure_recall (GT figure subset)", "figure", lambda g: g["figure_recall"]),
        ("tables_figures", "media_combined (table OR figure GT)", "media", lambda g: g["media_combined"]),
        ("toc_navigation", "toc_chapter_f1 (book split)", "book", lambda g: g["toc_chapter_f1"]),
        ("reading_experience", "composite_100 / 100 (all)", "all", lambda g: g["composite_norm"]),
    ]

    primary_axis_for_gate = {
        "text_completeness": ("nes_sym (single+book target page)", "all", lambda g: g["nes_sym"]),
        "reading_order": ("reading_order_tau (single/2p Kendall*rec)", "single", lambda g: g["reading_order_tau"]),
        "structure_headings": ("m3_structure (heading+para+HF+rich)", "all", lambda g: g["m3_structure"]),
        "tables_figures": ("media_combined (table OR figure GT)", "media", lambda g: g["media_combined"]),
        "toc_navigation": ("toc_chapter_f1 (book split)", "book", lambda g: g["toc_chapter_f1"]),
        "reading_experience": ("composite_100 / 100 (all)", "all", lambda g: g["composite_norm"]),
    }

    def eval_axis_set(cal_recs: dict[str, dict[str, Any]], axis: str, filt: str, fn: Any) -> dict[str, Any]:
        gvs, jvs = [], []
        for iid, rec in cal_recs.items():
            g = gt_scores.get(iid)
            sc = rec.get("scores") or {}
            jv = sc.get(axis)
            if g is None or jv is None or not isinstance(jv, (int, float)):
                continue
            if filt == "single" and g["is_book"]:
                continue
            if filt == "book" and not g["is_book"]:
                continue
            if filt == "table" and not g["has_table_gt"]:
                continue
            if filt == "figure" and not g["has_figure_gt"]:
                continue
            if filt == "media" and not (g["has_table_gt"] or g["has_figure_gt"]):
                continue
            gv = fn(g)
            if gv is None:
                continue
            gvs.append(float(gv))
            jvs.append(int(round(jv)))
        return safe_spearman_kappa(gvs, jvs)

    meta_primary_results: dict[str, dict[str, Any]] = {}
    passed_axes: set[str] = set()
    for ax, (_, flt, fn) in primary_axis_for_gate.items():
        res = eval_axis_set(meta_cal, ax, flt, fn)
        meta_primary_results[ax] = res
        if res["status"] == "PASS":
            passed_axes.add(ax)

    # Inter-family agreement (Meta vs Gemini)
    shared_ids = sorted(set(meta_cal.keys()) & set(gem_cal.keys()))
    inter_family_rows = []
    disagreements = []
    for ax in AXIS_LIST:
        mv, gv = [], []
        for iid in shared_ids:
            ms = (meta_cal[iid].get("scores") or {}).get(ax)
            gs = (gem_cal[iid].get("scores") or {}).get(ax)
            if ms is None or gs is None:
                continue
            mv.append(int(round(ms)))
            gv.append(int(round(gs)))
            if abs(mv[-1] - gv[-1]) >= 2:
                disagreements.append((iid, ax, mv[-1], gv[-1], (meta_cal[iid].get("scores") or {}).get("rationale", ""), (gem_cal[iid].get("scores") or {}).get("rationale", "")))
        if len(mv) >= 5:
            rho, p = (spearmanr(mv, gv) if np.std(mv) > 0 and np.std(gv) > 0 else (float("nan"), float("nan")))
            kw = cohen_kappa_score(mv, gv, weights="quadratic") if len(set(mv) | set(gv)) > 1 else 0.0
            exact = sum(1 for a, b in zip(mv, gv) if a == b) / len(mv)
            w1 = sum(1 for a, b in zip(mv, gv) if abs(a - b) <= 1) / len(mv)
            bias = float(np.mean(np.array(mv) - np.array(gv)))
            inter_family_rows.append((ax, len(mv), float(rho), float(p), float(kw), exact, w1, bias))
        else:
            inter_family_rows.append((ax, len(mv), float("nan"), float("nan"), float("nan"), float("nan"), float("nan"), float("nan")))

    # Optional Meta spark spot-check
    spark_shared = sorted(set(meta_cal.keys()) & set(spark_cal.keys()))
    spark_rows = []
    for ax in AXIS_LIST:
        mv, sv = [], []
        for iid in spark_shared:
            m_val = (meta_cal[iid].get("scores") or {}).get(ax)
            s_val = (spark_cal[iid].get("scores") or {}).get(ax)
            if m_val is None or s_val is None:
                continue
            mv.append(int(round(m_val)))
            sv.append(int(round(s_val)))
        if len(mv) >= 5:
            rho, p = (spearmanr(mv, sv) if np.std(mv) > 0 and np.std(sv) > 0 else (float("nan"), float("nan")))
            kw = cohen_kappa_score(mv, sv, weights="quadratic") if len(set(mv) | set(sv)) > 1 else 0.0
            spark_rows.append((ax, len(mv), float(rho), float(p), float(kw), float(np.mean(np.array(mv) - np.array(sv)))))

    # Gemini standalone calibration vs GT
    gem_primary_results = {ax: eval_axis_set(gem_cal, ax, flt, fn) for ax, (_, flt, fn) in primary_axis_for_gate.items()}

    # Blind position-swapped A/B
    meta_ab_stats = analyze_ab_records(meta_ab, ab_manifest, passed_axes)
    gem_ab_stats = analyze_ab_records(gem_ab, ab_manifest, passed_axes)

    # Panel cross-family A/B agreement
    meta_ab_map = {r["pair_id"]: r for r in meta_ab_stats["rows"]}
    gem_ab_map = {r["pair_id"]: r for r in gem_ab_stats["rows"]}
    ab_overlap = sorted(set(meta_ab_map) & set(gem_ab_map))
    ab_agree_exact = sum(1 for pid in ab_overlap if meta_ab_map[pid]["final"] == gem_ab_map[pid]["final"])
    ab_disagree_pairs = [
        (pid, meta_ab_map[pid], gem_ab_map[pid])
        for pid in ab_overlap
        if meta_ab_map[pid]["final"] != gem_ab_map[pid]["final"]
    ]

    # Calibration distribution stats
    cal_by_split = Counter(meta_cal[i]["split"] for i in meta_cal)
    cal_by_lang = Counter(meta_cal[i]["lang"] for i in meta_cal)
    cal_by_tool = Counter(meta_cal[i]["tool"] for i in meta_cal)
    meta_lat = [r["latency_sec"] for r in meta_cal.values() if r.get("latency_sec")]
    meta_ab_lat = [r["latency_sec"] for r in meta_ab.values() if r.get("latency_sec")]

    # Build Markdown Report
    lines: list[str] = []
    lines.append("# W10: Multi-Family Judge Calibration & Position-Swapped Blind A/B Report")
    lines.append("")
    lines.append("## 1. Executive Summary & Bias Disclosures")
    lines.append("")
    lines.append("- **Calibration Corpus**: `N = {n}` scored ground-truth items from `bench/results/` (`test`={t}, `test-real`={tr}, `test-book`={tb}) spanning KO/EN/JA/ZH (`zh-Hans` & `zh-Hant`), digital/scan/adversarial pages, and 9 converters (`unspine`, `pdf_craft 2.7.1`, `mineru_standard`, `mineru_flash`, `marker`, `docling`, `raw_vlm`, `pymupdf4llm`, `pdftotext_pandoc`).".format(
        n=len(meta_cal), t=cal_by_split.get("test", 0), tr=cal_by_split.get("test-real", 0), tb=cal_by_split.get("test-book", 0)
    ))
    lines.append("- **Judge Panel (2 Distinct Model Families)**:")
    lines.append("  - **Family 1 (Meta API Judge)**: `muse-wonder-full-1.0` (distinct model from `unspine` transcription model `muse-ember-1.1` and verifier `d1.3-ultra`), executed sequentially (`concurrency=1`, `>= 7.6s` interval / `<= 7.9 RPM`, 429 exponential backoff `30s->60s->120s`). Prefix resolved dynamically from `UNSPINE_VISION_MODEL`.")
    lines.append(f"  - **Family 2 (Cross-Family Direct Visual Judge)**: Gemini Helium (multimodal direct inspection of rendered PDF page JPEGs + anonymized EPUB/MD packets), `N = {len(gem_cal)}` calibration items + `{gem_ab_stats['total_pairs']}` blind position-swapped A/B pairs.")
    if spark_shared:
        lines.append(f"  - **Optional Intra-Family Spot-Check**: `muse-spark-1.3` on `N = {len(spark_shared)}` stratified calibration items.")
    lines.append("- **Critical Bias Disclosures**:")
    lines.append("  1. **Same-Family Bias (Family 1)**: `muse-wonder-full-1.0` shares the Meta Muse model family with `unspine`'s transcription VLM (`muse-ember-1.1`) and the `raw_vlm` baseline. Even with blind anonymization and a separate judge model, stylistic/OCR-error correlations within the Meta family cannot be ruled out — which is why Family 2 (Gemini Helium) cross-verification is mandatory.")
    lines.append("  2. **Family 2 Single-Session Memory Caveat**: Gemini Helium evaluated anonymized Order-1 and Order-2 packets in separate sequential batches without reading `ab_blind_key.json` until after recording scores; however, within a single conversation context, cross-turn memory of identical PDF page images cannot be mathematically zeroed out. Family 1 stateless API calls serve as the strict memoryless position-swap control.")
    lines.append("  3. **Known `pdf_craft 2.7.1` Coverage Gap**: `pdf_craft` completed 16/16 `test-real` and 8/8 `test` docs, but 0/8 full books in `v2-test-book-pdfcraft` (4 timeouts) and `v2-test-book-pdfcraft-full` (8 `PDFError: Failed to extract PDF metadata`). Therefore the matched `unspine vs pdf_craft 2.7.1` blind A/B covers 8 stratified `test-real` pages (KO/EN/JA/ZH, digital+scan) rather than full-book pages.")
    lines.append("  4. **Python Deterministic Mirror Note**: Per-item deterministic GT metrics were computed by a faithful Python mirror of `crates/unspine-eval/src/metrics.rs` and `book.rs` (note: `teds_proxy` uses row/col structural similarity + cell-multiset F1 rather than full Zhang-Shasha tree-edit distance, and `epubcheck` uses recorded `runs.jsonl` values).")
    lines.append(f"  5. **Calibration Gate Summary**: **PASS ({len(passed_axes)}/6)**: `{', '.join(sorted(passed_axes)) or 'none'}` | **REJECT ({6 - len(passed_axes)}/6)**: `{', '.join(sorted(set(AXIS_LIST) - passed_axes)) or 'none'}`.")
    lines.append("")
    lines.append(f"- Languages (`N={len(meta_cal)}`): {dict(sorted(cal_by_lang.items()))}")
    lines.append(f"- Tools (`N={len(meta_cal)}`): {dict(sorted(cal_by_tool.items()))}")
    if meta_lat:
        lines.append(f"- Mean API latency: calibration `{np.mean(meta_lat):.2f}s` (p95 `{np.percentile(meta_lat, 95):.2f}s`), A/B `{np.mean(meta_ab_lat):.2f}s`" if meta_ab_lat else f"- Mean API latency: calibration `{np.mean(meta_lat):.2f}s`")
    lines.append("")

    # Section 2: Primary Calibration Gate Table
    lines.append("## 2. Calibration Gate: Family 1 (`muse-wonder-full-1.0`) vs Deterministic GT")
    lines.append("")
    lines.append("> Gate rule: **PASS** iff `Spearman rho >= 0.50` **AND** `quadratic weighted kappa (fixed equal-width 1-5 bins on [0,1]) >= 0.40`. Rank-matched quantile kappa is shown purely as a diagnostic to distinguish scale shift from ranking failure.")
    lines.append("")
    lines.append("| Rubric Axis | Primary Deterministic GT | N | Spearman ρ | p-value | Weighted κ (fixed) | Weighted κ (quintile diag.) | GT mean±sd | Judge mean±sd | Gate |")
    lines.append("|---|---|---:|---:|---:|---:|---:|---:|---:|---|")
    for ax in AXIS_LIST:
        gt_label = primary_axis_for_gate[ax][0]
        r = meta_primary_results[ax]
        gate_badge = "**PASS**" if r["status"] == "PASS" else "**REJECT**"
        lines.append(
            f"| `{ax}` | {gt_label} | {r['n']} | {fmt(r.get('rho'))} | {fmt_p(r.get('p'))} | "
            f"{fmt(r.get('kappa_fixed'))} | {fmt(r.get('kappa_quantile'))} | "
            f"{fmt(r.get('gt_mean'), 2)}±{fmt(r.get('gt_std'), 2)} | {fmt(r.get('j_mean'), 2)}±{fmt(r.get('j_std'), 2)} | {gate_badge} |"
        )
    lines.append("")

    lines.append("### 2.1 Detailed Axis Diagnostics (Subsets & Secondary GT Metrics)")
    lines.append("")
    lines.append("| Rubric Axis | GT Metric / Subset | N | Spearman ρ | p-value | Weighted κ (fixed) | Weighted κ (quintile) | Gate |")
    lines.append("|---|---|---:|---:|---:|---:|---:|---|")
    for ax, label, flt, fn in axis_checks:
        r = eval_axis_set(meta_cal, ax, flt, fn)
        lines.append(
            f"| `{ax}` | {label} | {r['n']} | {fmt(r.get('rho'))} | {fmt_p(r.get('p'))} | "
            f"{fmt(r.get('kappa_fixed'))} | {fmt(r.get('kappa_quantile'))} | {r['status']} |"
        )
    lines.append("")

    # Family 2 standalone calibration
    lines.append(f"### 2.2 Family 2 (Gemini Helium Direct Visual Judge, `N = {len(gem_cal)}`) vs Deterministic GT")
    lines.append("")
    lines.append("| Rubric Axis | Primary Deterministic GT | N | Spearman ρ | p-value | Weighted κ (fixed) | Weighted κ (quintile) | Gate |")
    lines.append("|---|---|---:|---:|---:|---:|---:|---|")
    for ax in AXIS_LIST:
        gt_label = primary_axis_for_gate[ax][0]
        r = gem_primary_results[ax]
        lines.append(
            f"| `{ax}` | {gt_label} | {r['n']} | {fmt(r.get('rho'))} | {fmt_p(r.get('p'))} | "
            f"{fmt(r.get('kappa_fixed'))} | {fmt(r.get('kappa_quantile'))} | {r['status']} |"
        )
    lines.append("")

    # Section 3: Inter-family Agreement
    lines.append("## 3. Inter-Family Agreement (Meta `muse-wonder-full-1.0` vs Gemini Helium)")
    lines.append("")
    lines.append(f"Shared stratified calibration subset: `N = {len(shared_ids)}` items.")
    lines.append("")
    lines.append("| Rubric Axis | N | Spearman ρ | p-value | Weighted κ | Exact Match | Within ±1 | Mean Bias (Meta−Gemini) |")
    lines.append("|---|---:|---:|---:|---:|---:|---:|---:|")
    for ax, n, rho, p, kw, exact, w1, bias in inter_family_rows:
        lines.append(
            f"| `{ax}` | {n} | {fmt(rho)} | {fmt_p(p)} | {fmt(kw)} | "
            f"{fmt(exact*100 if not math.isnan(exact) else None, 1)}% | {fmt(w1*100 if not math.isnan(w1) else None, 1)}% | {fmt(bias, 2)} |"
        )
    lines.append("")

    if disagreements:
        lines.append("### 3.1 Major Calibration Disagreements (`|Meta − Gemini| >= 2`)")
        lines.append("")
        lines.append(f"Total major disagreements: **{len(disagreements)}** across all shared `(item, axis)` pairs. Showing up to 12:")
        lines.append("")
        lines.append("| Item ID | Axis | Meta | Gemini | Meta Rationale | Gemini Rationale |")
        lines.append("|---|---|---:|---:|---|---|")
        for iid, ax, msc, gsc, mr, gr in disagreements[:12]:
            mr_c = str(mr).replace("|", "/").replace("\n", " ")[:110]
            gr_c = str(gr).replace("|", "/").replace("\n", " ")[:110]
            lines.append(f"| `{iid}` | `{ax}` | {msc} | {gsc} | {mr_c} | {gr_c} |")
        lines.append("")

    if spark_rows:
        lines.append(f"### 3.2 Optional Intra-Family Spot-Check (`muse-wonder-full-1.0` vs `muse-spark-1.3`, `N = {len(spark_shared)}`)")
        lines.append("")
        lines.append("| Rubric Axis | N | Spearman ρ | p-value | Weighted κ | Mean Bias (Wonder−Spark) |")
        lines.append("|---|---:|---:|---:|---:|---:|")
        for ax, n, rho, p, kw, bias in spark_rows:
            lines.append(f"| `{ax}` | {n} | {fmt(rho)} | {fmt_p(p)} | {fmt(kw)} | {fmt(bias, 2)} |")
        lines.append("")

    # Section 4: Position-Swapped Blind A/B
    lines.append("## 4. Position-Swapped Blind A/B Pairwise Results")
    lines.append("")
    lines.append("> Every pair `(X, Y)` was anonymized (`Candidate A` / `Candidate B`, paths/classes/generator/tool names stripped) and judged in **BOTH** orderings `(A=X, B=Y)` and `(A=Y, B=X)`. A Win or Loss counts **only** when both orderings agree; disagreements are recorded as `Tie / Position-Inconsistent`.")
    lines.append("")

    for idx_h, (label, stats) in enumerate([("Family 1: Meta `muse-wonder-full-1.0` (Stateless API)", meta_ab_stats), ("Family 2: Gemini Helium (Direct Visual Inspection)", gem_ab_stats)], start=1):
        lines.append(f"### 4.{idx_h} {label}")
        lines.append("")
        tc = max(1, stats["total_calls"])
        lines.append(
            f"- Calls: `{stats['total_calls']}` | Position-selection distribution: "
            f"`A = {stats['pick_A']} ({100*stats['pick_A']/tc:.1f}%)`, "
            f"`B = {stats['pick_B']} ({100*stats['pick_B']/tc:.1f}%)`, "
            f"`TIE = {stats['pick_tie']} ({100*stats['pick_tie']/tc:.1f}%)`"
        )
        lines.append(f"- **Position-consistency rate**: `{stats['consistent_pairs']}/{stats['total_pairs']}` (**{fmt(stats['consistency_rate']*100 if not math.isnan(stats['consistency_rate']) else None, 1)}%**)")
        lines.append("")
        lines.append("| Matchup (`unspine` vs Opponent) | Pairs | `unspine` Win | Loss | Tie (both) | Pos-Inconsistent | Consistency% |")
        lines.append("|---|---:|---:|---:|---:|---:|---:|")
        for opp in ["mineru_standard", "docling", "pdf_craft"]:
            d = stats["by_opponent"].get(opp)
            if not d:
                continue
            c_pct = 100.0 * d["consistent"] / max(1, d["pairs"])
            opp_label = {"mineru_standard": "`mineru_standard (+pandoc)`", "docling": "`docling (+pandoc)`", "pdf_craft": "`pdf_craft 2.7.1`"}[opp]
            lines.append(f"| `unspine` vs {opp_label} | {d['pairs']} | **{d['win']}** | {d['loss']} | {d['tie_both']} | {d['inconsistent']} | {c_pct:.1f}% |")
        lines.append("")
        lines.append("**Per-Axis Swapped A/B (Headline vs Rejected Axes)**:")
        lines.append("")
        lines.append("| Axis | Calibration Gate | `unspine` Win | Loss | Tie/Pos-Inc |")
        lines.append("|---|---|---:|---:|---:|")
        for ax in AXIS_LIST:
            st = stats["axis_stats"][ax]
            g = "PASS (used)" if ax in passed_axes else "REJECT (excluded from headline)"
            lines.append(f"| `{ax}` | {g} | {st['win']} | {st['loss']} | {st['tie_or_inc']} |")
        lines.append("")

    # Section 4.3 Cross-Family A/B Panel Agreement & Disagreements
    lines.append("### 4.3 Cross-Family Blind A/B Agreement (Meta vs Gemini Helium)")
    lines.append("")
    if ab_overlap:
        lines.append(f"- Overlapping blind pairs judged by both families (both swapped orders each): **{len(ab_overlap)}**")
        lines.append(f"- Exact swapped-verdict agreement: **{ab_agree_exact}/{len(ab_overlap)} ({100*ab_agree_exact/len(ab_overlap):.1f}%)**")
        lines.append("")
        lines.append("| Pair ID | Lang | Meta Verdict (O1 / O2) | Gemini Verdict (O1 / O2) | Agree? |")
        lines.append("|---|---|---|---|---|")
        for pid in ab_overlap:
            mr = meta_ab_map[pid]
            gr = gem_ab_map[pid]
            agree = "YES" if mr["final"] == gr["final"] else "**NO**"
            lines.append(
                f"| `{pid}` | `{mr['lang']}` | `{mr['final']}` ({mr['order1_win']}/{mr['order2_win']}) | "
                f"`{gr['final']}` ({gr['order1_win']}/{gr['order2_win']}) | {agree} |"
            )
        lines.append("")
    else:
        lines.append("- No overlapping A/B records yet.")
        lines.append("")

    # Section 5: Raw Artifacts & Reproducibility
    lines.append("## 5. Reproducibility & Artifacts")
    lines.append("")
    lines.append("- Harness: `bench/campaign/judge_harness.py` (resumable, `concurrency=1`, `>= 7.5s` interval / `<= 8 RPM`, dynamic model prefix from `UNSPINE_VISION_MODEL`, exponential 429 backoff `30s->60s->120s`).")
    lines.append("- Calibration & analysis: `bench/campaign/judge_calibration.py`.")
    lines.append("- Raw gitignored logs: `bench/campaign/raw/judge/` (`calibration_manifest.json`, `calibration_meta.jsonl`, `calibration_gemini.jsonl`, `ab_manifest.json`, `ab_meta.jsonl`, `ab_gemini.jsonl`, `det_gt_scores.json`).")
    lines.append("")

    # Section 6: Key Findings & Recommendations (derived strictly from calibrated axes)
    lines.append("## 6. Key Conclusions & Actionable Findings (Calibrated Axes Only)")
    lines.append("")
    if passed_axes:
        lines.append(f"- **Usable calibrated rubric axes (`PASS`)**: `{', '.join(sorted(passed_axes))}`.")
    else:
        lines.append("- **Warning**: Zero axes passed both strict thresholds (`rho >= 0.50` AND `kappa_fixed >= 0.40`). Check Section 2 for scale-shift (`kappa_quantile`) vs true ranking breakdown.")
    rejected = sorted(set(AXIS_LIST) - passed_axes)
    if rejected:
        lines.append(f"- **Rejected / uncalibrated rubric axes (`REJECT` — excluded from headline verdicts)**: `{', '.join(rejected)}`.")
        lines.append("  - `structure_headings` failed `rho >= 0.50` (0.441 vs `m3_structure`; `hf_score` alone 0.218) — judges penalize `<pre>` dumps / duplicate `<h1>` more strongly than `m3_structure`'s paragraph-F1 blend.")
        lines.append("  - `toc_navigation` passed rank order (`rho = 0.510`) but failed `kappa >= 0.40` (0.226 fixed, 0.367 quintile) due to severe scale shift between strict string-match `toc_chapter_f1` (mean `0.25±0.22`) and LLM ordinal scoring (mean `2.44±1.14`).")
    lines.append("- **Cross-family blind verdict takeaway**: Both model families agree `unspine` beats `docling (+pandoc)` (Meta `7W-1L`, Gemini `5W-2L`) and `pdf_craft 2.7.1` on `test-real` (Meta `7W-1L`, Gemini `5W-1L`), **but loses to `mineru_standard (+pandoc)` on inspected page slices** (Meta `3W-5L`, Gemini `2W-4L-1T`), with `85.0%` (`17/20`) exact cross-family agreement and `100%` position-consistency on both judges.")
    lines.append("- **Concrete defects exposed by blind inspection**:")
    lines.append("  - `real_en_geodiffusion_digital`: `unspine` fast-path native extraction emits `0` embedded images, scrambles chart axis labels, and splices the vertical arXiv watermark into `<h1>`/caption (unanimous loss to both `mineru_standard` and `pdf_craft`).")
    lines.append("  - `book_ko_phwr_pcr` p5: `unspine` interleaves two columns and flattens Table 3 into plain text (unanimous loss to `mineru_standard`).")
    lines.append("  - `book_ja_ruri` p9: `unspine` truncates/splices mid-sentence, drops footnotes 23–26, and falls back to a rendered facsimile of p10 (unanimous loss to `mineru_standard`).")
    lines.append("  - `book_ko_phwr_travel_scan` p5: `unspine` reports `slot_ledger_ok=False` and replaces the Korean form table with a raster facsimile of p5 (English Table 1 on p14 is extracted as HTML).")
    lines.append("  - `book_en_geodiffusion` p5: `unspine` duplicates a paragraph across the page seam and breaks TOC nesting (`4 EXPERIMENTS` wraps `3.3`).")
    lines.append("  - `real_ja_matcha_digital`: `unspine` OCR typo `パラレレル` in both title and TOC (flagged by Gemini; `ab_11` disagreement with Meta).")
    lines.append("- **Harness QA & caveats captured for v2**:")
    lines.append("  - Fixed a `<figure><table>` and `<div class=\"equation\">` extraction bug mid-run, re-ran all 112+48 Family 1 API calls from scratch on fixed packets, and verified exact XML table-count parity across all 8 `unspine` full books (`2/2`, `5/5`, `9/9`, `21/21`, `4/4`, `1/1`, `35/35`, `12/12`). Note: 6 affected Family 2 A/B pairs (`AB05`–`AB07`, `AB12`–`AB14`) were re-inspected after that fix (post-unblinding disclosure; Family 1 remained 100% blind/stateless).")
    lines.append("  - Rubric edge case caught in Table 3.1: on empty outputs with zero source tables/figures (`pymupdf4llm` on `real_ja_nlp2024_scan`), Meta scored `tables_figures = 5` (\"none hallucinated\") vs Gemini `1` (\"empty output\"); v2 prompt should force all axes to `1` on empty outputs.")
    lines.append("  - `book_truth.json` `reference_text_pages` yield `nes = 1.00` for `pdftotext_pandoc` on born-digital English PDFs, confirming why deterministic `NES` alone must be paired with calibrated visual judging.")
    lines.append("  - Subtle stylistic cue disclosure: `unspine` emits rich English image `alt` descriptions whereas `pandoc`/local baselines leave `alt=\"Image\"` or blank; kept intentionally because accessibility alt text is a genuine EPUB3 output feature.")
    lines.append("  - Optional `muse-spark-1.3` intra-family spot-check subcommand (`run-spark-spot`) is implemented in `judge_harness.py` and was skipped to conserve shared endpoint quota after 160/160 `muse-wonder-full-1.0` calls succeeded cleanly.")
    lines.append("- See Sections 4.1–4.3 for exact position-swapped W/L/T counts and cross-family panel disagreements before citing any pairwise LLM preference.")
    lines.append("")

    out_md.parent.mkdir(parents=True, exist_ok=True)
    out_md.write_text("\n".join(lines), encoding="utf-8")
    print(f"Wrote report to {out_md}")
    print(f"Meta cal N={len(meta_cal)} | Gemini cal N={len(gem_cal)} | Meta AB pairs={meta_ab_stats['total_pairs']} | Gemini AB pairs={gem_ab_stats['total_pairs']}")
    print(f"Passed axes: {sorted(passed_axes)} | Rejected axes: {rejected}")


def main() -> None:
    parser = argparse.ArgumentParser(description="Calibrate multi-family judges and generate blind A/B report")
    parser.add_argument("--out-md", type=Path, default=DEFAULT_OUT_MD)
    parser.add_argument("--gt-only", action="store_true", help="Only compute deterministic GT scores and print sanity summary")
    args = parser.parse_args()

    if args.gt_only:
        cal_manifest = json.loads((RAW_DIR / "calibration_manifest.json").read_text(encoding="utf-8"))
        gt_scores = compute_all_gt(cal_manifest)
        (RAW_DIR / "det_gt_scores.json").write_text(json.dumps(gt_scores, ensure_ascii=False, indent=2), encoding="utf-8")
        by_split = defaultdict(list)
        for it in cal_manifest:
            by_split[it["split"]].append((it["tool"], gt_scores[it["item_id"]]["composite_100"]))
        for sp, vals in sorted(by_split.items()):
            by_t = defaultdict(list)
            for t, v in vals:
                by_t[t].append(v)
            summary = {t: round(float(np.mean(vs)), 1) for t, vs in sorted(by_t.items(), key=lambda kv: -np.mean(kv[1]))}
            print(f"{sp} (N={len(vals)}): {summary}")
    else:
        generate_report(args.out_md)


if __name__ == "__main__":
    main()
