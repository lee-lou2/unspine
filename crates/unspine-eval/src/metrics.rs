//! Deterministic CJK-aware evaluation metrics, hard binary assertions, and paired bootstrap CI.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;
use unicode_segmentation::UnicodeSegmentation;
use unspine_core::LangTag;

use crate::adapter::{EvalBlockKind, EvalDoc, GroundTruthDoc, RubyPair};
use crate::teds::{cell_matrix_f1, hungarian_max_weight, teds_score};

static CRIT_TOK_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?x)
        https?://[^\s)\]>」』]+
        | [A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}
        | \[\d+(?:[-,]\s*\d+)*\]
        | \d{4}-\d{2}-\d{2}
        | [-−]?[$€£¥₩]\s?\d[\d,]*(?:\.\d+)?
        | [-−]?\d[\d,]*(?:\.\d+)?\s?%
        | [-−]?\d[\d,]*(?:\.\d+)?
        ",
    )
    .expect("valid critical token regex")
});

/// Unambiguous Traditional -> Simplified character pairs used to catch TC->SC corruption.
const TRAD_TO_SIMP: &[(char, char)] = &[
    ('簡', '简'),
    ('體', '体'),
    ('書', '书'),
    ('學', '学'),
    ('國', '国'),
    ('語', '语'),
    ('點', '点'),
    ('會', '会'),
    ('對', '对'),
    ('經', '经'),
    ('過', '过'),
    ('這', '这'),
    ('為', '为'),
    ('說', '说'),
    ('發', '发'),
    ('開', '开'),
    ('關', '关'),
    ('問', '问'),
    ('機', '机'),
    ('實', '实'),
    ('業', '业'),
    ('無', '无'),
    ('與', '与'),
    ('從', '从'),
    ('裡', '里'),
    ('來', '来'),
    ('後', '后'),
    ('見', '见'),
    ('長', '长'),
    ('門', '门'),
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BinaryAssertions {
    pub zero_nfd_jamo: bool,
    pub zero_pua_fffd: bool,
    pub zero_kangxi: bool,
    pub noteref_bijection: bool,
    pub zero_dot_leaders: bool,
    pub zero_raw_figure_placeholders: bool,
}

impl BinaryAssertions {
    pub fn all_pass(&self) -> bool {
        self.zero_nfd_jamo
            && self.zero_pua_fffd
            && self.zero_kangxi
            && self.noteref_bijection
            && self.zero_dot_leaders
            && self.zero_raw_figure_placeholders
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocScore {
    pub doc_id: String,
    pub lang: LangTag,
    pub m1_text: f64,
    pub cer: f64,
    pub crit_tok_f1: f64,
    pub m2_reading_order: f64,
    pub m3_structure: f64,
    pub m4_tables: f64,
    pub m5_figures: f64,
    pub m6_epub_valid: f64,
    pub core_score_90: f64,
    pub composite_100: f64,
    pub binary_assertions: BinaryAssertions,
    #[serde(default)]
    pub notes: Vec<String>,
}

fn is_han(c: char) -> bool {
    matches!(
        c as u32,
        0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x2A6DF
    )
}

fn is_kana(c: char) -> bool {
    matches!(c as u32, 0x3040..=0x30FF | 0x31F0..=0x31FF)
}

fn is_cjk_open_punct(c: char) -> bool {
    matches!(c, '（' | '「' | '『' | '【' | '《' | '〈' | '［')
}

fn is_cjk_close_punct(c: char) -> bool {
    matches!(
        c,
        '。' | '，'
            | '、'
            | '；'
            | '：'
            | '！'
            | '？'
            | '）'
            | '」'
            | '』'
            | '】'
            | '》'
            | '〉'
            | '］'
    )
}

fn is_cjk_no_space_char(c: char) -> bool {
    is_han(c) || is_kana(c) || is_cjk_open_punct(c) || is_cjk_close_punct(c)
}

fn is_ivs_or_svs(c: char) -> bool {
    matches!(c as u32, 0xFE00..=0xFE0F | 0xE0100..=0xE01EF)
}

/// NFC + IVS-safe + script-aware whitespace canonicalization (NO blind NFKC).
/// Preserves Korean spacing (`띄어쓰기`) and Latin word boundaries while collapsing optional
/// spaces between Han/Kana/CJK punctuation characters.
pub fn canonicalize_cjk_text(s: &str, lang: LangTag) -> String {
    let nfc: String = s.nfc().collect();
    let mut cleaned = String::with_capacity(nfc.len());
    let mut prev_non_ws: Option<char> = None;

    for ch in nfc.chars() {
        // Strip zero-width join noise and BOM / soft hyphen.
        if matches!(ch, '\u{200B}' | '\u{FEFF}' | '\u{00AD}') {
            continue;
        }
        // Preserve IVS/SVS strictly when following a Han ideograph.
        if is_ivs_or_svs(ch) {
            if prev_non_ws.is_some_and(is_han) {
                cleaned.push(ch);
            }
            continue;
        }
        if ch.is_whitespace() || matches!(ch, '\u{00A0}' | '\u{3000}') {
            if !cleaned.ends_with(' ') && !cleaned.is_empty() {
                cleaned.push(' ');
            }
            continue;
        }
        cleaned.push(ch);
        prev_non_ws = Some(ch);
    }

    let chars: Vec<char> = cleaned.trim().chars().collect();
    let mut out = String::with_capacity(chars.len() * 2);
    for (i, &ch) in chars.iter().enumerate() {
        if ch == ' ' {
            let prev = if i > 0 { Some(chars[i - 1]) } else { None };
            let next = chars.get(i + 1).copied();
            let drop_space = match (prev, next) {
                (Some(p), Some(n)) => {
                    is_cjk_open_punct(p)
                        || is_cjk_close_punct(n)
                        || (is_cjk_no_space_char(p) && is_cjk_no_space_char(n))
                        || (matches!(lang, LangTag::Ja | LangTag::ZhHans | LangTag::ZhHant)
                            && (is_cjk_no_space_char(p) || is_cjk_no_space_char(n))
                            && !(p.is_ascii_alphanumeric() && n.is_ascii_alphanumeric()))
                }
                _ => true,
            };
            if !drop_space {
                out.push(' ');
            }
        } else {
            out.push(ch);
        }
    }
    out
}

/// Exact Levenshtein distance over Unicode extended grapheme clusters with prefix/suffix trimming.
pub fn grapheme_levenshtein(a: &str, b: &str) -> usize {
    if a == b {
        return 0;
    }
    let ga: Vec<&str> = a.graphemes(true).collect();
    let gb: Vec<&str> = b.graphemes(true).collect();

    let mut start = 0usize;
    while start < ga.len() && start < gb.len() && ga[start] == gb[start] {
        start += 1;
    }
    let mut ea = ga.len();
    let mut eb = gb.len();
    while ea > start && eb > start && ga[ea - 1] == gb[eb - 1] {
        ea -= 1;
        eb -= 1;
    }
    let sa = &ga[start..ea];
    let sb = &gb[start..eb];
    if sa.is_empty() {
        return sb.len();
    }
    if sb.is_empty() {
        return sa.len();
    }

    // Keep DP row over the shorter slice for O(min(n, m)) memory.
    let (short, long) = if sa.len() <= sb.len() {
        (sa, sb)
    } else {
        (sb, sa)
    };
    let m = short.len();
    let mut prev: Vec<usize> = (0..=m).collect();
    let mut curr = vec![0usize; m + 1];

    for (i, &lc) in long.iter().enumerate() {
        curr[0] = i + 1;
        for (j, &sc) in short.iter().enumerate() {
            let cost = usize::from(lc != sc);
            curr[j + 1] = (prev[j + 1] + 1).min(curr[j] + 1).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[m]
}

/// Compute uncapped CER (`dist / |gt|`) and symmetric Normalized Edit Similarity (`1 - dist / max(|gt|, |pred|)`).
pub fn compute_cer_and_nes(gt: &str, pred: &str) -> (f64, f64) {
    let gt_len = gt.graphemes(true).count();
    let pred_len = pred.graphemes(true).count();
    if gt_len == 0 && pred_len == 0 {
        return (0.0, 1.0);
    }
    let dist = grapheme_levenshtein(gt, pred);
    let cer = dist as f64 / gt_len.max(1) as f64;
    let nes_sym = (1.0 - dist as f64 / gt_len.max(pred_len).max(1) as f64).clamp(0.0, 1.0);
    (cer, nes_sym)
}

fn norm_similarity(a: &str, b: &str) -> f64 {
    compute_cer_and_nes(a, b).1
}

fn extract_critical_tokens(text: &str) -> HashMap<String, usize> {
    let mut counts = HashMap::new();
    for m in CRIT_TOK_RE.find_iter(text) {
        let mut raw = m.as_str();
        // Keep leading `-`/`−` only when unary (not a range/hyphenated word like `10-20` or `v1-2`).
        if raw.starts_with(['-', '−']) {
            let prev = text[..m.start()].chars().next_back();
            let is_binary_minus =
                prev.is_some_and(|c| c.is_alphanumeric() || matches!(c, ')' | ']' | '%' | '.'));
            if is_binary_minus {
                raw = raw.trim_start_matches(['-', '−']);
            }
        }
        let tok = raw.replace(' ', "").replace('−', "-");
        *counts.entry(tok).or_insert(0) += 1;
    }
    counts
}

fn strip_html_tags_for_tokens(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    for ch in html.chars() {
        match ch {
            '<' => {
                in_tag = true;
                out.push(' ');
            }
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

/// Critical token multiset F1 (numbers, currencies, `%`, dates, URLs, emails, citations),
/// blended with curated GT token recall when `gt_tokens` is provided.
pub fn compute_crit_tok_f1(
    gt_tokens: &[String],
    gt_text: &str,
    pred_text: &str,
    lang: LangTag,
) -> f64 {
    let gt_map = extract_critical_tokens(gt_text);
    let pred_map = extract_critical_tokens(pred_text);

    let auto_f1 = if gt_map.is_empty() && pred_map.is_empty() {
        1.0
    } else if gt_map.is_empty() || pred_map.is_empty() {
        0.0
    } else {
        let tp: usize = gt_map
            .iter()
            .map(|(k, &gv)| gv.min(*pred_map.get(k).unwrap_or(&0)))
            .sum();
        let gt_total: usize = gt_map.values().sum();
        let pred_total: usize = pred_map.values().sum();
        (2.0 * tp as f64) / (gt_total + pred_total) as f64
    };

    if gt_tokens.is_empty() {
        return auto_f1;
    }
    let canon_pred = canonicalize_cjk_text(pred_text, lang);
    let hit = gt_tokens
        .iter()
        .filter(|t| {
            let ct = canonicalize_cjk_text(t, lang);
            !ct.is_empty() && canon_pred.contains(&ct)
        })
        .count();
    let curated_recall = hit as f64 / gt_tokens.len() as f64;
    0.5 * auto_f1 + 0.5 * curated_recall
}

/// Normalized Kendall's tau in `[0.0, 1.0]` over a sequence of matched ground-truth indices.
pub fn kendall_tau_norm(order: &[usize]) -> f64 {
    let n = order.len();
    if n <= 1 {
        return 1.0;
    }
    let mut concordant = 0usize;
    let mut discordant = 0usize;
    for i in 0..n {
        for j in (i + 1)..n {
            if order[i] < order[j] {
                concordant += 1;
            } else if order[i] > order[j] {
                discordant += 1;
            }
        }
    }
    let total = (concordant + discordant) as f64;
    if total == 0.0 {
        return 1.0;
    }
    let tau = (concordant as f64 - discordant as f64) / total;
    ((tau + 1.0) / 2.0).clamp(0.0, 1.0)
}

/// Block-sequence Longest Common Subsequence similarity in `[0.0, 1.0]`.
pub fn lcs_similarity(gt_seq: &[usize], pred_seq: &[usize]) -> f64 {
    let n = gt_seq.len();
    let m = pred_seq.len();
    if n == 0 && m == 0 {
        return 1.0;
    }
    if n == 0 || m == 0 {
        return 0.0;
    }
    let mut prev = vec![0usize; m + 1];
    let mut curr = vec![0usize; m + 1];
    for &g in gt_seq {
        for (j, &p) in pred_seq.iter().enumerate() {
            curr[j + 1] = if g == p {
                prev[j] + 1
            } else {
                prev[j + 1].max(curr[j])
            };
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[m] as f64 / n.max(m) as f64
}

fn tc_to_sc_drift_count(gt_text: &str, pred_text: &str) -> usize {
    let mut drift = 0usize;
    for &(trad, simp) in TRAD_TO_SIMP {
        if trad == simp {
            continue;
        }
        let gt_t = gt_text.chars().filter(|&c| c == trad).count();
        if gt_t == 0 {
            continue;
        }
        let pred_t = pred_text.chars().filter(|&c| c == trad).count();
        let pred_s = pred_text.chars().filter(|&c| c == simp).count();
        let gt_s = gt_text.chars().filter(|&c| c == simp).count();
        if pred_t < gt_t && pred_s > gt_s {
            drift += (gt_t - pred_t).min(pred_s - gt_s);
        }
    }
    drift
}

fn code_indent_score(gt_blocks: &[String], pred_blocks: &[String]) -> f64 {
    let gt_lines: Vec<&str> = gt_blocks
        .iter()
        .flat_map(|b| b.lines())
        .filter(|l| !l.trim().is_empty())
        .collect();
    if gt_lines.is_empty() {
        return 1.0;
    }
    let pred_lines: HashSet<&str> = pred_blocks
        .iter()
        .flat_map(|b| b.lines())
        .filter(|l| !l.trim().is_empty())
        .collect();
    let matched = gt_lines.iter().filter(|l| pred_lines.contains(*l)).count();
    matched as f64 / gt_lines.len() as f64
}

fn ruby_pair_f1(gt: &[RubyPair], pred: &[RubyPair]) -> f64 {
    if gt.is_empty() && pred.is_empty() {
        return 1.0;
    }
    if gt.is_empty() || pred.is_empty() {
        return 0.0;
    }
    let mut gt_map: HashMap<(&str, &str), usize> = HashMap::new();
    for r in gt {
        *gt_map.entry((r.base.trim(), r.rt.trim())).or_insert(0) += 1;
    }
    let mut pred_map: HashMap<(&str, &str), usize> = HashMap::new();
    for r in pred {
        *pred_map.entry((r.base.trim(), r.rt.trim())).or_insert(0) += 1;
    }
    let tp: usize = gt_map
        .iter()
        .map(|(k, &v)| v.min(*pred_map.get(k).unwrap_or(&0)))
        .sum();
    (2.0 * tp as f64) / (gt.len() + pred.len()) as f64
}

/// Score a predicted `EvalDoc` against an exact `GroundTruthDoc`.
/// `epub_valid_score` is in `[0.0, 1.0]` (pass `0.0` for Markdown-only tools; separated in `core_score_90`).
pub fn score_document(gt: &GroundTruthDoc, pred: &EvalDoc, epub_valid_score: f64) -> DocScore {
    let mut notes = Vec::new();
    let lang = gt.lang;

    // Build canonical body text (excluding code leading-indent nuances via canonicalization).
    let gt_body_raw = gt
        .blocks
        .iter()
        .filter(|b| b.kind != EvalBlockKind::Footnote)
        .map(|b| b.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let pred_body_raw = pred
        .blocks
        .iter()
        .filter(|b| b.kind != EvalBlockKind::Footnote)
        .map(|b| b.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");

    let gt_canon = canonicalize_cjk_text(&gt_body_raw, lang);
    let pred_canon = canonicalize_cjk_text(&pred_body_raw, lang);

    // M1: Text fidelity (28)
    let (cer, nes_sym) = compute_cer_and_nes(&gt_canon, &pred_canon);
    let gt_crit_src = if gt.tables.is_empty() {
        gt_body_raw.clone()
    } else {
        let tbl_txt = gt
            .tables
            .iter()
            .map(|t| strip_html_tags_for_tokens(&t.html))
            .collect::<Vec<_>>()
            .join("\n");
        format!("{gt_body_raw}\n{tbl_txt}")
    };
    let pred_crit_src = if pred.tables.is_empty() {
        pred_body_raw.clone()
    } else {
        let tbl_txt = pred
            .tables
            .iter()
            .map(|t| strip_html_tags_for_tokens(&t.html))
            .collect::<Vec<_>>()
            .join("\n");
        format!("{pred_body_raw}\n{tbl_txt}")
    };
    let crit_tok_f1 = compute_crit_tok_f1(&gt.critical_tokens, &gt_crit_src, &pred_crit_src, lang);
    let m1_text = (0.70 * nes_sym + 0.30 * crit_tok_f1).clamp(0.0, 1.0);
    notes.push(format!("nes_sym={nes_sym:.4}"));
    if lang == LangTag::ZhHant {
        let drift = tc_to_sc_drift_count(&gt_body_raw, &pred_body_raw);
        if drift > 0 {
            notes.push(format!("tc_to_sc_drift={drift}"));
        }
    }

    // M2: Reading Order (18) — match GT prose/heading/caption blocks to pred blocks via Hungarian.
    let gt_order_blocks: Vec<_> = if !gt.reading_order.is_empty() {
        let by_id: HashMap<&str, &_> = gt.blocks.iter().map(|b| (b.id.as_str(), b)).collect();
        let ordered: Vec<_> = gt
            .reading_order
            .iter()
            .filter_map(|id| by_id.get(id.as_str()).copied())
            .collect();
        if ordered.is_empty() {
            gt.blocks.iter().collect()
        } else {
            ordered
        }
    } else {
        gt.blocks.iter().collect()
    };
    let gt_texts: Vec<String> = gt_order_blocks
        .iter()
        .map(|b| canonicalize_cjk_text(&b.text, lang))
        .collect();
    let pred_texts: Vec<String> = pred
        .blocks
        .iter()
        .map(|b| canonicalize_cjk_text(&b.text, lang))
        .collect();

    let mut gt_to_pred: HashMap<usize, usize> = HashMap::new();
    let mut gt_id_to_pred_pos: HashMap<&str, usize> = HashMap::new();
    let m2_reading_order = if gt_texts.is_empty() && pred_texts.is_empty() {
        1.0
    } else if gt_texts.is_empty() || pred_texts.is_empty() {
        0.0
    } else {
        let weights: Vec<Vec<f64>> = gt_texts
            .iter()
            .map(|g| {
                pred_texts
                    .iter()
                    .map(|p| {
                        let sim = norm_similarity(g, p);
                        if sim >= 0.55 { sim } else { 0.0 }
                    })
                    .collect()
            })
            .collect();
        let pairs = hungarian_max_weight(&weights);
        for (gi, pi) in pairs {
            if weights[gi][pi] >= 0.55 {
                gt_to_pred.insert(gi, pi);
                gt_id_to_pred_pos.insert(gt_order_blocks[gi].id.as_str(), pi);
            }
        }
        let mut matched: Vec<(usize, usize)> = gt_to_pred.iter().map(|(&g, &p)| (g, p)).collect();
        matched.sort_by_key(|&(_, p)| p);
        let pred_order_of_gt: Vec<usize> = matched.iter().map(|&(g, _)| g).collect();
        let gt_seq: Vec<usize> = (0..gt_texts.len()).collect();

        let recall = pred_order_of_gt.len() as f64 / gt_texts.len() as f64;
        let ro_kendall = recall * kendall_tau_norm(&pred_order_of_gt);
        let ro_lcs = lcs_similarity(&gt_seq, &pred_order_of_gt);

        let assertion_rate = if gt.assertions.is_empty() {
            1.0
        } else {
            let mut passed = 0usize;
            for a in &gt.assertions {
                let ok = match a.kind.as_str() {
                    "col_before" => match (a.a.as_deref(), a.b.as_deref()) {
                        (Some(aid), Some(bid)) => {
                            match (gt_id_to_pred_pos.get(aid), gt_id_to_pred_pos.get(bid)) {
                                (Some(&pa), Some(&pb)) => pa < pb,
                                _ => false,
                            }
                        }
                        _ => true,
                    },
                    "absent" => a
                        .text
                        .as_deref()
                        .is_none_or(|needle| !pred_body_raw.contains(needle)),
                    "present" => a
                        .text
                        .as_deref()
                        .is_none_or(|needle| pred_body_raw.contains(needle)),
                    _ => true,
                };
                if ok {
                    passed += 1;
                } else {
                    notes.push(format!("assertion_fail={}", a.kind));
                }
            }
            passed as f64 / gt.assertions.len() as f64
        };
        (0.45 * ro_kendall + 0.45 * ro_lcs + 0.10 * assertion_rate).clamp(0.0, 1.0)
    };

    // M3: Structural Fidelity (18)
    let heading_f1 = compute_heading_f1(gt, pred, lang);
    let para_f1 = compute_para_f1(gt, pred, lang);
    let (hf_score, leaked_hf) = compute_header_footer_score(gt, pred);
    if leaked_hf > 0 {
        notes.push(format!("hf_leaks={leaked_hf}"));
    }
    let rich_score = compute_rich_elements_score(gt, pred, lang);
    let m3_structure =
        (0.35 * heading_f1 + 0.30 * para_f1 + 0.25 * hf_score + 0.10 * rich_score).clamp(0.0, 1.0);
    notes.push(format!(
        "heading_f1={heading_f1:.3} para_f1={para_f1:.3} hf={hf_score:.3} rich={rich_score:.3}"
    ));

    // M4: Tables (14) — TEDS harmonic F1 across Hungarian-matched tables.
    let m4_tables = if gt.tables.is_empty() && pred.tables.is_empty() {
        1.0
    } else if gt.tables.is_empty() || pred.tables.is_empty() {
        0.0
    } else {
        let t_weights: Vec<Vec<f64>> = gt
            .tables
            .iter()
            .map(|g| {
                pred.tables
                    .iter()
                    .map(|p| teds_score(&g.html, &p.html, lang))
                    .collect()
            })
            .collect();
        let pairs = hungarian_max_weight(&t_weights);
        let teds_sum: f64 = pairs.iter().map(|&(gi, pi)| t_weights[gi][pi]).sum();
        let cell_sum: f64 = pairs
            .iter()
            .map(|&(gi, pi)| cell_matrix_f1(&gt.tables[gi].html, &pred.tables[pi].html, lang))
            .sum();
        notes.push(format!(
            "teds_mean={:.3} cell_f1_mean={:.3}",
            teds_sum / pairs.len().max(1) as f64,
            cell_sum / pairs.len().max(1) as f64
        ));
        ((2.0 * teds_sum) / (gt.tables.len() + pred.tables.len()) as f64).clamp(0.0, 1.0)
    };

    // M5: Figures (12) — count F1 + caption colocation + relative placement distance.
    let pred_figs: Vec<_> = pred.figures.iter().filter(|f| !f.is_cover).collect();
    let m5_figures = if gt.figures.is_empty() && pred_figs.is_empty() {
        1.0
    } else if gt.figures.is_empty() || pred_figs.is_empty() {
        0.0
    } else {
        let count_f1 = (2.0 * gt.figures.len().min(pred_figs.len()) as f64)
            / (gt.figures.len() + pred_figs.len()) as f64;
        let fig_weights: Vec<Vec<f64>> = gt
            .figures
            .iter()
            .map(|gf| {
                pred_figs
                    .iter()
                    .map(|pf| match (gf.caption.as_deref(), pf.caption.as_deref()) {
                        (Some(gc), Some(pc)) => norm_similarity(
                            &canonicalize_cjk_text(gc, lang),
                            &canonicalize_cjk_text(pc, lang),
                        ),
                        (None, None) => 0.7,
                        _ => 0.25,
                    })
                    .collect()
            })
            .collect();
        let pairs = hungarian_max_weight(&fig_weights);
        let mut cap_hits = 0.0_f64;
        let mut placement_sum = 0.0_f64;
        for &(gi, pi) in &pairs {
            let gf = &gt.figures[gi];
            let pf = pred_figs[pi];
            // Caption colocation check: either attached to figure or within +-1 block.
            let cap_ok = match gf.caption.as_deref() {
                None => 1.0,
                Some(gc) => {
                    let gcn = canonicalize_cjk_text(gc, lang);
                    let attached = pf.caption.as_deref().is_some_and(|pc| {
                        norm_similarity(&gcn, &canonicalize_cjk_text(pc, lang)) >= 0.70
                    });
                    if attached {
                        1.0
                    } else if let Some(anchor) = pf.anchor_block_idx {
                        let lo = anchor.saturating_sub(1);
                        let hi = (anchor + 2).min(pred.blocks.len());
                        let nearby = pred.blocks[lo..hi].iter().any(|b| {
                            norm_similarity(&gcn, &canonicalize_cjk_text(&b.text, lang)) >= 0.70
                        });
                        if nearby { 0.85 } else { 0.0 }
                    } else {
                        0.0
                    }
                }
            };
            cap_hits += cap_ok;

            let placement = match (
                gf.anchor_block
                    .as_deref()
                    .and_then(|id| gt_id_to_pred_pos.get(id).copied()),
                pf.anchor_block_idx,
            ) {
                (Some(expected), Some(actual)) => {
                    let delta = expected.abs_diff(actual) as f64;
                    (-0.5 * delta).exp()
                }
                _ => {
                    // Fallback to normalized document-order ratio when anchor block unmatched.
                    let gt_ratio = (gi + 1) as f64 / (gt.figures.len() + 1) as f64;
                    let pred_ratio = pf
                        .anchor_block_idx
                        .map(|idx| idx as f64 / pred.blocks.len().max(1) as f64)
                        .unwrap_or(1.0);
                    (1.0 - (gt_ratio - pred_ratio).abs() * 2.0).clamp(0.0, 1.0)
                }
            };
            placement_sum += placement;
        }
        let denom = gt.figures.len().max(1) as f64;
        let cap_score = (cap_hits / denom).clamp(0.0, 1.0);
        let place_score = (placement_sum / denom).clamp(0.0, 1.0);
        notes.push(format!(
            "fig_f1={count_f1:.3} cap={cap_score:.3} place={place_score:.3}"
        ));
        (0.45 * count_f1 + 0.25 * cap_score + 0.30 * place_score).clamp(0.0, 1.0)
    };

    // M6: EPUB3 technical validity (10)
    let m6_epub_valid = epub_valid_score.clamp(0.0, 1.0);

    let core_score_90 = 28.0 * m1_text
        + 18.0 * m2_reading_order
        + 18.0 * m3_structure
        + 14.0 * m4_tables
        + 12.0 * m5_figures;
    let composite_100 = core_score_90 + 10.0 * m6_epub_valid;

    // Hard binary assertions
    let noteref_bijection = if gt.footnotes.is_empty() {
        pred.footnotes
            .iter()
            .all(|e| e.resolved && !e.ref_id.is_empty() && !e.target_id.is_empty())
    } else if pred.footnotes.is_empty() {
        false
    } else {
        pred.footnotes.len() >= gt.footnotes.len()
            && pred
                .footnotes
                .iter()
                .all(|e| e.resolved && !e.ref_id.is_empty() && !e.target_id.is_empty())
    };
    let binary_assertions = BinaryAssertions {
        zero_nfd_jamo: pred.raw_nfd_jamo_count == 0,
        zero_pua_fffd: pred.raw_pua_count == 0 && pred.raw_fffd_count == 0,
        zero_kangxi: pred.raw_kangxi_count == 0,
        noteref_bijection,
        zero_dot_leaders: pred.raw_dot_leader_hits == 0,
        zero_raw_figure_placeholders: pred.raw_figure_placeholder_hits == 0,
    };

    DocScore {
        doc_id: gt.doc_id.clone(),
        lang,
        m1_text,
        cer,
        crit_tok_f1,
        m2_reading_order,
        m3_structure,
        m4_tables,
        m5_figures,
        m6_epub_valid,
        core_score_90,
        composite_100,
        binary_assertions,
        notes,
    }
}

fn compute_heading_f1(gt: &GroundTruthDoc, pred: &EvalDoc, lang: LangTag) -> f64 {
    let gh: Vec<(u8, String)> = gt
        .blocks
        .iter()
        .filter(|b| b.kind == EvalBlockKind::Heading)
        .map(|b| (b.level.unwrap_or(1), canonicalize_cjk_text(&b.text, lang)))
        .collect();
    let ph: Vec<(u8, String)> = pred
        .blocks
        .iter()
        .filter(|b| b.kind == EvalBlockKind::Heading)
        .map(|b| (b.level.unwrap_or(1), canonicalize_cjk_text(&b.text, lang)))
        .collect();
    if gh.is_empty() && ph.is_empty() {
        return 1.0;
    }
    if gh.is_empty() || ph.is_empty() {
        return 0.0;
    }
    let g_min = gh.iter().map(|h| h.0).min().unwrap_or(1);
    let p_min = ph.iter().map(|h| h.0).min().unwrap_or(1);

    let weights: Vec<Vec<f64>> = gh
        .iter()
        .map(|(_, gt_t)| {
            ph.iter()
                .map(|(_, pr_t)| {
                    let s = norm_similarity(gt_t, pr_t);
                    if s >= 0.75 { s } else { 0.0 }
                })
                .collect()
        })
        .collect();
    let pairs = hungarian_max_weight(&weights);
    let mut flat_tp = 0usize;
    let mut rel_tp = 0usize;
    for (gi, pi) in pairs {
        if weights[gi][pi] >= 0.75 {
            flat_tp += 1;
            if gh[gi].0.saturating_sub(g_min) == ph[pi].0.saturating_sub(p_min) {
                rel_tp += 1;
            }
        }
    }
    let denom = (gh.len() + ph.len()) as f64;
    let flat_f1 = (2.0 * flat_tp as f64) / denom;
    let rel_f1 = (2.0 * rel_tp as f64) / denom;
    0.7 * rel_f1 + 0.3 * flat_f1
}

fn compute_para_f1(gt: &GroundTruthDoc, pred: &EvalDoc, lang: LangTag) -> f64 {
    let gp: Vec<String> = gt
        .blocks
        .iter()
        .filter(|b| b.kind == EvalBlockKind::Paragraph)
        .map(|b| canonicalize_cjk_text(&b.text, lang))
        .collect();
    let pp: Vec<String> = pred
        .blocks
        .iter()
        .filter(|b| b.kind == EvalBlockKind::Paragraph)
        .map(|b| canonicalize_cjk_text(&b.text, lang))
        .collect();
    if gp.is_empty() && pp.is_empty() {
        return 1.0;
    }
    if gp.is_empty() || pp.is_empty() {
        return 0.0;
    }
    let weights: Vec<Vec<f64>> = gp
        .iter()
        .map(|g| {
            pp.iter()
                .map(|p| {
                    let s = norm_similarity(g, p);
                    if s >= 0.70 { s } else { 0.0 }
                })
                .collect()
        })
        .collect();
    let pairs = hungarian_max_weight(&weights);
    let tp = pairs
        .iter()
        .filter(|&&(gi, pi)| weights[gi][pi] >= 0.70)
        .count();
    (2.0 * tp as f64) / (gp.len() + pp.len()) as f64
}

fn compute_header_footer_score(gt: &GroundTruthDoc, pred: &EvalDoc) -> (f64, usize) {
    if gt.noise_items.is_empty() {
        return (1.0, 0);
    }
    let mut total_expected = 0usize;
    let mut leaked = 0usize;
    let body_blocks: Vec<&str> = pred
        .blocks
        .iter()
        .filter(|b| b.kind != EvalBlockKind::Footnote)
        .map(|b| b.text.as_str())
        .collect();

    for item in &gt.noise_items {
        total_expected += item.count.max(1);
        if let Some(txt) = item.text.as_deref()
            && !txt.trim().is_empty()
        {
            let needle = txt.trim();
            leaked += body_blocks.iter().filter(|b| b.contains(needle)).count();
        } else if let Some(pat) = item.regex.as_deref()
            && let Ok(re) = Regex::new(pat)
        {
            leaked += body_blocks.iter().filter(|b| re.is_match(b)).count();
        }
    }
    let score = (1.0 - (leaked as f64 / total_expected.max(1) as f64)).clamp(0.0, 1.0);
    (score, leaked)
}

fn compute_rich_elements_score(gt: &GroundTruthDoc, pred: &EvalDoc, lang: LangTag) -> f64 {
    let mut scores = Vec::new();
    if !gt.footnotes.is_empty() {
        let gt_fn: Vec<String> = gt
            .footnotes
            .iter()
            .map(|f| canonicalize_cjk_text(&f.text, lang))
            .collect();
        let pred_fn: Vec<String> = pred
            .footnotes
            .iter()
            .filter_map(|f| f.text.as_deref())
            .map(|t| canonicalize_cjk_text(t, lang))
            .collect();
        if pred_fn.is_empty() {
            scores.push(0.0);
        } else {
            let w: Vec<Vec<f64>> = gt_fn
                .iter()
                .map(|g| pred_fn.iter().map(|p| norm_similarity(g, p)).collect())
                .collect();
            let pairs = hungarian_max_weight(&w);
            let sum: f64 = pairs.iter().map(|&(gi, pi)| w[gi][pi]).sum();
            scores.push((2.0 * sum) / (gt_fn.len() + pred_fn.len()) as f64);
        }
    }
    if !gt.ruby_pairs.is_empty() {
        scores.push(ruby_pair_f1(&gt.ruby_pairs, &pred.ruby_pairs));
    }
    let gt_code: Vec<String> = gt
        .blocks
        .iter()
        .filter(|b| b.kind == EvalBlockKind::CodeBlock)
        .map(|b| b.text.clone())
        .collect();
    if !gt_code.is_empty() {
        let pred_code: Vec<String> = pred
            .blocks
            .iter()
            .filter(|b| b.kind == EvalBlockKind::CodeBlock)
            .map(|b| b.text.clone())
            .collect();
        scores.push(code_indent_score(&gt_code, &pred_code));
    }
    if scores.is_empty() {
        1.0
    } else {
        scores.iter().sum::<f64>() / scores.len() as f64
    }
}

/// Deterministic paired bootstrap 95% confidence interval for `mean(a - b)`.
/// Returns `(observed_mean_diff, ci_low_2_5, ci_high_97_5)`.
pub fn bootstrap_ci_95(a: &[f64], b: &[f64], iters: usize, seed: u64) -> (f64, f64, f64) {
    let n = a.len().min(b.len());
    if n == 0 || iters == 0 {
        return (0.0, 0.0, 0.0);
    }
    let diffs: Vec<f64> = (0..n).map(|i| a[i] - b[i]).collect();
    let mean_diff = diffs.iter().sum::<f64>() / n as f64;

    let mut state = if seed == 0 {
        0x9E37_79B9_7F4A_7C15
    } else {
        seed
    };
    let mut samples = Vec::with_capacity(iters);
    for _ in 0..iters {
        let mut s = 0.0_f64;
        for _ in 0..n {
            // xorshift64*
            state ^= state >> 12;
            state ^= state << 25;
            state ^= state >> 27;
            let r = state.wrapping_mul(0x2545_F491_4F6C_DD1D);
            let idx = (r as usize) % n;
            s += diffs[idx];
        }
        samples.push(s / n as f64);
    }
    samples.sort_by(|x, y| x.total_cmp(y));
    let lo_idx = ((iters as f64 * 0.025).floor() as usize).min(iters - 1);
    let hi_idx = ((iters as f64 * 0.975).ceil() as usize).min(iters - 1);
    (mean_diff, samples[lo_idx], samples[hi_idx])
}
