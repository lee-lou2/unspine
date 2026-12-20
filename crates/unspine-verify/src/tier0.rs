//! Tier 0 deterministic Rust invariants (0ms, $0).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use regex::Regex;
use unspine_core::{
    AnchorTrust, Block, DegradedReason, Inline, LangTag, NormBox, PageDraft, PageRoute,
    PageSignals, PageVerifyState, RawTextSpan, RegionBox, RegionKind, SlotDisposition, VerifyCheck,
};

static CRIT_TOK_RE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?P<url>https?://[^\s<>)\x22'\[\]）」』】]+)|",
        r"(?P<date>\d{4}[-/.]\d{1,2}[-/.]\d{1,2})|",
        r"(?P<currency>[$€£¥₩]\s*\d[\d,]*(?:\.\d+)?)|",
        r"(?P<percent>\d[\d,]*(?:\.\d+)?\s*(?:%|‰))|",
        r"(?P<number>\d[\d,]*(?:\.\d+)?)|",
        r"(?P<acronym>\b[A-Z]{2,}(?:[-_][A-Z0-9]+)*\b)"
    ))
    .ok()
});

static PLACEHOLDER_RE: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"\{\{\s*(?:FIGURE|TABLE|EQ)\s*:[^}]*\}\}").ok());

static PAGE_NUMBER_RE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)^(?:",
        r"(?:page|p\.?|第|쪽|페이지|ページ|頁|页)?\s*\d{1,5}(?:\s*(?:/|of|-|–|—)\s*\d{1,5})?\s*(?:쪽|페이지|頁|页)?|",
        r"[-–—·•|]\s*\d{1,5}\s*[-–—·•|]",
        r")$"
    ))
    .ok()
});

/// Run all zero-cost deterministic Tier 0 verification invariants on a single page draft.
pub fn run_tier0_checks(
    draft: &PageDraft,
    signals: &PageSignals,
    expected_slots: &[RegionBox],
) -> Vec<VerifyCheck> {
    let all_text = collect_all_draft_text(draft);
    let body_text = draft_plain_text(draft);
    vec![
        check_unicode_nfc_and_mojibake(&all_text),
        check_crit_tok_f1(draft, signals, &body_text),
        check_tc_sc_drift(signals, &body_text),
        check_script_preservation(signals, &body_text),
        check_slot_accounting_bijection(draft, signals, expected_slots, &all_text),
        check_footnote_bijection(draft),
        check_non_empty_content(draft, signals),
        check_repetition_and_refusal(&body_text),
    ]
}

/// Compute an honest 0..100 structural/invariant proxy score (NOT ground-truth CER).
pub fn compute_proxy_score(checks: &[VerifyCheck]) -> f32 {
    if checks.is_empty() {
        return 0.0;
    }

    let mut weighted_sum = 0.0f32;
    let mut weight_total = 0.0f32;
    let mut non_empty_failed = false;
    let mut hard_invariant_failed = false;

    for c in checks {
        let is_skipped = c.score.is_none() && c.passed && c.detail.starts_with("skipped");
        if is_skipped {
            continue;
        }
        let weight = check_weight(&c.name);
        let value = c
            .score
            .map(|s| {
                if s.is_finite() {
                    s.clamp(0.0, 1.0)
                } else {
                    0.0
                }
            })
            .unwrap_or(if c.passed { 1.0 } else { 0.0 });
        weighted_sum += value * weight;
        weight_total += weight;

        if !c.passed {
            if c.name == "non_empty_content" {
                non_empty_failed = true;
            }
            if matches!(
                c.name.as_str(),
                "unicode_nfc_and_mojibake" | "slot_accounting_bijection"
            ) {
                hard_invariant_failed = true;
            }
        }
    }

    if weight_total <= 0.0 {
        return 0.0;
    }

    let mut score = (weighted_sum / weight_total) * 100.0;
    let degraded_raster_fallback = checks
        .iter()
        .any(|c| c.name == "non_empty_content" && c.detail.contains("RasterFallback"));
    if non_empty_failed {
        score = score.min(20.0);
    } else if degraded_raster_fallback {
        score = score.min(50.0);
    } else if hard_invariant_failed {
        score = score.min(75.0);
    }
    score.clamp(0.0, 100.0)
}

fn check_weight(name: &str) -> f32 {
    match name {
        "non_empty_content" | "slot_accounting_bijection" => 2.0,
        "unicode_nfc_and_mojibake"
        | "crit_tok_f1"
        | "overall_fidelity"
        | "transcription_complete"
        | "reading_order_correct" => 1.5,
        _ => 1.0,
    }
}

/// Returns true if `s` contains canonically composable NFD sequences (such as decomposed modern Hangul)
/// outside protected CJK sequences. Preserved JIS compatibility ideographs (`U+FA0E..=U+FA2D`,
/// `U+FA6B..=U+FA6D`), valid Old Hangul (archaic Jamo clusters), and Ideographic/Standard Variation
/// Selectors (`U+E0100..=U+E01EF`, `U+FE00..=U+FE0F`) remain unchanged and therefore return `false`.
pub fn has_composable_nfd(s: &str) -> bool {
    unspine_core::cjk::nfc_preserving_protected(s) != s
}

fn is_kangxi_radical(c: char) -> bool {
    matches!(c as u32, 0x2F00..=0x2FDF)
}

fn is_suspicious_pua(c: char) -> bool {
    matches!(
        c as u32,
        0xE000..=0xF8FF | 0xF0000..=0xFFFFD | 0x100000..=0x10FFFD
    )
}

fn is_bad_control(c: char) -> bool {
    let cp = c as u32;
    matches!(cp, 0x00..=0x08 | 0x0B | 0x0C | 0x0E..=0x1F)
}

fn is_old_hangul_jamo(c: char) -> bool {
    matches!(
        c as u32,
        0x1113..=0x1160 | 0x1176..=0x11A7 | 0x11C3..=0x11FF | 0xA960..=0xA97C | 0xD7B0..=0xD7FB
    )
}

fn is_ivs(c: char) -> bool {
    matches!(c as u32, 0xE0100..=0xE01EF)
}

fn check_unicode_nfc_and_mojibake(text: &str) -> VerifyCheck {
    let nfd = has_composable_nfd(text);
    let mut fffd = 0usize;
    let mut kangxi = 0usize;
    let mut pua = 0usize;
    let mut ctrl = 0usize;
    let mut old_hangul = 0usize;
    let mut ivs = 0usize;

    for ch in text.chars() {
        if ch == '\u{FFFD}' {
            fffd += 1;
        } else if is_kangxi_radical(ch) {
            kangxi += 1;
        } else if is_suspicious_pua(ch) {
            pua += 1;
        } else if is_bad_control(ch) {
            ctrl += 1;
        } else if is_old_hangul_jamo(ch) {
            old_hangul += 1;
        } else if is_ivs(ch) {
            ivs += 1;
        }
    }

    let total = text.chars().count().max(1);
    let bad = fffd + kangxi + pua + ctrl;
    let passed = !nfd && bad == 0;
    let mut penalty = bad as f32 / total as f32;
    if nfd {
        penalty = (penalty + 0.15).min(1.0);
    }
    let score = if passed {
        1.0
    } else {
        (1.0 - penalty).clamp(0.0, 0.94)
    };

    let mut notes = Vec::new();
    if nfd {
        notes.push("composable_nfd".to_string());
    }
    if fffd > 0 {
        notes.push(format!("fffd={fffd}"));
    }
    if kangxi > 0 {
        notes.push(format!("kangxi={kangxi}"));
    }
    if pua > 0 {
        notes.push(format!("pua={pua}"));
    }
    if ctrl > 0 {
        notes.push(format!("ctrl={ctrl}"));
    }
    if old_hangul > 0 {
        notes.push(format!("old_hangul_preserved={old_hangul}"));
    }
    if ivs > 0 {
        notes.push(format!("ivs_preserved={ivs}"));
    }

    let detail = if notes.is_empty() {
        "clean NFC text".to_string()
    } else {
        notes.join(", ")
    };

    VerifyCheck {
        name: "unicode_nfc_and_mojibake".into(),
        tier: 0,
        passed,
        score: Some(score),
        threshold: Some(1.0),
        detail,
    }
}

