//! Deterministic CJK-aware evaluation metrics, hard binary assertions, and paired bootstrap CI.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use unicode_normalization::UnicodeNormalization;
use unicode_segmentation::UnicodeSegmentation;
use unspine_core::LangTag;

use crate::adapter::{EvalBlockKind, EvalDoc, GroundTruthDoc, RubyPair};
use crate::teds::{cell_matrix_f1, hungarian_max_weight, teds_score};

/// Identifier for the tool-agnostic evaluation ruler specification.
pub const RULER_VERSION: &str = "eval-ruler-v2.1";

/// Canonical JSON specification summarizing v2.1 scoring weights & rules (informational metadata;
/// `ruler_sha256()` hashes the actual Rust scoring implementation source files directly).
pub const RULER_SPEC_CANONICAL: &str = r#"{"cjk_short_heading_bonus":0.8,"cjk_short_heading_max_extra_chars":6,"cjk_short_heading_max_len":3,"cjk_short_heading_min_len":2,"empty_gt_policy":"exclude_from_denominator_and_cer_macro","heading_prefix_regex":"(?i)^(?:(?:chapter|ch\\.?|part|section)\\s+[0-9ivxlcdm]+[\\s.:：\\-–—]*|제\\s*[0-9일이삼사오육칠팔구십]+\\s*[장절편부관항][\\s.:：\\-–—]*|第\\s*[0-9〇零一二三四五六七八九十百千壹貳參肆伍陸柒捌玖拾]+\\s*[章節节講讲篇部回款項项條条][\\s.:：\\-–—]*|[壹貳參肆伍陸柒捌玖拾一二三四五六七八九十]+[、.．]\\s*|\\d{1,3}(?:\\.\\d{1,3})*(?:[.)、:：\\-–—]+\\s*|\\s+))","kangxi_eval_fold":"U+2F00..=U+2FD5,U+2E9F->U+6BCD,U+2EF3->U+9F9F","list_marker_prefix_regex":"^\\d{1,3}[.)．]\\s+","punct_fold":{"＆":"&","（":"(","）":")","，":",","．":".","：":":","；":";"},"stitch_max_gap_chars":24,"stitch_neg_weight":0.35,"stitch_pos_weight":0.65,"toc_full_weight":0.5,"toc_h1_weight":0.5,"toc_level_off_by_one_credit":0.5,"toc_match_threshold":0.65,"version":"eval-ruler-v2.1","weights":{"epub_validity":10,"hf_clean":15,"media":15,"stitch":20,"text_nes":20,"toc_f1":20}}"#;