/// Extract a multiset of critical tokens (URLs, dates, currencies, percentages, numbers, acronyms).
pub fn extract_critical_tokens(text: &str) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    let Some(re) = CRIT_TOK_RE.as_ref() else {
        return out;
    };
    for caps in re.captures_iter(text) {
        let token = if let Some(m) = caps.name("url") {
            m.as_str()
                .trim_end_matches(['.', ',', ';', ':', '!', '?'])
                .to_string()
        } else if let Some(m) = caps.name("date") {
            m.as_str().to_string()
        } else if let Some(m) = caps.name("currency") {
            normalize_numeric_token(m.as_str())
        } else if let Some(m) = caps.name("percent") {
            normalize_numeric_token(m.as_str())
        } else if let Some(m) = caps.name("number") {
            normalize_numeric_token(m.as_str())
        } else if let Some(m) = caps.name("acronym") {
            m.as_str().to_string()
        } else {
            continue;
        };
        if !token.is_empty() {
            *out.entry(token).or_insert(0) += 1;
        }
    }
    out
}

fn normalize_numeric_token(raw: &str) -> String {
    raw.chars()
        .filter(|c| !c.is_whitespace() && *c != ',')
        .collect()
}

fn is_header_footer_bbox(b: NormBox) -> bool {
    b.bottom <= 0.12 || b.top >= 0.88
}

fn is_header_footer_kind(kind: &str) -> bool {
    let k = kind.to_ascii_lowercase();
    k.contains("header") || k.contains("footer") || k.contains("page_number") || k == "folio"
}

fn normalize_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn compact_ws(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

fn looks_like_page_number(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return false;
    }
    PAGE_NUMBER_RE
        .as_ref()
        .is_some_and(|re| re.is_match(trimmed))
}

fn matches_edge_spans(preview: &str, spans: &[RawTextSpan]) -> bool {
    let cleaned = preview
        .trim()
        .trim_end_matches('…')
        .trim_end_matches("...")
        .trim();
    let needle = normalize_ws(cleaned);
    let needle_compact = compact_ws(cleaned);
    if needle.is_empty() {
        return false;
    }
    let needle_chars = needle.chars().count();

    let mut top_parts = Vec::new();
    let mut bot_parts = Vec::new();
    for sp in spans {
        let t = sp.text.trim();
        if t.is_empty() {
            continue;
        }
        if sp.bbox.bottom <= 0.12 {
            if normalize_ws(t) == needle {
                return true;
            }
            top_parts.push(t);
        } else if sp.bbox.top >= 0.88 {
            if normalize_ws(t) == needle {
                return true;
            }
            bot_parts.push(t);
        }
    }

    if needle_chars < 2 {
        return false;
    }

    for parts in [top_parts, bot_parts] {
        if parts.is_empty() {
            continue;
        }
        let joined = normalize_ws(&parts.join(" "));
        if joined.contains(&needle) {
            return true;
        }
        let joined_compact = compact_ws(&parts.join(""));
        if !needle_compact.is_empty() && joined_compact.contains(&needle_compact) {
            return true;
        }
    }
    false
}

fn looks_like_titled_page_folio(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 80 {
        return false;
    }
    if trimmed
        .chars()
        .any(|c| matches!(c, '₩' | '$' | '¥' | '€' | '£' | '%' | ',' | '.'))
    {
        return false;
    }
    // Check trailing "N / M" or "N/M" folio suffix (e.g. "수필 선집 · 1 / 2" or "Essay — 3/12")
    let Some(slash_idx) = trimmed.rfind('/') else {
        return false;
    };
    let right_raw = trimmed[slash_idx + 1..].trim();
    let Ok(total) = right_raw.parse::<u32>() else {
        return false;
    };
    if total == 0 || total > 9999 {
        return false;
    }
    let left_part = trimmed[..slash_idx].trim_end();
    let num_start = left_part
        .rfind(|c: char| !c.is_ascii_digit())
        .map(|i| i + left_part[i..].chars().next().map_or(1, char::len_utf8))
        .unwrap_or(0);
    let left_num_raw = &left_part[num_start..];
    let Ok(cur) = left_num_raw.parse::<u32>() else {
        return false;
    };
    if cur == 0 || cur > total {
        return false;
    }
    let prefix = left_part[..num_start].trim();
    // Prefix must not carry financial or multi-number data
    !prefix.chars().any(|c| c.is_ascii_digit())
}

fn has_ascii_word(haystack_lower: &str, word: &str) -> bool {
    haystack_lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|tok| tok == word)
}

fn has_issue_no_cue(lower: &str) -> bool {
    let bytes = lower.as_bytes();
    let mut i = 0;
    while i + 2 <= bytes.len() {
        if &bytes[i..i + 2] == b"no" {
            let left_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
            let mut j = i + 2;
            let has_dot = j < bytes.len() && bytes[j] == b'.';
            if has_dot {
                j += 1;
            }
            let right_sep = j < bytes.len() && !bytes[j].is_ascii_alphanumeric();
            if left_ok && right_sep {
                while j < bytes.len() && matches!(bytes[j], b' ' | b'\t' | b'#' | b':') {
                    j += 1;
                }
                if j < bytes.len() && bytes[j].is_ascii_digit() {
                    let num_start = j;
                    while j < bytes.len() && bytes[j].is_ascii_digit() {
                        j += 1;
                    }
                    let num_len = j - num_start;
                    let not_decimal = j >= bytes.len() || bytes[j] != b'.';
                    if (1..=4).contains(&num_len) && not_decimal {
                        if has_dot {
                            return true;
                        }
                        let next_after = lower[j..].trim_start();
                        if next_after.is_empty()
                            || next_after.starts_with(',')
                            || next_after.starts_with('(')
                            || next_after.starts_with('/')
                            || next_after.starts_with('-')
                            || next_after.starts_with('·')
                        {
                            return true;
                        }
                    }
                }
            }
        }
        i += 1;
    }
    false
}

fn has_cjk_vol_issue(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    for (idx, &c) in chars.iter().enumerate() {
        if matches!(c, '권' | '호' | '巻' | '号') && idx > 0 && chars[idx - 1].is_ascii_digit() {
            let mut k = idx - 1;
            while k > 0 && chars[k - 1].is_ascii_digit() {
                k -= 1;
            }
            if matches!(c, '권' | '巻') || (k > 0 && matches!(chars[k - 1], '제' | '第')) {
                return true;
            }
        }
    }
    false
}

fn looks_like_year_only_header(text: &str) -> bool {
    let numeric_tokens: Vec<String> = extract_critical_tokens(text)
        .into_keys()
        .filter(|tok| tok.chars().any(|c| c.is_ascii_digit()))
        .collect();
    if numeric_tokens.is_empty() {
        return false;
    }
    numeric_tokens.iter().all(|tok| {
        tok.len() == 4
            && tok.bytes().all(|b| b.is_ascii_digit())
            && matches!(tok.parse::<u32>(), Ok(1900..=2099))
    })
}