/// Exact Unicode 15.0 mapping for all 214 contiguous Kangxi Radicals (`U+2F00..=U+2FD5`)
/// to their corresponding Unified CJK Ideographs (eval canonicalization only).
const KANGXI_TO_UNIFIED: [u32; 214] = [
    0x4E00, 0x4E28, 0x4E36, 0x4E3F, 0x4E59, 0x4E85, 0x4E8C, 0x4EA0, 0x4EBA, 0x513F, 0x5165, 0x516B,
    0x5182, 0x5196, 0x51AB, 0x51E0, 0x51F5, 0x5200, 0x529B, 0x52F9, 0x5315, 0x531A, 0x5338, 0x5341,
    0x535C, 0x5369, 0x5382, 0x53B6, 0x53C8, 0x53E3, 0x56D7, 0x571F, 0x58EB, 0x5902, 0x590A, 0x5915,
    0x5927, 0x5973, 0x5B50, 0x5B80, 0x5BF8, 0x5C0F, 0x5C22, 0x5C38, 0x5C6E, 0x5C71, 0x5DDB, 0x5DE5,
    0x5DF1, 0x5DFE, 0x5E72, 0x5E7A, 0x5E7F, 0x5EF4, 0x5EFE, 0x5F0B, 0x5F13, 0x5F50, 0x5F61, 0x5F73,
    0x5FC3, 0x6208, 0x6236, 0x624B, 0x652F, 0x6534, 0x6587, 0x6597, 0x65A4, 0x65B9, 0x65E0, 0x65E5,
    0x66F0, 0x6708, 0x6728, 0x6B20, 0x6B62, 0x6B79, 0x6BB3, 0x6BCB, 0x6BD4, 0x6BDB, 0x6C0F, 0x6C14,
    0x6C34, 0x706B, 0x722A, 0x7236, 0x723B, 0x723F, 0x7247, 0x7259, 0x725B, 0x72AC, 0x7384, 0x7389,
    0x74DC, 0x74E6, 0x7518, 0x751F, 0x7528, 0x7530, 0x758B, 0x7592, 0x7676, 0x767D, 0x76AE, 0x76BF,
    0x76EE, 0x77DB, 0x77E2, 0x77F3, 0x793A, 0x79B8, 0x79BE, 0x7A74, 0x7ACB, 0x7AF9, 0x7C73, 0x7CF8,
    0x7F36, 0x7F51, 0x7F8A, 0x7FBD, 0x8001, 0x800C, 0x8012, 0x8033, 0x807F, 0x8089, 0x81E3, 0x81EA,
    0x81F3, 0x81FC, 0x820C, 0x821B, 0x821F, 0x826E, 0x8272, 0x8278, 0x864D, 0x866B, 0x8840, 0x884C,
    0x8863, 0x897E, 0x898B, 0x89D2, 0x8A00, 0x8C37, 0x8C46, 0x8C55, 0x8C78, 0x8C9D, 0x8D64, 0x8D70,
    0x8DB3, 0x8EAB, 0x8ECA, 0x8F9B, 0x8FB0, 0x8FB5, 0x9091, 0x9149, 0x91C6, 0x91CC, 0x91D1, 0x9577,
    0x9580, 0x961C, 0x96B6, 0x96B9, 0x96E8, 0x9751, 0x975E, 0x9762, 0x9769, 0x97CB, 0x97ED, 0x97F3,
    0x9801, 0x98A8, 0x98DB, 0x98DF, 0x9996, 0x9999, 0x99AC, 0x9AA8, 0x9AD8, 0x9ADF, 0x9B25, 0x9B2F,
    0x9B32, 0x9B3C, 0x9B5A, 0x9CE5, 0x9E75, 0x9E7F, 0x9EA5, 0x9EBB, 0x9EC3, 0x9ECD, 0x9ED1, 0x9EF9,
    0x9EFD, 0x9F0E, 0x9F13, 0x9F20, 0x9F3B, 0x9F4A, 0x9F52, 0x9F8D, 0x9F9C, 0x9FA0,
];

/// Deterministic SHA-256 hex digest over the actual Rust scoring implementation source files
/// (`book.rs`, `metrics.rs`, `adapter.rs`) so any 1-byte edit automatically changes the hash.
pub fn ruler_sha256() -> String {
    let mut hasher = Sha256::new();
    for (name, src) in [
        ("book.rs", include_str!("book.rs")),
        ("metrics.rs", include_str!("metrics.rs")),
        ("adapter.rs", include_str!("adapter.rs")),
    ] {
        hasher.update(name.as_bytes());
        hasher.update([0u8]);
        hasher.update((src.len() as u64).to_be_bytes());
        hasher.update(src.as_bytes());
        hasher.update([0u8]);
    }
    hex::encode(hasher.finalize())
}

fn default_ruler_version() -> String {
    RULER_VERSION.to_string()
}

/// Fold Kangxi Radicals (`U+2F00..=U+2FD5`) and unambiguous Radicals Supplement glyphs
/// (`U+2E9F`→`母`, `U+2EF3`→`龟`) for evaluation comparison only.
/// Raw output assertions (`zero_kangxi`) remain strict and run prior to canonicalization.
pub fn fold_kangxi_radicals_eval(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        let cp = ch as u32;
        if (0x2F00..=0x2FD5).contains(&cp)
            && let Some(mapped) = char::from_u32(KANGXI_TO_UNIFIED[(cp - 0x2F00) as usize])
        {
            out.push(mapped);
        } else if cp == 0x2E9F {
            out.push('\u{6BCD}'); // ⺟ -> 母
        } else if cp == 0x2EF3 {
            out.push('\u{9F9F}'); // ⻳ -> 龟
        } else {
            out.push(ch);
        }
    }
    out
}

/// Fold fullwidth CJK punctuation (`．`, `，`, `；`, `：`, `（`, `）`, `＆`) to ASCII equivalents
/// strictly for structural matching (cross-page stitch & heading comparison).
pub fn fold_match_punctuation(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '．' => out.push('.'),
            '，' => out.push(','),
            '；' => out.push(';'),
            '：' => out.push(':'),
            '（' => out.push('('),
            '）' => out.push(')'),
            '＆' => out.push('&'),
            _ => out.push(ch),
        }
    }
    out
}