fn has_substantive_contact_cues(text_preview: &str) -> bool {
    let lower = text_preview.to_ascii_lowercase();
    lower.contains("corresponding author")
        || lower.contains("e-mail")
        || lower.contains("email:")
        || lower.contains("tel:")
        || lower.contains("tel.")
        || lower.contains("fax:")
        || text_preview.contains("교신저자")
        || text_preview.contains("연락처")
        || text_preview.split_whitespace().any(|tok| {
            let trimmed =
                tok.trim_matches(|c: char| matches!(c, '(' | ')' | ',' | ';' | '<' | '>'));
            if let Some((local, domain)) = trimmed.split_once('@') {
                !local.is_empty() && domain.contains('.') && domain.len() >= 4
            } else {
                false
            }
        })
}

fn looks_like_bibliographic_journal_hf(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 220 {
        return false;
    }
    if trimmed
        .chars()
        .any(|c| matches!(c, '₩' | '$' | '¥' | '€' | '£' | '%' | '\t' | '|'))
    {
        return false;
    }
    if has_substantive_contact_cues(trimmed) {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    let has_issn =
        lower.contains("eissn") || lower.contains("pissn") || has_ascii_word(&lower, "issn");
    let has_doi =
        lower.contains("doi.org/") || lower.contains("doi:") || has_ascii_word(&lower, "doi");
    let has_www =
        lower.contains("www.") || lower.contains("http://") || lower.contains("https://");
    let has_vol = has_ascii_word(&lower, "vol")
        || has_ascii_word(&lower, "volume")
        || has_cjk_vol_issue(trimmed);
    let has_no = has_issue_no_cue(&lower);
    has_issn
        || has_doi
        || has_www
        || has_vol
        || has_no
        || looks_like_year_only_header(trimmed)
}

fn has_financial_or_multi_numeric_tokens(text_preview: &str, allow_biblio_hf: bool) -> bool {
    if text_preview
        .chars()
        .any(|c| matches!(c, '₩' | '$' | '¥' | '€' | '£'))
    {
        return true;
    }
    if looks_like_page_number(text_preview) || looks_like_titled_page_folio(text_preview) {
        return false;
    }
    if allow_biblio_hf && looks_like_bibliographic_journal_hf(text_preview) {
        return false;
    }
    let numeric_count: usize = extract_critical_tokens(text_preview)
        .iter()
        .filter(|(tok, _)| tok.chars().any(|c| c.is_ascii_digit()))
        .map(|(_, &cnt)| cnt)
        .sum();
    numeric_count >= 2
}

fn is_verified_dropped_element(
    kind: &str,
    text_preview: &str,
    bbox: Option<NormBox>,
    spans: &[RawTextSpan],
) -> bool {
    if has_substantive_contact_cues(text_preview) {
        return false;
    }
    let k = kind.to_ascii_lowercase();
    let is_hf_kind = is_header_footer_kind(&k);
    let allow_biblio_hf = is_hf_kind && (spans.is_empty() || bbox.is_none());
    if has_financial_or_multi_numeric_tokens(text_preview, allow_biblio_hf) {
        return false;
    }
    match (is_hf_kind, bbox) {
        (true, Some(b)) => is_header_footer_bbox(b),
        (true, None) => {
            looks_like_page_number(text_preview) || matches_edge_spans(text_preview, spans)
        }
        (_, Some(b)) if k == "watermark" => b.area() > 0.0,
        _ => false,
    }
}

fn multiset_subtract(target: &mut BTreeMap<String, usize>, drop: &BTreeMap<String, usize>) {
    for (k, &v) in drop {
        if let Some(entry) = target.get_mut(k) {
            if *entry <= v {
                target.remove(k);
            } else {
                *entry -= v;
            }
        }
    }
}

fn check_crit_tok_f1(draft: &PageDraft, signals: &PageSignals, body_text: &str) -> VerifyCheck {
    if draft.anchor_trust == AnchorTrust::None {
        return VerifyCheck {
            name: "crit_tok_f1".into(),
            tier: 0,
            passed: true,
            score: None,
            threshold: None,
            detail: "skipped (anchor_trust=none; no trustworthy native text layer)".into(),
        };
    }

    let mut native_tokens = extract_critical_tokens(&signals.sanitized_text);
    // Subtract ONLY verified header/footer/page_number/watermark drops to avoid silent token laundering.
    for el in &draft.dropped_elements {
        if is_verified_dropped_element(&el.kind, &el.text_preview, el.bbox, &signals.spans) {
            let dropped = extract_critical_tokens(&el.text_preview);
            multiset_subtract(&mut native_tokens, &dropped);
        }
    }
    let draft_tokens = extract_critical_tokens(body_text);

    let native_total: usize = native_tokens.values().sum();
    let draft_total: usize = draft_tokens.values().sum();
    if native_total == 0 && draft_total == 0 {
        return VerifyCheck {
            name: "crit_tok_f1".into(),
            tier: 0,
            passed: true,
            score: Some(1.0),
            threshold: Some(1.0),
            detail: "no critical tokens on page".into(),
        };
    }

    let mut overlap = 0usize;
    let mut missing = Vec::new();
    let mut extra = Vec::new();
    let keys: BTreeSet<&String> = native_tokens.keys().chain(draft_tokens.keys()).collect();
    for k in keys {
        let n = native_tokens.get(k).copied().unwrap_or(0);
        let d = draft_tokens.get(k).copied().unwrap_or(0);
        overlap += n.min(d);
        if n > d && missing.len() < 8 {
            missing.push(k.clone());
        }
        if d > n && extra.len() < 8 {
            extra.push(k.clone());
        }
    }

    let f1 = (2.0 * overlap as f32) / ((native_total + draft_total) as f32);
    let threshold = match draft.anchor_trust {
        AnchorTrust::High => 0.99,
        AnchorTrust::Partial => 0.90,
        AnchorTrust::None => 0.0,
    };
    let passed = f1 >= threshold;
    let detail = if passed {
        format!("overlap={overlap}/{native_total} (draft={draft_total})")
    } else {
        format!(
            "f1={f1:.3} missing={missing:?} extra={extra:?} (native={native_total}, draft={draft_total})"
        )
    };

    VerifyCheck {
        name: "crit_tok_f1".into(),
        tier: 0,
        passed,
        score: Some(f1),
        threshold: Some(threshold),
        detail,
    }
}

/// Curated unambiguous Traditional <-> Simplified Chinese pairs.
/// Intentionally excludes ambiguous pairs valid in both scripts (e.g. 后/後, 干/乾, 面/麵, 里/裡, 台/臺, 只/隻).
const TRAD_SIMP_PAIRS: &[(char, char)] = &[
    ('體', '体'),
    ('國', '国'),
    ('學', '学'),
    ('書', '书'),
    ('時', '时'),
    ('經', '经'),
    ('過', '过'),
    ('這', '这'),
    ('為', '为'),
    ('說', '说'),
    ('話', '话'),
    ('語', '语'),
    ('讀', '读'),
    ('寫', '写'),
    ('專', '专'),
    ('業', '业'),
    ('發', '发'),
    ('對', '对'),
    ('與', '与'),
    ('從', '从'),
    ('來', '来'),
    ('動', '动'),
    ('實', '实'),
    ('現', '现'),
    ('關', '关'),
    ('開', '开'),
    ('門', '门'),
    ('問', '问'),
    ('間', '间'),
    ('長', '长'),
    ('東', '东'),
    ('車', '车'),
    ('馬', '马'),
    ('鳥', '鸟'),
    ('魚', '鱼'),
    ('風', '风'),
    ('電', '电'),
    ('雲', '云'),
    ('飛', '飞'),
    ('點', '点'),
    ('黨', '党'),
    ('總', '总'),
    ('結', '结'),
    ('線', '线'),
    ('網', '网'),
    ('羅', '罗'),
    ('義', '义'),
    ('買', '买'),
    ('賣', '卖'),
    ('貝', '贝'),
    ('費', '费'),
    ('資', '资'),
    ('財', '财'),
    ('轉', '转'),
    ('輪', '轮'),
    ('邊', '边'),
    ('進', '进'),
    ('遠', '远'),
    ('選', '选'),
    ('還', '还'),
    ('運', '运'),
    ('億', '亿'),
    ('萬', '万'),
    ('華', '华'),
    ('廣', '广'),
    ('廠', '厂'),
    ('應', '应'),
    ('慶', '庆'),
    ('廳', '厅'),
    ('變', '变'),
    ('讓', '让'),
    ('證', '证'),
    ('議', '议'),
    ('論', '论'),
    ('識', '识'),
    ('試', '试'),
    ('該', '该'),
    ('設', '设'),
    ('計', '计'),
    ('許', '许'),
    ('記', '记'),
    ('訪', '访'),
    ('訴', '诉'),
    ('評', '评'),
    ('調', '调'),
    ('請', '请'),
    ('謝', '谢'),
    ('誰', '谁'),
    ('護', '护'),
    ('譯', '译'),
    ('觀', '观'),
    ('見', '见'),
    ('規', '规'),
    ('覺', '觉'),
    ('觸', '触'),
    ('親', '亲'),
    ('類', '类'),
    ('顯', '显'),
    ('題', '题'),
    ('頭', '头'),
    ('館', '馆'),
    ('飯', '饭'),
    ('飲', '饮'),
    ('機', '机'),
    ('構', '构'),
    ('權', '权'),
    ('橋', '桥'),
    ('樹', '树'),
    ('條', '条'),
    ('檢', '检'),
    ('樣', '样'),
    ('樂', '乐'),
    ('標', '标'),
    ('歲', '岁'),
    ('歸', '归'),
    ('氣', '气'),
    ('漢', '汉'),
    ('濟', '济'),
    ('無', '无'),
    ('區', '区'),
    ('雙', '双'),
    ('認', '认'),
];

fn check_tc_sc_drift(signals: &PageSignals, text: &str) -> VerifyCheck {
    let expected = signals.detected_lang;
    if !matches!(expected, LangTag::ZhHant | LangTag::ZhHans) {
        return VerifyCheck {
            name: "tc_sc_drift".into(),
            tier: 0,
            passed: true,
            score: None,
            threshold: None,
            detail: "skipped (not zh-Hans/zh-Hant)".into(),
        };
    }

    let mut trad_hits = 0usize;
    let mut simp_hits = 0usize;
    let mut wrong_samples = Vec::new();
    for ch in text.chars() {
        for &(t, s) in TRAD_SIMP_PAIRS {
            if ch == t {
                trad_hits += 1;
                if expected == LangTag::ZhHans
                    && wrong_samples.len() < 6
                    && !wrong_samples.contains(&ch)
                {
                    wrong_samples.push(ch);
                }
                break;
            } else if ch == s {
                simp_hits += 1;
                if expected == LangTag::ZhHant
                    && wrong_samples.len() < 6
                    && !wrong_samples.contains(&ch)
                {
                    wrong_samples.push(ch);
                }
                break;
            }
        }
    }

    let total = trad_hits + simp_hits;
    if total == 0 {
        return VerifyCheck {
            name: "tc_sc_drift".into(),
            tier: 0,
            passed: true,
            score: Some(1.0),
            threshold: Some(0.95),
            detail: "no tracked TC/SC diagnostic chars".into(),
        };
    }

    let wrong = match expected {
        LangTag::ZhHant => simp_hits,
        LangTag::ZhHans => trad_hits,
        _ => 0,
    };
    let purity = 1.0 - (wrong as f32 / total as f32);
    let threshold = 0.95f32;
    let passed = wrong == 0 || purity >= threshold;
    let detail = if passed {
        format!("lang={expected:?} purity={purity:.3} (trad={trad_hits}, simp={simp_hits})")
    } else {
        format!(
            "lang={expected:?} drift detected: purity={purity:.3} wrong={wrong}/{total} samples={wrong_samples:?}"
        )
    };

    VerifyCheck {
        name: "tc_sc_drift".into(),
        tier: 0,
        passed,
        score: Some(purity),
        threshold: Some(threshold),
        detail,
    }
}

fn check_script_preservation(signals: &PageSignals, text: &str) -> VerifyCheck {
    let min_chars = 20usize;
    let native_count = match signals.detected_lang {
        LangTag::Ko => signals
            .sanitized_text
            .chars()
            .filter(|&c| is_hangul(c))
            .count(),
        LangTag::Ja => signals
            .sanitized_text
            .chars()
            .filter(|&c| is_kana(c) || is_han(c))
            .count(),
        LangTag::ZhHans | LangTag::ZhHant => signals
            .sanitized_text
            .chars()
            .filter(|&c| is_han(c))
            .count(),
        _ => {
            return VerifyCheck {
                name: "script_preservation".into(),
                tier: 0,
                passed: true,
                score: None,
                threshold: None,
                detail: "skipped (non-CJK page)".into(),
            };
        }
    };
    if native_count < min_chars {
        return VerifyCheck {
            name: "script_preservation".into(),
            tier: 0,
            passed: true,
            score: None,
            threshold: None,
            detail: "skipped (insufficient native CJK sample)".into(),
        };
    }

    let draft_total = text.chars().filter(|c| !c.is_whitespace()).count().max(1);
    let native_total = signals
        .sanitized_text
        .chars()
        .filter(|c| !c.is_whitespace())
        .count()
        .max(1);
    let draft_target = match signals.detected_lang {
        LangTag::Ko => text.chars().filter(|&c| is_hangul(c)).count(),
        LangTag::Ja => text.chars().filter(|&c| is_kana(c) || is_han(c)).count(),
        LangTag::ZhHans | LangTag::ZhHant => text.chars().filter(|&c| is_han(c)).count(),
        _ => 0,
    };

    let native_ratio = native_count as f32 / native_total as f32;
    let draft_ratio = draft_target as f32 / draft_total as f32;
    let retention = (draft_ratio / native_ratio.max(0.01)).clamp(0.0, 1.0);
    let passed = retention >= 0.70;

    VerifyCheck {
        name: "script_preservation".into(),
        tier: 0,
        passed,
        score: Some(retention),
        threshold: Some(0.70),
        detail: format!(
            "lang={:?} native_ratio={native_ratio:.2} draft_ratio={draft_ratio:.2} retention={retention:.2}",
            signals.detected_lang
        ),
    }
}

fn is_hangul(c: char) -> bool {
    matches!(c as u32, 0xAC00..=0xD7A3 | 0x1100..=0x11FF | 0x3130..=0x318F)
}

fn is_kana(c: char) -> bool {
    matches!(c as u32, 0x3040..=0x30FF | 0x31F0..=0x31FF)
}

fn is_han(c: char) -> bool {
    matches!(c as u32, 0x4E00..=0x9FFF | 0x3400..=0x4DBF)
}

fn is_non_decorative_slot(kind: RegionKind) -> bool {
    matches!(
        kind,
        RegionKind::Figure
            | RegionKind::Chart
            | RegionKind::Diagram
            | RegionKind::Table
            | RegionKind::Formula
    )
}

/// Find any unrendered `{{FIGURE:...}}`, `{{TABLE:...}}`, or `{{EQ:...}}` placeholders in `text`.
pub fn find_dangling_placeholders(text: &str) -> Vec<String> {
    let Some(re) = PLACEHOLDER_RE.as_ref() else {
        return Vec::new();
    };
    re.find_iter(text).map(|m| m.as_str().to_string()).collect()
}

fn check_slot_accounting_bijection(
    draft: &PageDraft,
    signals: &PageSignals,
    expected_slots: &[RegionBox],
    all_text: &str,
) -> VerifyCheck {
    let accounted_ids: BTreeSet<&str> = draft
        .slot_accounting
        .iter()
        .map(|s| s.slot_id.as_str())
        .chain(draft.slot_accounting.iter().map(|s| s.region_id.as_str()))
        .collect();

    let mut missing_slots = Vec::new();
    let mut unverified_discards = Vec::new();
    for region in expected_slots {
        if !is_non_decorative_slot(region.kind) {
            continue;
        }
        if !accounted_ids.contains(region.id.as_str()) {
            missing_slots.push(region.id.clone());
            continue;
        }
        if let Some(entry) = draft
            .slot_accounting
            .iter()
            .find(|s| s.slot_id == region.id || s.region_id == region.id)
            && let SlotDisposition::Discarded(reason) = &entry.disposition
        {
            let verified_source = matches!(
                entry.verified_by.as_str(),
                "tier1_crop_halo" | "user_hitl" | "tier0_native"
            );
            if region.snapped_bbox.area() >= 0.015 && (!verified_source || reason.trim().is_empty())
            {
                unverified_discards.push(region.id.clone());
            }
        }
    }

    let dangling = find_dangling_placeholders(all_text);

    // Prevent silent VLM laundering of real body paragraphs into dropped_elements.
    // On rotated or empty-span pages, accept legitimate non-financial running H/F or watermark drops
    // so Tier-0 does not falsely cap proxy_score at 75.0.
    let page_rotated_or_empty_spans = signals.spans.is_empty()
        || signals.transform.rotation_deg != 0
        || signals.spans.iter().any(|s| s.angle_deg.abs() > 1.0);
    let mut unverified_drops = Vec::new();
    for el in &draft.dropped_elements {
        let k = el.kind.to_ascii_lowercase();
        let is_hf = is_header_footer_kind(&k);
        let hf_or_wm = is_hf || k == "watermark";
        let allow_biblio_hf = is_hf && (signals.spans.is_empty() || el.bbox.is_none());
        let blocked_drop = has_substantive_contact_cues(&el.text_preview)
            || has_financial_or_multi_numeric_tokens(&el.text_preview, allow_biblio_hf);
        let tolerated_rot_or_empty = page_rotated_or_empty_spans && hf_or_wm && !blocked_drop;
        if !is_verified_dropped_element(&el.kind, &el.text_preview, el.bbox, &signals.spans)
            && !tolerated_rot_or_empty
        {
            unverified_drops.push(format!(
                "{}({})",
                el.kind,
                truncate_chars(&el.text_preview, 18)
            ));
        }
    }

    // Ensure every Figure block references a live accounted slot.
    let mut orphan_figure_blocks = Vec::new();
    for block in &draft.blocks {
        collect_orphan_figure_blocks(block, &draft.slot_accounting, &mut orphan_figure_blocks);
    }

    let issue_count = missing_slots.len()
        + dangling.len()
        + unverified_discards.len()
        + unverified_drops.len()
        + orphan_figure_blocks.len();
    let passed = issue_count == 0;
    let total_expected = expected_slots
        .iter()
        .filter(|r| is_non_decorative_slot(r.kind))
        .count()
        .max(1);
    let score = if passed {
        1.0
    } else {
        (1.0 - (issue_count as f32 / (total_expected + 2) as f32)).clamp(0.0, 0.85)
    };

    let mut parts = Vec::new();
    if !missing_slots.is_empty() {
        parts.push(format!("missing_slots={missing_slots:?}"));
    }
    if !dangling.is_empty() {
        parts.push(format!("dangling_placeholders={dangling:?}"));
    }
    if !unverified_discards.is_empty() {
        parts.push(format!("unverified_discards={unverified_discards:?}"));
    }
    if !unverified_drops.is_empty() {
        parts.push(format!("unverified_dropped_elements={unverified_drops:?}"));
    }
    if !orphan_figure_blocks.is_empty() {
        parts.push(format!("orphan_figure_blocks={orphan_figure_blocks:?}"));
    }

    VerifyCheck {
        name: "slot_accounting_bijection".into(),
        tier: 0,
        passed,
        score: Some(score),
        threshold: Some(1.0),
        detail: if parts.is_empty() {
            "all slots accounted, zero dangling placeholders".into()
        } else {
            parts.join("; ")
        },
    }
}

fn collect_orphan_figure_blocks(
    block: &Block,
    ledger: &[unspine_core::SlotLedgerEntry],
    out: &mut Vec<String>,
) {
    match block {
        Block::Figure { slot_id, id, .. } => {
            let ok = ledger.iter().any(|s| {
                (s.slot_id == *slot_id || s.region_id == *slot_id)
                    && matches!(
                        s.disposition,
                        SlotDisposition::Placed
                            | SlotDisposition::PlacedInline
                            | SlotDisposition::RasterFallback
                    )
            });
            if !ok {
                out.push(format!("{id}->{slot_id}"));
            }
        }
        Block::Blockquote { blocks, .. } | Block::Callout { blocks, .. } => {
            for b in blocks {
                collect_orphan_figure_blocks(b, ledger, out);
            }
        }
        _ => {}
    }
}

fn check_footnote_bijection(draft: &PageDraft) -> VerifyCheck {
    let mut local_refs = BTreeSet::new();
    let mut external_refs = BTreeSet::new();
    let mut defs = BTreeSet::new();
    let mut ref_labels_by_note: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

    for block in &draft.blocks {
        collect_footnotes_in_block_with_labels(
            block,
            &mut local_refs,
            &mut external_refs,
            &mut defs,
            &mut ref_labels_by_note,
        );
    }

    if local_refs.is_empty() && external_refs.is_empty() && defs.is_empty() {
        return VerifyCheck {
            name: "footnote_bijection".into(),
            tier: 0,
            passed: true,
            score: Some(1.0),
            threshold: Some(1.0),
            detail: "no footnotes on page".into(),
        };
    }

    let missing_defs: Vec<String> = local_refs.difference(&defs).cloned().collect();
    let orphan_defs: Vec<String> = defs.difference(&local_refs).cloned().collect();
    let dup_label_collisions: Vec<String> = if orphan_defs.is_empty() {
        Vec::new()
    } else {
        ref_labels_by_note
            .iter()
            .filter(|(_, labels)| labels.len() >= 2)
            .map(|(note_id, labels)| {
                let list: Vec<&str> = labels.iter().map(String::as_str).collect();
                format!("{note_id}:{list:?}")
            })
            .collect()
    };

    let deferred_missing = !missing_defs.is_empty() && draft.continues_next_page;
    let deferred_orphans = !orphan_defs.is_empty() && draft.continues_prev_page;

    let hard_missing = !missing_defs.is_empty() && !deferred_missing;
    let hard_orphans = !orphan_defs.is_empty() && !deferred_orphans;
    let hard_collision = !dup_label_collisions.is_empty();
    let passed = !hard_missing && !hard_orphans && !hard_collision;

    let total = (local_refs.len() + defs.len()).max(1);
    let score = if passed && missing_defs.is_empty() && orphan_defs.is_empty() {
        1.0
    } else if passed {
        0.90
    } else {
        let errs = usize::from(hard_missing) * missing_defs.len()
            + usize::from(hard_orphans) * orphan_defs.len()
            + dup_label_collisions.len();
        (1.0 - errs as f32 / total as f32).clamp(0.0, 0.85)
    };

    let mut notes = Vec::new();
    if !missing_defs.is_empty() {
        let label = if deferred_missing {
            "open_cross_page_refs"
        } else {
            "missing_defs"
        };
        notes.push(format!("{label}={missing_defs:?}"));
    }
    if !orphan_defs.is_empty() {
        let label = if deferred_orphans {
            "continued_prev_defs"
        } else {
            "orphan_defs"
        };
        notes.push(format!("{label}={orphan_defs:?}"));
    }
    if !dup_label_collisions.is_empty() {
        notes.push(format!("duplicate_ref_labels={dup_label_collisions:?}"));
    }
    if !external_refs.is_empty() {
        notes.push(format!("external_refs={}", external_refs.len()));
    }

    VerifyCheck {
        name: "footnote_bijection".into(),
        tier: 0,
        passed,
        score: Some(score),
        threshold: Some(1.0),
        detail: if notes.is_empty() {
            format!("all {} footnote(s) paired", defs.len())
        } else {
            notes.join("; ")
        },
    }
}

pub(crate) fn collect_footnotes_in_block(
    block: &Block,
    local_refs: &mut BTreeSet<String>,
    external_refs: &mut BTreeSet<String>,
    defs: &mut BTreeSet<String>,
) {
    let mut ignored_labels = BTreeMap::new();
    collect_footnotes_in_block_with_labels(
        block,
        local_refs,
        external_refs,
        defs,
        &mut ignored_labels,
    );
}

fn collect_footnotes_in_block_with_labels(
    block: &Block,
    local_refs: &mut BTreeSet<String>,
    external_refs: &mut BTreeSet<String>,
    defs: &mut BTreeSet<String>,
    ref_labels_by_note: &mut BTreeMap<String, BTreeSet<String>>,
) {
    match block {
        Block::Heading { content, .. } | Block::Paragraph { content, .. } => {
            for inl in content {
                collect_footnotes_in_inline(inl, local_refs, external_refs, ref_labels_by_note);
            }
        }
        Block::List { items, .. } => {
            for item in items {
                for inl in item {
                    collect_footnotes_in_inline(inl, local_refs, external_refs, ref_labels_by_note);
                }
            }
        }
        Block::Blockquote { blocks, .. } | Block::Callout { blocks, .. } => {
            for b in blocks {
                collect_footnotes_in_block_with_labels(
                    b,
                    local_refs,
                    external_refs,
                    defs,
                    ref_labels_by_note,
                );
            }
        }
        Block::Table {
            caption,
            headers,
            rows,
            ..
        } => {
            if let Some(cap) = caption {
                for inl in cap {
                    collect_footnotes_in_inline(inl, local_refs, external_refs, ref_labels_by_note);
                }
            }
            for row in headers.iter().chain(rows.iter()) {
                for cell in &row.cells {
                    for inl in &cell.content {
                        collect_footnotes_in_inline(
                            inl,
                            local_refs,
                            external_refs,
                            ref_labels_by_note,
                        );
                    }
                }
            }
        }
        Block::Figure { caption, .. } => {
            if let Some(cap) = caption {
                for inl in cap {
                    collect_footnotes_in_inline(inl, local_refs, external_refs, ref_labels_by_note);
                }
            }
        }
        Block::FootnoteDef {
            note_id, content, ..
        } => {
            defs.insert(note_id.clone());
            for inl in content {
                collect_footnotes_in_inline(inl, local_refs, external_refs, ref_labels_by_note);
            }
        }
        Block::CodeBlock { .. }
        | Block::Equation { .. }
        | Block::ThematicBreak { .. }
        | Block::PageBreak { .. } => {}
    }
}

fn collect_footnotes_in_inline(
    inline: &Inline,
    local_refs: &mut BTreeSet<String>,
    external_refs: &mut BTreeSet<String>,
    ref_labels_by_note: &mut BTreeMap<String, BTreeSet<String>>,
) {
    match inline {
        Inline::NoteRef {
            note_id,
            label,
            target_href,
            ..
        } => {
            if target_href
                .as_deref()
                .is_some_and(|h| !h.is_empty() && !h.starts_with('#'))
            {
                external_refs.insert(note_id.clone());
            } else {
                local_refs.insert(note_id.clone());
                let trimmed = label.trim();
                if !trimmed.is_empty() {
                    ref_labels_by_note
                        .entry(note_id.clone())
                        .or_default()
                        .insert(trimmed.to_string());
                }
            }
        }
        Inline::Strong { children }
        | Inline::Emphasis { children }
        | Inline::Underline { children }
        | Inline::Strike { children }
        | Inline::Sup { children }
        | Inline::Sub { children }
        | Inline::SmallCaps { children }
        | Inline::Bidi { children, .. }
        | Inline::Lang { children, .. } => {
            for c in children {
                collect_footnotes_in_inline(c, local_refs, external_refs, ref_labels_by_note);
            }
        }
        _ => {}
    }
}

fn check_non_empty_content(draft: &PageDraft, signals: &PageSignals) -> VerifyCheck {
    if signals.is_blank || draft.route == PageRoute::SkipBlank {
        return VerifyCheck {
            name: "non_empty_content".into(),
            tier: 0,
            passed: true,
            score: Some(1.0),
            threshold: Some(1.0),
            detail: if signals.is_blank {
                "blank source page".into()
            } else {
                "skipped blank page".into()
            },
        };
    }

    let is_raster_fallback = matches!(draft.degraded, Some(DegradedReason::RasterFallback))
        || draft.verify_state == PageVerifyState::FallbackRaster
        || (draft.route == PageRoute::FixedLayoutRaster && draft.degraded.is_some());
    let has_substantive_block = draft.blocks.iter().any(|b| match b {
        Block::PageBreak { .. } | Block::ThematicBreak { .. } => false,
        Block::Figure { .. } | Block::Table { .. } | Block::Equation { .. } => true,
        other => !other.plain_text().trim().is_empty(),
    });

    let passed = has_substantive_block || is_raster_fallback;
    VerifyCheck {
        name: "non_empty_content".into(),
        tier: 0,
        passed,
        score: Some(if is_raster_fallback {
            0.50
        } else if passed {
            1.0
        } else {
            0.0
        }),
        threshold: Some(1.0),
        detail: if is_raster_fallback {
            "preserved via RasterFallback (degraded)".into()
        } else if passed {
            format!("{} block(s) present", draft.blocks.len())
        } else {
            "non-blank PDF page produced empty blocks without RasterFallback".into()
        },
    }
}

fn check_repetition_and_refusal(text: &str) -> VerifyCheck {
    const REFUSAL_PATTERNS: &[&str] = &[
        "i cannot transcribe",
        "i'm sorry, i cannot",
        "as an ai",
        "죄송합니다",
        "판독할 수 없",
        "無法辨識",
        "読み取れません",
    ];
    let lower = text.to_ascii_lowercase();
    for pat in REFUSAL_PATTERNS {
        if lower.contains(pat) || text.contains(pat) {
            return VerifyCheck {
                name: "repetition_and_refusal".into(),
                tier: 0,
                passed: false,
                score: Some(0.0),
                threshold: Some(1.0),
                detail: format!("possible refusal phrase detected: {pat}"),
            };
        }
    }

    // Check for 3+ consecutive repeats of any 24-char slice (skipping markdown/ASCII rule runs).
    let chars: Vec<char> = text.chars().collect();
    let win = 24usize;
    if chars.len() >= win * 3 {
        let mut i = 0usize;
        while i + win * 3 <= chars.len() {
            let chunk = &chars[i..i + win];
            let unique: BTreeSet<char> = chunk.iter().copied().collect();
            if unique.len() >= 4
                && chunk == &chars[i + win..i + win * 2]
                && chunk == &chars[i + win * 2..i + win * 3]
            {
                let snippet: String = chunk.iter().collect();
                return VerifyCheck {
                    name: "repetition_and_refusal".into(),
                    tier: 0,
                    passed: false,
                    score: Some(0.1),
                    threshold: Some(1.0),
                    detail: format!("repetition loop detected: {snippet:?}"),
                };
            }
            i += 1;
        }
    }

    VerifyCheck {
        name: "repetition_and_refusal".into(),
        tier: 0,
        passed: true,
        score: Some(1.0),
        threshold: Some(1.0),
        detail: "no refusal or repetition loop".into(),
    }
}

/// Plain text extracted from `draft.blocks` (for content comparisons such as `crit_tok_f1`).
pub fn draft_plain_text(draft: &PageDraft) -> String {
    draft
        .blocks
        .iter()
        .map(Block::plain_text)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Collects all textual strings in `draft.blocks` including metadata fields (`alt`, `title`, `rt`,
/// `latex`, `code`) so encoding and placeholder checks cannot miss hidden fields.
pub fn collect_all_draft_text(draft: &PageDraft) -> String {
    let mut parts = Vec::new();
    for block in &draft.blocks {
        collect_all_block_text(block, &mut parts);
    }
    parts.join("\n")
}

pub(crate) fn collect_all_block_text(block: &Block, out: &mut Vec<String>) {
    match block {
        Block::Heading { content, .. }
        | Block::Paragraph { content, .. }
        | Block::FootnoteDef { content, .. } => {
            for inl in content {
                collect_all_inline_text(inl, out);
            }
        }
        Block::List { items, .. } => {
            for item in items {
                for inl in item {
                    collect_all_inline_text(inl, out);
                }
            }
        }
        Block::Blockquote { blocks, .. } => {
            for b in blocks {
                collect_all_block_text(b, out);
            }
        }
        Block::Callout { title, blocks, .. } => {
            if let Some(t) = title {
                out.push(t.clone());
            }
            for b in blocks {
                collect_all_block_text(b, out);
            }
        }
        Block::CodeBlock { code, .. } => out.push(code.clone()),
        Block::Table {
            caption,
            headers,
            rows,
            ..
        } => {
            if let Some(cap) = caption {
                for inl in cap {
                    collect_all_inline_text(inl, out);
                }
            }
            for row in headers.iter().chain(rows.iter()) {
                for cell in &row.cells {
                    for inl in &cell.content {
                        collect_all_inline_text(inl, out);
                    }
                }
            }
        }
        Block::Figure { caption, alt, .. } => {
            out.push(alt.clone());
            if let Some(cap) = caption {
                for inl in cap {
                    collect_all_inline_text(inl, out);
                }
            }
        }
        Block::Equation { latex, .. } => out.push(latex.clone()),
        Block::PageBreak { label, .. } => out.push(label.clone()),
        Block::ThematicBreak { .. } => {}
    }
}

fn collect_all_inline_text(inl: &Inline, out: &mut Vec<String>) {
    match inl {
        Inline::Text { text }
        | Inline::Code { text }
        | Inline::Tcy { text }
        | Inline::EmDot { text } => {
            out.push(text.clone());
        }
        Inline::Strong { children }
        | Inline::Emphasis { children }
        | Inline::Underline { children }
        | Inline::Strike { children }
        | Inline::Sup { children }
        | Inline::Sub { children }
        | Inline::SmallCaps { children }
        | Inline::Bidi { children, .. }
        | Inline::Lang { children, .. } => {
            for c in children {
                collect_all_inline_text(c, out);
            }
        }
        Inline::Ruby { segments, .. } => {
            for s in segments {
                out.push(s.base.clone());
                out.push(s.rt.clone());
            }
        }
        Inline::NoteRef { label, .. } => out.push(label.clone()),
        Inline::Link { text, .. } => out.push(text.clone()),
        Inline::InlineFigure { alt, .. } => out.push(alt.clone()),
        Inline::InlineMath { latex, .. } => out.push(latex.clone()),
        Inline::PageBreak { label, .. } => out.push(label.clone()),
    }
}

pub(crate) fn truncate_chars(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let collected: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{collected}…")
    } else {
        collected
    }
}

fn is_hangul_char(c: char) -> bool {
    matches!(c as u32, 0xAC00..=0xD7A3 | 0x1100..=0x11FF | 0x3131..=0x318E)
}

fn is_cjk_han_or_kana(c: char) -> bool {
    matches!(
        c as u32,
        0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0x3040..=0x30FF
    )
}

fn looks_like_list_or_outline_line(t: &str) -> bool {
    let s = t.trim_start();
    if s.starts_with(['○', '●', '▪', '▫', '•', '·', '※', '–', '—', '-', '*'])
        || s.starts_with("《")
        || s.starts_with("「")
        || s.starts_with("『")
    {
        return true;
    }
    if let Some(first) = s.chars().next()
        && ('①'..='⑳').contains(&first)
    {
        return true;
    }
    // Korean outline items like `가. `, `나. `, `다. ` or `(1) ` or `1. `.
    let mut chars = s.chars();
    if let (Some(c0), Some(c1)) = (chars.next(), chars.next()) {
        if c0 == '(' && c1.is_ascii_digit() {
            return true;
        }
        if (c0.is_ascii_digit() || matches!(c0, '가' | '나' | '다' | '라' | '마' | '바' | '사'))
            && matches!(c1, '.' | ')')
        {
            return true;
        }
    }
    false
}

fn is_mid_word_open_prose_para(blk: &Block) -> Option<String> {
    let Block::Paragraph { content, .. } = blk else {
        return None;
    };
    let raw: String = content.iter().map(Inline::plain_text).collect();
    let trimmed = raw.trim();
    if trimmed.chars().count() < 15 {
        return None;
    }
    if unspine_core::cjk::is_explicit_float_note_text(trimmed)
        || unspine_core::cjk::is_caption_label_text(trimmed)
        || looks_like_list_or_outline_line(trimmed)
    {
        return None;
    }
    if unspine_core::cjk::inlines_end_with_terminal_punct(content) {
        return None;
    }
    let last = trimmed.chars().last()?;
    if matches!(
        last,
        ':' | '：' | ';' | '；' | '…' | ')' | '）' | ']' | '】' | '”' | '’' | '」' | '』'
    ) {
        return None;
    }
    Some(trimmed.to_string())
}

fn is_splice_non_prose_block(blk: &Block) -> bool {
    match blk {
        Block::Callout { .. } => true,
        Block::Paragraph { content, .. } => {
            let txt: String = content.iter().map(Inline::plain_text).collect();
            let t = txt.trim();
            if t.is_empty() || t.chars().count() > 260 {
                return false;
            }
            unspine_core::cjk::is_journal_submission_strip(t)
                || unspine_core::cjk::is_explicit_float_note_text(t)
                || unspine_core::cjk::is_caption_label_text(t)
                || looks_like_page_number(t)
                || looks_like_titled_page_folio(t)
                || looks_like_bibliographic_journal_hf(t)
        }
        _ => false,
    }
}

fn continues_broken_word_or_sentence(prev_trim: &str, next_trim: &str) -> bool {
    let (Some(prev_last), Some(next_first)) =
        (prev_trim.chars().last(), next_trim.chars().next())
    else {
        return false;
    };
    if unspine_core::cjk::is_explicit_float_note_text(next_trim)
        || unspine_core::cjk::is_caption_label_text(next_trim)
        || looks_like_list_or_outline_line(next_trim)
    {
        return false;
    }
    if matches!(prev_last, '-' | '\u{00AD}' | '\u{2010}')
        && (next_first.is_ascii_lowercase() || is_hangul_char(next_first))
    {
        return true;
    }
    if prev_last.is_ascii_alphabetic() && next_first.is_ascii_lowercase() {
        return true;
    }
    if is_hangul_char(prev_last) && is_hangul_char(next_first) {
        if unspine_core::cjk::is_ko_attached_continuation(prev_last, next_trim) {
            return true;
        }
        // Short 1-2 syllable Hangul fragment ending a broken word before punctuation or space
        // (e.g. `말라리` + `아, ...` or `귀솟음 기` + `법이 ...`).
        let first_tok = next_trim.split_whitespace().next().unwrap_or("");
        let hangul_prefix = first_tok
            .chars()
            .take_while(|&c| is_hangul_char(c))
            .count();
        let after_hangul = first_tok
            .chars()
            .nth(hangul_prefix)
            .is_none_or(|c| matches!(c, ',' | '.' | '!' | '?' | ';' | '，' | '。'));
        if (1..=2).contains(&hangul_prefix) && after_hangul {
            return true;
        }
    }
    if is_cjk_han_or_kana(prev_last)
        && is_cjk_han_or_kana(next_first)
        && !matches!(
            next_first,
            '「' | '『' | '（' | '【' | '《' | '※' | '○' | '●'
        )
    {
        return true;
    }
    false
}

/// Deterministic zero-cost detector for mid-word / mid-sentence non-prose splices on a page:
/// 1. Inline-prepended journal submission strip inside a continuing paragraph right after an open
///    mid-word paragraph (e.g., `...말라리` + `Received ... Accepted ... 아, 뎅기열...`).
/// 2. One or more non-prose metadata/folio/running-HF/callout blocks (`k+1..=k+m`) sandwiched
///    between a mid-word open paragraph `k` and its continuing prose paragraph `k+m+1`.
pub fn detect_mid_word_splice_warning(blocks: &[Block]) -> Option<String> {
    let n = blocks.len();
    for k in 0..n {
        let Some(prev_txt) = is_mid_word_open_prose_para(&blocks[k]) else {
            continue;
        };

        // Pattern 1: inline-prepended journal submission strip at the start of block k+1.
        if k + 1 < n
            && let Block::Paragraph { content, .. } = &blocks[k + 1]
        {
            let next_raw: String = content.iter().map(Inline::plain_text).collect();
            if let Some((strip, rem)) =
                unspine_core::cjk::split_leading_journal_submission_strip(next_raw.trim())
                && !rem.trim().is_empty()
                && continues_broken_word_or_sentence(&prev_txt, rem.trim())
            {
                return Some(format!(
                    "inline metadata splice between {} and {}: {}",
                    blocks[k].id(),
                    blocks[k + 1].id(),
                    truncate_chars(strip, 60)
                ));
            }
        }

        // Pattern 2: 1..=6 non-prose metadata/folio/callout blocks inserted between k and k+m+1.
        let mut m = 0usize;
        while k + 1 + m < n && m < 6 && is_splice_non_prose_block(&blocks[k + 1 + m]) {
            m += 1;
        }
        if m > 0
            && k + 1 + m < n
            && let Block::Paragraph { content, .. } = &blocks[k + 1 + m]
        {
            let next_raw: String = content.iter().map(Inline::plain_text).collect();
            let next_trim = next_raw.trim();
            if next_trim.chars().count() >= 4
                && continues_broken_word_or_sentence(&prev_txt, next_trim)
            {
                let mid_preview = blocks[k + 1].plain_text();
                return Some(format!(
                    "non-prose block {} spliced between {} and {}: {}",
                    blocks[k + 1].id(),
                    blocks[k].id(),
                    blocks[k + 1 + m].id(),
                    truncate_chars(mid_preview.trim(), 60)
                ));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_composable_nfd_preserves_jis_compat_ideographs_and_catches_real_nfd() {
        // JIS-protected compat ideographs (including U+FA2D 鶴) must NOT be flagged as NFD.
        let jis = "鶴見\u{FA2D}町 \u{FA10}野 \u{FA20}山 \u{FA6B}谷";
        assert!(!has_composable_nfd(jis));
        let check_jis = check_unicode_nfc_and_mojibake(jis);
        assert!(
            check_jis.passed,
            "JIS compat ideographs should pass tier0 NFC check, got: {}",
            check_jis.detail
        );
        assert_eq!(check_jis.score, Some(1.0));

        // Old Hangul and IVS remain protected and pass cleanly.
        let old_ivs = "\u{1112}\u{119E}\u{11AB} 葛\u{E0101}飾区";
        assert!(!has_composable_nfd(old_ivs));
        assert!(check_unicode_nfc_and_mojibake(old_ivs).passed);

        // Genuine modern NFD Hangul, voiced kana NFD, and unprotected compat ideographs still fail.
        for bad in [
            "\u{1112}\u{1161}\u{11AB}글",
            "か\u{3099}き",
            "\u{F90A}沢",
            "鶴見\u{FA2D}町 \u{1112}\u{1161}\u{11AB}",
        ] {
            assert!(has_composable_nfd(bad), "expected NFD failure for {bad:?}");
            let check = check_unicode_nfc_and_mojibake(bad);
            assert!(
                !check.passed,
                "expected tier0 NFC check to fail for {bad:?}, got: {}",
                check.detail
            );
            assert!(check.detail.contains("composable_nfd"));
        }
    }

    #[test]
    fn mid_word_splice_warning_detects_inline_and_block_splices_with_zero_fp_on_clean_pages() {
        use unspine_core::OriginTier;
        let mk_p = |id: &str, text: &str| Block::Paragraph {
            id: id.into(),
            content: vec![Inline::Text { text: text.into() }],
            source_page: 1,
            origin: OriginTier::VlmPrimary,
            human_locked: false,
        };

        // 1. Inline-prepended journal submission strip (travel_scan p1 exact pattern).
        let inline_case = vec![
            mk_p("p1_b12", "여행 중 감염될 수 있는 질환으로는 말라리"),
            mk_p(
                "p1_b13",
                "Received August 11, 2025 Revised August 22, 2025 Accepted August 25, 2025 아, 뎅기열, 장티푸스 등이 포함된다.",
            ),
        ];
        assert!(detect_mid_word_splice_warning(&inline_case).is_some());

        // 2. Standalone metadata block sandwiched between broken Hangul word fragments.
        let block_case = vec![
            mk_p("p1_b12", "여행 중 감염될 수 있는 질환으로는 말라리"),
            mk_p(
                "p1_b13",
                "Received August 11, 2025 Revised August 22, 2025 Accepted August 25, 2025",
            ),
            mk_p("p1_b14", "아, 뎅기열, 장티푸스 등이 포함된다."),
        ];
        assert!(detect_mid_word_splice_warning(&block_case).is_some());

        // 3. Clean page with normal sentence breaks, cover frontmatter, or equation mid-sentence -> None!
        let clean_case = vec![
            mk_p("p1_b1", "다중 도메인 평가 결과에서 유의미한 향상을 확인하였다."),
            mk_p(
                "p1_b2",
                "Received August 11, 2025 Revised August 22, 2025 Accepted August 25, 2025",
            ),
            mk_p("p1_b3", "후속 연구에서는 장기 추적 데이터를 확보할 예정이다."),
        ];
        assert!(detect_mid_word_splice_warning(&clean_case).is_none());

        let equation_case = vec![
            mk_p("p5_b1", "本文将个体选民偏好量子态规范表达为："),
            Block::Equation {
                id: "p5_b2".into(),
                latex: "|\\psi\\rangle = \\alpha|S\\rangle".into(),
                label: None,
                fallback_asset_id: None,
                source_page: 5,
            },
            mk_p("p5_b3", "式中，表示选民的偏好量子态。"),
        ];
        assert!(detect_mid_word_splice_warning(&equation_case).is_none());
    }
}