/// Detailed grapheme-level CER / NES breakdown guarding against `gt_len == 0` division explosion.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CerStats {
    pub gt_chars: usize,
    pub pred_chars: usize,
    pub edit_dist: usize,
    /// `None` when `gt_chars == 0` (excluded from macro/median/micro CER).
    pub cer: Option<f64>,
    pub nes_sym: f64,
    /// Predicted grapheme count when `gt_chars == 0` (0 otherwise).
    pub empty_gt_hallucination_chars: usize,
}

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
    /// `None` when `gt_chars == 0` so empty-GT documents cannot explode macro-mean CER.
    pub cer: Option<f64>,
    #[serde(default)]
    pub gt_chars: usize,
    #[serde(default)]
    pub edit_dist: usize,
    #[serde(default)]
    pub empty_gt_hallucination_chars: usize,
    pub crit_tok_f1: f64,
    pub m2_reading_order: f64,
    pub m3_structure: f64,
    pub m4_tables: f64,
    pub m5_figures: f64,
    pub m6_epub_valid: f64,
    pub core_score_90: f64,
    pub composite_100: f64,
    pub binary_assertions: BinaryAssertions,
    #[serde(default = "default_ruler_version")]
    pub ruler_version: String,
    #[serde(default)]
    pub ruler_sha256: String,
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

pub(crate) fn is_cjk_script_char(c: char) -> bool {
    is_han(c)
        || is_kana(c)
        || matches!(c as u32, 0xAC00..=0xD7AF | 0x1100..=0x11FF | 0x3130..=0x318F)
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

/// Kangxi-fold (eval only) + NFC + IVS-safe + script-aware whitespace canonicalization (NO blind NFKC).
/// Preserves Korean spacing (`띄어쓰기`) and Latin word boundaries while collapsing optional
/// spaces between Han/Kana/CJK punctuation characters.
pub fn canonicalize_cjk_text(s: &str, lang: LangTag) -> String {
    let folded = fold_kangxi_radicals_eval(s);
    let nfc: String = folded.nfc().collect();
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

/// Compute grapheme-level CER statistics with explicit `gt_chars == 0` guard.
pub fn compute_cer_stats(gt: &str, pred: &str) -> CerStats {
    let gt_chars = gt.graphemes(true).count();
    let pred_chars = pred.graphemes(true).count();
    if gt_chars == 0 {
        return CerStats {
            gt_chars: 0,
            pred_chars,
            edit_dist: pred_chars,
            cer: None,
            nes_sym: if pred_chars == 0 { 1.0 } else { 0.0 },
            empty_gt_hallucination_chars: pred_chars,
        };
    }
    let edit_dist = grapheme_levenshtein(gt, pred);
    let cer = Some(edit_dist as f64 / gt_chars as f64);
    let nes_sym = (1.0 - edit_dist as f64 / gt_chars.max(pred_chars).max(1) as f64).clamp(0.0, 1.0);
    CerStats {
        gt_chars,
        pred_chars,
        edit_dist,
        cer,
        nes_sym,
        empty_gt_hallucination_chars: 0,
    }
}

/// Compute uncapped CER (`dist / |gt|`, `0.0` when `|gt| == 0` — prefer `compute_cer_stats`
/// for aggregation) and symmetric Normalized Edit Similarity (`1 - dist / max(|gt|, |pred|)`).
pub fn compute_cer_and_nes(gt: &str, pred: &str) -> (f64, f64) {
    let stats = compute_cer_stats(gt, pred);
    (stats.cer.unwrap_or(0.0), stats.nes_sym)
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
    let cer_stats = compute_cer_stats(&gt_canon, &pred_canon);
    let nes_sym = cer_stats.nes_sym;
    if cer_stats.gt_chars == 0 {
        notes.push(format!(
            "empty_gt_hallucination_chars={}",
            cer_stats.empty_gt_hallucination_chars
        ));
    }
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
        cer: cer_stats.cer,
        gt_chars: cer_stats.gt_chars,
        edit_dist: cer_stats.edit_dist,
        empty_gt_hallucination_chars: cer_stats.empty_gt_hallucination_chars,
        crit_tok_f1,
        m2_reading_order,
        m3_structure,
        m4_tables,
        m5_figures,
        m6_epub_valid,
        core_score_90,
        composite_100,
        binary_assertions,
        ruler_version: RULER_VERSION.to_string(),
        ruler_sha256: ruler_sha256(),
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
