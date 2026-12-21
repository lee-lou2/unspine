//! Pure deterministic CJK & multilingual text hygiene, line-joining, cross-page stitching,
//! and broken-CMap detection. Owned by `arch-cjk-edge`.
//!
//! Pipeline ordering (called by `unspine-pdf`, `unspine-providers`, `unspine-epub`, `unspine-eval`):
//! 1. Faux-bold / drop-shadow deduplication (upstream in `unspine-pdf` using glyph bboxes)
//! 2. Control & invisible hygiene (ZWJ, IVS/SVS after Han preserved; `U+3164` stripped in words)
//! 3. Kangxi Radicals (all 214) + safe CJK Compatibility Ideographs (excluding JIS/legal protected range)
//! 4. Hangul Compat Jamo context repair + canonical NFC (NO blind NFKC; Old Hangul preserved)
//! 5. Typographic ligatures + vertical presentation forms (`U+FE10..=FE19`, `U+FE30..=FE4F`)
//! 6. Script- and geometry-aware line-break joining (`join_lines`)
//! 7. Cross-page paragraph stitching (`score_cross_page`)
//! 8. Per-font / per-span broken-CMap plausibility detection (`detect_broken_cmap`)

use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

use crate::cjk_tables::{LATIN_BIGRAM_SCORE, LATIN_TOP256_BIGRAM_BITS, TOP_COMMON_HAN};
use crate::ir::{Block, Inline};
use crate::types::{CmapVerdict, LangTag};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NormCtx {
    pub lang_hint: LangTag,
    pub preserve_ivs: bool,
    pub preserve_old_hangul: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CjkNormStats {
    pub nfd_repaired: u32,
    pub compat_jamo_repaired: u32,
    pub kangxi_mapped: u32,
    pub ivs_preserved: u32,
    pub ligatures_expanded: u32,
    pub old_hangul_detected: u32,
    pub suspicious_pua: u32,
    pub fffd_count: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum JoinDecision {
    NoSpace,
    Space,
    KeepHyphen,
    StripHyphen,
    AskDecisions,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum StitchScore {
    Join,
    Split,
    Uncertain(f32),
}

#[derive(Debug, Clone, Default)]
pub struct LineBoundary {
    pub text: String,
    pub fill_ratio: f32,
    pub has_indent: bool,
    pub is_heading_or_list: bool,
}

#[derive(Debug, Clone, Default)]
pub struct FontHealthHint {
    pub missing_tounicode: bool,
    pub tr3_ratio: f32,
    pub extractor_disagreement: f32,
}

/// Exact Unicode 15.0 mapping for all 214 contiguous Kangxi Radicals (`U+2F00..=U+2FD5`)
/// to their corresponding Unified CJK Ideographs.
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

/// Map a Unicode Kangxi Radical (`U+2F00..=U+2FD5`) to its Unified CJK Ideograph equivalent.
pub fn normalize_kangxi_radical(ch: char) -> Option<char> {
    let cp = ch as u32;
    if (0x2F00..=0x2FD5).contains(&cp) {
        char::from_u32(KANGXI_TO_UNIFIED[(cp - 0x2F00) as usize])
    } else {
        None
    }
}

/// KS X 1001 common 2,350 Hangul syllables bitset indexed by `(cp - 0xAC00)`.
/// Total modern Hangul syllables = 11,172 bits = 175 x u64.
const KSX1001_HANGUL_BITS: [u64; 175] = [
    0x1303B0113EFF0793,
    0x0593000011102801,
    0x3B019703B0111E7B,
    0x306B959300A01112,
    0x113032011102B051,
    0xB879300A011102B0,
    0x0080001030011306,
    0x93000011100B0113,
    0x0593000000102B03,
    0x3B011323B051746B,
    0x7000000000001030,
    0x111029001303B011,
    0xB015300000012180,
    0x020000303001030E,
    0x1300000010230111,
    0x0113030010106B81,
    0x0000010030111013,
    0x3000000022B85530,
    0x113AFB079702B011,
    0x00000021011303B0,
    0x03B011383B0D1B00,
    0x1300000111330113,
    0x00000100111C2B05,
    0x2A011300B0111000,
    0x1010000102B01930,
    0x1030030111000000,
    0x0011146B07130230,
    0x8FB8F9742B051300,
    0x00000000103B0113,
    0x01134AB0D9700000,
    0x000011030011103B,
    0x100001112AB15930,
    0x00100B0111010000,
    0x0000102B01130000,
    0x02A0111020000101,
    0x0102B05930210111,
    0x011307B019300000,
    0x00000003B011383B,
    0x383B0D1300000000,
    0x000010000103B011,
    0x0010102001130000,
    0x0000011000000100,
    0x0002181130000000,
    0x0111000000100000,
    0x0B01930000000023,
    0x302B011100301110,
    0x01303B0113C7B011,
    0xB011300000000280,
    0x03B011302B011383,
    0x1102B011300A0011,
    0x0111010000002000,
    0x2B011302A011102B,
    0x3000000101000010,
    0x11302B0113029011,
    0xB0113000000066B0,
    0x07B0113A6B07D302,
    0x1300000000200103,
    0x011303B011386B05,
    0x2B051B00000010B8,
    0x1000000003000110,
    0x79700A011102A011,
    0x0000100A0111A2B0,
    0x0090111000011100,
    0x9300000000090111,
    0x011322B0F9F2BB05,
    0x000000002001323B,
    0x303B019306B05930,
    0x117000001123A011,
    0x00001010001102B0,
    0x0000011003011301,
    0x01010010162B0793,
    0x0111020011300000,
    0x00000000B0113029,
    0x383B05130EB05130,
    0x000001000303B011,
    0x0000103901930000,
    0x000000003B000302,
    0x0000000000230113,
    0x0001000000100000,
    0x0000000290113020,
    0x1000000000000000,
    0x0000030111020000,
    0xB079B02B01130000,
    0x02B011303B011323,
    0x1343B0D9F0210111,
    0x011103B011303B01,
    0x20011322B0517020,
    0x300B011101901110,
    0x0016AB019302B011,
    0xB011302101130100,
    0x02B0313029010302,
    0x1B42B81930000000,
    0x0000033011383301,
    0x3305130000000020,
    0x0000000000001110,
    0x0130230593000001,
    0x3011101000010100,
    0x0230113000000100,
    0x1100000010100001,
    0x8513020000000000,
    0x2B01130010111003,
    0x303B011363B87730,
    0x7B30020111A2B091,
    0xF0D1702B011357F0,
    0x0AB971301B0111E3,
    0x13029001303B0113,
    0x071302B011302B01,
    0x230113033011302B,
    0x30AB011302B01130,
    0x7130090111FEB411,
    0xB011307B05D347B8,
    0x0000111021015303,
    0x1102B011306B0513,
    0x0513000000103301,
    0x30000102A01038EB,
    0x3020001302B01110,
    0x001010000102B071,
    0x1011100B01130000,
    0x000000002B011300,
    0x1303B095366B0593,
    0x0000020001103B01,
    0x20000103B0113000,
    0x3000000001000010,
    0x00101001030AB011,
    0x0000000301110100,
    0x0300001023011302,
    0x0100000010000000,
    0x0000029000100000,
    0x7B01538630113000,
    0x0021015103B01130,
    0x11303B0113000000,
    0x00011010001102B0,
    0x020011102B011302,
    0x0102B01110000000,
    0x000102B011300100,
    0x2B01110000011010,
    0x002B011302101110,
    0x11302B0393000000,
    0x0000303B011302B0,
    0x03B0193000000002,
    0x0103B011102B0113,
    0x011302B011300000,
    0x0001010200001021,
    0x102B011300000010,
    0x1130200001020011,
    0x30113001011102B0,
    0x02B0113000000002,
    0x0103B011303B0313,
    0x0513000000002000,
    0x10001102B011303B,
    0x142B011300000110,
    0x0110000001000001,
    0xB011300000010280,
    0x0000001010000102,
    0x9302101110230113,
    0x0113003011100B05,
    0x3B011323B051702B,
    0x3000000000000030,
    0x11102B011303B011,
    0xB011300A01010330,
    0x0000000020000102,
    0x9300A01110000011,
    0x0000020000102B05,
    0x2901110090111000,
    0x3000000000B01110,
    0x11302B211302B011,
    0x00000020000103B0,
    0x02B011302B051300,
    0x13002011103B0113,
    0x0013028011322B21,
    0x0A011102A0113028,
    0x3021011102921130,
    0x11302B0113020011,
    0x3011122B03D30290,
    0x000000002B011302,
];

/// Modern English compound prefixes that should keep their hyphen when wrapped across lines.
/// Ambiguous Latin prefixes (`pre`, `re`, `co`, `pro`, `sub`) are intentionally excluded so
/// words like `pre-\nvious`, `re-\nsult`, and `pro-\ngram` de-hyphenate cleanly.
const KEEP_HYPHEN_PREFIXES: &[&str] = &[
    "self", "well", "non", "multi", "cross", "half", "high", "low", "real", "long", "short",
    "full", "open", "end", "all", "zero", "vice", "quasi", "pseudo", "free", "two", "three",
    "four", "five",
];

/// Korean bound particles and common unit suffixes that attach directly to preceding Latin/digits
/// or narrow-column wrapped Hangul without an ASCII space.
const KO_BOUND_SUFFIXES: &[&str] = &[
    "에서",
    "에게",
    "으로",
    "까지",
    "부터",
    "처럼",
    "보다",
    "이다",
    "입니다",
    "퍼센트",
    "달러",
    "은",
    "는",
    "이",
    "가",
    "을",
    "를",
    "의",
    "에",
    "로",
    "와",
    "과",
    "도",
    "만",
    "년",
    "월",
    "일",
    "시",
    "분",
    "초",
    "명",
    "개",
    "건",
    "원",
    "배",
    "쪽",
    "장",
    "권",
    "회",
    "차",
    "층",
    "번",
    "살",
    "세",
    "호",
    "위",
    "점",
    "대",
];

const KO_CONNECTIVE_ENDINGS: &[&str] = &[
    "지만", "는데", "은데", "한데", "하여", "해서", "되어", "되는", "하는", "같은", "위한", "대한",
    "관한", "따라", "통해", "에서", "으로", "고", "며", "의", "에", "을", "를", "로", "와", "과",
];

/// Full 8-step deterministic normalization pass on a single extracted or transcribed span.
pub fn normalize_span(raw: &str, ctx: &NormCtx) -> (String, CjkNormStats) {
    let mut stats = CjkNormStats::default();
    let chars: Vec<char> = raw.chars().collect();
    let mut stage: Vec<char> = Vec::with_capacity(chars.len());
    let mut protected: Vec<bool> = Vec::with_capacity(chars.len());

    // Step 2: Control & invisible hygiene + IVS/SVS protection.
    // Step 3: Kangxi Radicals (214) + unambiguous radicals + safe CJK Compatibility Ideographs.
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        let cp = ch as u32;

        // Strip illegal XML/C0 controls and body BOM.
        if matches!(cp, 0x0000..=0x0008 | 0x000B..=0x000C | 0x000E..=0x001F | 0x007F | 0xFEFF) {
            i += 1;
            continue;
        }
        // Strip zero-width / directional marks except ZWJ (U+200D).
        if matches!(cp, 0x200B..=0x200C | 0x200E..=0x200F) {
            i += 1;
            continue;
        }
        // Strip Hangul Filler (U+3164) layout artifact inside or adjacent to words.
        if cp == 0x3164 {
            i += 1;
            continue;
        }
        // Variation selectors: preserve IVS/SVS immediately following Han when requested;
        // also preserve emoji presentation selectors U+FE0E/FE0F after non-ASCII symbols.
        if is_variation_selector(cp) {
            let prev = stage.last().copied();
            if let Some(p) = prev {
                if ctx.preserve_ivs && is_han(p) {
                    // Mark preceding Han as protected so canonical NFC won't fold it.
                    if let Some(flag) = protected.last_mut() {
                        *flag = true;
                    }
                    stage.push(ch);
                    protected.push(true);
                    stats.ivs_preserved += 1;
                    i += 1;
                    continue;
                }
                if matches!(cp, 0xFE0E | 0xFE0F) && !p.is_ascii() && !p.is_whitespace() {
                    stage.push(ch);
                    protected.push(true);
                    i += 1;
                    continue;
                }
            }
            // Orphaned or disabled variation selector: drop cleanly.
            i += 1;
            continue;
        }

        // Check whether next char is an active variation selector protecting this Han ideograph.
        let followed_by_vs = ctx.preserve_ivs
            && is_han(ch)
            && chars
                .get(i + 1)
                .is_some_and(|&n| is_variation_selector(n as u32));

        // Step 3a: All 214 Kangxi Radicals (U+2F00..=U+2FD5) -> Unified CJK Ideograph.
        if !followed_by_vs && let Some(mapped) = normalize_kangxi_radical(ch) {
            stage.push(mapped);
            protected.push(false);
            stats.kangxi_mapped += 1;
            i += 1;
            continue;
        }
        // Step 3b: Unambiguous CJK Radicals Supplement single-ideograph mappings.
        if let Some(mapped) = map_radical_supplement(cp)
            && !followed_by_vs
        {
            stage.push(mapped);
            protected.push(false);
            stats.kangxi_mapped += 1;
            i += 1;
            continue;
        }
        // Step 3c: Safe CJK Compatibility Ideographs (U+F900..=U+FAFF),
        // explicitly preserving JIS/legal range U+FA0E..=U+FA2D, U+FA6B..=U+FA6D, and IVS-followed chars.
        if (0xF900..=0xFAFF).contains(&cp) {
            if is_protected_compat_ideograph(cp) || followed_by_vs {
                stage.push(ch);
                protected.push(true);
                i += 1;
                continue;
            }
            if let Some(mapped) = ch.nfc().next()
                && mapped != ch
            {
                stage.push(mapped);
                protected.push(false);
                stats.kangxi_mapped += 1;
                i += 1;
                continue;
            }
        }

        stage.push(ch);
        protected.push(followed_by_vs);
        i += 1;
    }

    // Step 4a: Context-sensitive Hangul Compatibility Jamo (U+3131..=U+318E) repair.
    let (repaired, compat_count) = repair_compat_jamo(&stage, &protected);
    stats.compat_jamo_repaired = compat_count;

    // Step 4b: Canonical NFC on non-protected segments ONLY (never folds protected compat/IVS!).
    let mut after_nfc = String::with_capacity(raw.len());
    let mut seg = String::new();
    for (ch, is_prot) in repaired {
        if is_prot {
            flush_nfc_segment(&mut seg, &mut after_nfc, &mut stats);
            after_nfc.push(ch);
        } else {
            seg.push(ch);
        }
    }
    flush_nfc_segment(&mut seg, &mut after_nfc, &mut stats);

    // Step 4c: Detect surviving Old Hangul conjoining jamo clusters.
    if ctx.preserve_old_hangul {
        stats.old_hangul_detected = count_old_hangul_clusters(&after_nfc);
    }

    // Step 5: Typographic ligatures + vertical presentation forms.
    let mut out = String::with_capacity(after_nfc.len());
    for ch in after_nfc.chars() {
        if let Some(expanded) = expand_ligature(ch) {
            out.push_str(expanded);
            stats.ligatures_expanded += 1;
            continue;
        }
        if let Some(horiz) = normalize_vertical_form(ch) {
            out.push(horiz);
            continue;
        }
        out.push(ch);
    }
    let out = normalize_cjk_numeral_zeros(&out);

    // Step 6: Diagnostics (FFFD and suspicious PUA, exempting a single leading bullet PUA).
    stats.fffd_count = out.chars().filter(|&c| c == '\u{FFFD}').count() as u32;
    stats.suspicious_pua = count_suspicious_pua(&out);

    (out, stats)
}

/// Returns `true` if `s` contains any sequence that canonical NFC would collapse,
/// while skipping protected JIS/legal compatibility ideographs (`U+FA0E..=FA2D`, `U+FA6B..=FA6D`)
/// and Han characters followed by variation selectors. Genuine Old Hangul (`옛한글`) returns `false`.
pub fn has_composable_nfd(s: &str) -> bool {
    let chars: Vec<char> = s.chars().collect();
    let mut seg = String::new();
    for i in 0..chars.len() {
        let ch = chars[i];
        let cp = ch as u32;
        let followed_by_vs = is_han(ch)
            && chars
                .get(i + 1)
                .is_some_and(|&n| is_variation_selector(n as u32));
        if is_protected_compat_ideograph(cp) || followed_by_vs || is_variation_selector(cp) {
            if segment_has_nfc_diff(&seg) {
                return true;
            }
            seg.clear();
        } else {
            seg.push(ch);
        }
    }
    segment_has_nfc_diff(&seg)
}

/// Counts Kangxi Radicals (`U+2F00..=U+2FD5`) present in `s`.
pub fn count_kangxi_radicals(s: &str) -> usize {
    s.chars()
        .filter(|&c| (0x2F00..=0x2FD5).contains(&(c as u32)))
        .count()
}

/// Script- and geometry-aware line-break joining across EN, KO, JA, ZH, and mixed prose.
pub fn join_lines(prev: &LineBoundary, next: &LineBoundary, lang: LangTag) -> JoinDecision {
    let prev_trim = prev.text.trim_end_matches(['\r', '\n']);
    let next_trim = next.text.trim_start_matches(['\r', '\n']);
    if prev_trim.is_empty() || next_trim.is_empty() {
        return JoinDecision::NoSpace;
    }

    // Soft hyphen always strips and joins seamlessly.
    if prev_trim.ends_with('\u{00AD}') {
        return JoinDecision::StripHyphen;
    }

    let prev_no_sp = prev_trim.trim_end();
    let next_no_sp = next_trim.trim_start();
    let (Some(last_ch), Some(first_ch)) = (prev_no_sp.chars().last(), next_no_sp.chars().next())
    else {
        return JoinDecision::NoSpace;
    };

    // Never insert space after CJK opening punctuation or before CJK closing punctuation.
    if is_cjk_open_punct(last_ch) || is_cjk_close_punct(first_ch) {
        return JoinDecision::NoSpace;
    }

    // Explicit non-breaking hyphen keeps the hyphen across line wraps.
    if last_ch == '\u{2011}' {
        return JoinDecision::KeepHyphen;
    }

    // Hyphenated Latin/alphanumeric EOL wrap.
    if last_ch == '-' || last_ch == '\u{2010}' {
        return decide_hyphen_join(prev_no_sp, next_no_sp);
    }

    // Ideographic space at EOL is dropped with zero space in CJK contexts.
    if prev_trim.ends_with('\u{3000}')
        && (is_cjk_ideograph_or_kana(last_ch) || is_cjk_ideograph_or_kana(first_ch))
    {
        return JoinDecision::NoSpace;
    }

    let prev_cjk_nk = is_cjk_ideograph_or_kana(last_ch);
    let next_cjk_nk = is_cjk_ideograph_or_kana(first_ch);
    let prev_hangul = is_hangul_syllable_or_jamo(last_ch);
    let next_hangul = is_hangul_syllable_or_jamo(first_ch);

    // JA / ZH Han/Kana <-> Han/Kana: strictly zero space.
    if prev_cjk_nk && next_cjk_nk {
        return JoinDecision::NoSpace;
    }

    // Mixed CJK (non-Korean) <-> Latin/Digit: zero space by default.
    if matches!(lang, LangTag::Ja | LangTag::ZhHans | LangTag::ZhHant)
        && ((prev_cjk_nk && first_ch.is_ascii_alphanumeric())
            || (last_ch.is_ascii_alphanumeric() && next_cjk_nk))
    {
        return JoinDecision::NoSpace;
    }

    // Korean mixed Latin/Digit <-> Hangul bound particle or unit suffix.
    if matches!(lang, LangTag::Ko | LangTag::Mixed)
        && (last_ch.is_ascii_alphanumeric() || is_hangul_syllable_or_jamo(last_ch))
        && next_hangul
        && starts_with_ko_bound_suffix(next_no_sp)
    {
        if last_ch.is_ascii_alphanumeric() {
            return JoinDecision::NoSpace;
        }
        // Hangul -> Hangul narrow justified wrap splitting a particle/ending.
        if prev.fill_ratio >= 0.94 {
            return JoinDecision::NoSpace;
        }
    }

    // Korean Hangul <-> Hangul geometry-aware eojeol vs mid-word wrap.
    if prev_hangul && next_hangul {
        if prev.fill_ratio >= 0.94
            && (starts_with_ko_bound_suffix(next_no_sp)
                || looks_like_mid_word_ko_split(prev_no_sp, next_no_sp))
        {
            return JoinDecision::NoSpace;
        }
        if prev.fill_ratio >= 0.85 && prev.fill_ratio < 0.94 {
            return JoinDecision::AskDecisions;
        }
        return JoinDecision::Space;
    }

    // Fallback by document language for remaining CJK/Latin mixes.
    if matches!(lang, LangTag::Ja | LangTag::ZhHans | LangTag::ZhHant)
        && (prev_cjk_nk || next_cjk_nk)
    {
        return JoinDecision::NoSpace;
    }

    JoinDecision::Space
}

/// Deterministic cross-page paragraph continuation scorer.
/// Returns `Join` / `Split` for high-confidence boundaries, or `Uncertain(score)` in `[0.30, 0.70]`.
pub fn score_cross_page(tail: &LineBoundary, head: &LineBoundary) -> StitchScore {
    if head.is_heading_or_list || tail.is_heading_or_list {
        return StitchScore::Split;
    }
    let tail_trim = tail.text.trim_end();
    let head_trim = head.text.trim_start();
    if tail_trim.is_empty() || head_trim.is_empty() {
        return StitchScore::Split;
    }

    // Scene breaks never merge into the following page.
    if is_scene_break(tail_trim) || is_scene_break(head_trim) {
        return StitchScore::Split;
    }

    let term = ends_with_terminal_punct(tail_trim);
    if term && head.has_indent {
        return StitchScore::Split;
    }

    // Strong YES: explicit continuation punctuation, unclosed bracket/quote, or Korean connective.
    if tail_trim.ends_with([
        '-', '\u{00AD}', '\u{2010}', '\u{2011}', ',', '、', '，', ';', '；', ':', '：', '—', '–',
        '(', '（', '[', '「', '『', '“', '‘',
    ]) || has_unclosed_opener(tail_trim)
    {
        return StitchScore::Join;
    }

    if !term && !head.has_indent && ends_with_ko_connective(tail_trim) {
        return StitchScore::Join;
    }

    // Hard negative guard: short unpunctuated title/caption tail with low measured fill ratio
    // (e.g. `"그림 1. 요약"` at `fill_ratio = 0.30`) must strictly Split.
    if tail_trim.chars().count() < 20 && tail.fill_ratio > 0.0 && tail.fill_ratio < 0.50 {
        return StitchScore::Split;
    }

    let starts_lower_or_close = head_trim
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || is_cjk_close_punct(c));
    let starts_ko_bound = starts_with_ko_bound_suffix(head_trim);

    if !term
        && !head.has_indent
        && tail.fill_ratio >= 0.92
        && (starts_lower_or_close || starts_ko_bound)
    {
        return StitchScore::Join;
    }

    // Calibrated soft score for ambiguous page seams.
    let mut score: f32 = 0.50;
    if !term {
        score += 0.20;
    } else {
        score -= 0.25;
    }
    if tail.fill_ratio >= 0.90 {
        score += 0.15;
    } else if tail.fill_ratio > 0.0 && tail.fill_ratio < 0.70 {
        score -= 0.10;
    }
    if head.has_indent {
        score -= 0.20;
    } else {
        score += 0.05;
    }
    if starts_lower_or_close || starts_ko_bound {
        score += 0.15;
    }
    let score = score.clamp(0.0, 1.0);
    if score > 0.70 {
        StitchScore::Join
    } else if score < 0.30 {
        StitchScore::Split
    } else {
        StitchScore::Uncertain(score)
    }
}

/// Multi-signal broken-CMap / invisible-OCR / NFD verdict with Old Hangul & rare-Hanja safeguards.
pub fn detect_broken_cmap(
    stats: &CjkNormStats,
    health: &FontHealthHint,
    sample: &str,
    lang: LangTag,
) -> CmapVerdict {
    if health.tr3_ratio > 0.5 {
        return CmapVerdict::InvisibleOcr;
    }

    let char_count = sample.chars().count();
    let len = char_count.max(1) as f32;
    if health.missing_tounicode
        || (stats.fffd_count as f32 / len) > 0.005
        || (stats.suspicious_pua as f32 / len) > 0.02
        || health.extractor_disagreement > 0.15
    {
        return CmapVerdict::BrokenCMap;
    }

    // Script-coherence checks (only on substantial samples to avoid false positives on short headers).
    if char_count >= 40 {
        let (hangul_syl, ksx_ok, han, kana, ascii_alpha, ascii_vowels, ascii_sym) =
            script_plausibility_counts(sample);

        // Korean KS X 1001 check — skipped when genuine Old Hangul is present.
        if stats.old_hangul_detected == 0
            && hangul_syl >= 20
            && (ksx_ok as f32 / hangul_syl as f32) < 0.70
        {
            return CmapVerdict::BrokenCMap;
        }

        // Japanese with >= 200 Han ideographs and zero kana signals corrupted decoding or wrong lang.
        if lang == LangTag::Ja && han >= 200 && kana == 0 {
            return CmapVerdict::BrokenCMap;
        }

        // English/Latin gibberish check (shifted ASCII CMap with valid UTF-8).
        if lang == LangTag::En && ascii_alpha >= 40 {
            let vowel_ratio = ascii_vowels as f32 / ascii_alpha as f32;
            let sym_ratio = ascii_sym as f32 / len;
            if !(0.12..=0.68).contains(&vowel_ratio) || sym_ratio > 0.35 {
                return CmapVerdict::BrokenCMap;
            }
        }
    }

    if stats.suspicious_pua > 0 || stats.fffd_count > 0 || health.tr3_ratio > 0.05 {
        return CmapVerdict::PartialTaint;
    }
    if stats.nfd_repaired > 0 || stats.compat_jamo_repaired > 0 {
        return CmapVerdict::RecoverableNfd;
    }
    CmapVerdict::Clean
}

/// Traditional-exclusive Han characters (disjoint from `SIMP_ONLY_HAN`).
const TRAD_ONLY_HAN: &[char] = &[
    '臺', '體', '裡', '裏', '學', '國', '為', '說', '發', '資', '證', '頭', '與', '門', '動', '結',
    '業', '點', '時', '機', '經', '關', '區', '廣', '產', '對', '開', '會', '實', '應', '當', '這',
    '來', '後', '過', '問', '間', '長', '進', '見', '將', '從', '無', '現', '義', '書', '畫', '語',
    '話', '論', '條', '記', '歷', '轉', '運', '邊', '選', '達', '適', '還', '醫', '藥', '鐵', '銀',
    '錢', '買', '賣', '價', '費', '際', '離', '電', '響', '風', '飛', '馬', '魚', '鳥', '齊', '龍',
    '龜', '灣', '圖', '館', '專', '軟', '數', '網', '頁', '類', '總', '統', '計', '識', '別', '讀',
    '寫', '號', '碼', '錯', '誤', '檢', '測', '試', '報', '導', '規', '範', '準', '確', '編', '譯',
    '變', '傳', '處', '華', '東', '車', '樂', '愛', '視', '覺', '聲',
];

/// Simplified-exclusive Han characters (disjoint from `TRAD_ONLY_HAN`).
const SIMP_ONLY_HAN: &[char] = &[
    '台', '体', '里', '学', '国', '为', '说', '发', '资', '证', '头', '与', '门', '动', '结', '业',
    '点', '时', '机', '经', '关', '区', '广', '产', '对', '开', '会', '实', '应', '当', '这', '来',
    '后', '过', '问', '间', '长', '进', '见', '将', '从', '无', '现', '义', '书', '画', '语', '话',
    '论', '条', '记', '历', '转', '运', '边', '选', '达', '适', '还', '医', '药', '铁', '银', '钱',
    '买', '卖', '价', '费', '际', '离', '电', '响', '风', '飞', '马', '鱼', '鸟', '齐', '龙', '龟',
    '湾', '图', '馆', '专', '软', '数', '网', '页', '类', '总', '统', '计', '识', '别', '读', '写',
    '号', '码', '错', '误', '检', '测', '试', '报', '导', '规', '范', '准', '确', '编', '译', '变',
    '传', '处', '华', '东', '车', '乐', '爱', '视', '觉', '声',
];

/// Runs Unicode NFC ONLY on non-protected segments while preserving verbatim:
/// - JIS-protected CJK Compatibility Ideographs (`U+FA0E..=U+FA2D`, `U+FA6B..=U+FA6D`)
/// - Old Hangul Jamo clusters containing archaic Jamo outside modern `U+1100..=1112`,
///   `U+1161..=1175`, `U+11A8..=11C2` (including Extended-A/B Jamo)
/// - Ideographic and standard variation selectors (`U+E0100..=U+E01EF`, `U+FE00..=U+FE0F`)
///   and the immediately preceding base character
pub fn nfc_preserving_protected(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    if chars.is_empty() {
        return String::new();
    }

    let mut protected = vec![false; chars.len()];
    let mut i = 0usize;
    while i < chars.len() {
        let ch = chars[i];
        let cp = ch as u32;

        if is_protected_compat_ideograph(cp) {
            protected[i] = true;
            i += 1;
            continue;
        }
        if is_variation_selector(cp) {
            protected[i] = true;
            if i > 0 && (is_han(chars[i - 1]) || !chars[i - 1].is_ascii()) {
                protected[i - 1] = true;
            }
            i += 1;
            continue;
        }
        if is_hangul_jamo_char(cp) {
            // Segment maximal syllable cluster: L* V* T* (new cluster on L after V/T, or V after T).
            let start = i;
            let mut saw_v = false;
            let mut saw_t = false;
            let mut has_archaic = !is_modern_conjoining_jamo(cp);
            i += 1;
            while i < chars.len() {
                let ncp = chars[i] as u32;
                if !is_hangul_jamo_char(ncp) {
                    break;
                }
                let is_l = is_jamo_leading(ncp);
                let is_v = is_jamo_vowel(ncp);
                let is_t = is_jamo_trailing(ncp);
                if (is_l && (saw_v || saw_t)) || (is_v && saw_t) {
                    break;
                }
                if is_v {
                    saw_v = true;
                }
                if is_t {
                    saw_t = true;
                }
                if !is_modern_conjoining_jamo(ncp) {
                    has_archaic = true;
                }
                i += 1;
            }
            if has_archaic {
                for flag in &mut protected[start..i] {
                    *flag = true;
                }
            }
            continue;
        }
        i += 1;
    }

    let mut out = String::with_capacity(input.len());
    let mut seg = String::new();
    for (ch, is_prot) in chars.into_iter().zip(protected) {
        if is_prot {
            if !seg.is_empty() {
                out.extend(seg.nfc());
                seg.clear();
            }
            out.push(ch);
        } else {
            seg.push(ch);
        }
    }
    if !seg.is_empty() {
        out.extend(seg.nfc());
    }
    out
}

/// Returns `true` when Arabic script characters dominate the text (ignoring whitespace/punctuation).
pub fn is_arabic_dominant(text: &str) -> bool {
    let (ko, ja_kana, han, latin, arabic) = count_script_families(text);
    is_arabic_dominant_counts(ko, ja_kana, han, latin, arabic)
}

/// Per-font / script-isolated CMap integrity audit result (Fix 2 & Fix 4).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FontCmapAudit {
    pub is_broken: bool,
    pub is_shifted: bool,
    pub ks_x_1001_ratio: Option<f32>,
    pub top_han_ratio: Option<f32>,
    pub latin_bigram_ratio: Option<f32>,
    pub reasons: Vec<String>,
}

/// Returns `true` if ASCII lowercase pair `(a, b)` is in the Top-256 English/Latin bigram bitset.
pub fn is_common_latin_bigram(a: u8, b: u8) -> bool {
    let la = a.to_ascii_lowercase();
    let lb = b.to_ascii_lowercase();
    if !la.is_ascii_lowercase() || !lb.is_ascii_lowercase() {
        return false;
    }
    let idx = ((la - b'a') as usize) * 26 + ((lb - b'a') as usize);
    let word = idx / 64;
    let bit = idx % 64;
    word < LATIN_TOP256_BIGRAM_BITS.len() && (LATIN_TOP256_BIGRAM_BITS[word] & (1u64 << bit)) != 0
}

/// Quantized `0..=255` English/Latin bigram log-weight for lowercase ASCII pair `(a, b)`.
pub fn latin_bigram_score(a: u8, b: u8) -> u8 {
    let la = a.to_ascii_lowercase();
    let lb = b.to_ascii_lowercase();
    if !la.is_ascii_lowercase() || !lb.is_ascii_lowercase() {
        return 0;
    }
    let idx = ((la - b'a') as usize) * 26 + ((lb - b'a') as usize);
    LATIN_BIGRAM_SCORE[idx]
}

/// Returns `true` if `ch` is in the static high-frequency CJK Unified Ideograph table
/// (~1,447 common ZH-Hans, ZH-Hant, Japanese Joyo Kanji, and Korean Hanja codepoints).
pub fn is_top_common_han(ch: char) -> bool {
    TOP_COMMON_HAN.binary_search(&(ch as u32)).is_ok()
}

/// Returns `true` if `ch` is a Kangxi Radical (`U+2F00..=U+2FDF`).
pub fn is_kangxi_radical_char(ch: char) -> bool {
    (0x2F00..=0x2FDF).contains(&(ch as u32))
}

/// Returns `true` if `ch` is a Unicode Private Use Area codepoint (`U+E000..=U+F8FF` or supplementary PUA).
pub fn is_pua_char(ch: char) -> bool {
    is_pua(ch)
}

/// Returns `true` if `ch` is a JIS-protected CJK Compatibility Ideograph (`U+FA0E..=U+FA2D`, `U+FA6B..=U+FA6D`).
pub fn is_protected_jis_compat(ch: char) -> bool {
    is_protected_compat_ideograph(ch as u32)
}

/// Compute Top-256 Latin bigram hit ratio and mean quantized log-likelihood over eligible alpha words.
/// Returns `Some((top256_ratio, mean_score, bigram_count))` when at least one eligible bigram exists.
pub fn latin_bigram_metrics(text: &str) -> Option<(f32, f32, usize)> {
    let words = collect_eligible_latin_words(text);
    score_latin_words_with_shift(&words, 0)
}

/// Fix 4: Detect `+1`/`-1` or general Caesar/codepoint-offset shifted CMaps across
/// Latin/ASCII, Hangul (`U+AC00..=U+D7A3`), and Han (`U+4E00..=U+9FFF`) independently.
pub fn detect_caesar_shifted_cmap(text: &str) -> Option<String> {
    // 1. Raw ASCII codepoint ±1 shift (e.g., space 0x20 -> '!' 0x21, '.' -> '/', 'z' -> '{').
    if let Some(reason) = detect_raw_ascii_offset_shift(text) {
        return Some(reason);
    }

    // 2. Latin alphabetic Caesar shift (e.g., `Ifmmp Xpsme`, `UpVojdpef`, ROT13).
    let latin_words = collect_eligible_latin_words(text);
    if let Some((base_top256, base_score, bg_count)) = score_latin_words_with_shift(&latin_words, 0)
        && bg_count >= 6
    {
        let mut best_k = 0u8;
        let mut best_score = base_score;
        let mut best_top256 = base_top256;
        for k in 1u8..26 {
            if let Some((top256, score, _)) = score_latin_words_with_shift(&latin_words, k)
                && score > best_score
            {
                best_score = score;
                best_top256 = top256;
                best_k = k;
            }
        }
        let delta = best_score - base_score;
        let is_off_by_one = best_k == 25 || best_k == 1;
        if is_off_by_one
            && bg_count >= 6
            && base_score <= 115.0
            && best_score >= 120.0
            && delta >= 38.0
            && best_top256 >= 0.72
        {
            let shift_dir = if best_k == 25 { "+1" } else { "-1" };
            return Some(format!(
                "caesar_shifted_latin({shift_dir} score={base_score:.1}->{best_score:.1} n={bg_count})"
            ));
        }
        if !is_off_by_one
            && best_k != 0
            && bg_count >= 12
            && base_score <= 110.0
            && best_score >= 125.0
            && delta >= 45.0
            && best_top256 >= 0.75
        {
            let encoded_shift = (26 - best_k) % 26;
            return Some(format!(
                "caesar_shifted_latin(+{encoded_shift} score={base_score:.1}->{best_score:.1} n={bg_count})"
            ));
        }
    }

    // 3. Hangul syllable codepoint offset shift (skip when genuine Old Hangul is present).
    let mut hangul_cps: Vec<u32> = Vec::new();
    let mut has_old_hangul = false;
    let mut han_cps: Vec<u32> = Vec::new();
    for ch in text.chars() {
        let cp = ch as u32;
        if (0xAC00..=0xD7A3).contains(&cp) {
            hangul_cps.push(cp);
        } else if is_archaic_hangul_jamo(cp) {
            has_old_hangul = true;
        } else if (0x4E00..=0x9FFF).contains(&cp) {
            han_cps.push(cp);
        }
    }

    if !has_old_hangul && hangul_cps.len() >= 6 {
        let (base_plaus, base_ksx, base_t0) = hangul_shift_plausibility(&hangul_cps, 0);
        for &delta in &[-1i32, 1, -2, 2, -28, 28] {
            let (cand_plaus, cand_ksx, cand_t0) = hangul_shift_plausibility(&hangul_cps, delta);
            let jump = cand_plaus - base_plaus;
            let suspicious_base = base_ksx < 0.78
                || base_plaus < 0.72
                || (delta.abs() == 1 && base_t0 < 0.12 && cand_t0 >= 0.30);
            if suspicious_base && cand_plaus >= 0.85 && cand_ksx >= 0.85 && jump >= 0.22 {
                let encoded = -delta;
                return Some(format!(
                    "caesar_shifted_hangul({encoded:+} plaus={base_plaus:.2}->{cand_plaus:.2} ksx={base_ksx:.2}->{cand_ksx:.2})"
                ));
            }
        }
    }

    // 4. Han ideograph codepoint offset shift (`+1`/`-1`/`±2`).
    if han_cps.len() >= 8 {
        let base_top = top_han_ratio_shifted(&han_cps, 0);
        if base_top < 0.30 {
            for &delta in &[-1i32, 1, -2, 2] {
                let cand_top = top_han_ratio_shifted(&han_cps, delta);
                if cand_top >= 0.55 && (cand_top - base_top) >= 0.30 {
                    let encoded = -delta;
                    return Some(format!(
                        "caesar_shifted_han({encoded:+} top_han={base_top:.2}->{cand_top:.2})"
                    ));
                }
            }
        }
    }

    None
}

/// Fix 2 + Fix 4: Script-isolated per-font CMap integrity check.
/// Evaluates Hangul, Han, and Latin spans independently so clean Latin text can NEVER dilute
/// a broken CJK font (and vice versa).
pub fn detect_broken_cmap_font(text: &str) -> FontCmapAudit {
    let mut audit = FontCmapAudit::default();
    let non_ws = text.chars().filter(|c| !c.is_whitespace()).count();
    if non_ws == 0 {
        return audit;
    }

    let fffd_cnt = text.chars().filter(|&c| c == '\u{FFFD}').count();
    let pua_cnt = count_suspicious_pua(text) as usize;
    if fffd_cnt > 0 && (fffd_cnt as f32 / non_ws as f32) > 0.01 {
        audit.reasons.push(format!("font_fffd={fffd_cnt}/{non_ws}"));
    }
    if pua_cnt > 0 && (pua_cnt as f32 / non_ws as f32) > 0.02 {
        audit.reasons.push(format!("font_pua={pua_cnt}/{non_ws}"));
    }
    if text.contains("(cid:") {
        audit.reasons.push("font_cid_literal".into());
    }

    let mut hangul_syl = 0usize;
    let mut ksx_ok = 0usize;
    let mut has_old_hangul = false;
    let mut han = 0usize;
    let mut top_han_ok = 0usize;
    let mut in_6200_band = 0usize;
    let mut band_counts = [0usize; 216]; // (0x3400..=0x9FFF) in 128-cp buckets

    for ch in text.chars() {
        let cp = ch as u32;
        if (0xAC00..=0xD7A3).contains(&cp) {
            hangul_syl += 1;
            if is_ksx1001_syllable(ch) {
                ksx_ok += 1;
            }
        } else if is_archaic_hangul_jamo(cp) {
            has_old_hangul = true;
        } else if (0x3400..=0x9FFF).contains(&cp) {
            han += 1;
            if is_top_common_han(ch) {
                top_han_ok += 1;
            }
            if (0x6200..=0x629F).contains(&cp) {
                in_6200_band += 1;
            }
            let b = ((cp - 0x3400) / 128) as usize;
            if b < band_counts.len() {
                band_counts[b] += 1;
            }
        }
    }

    if hangul_syl > 0 {
        let ratio = ksx_ok as f32 / hangul_syl as f32;
        audit.ks_x_1001_ratio = Some(ratio);
        if !has_old_hangul && hangul_syl >= 8 && ratio < 0.72 {
            audit.reasons.push(format!(
                "font_low_ksx1001={ratio:.3}({ksx_ok}/{hangul_syl})"
            ));
        }
    }

    if han > 0 {
        let top_ratio = top_han_ok as f32 / han as f32;
        audit.top_han_ratio = Some(top_ratio);
        let ratio_6200 = in_6200_band as f32 / han as f32;
        if in_6200_band >= 6 && ratio_6200 >= 0.25 {
            audit.reasons.push(format!(
                "font_rare_han_6200={in_6200_band}/{han}({ratio_6200:.2})"
            ));
        } else if han >= 12 {
            let (max_idx, &max_cnt) = band_counts
                .iter()
                .enumerate()
                .max_by_key(|&(_, c)| c)
                .unwrap_or((0, &0));
            let band_start = 0x3400 + (max_idx as u32) * 128;
            let band_ratio = max_cnt as f32 / han as f32;
            if band_start != 0x4E00 && max_cnt >= 10 && band_ratio >= 0.30 {
                audit.reasons.push(format!(
                    "font_han_band_cluster=0x{band_start:04X}:{max_cnt}/{han}({band_ratio:.2})"
                ));
            }
        }
        if han >= 15 && top_ratio < 0.22 {
            audit.reasons.push(format!(
                "font_low_top_han={top_ratio:.3}({top_han_ok}/{han})"
            ));
        }
    }

    if let Some((top256_ratio, _score, bg_count)) = latin_bigram_metrics(text) {
        audit.latin_bigram_ratio = Some(top256_ratio);
        if bg_count >= 24 && top256_ratio < 0.45 {
            audit.reasons.push(format!(
                "font_low_latin_bigrams={top256_ratio:.3}(n={bg_count})"
            ));
        }
    }

    // Latin gibberish / consonant-run check (isolated to Latin words only).
    let (lat_reasons, _) = check_latin_gibberish_tokens(text);
    audit.reasons.extend(lat_reasons);

    if let Some(shift_reason) = detect_caesar_shifted_cmap(text) {
        audit.is_shifted = true;
        audit.reasons.push(shift_reason);
    }

    audit.is_broken = !audit.reasons.is_empty();
    audit
}

fn collect_eligible_latin_words(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    for raw_tok in text.split_whitespace() {
        let trimmed =
            raw_tok.trim_matches(|c: char| !c.is_alphanumeric() && expand_ligature(c).is_none());
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.chars().any(|c| {
            c.is_ascii_digit() || matches!(c, '/' | '\\' | '_' | '@' | '=' | ':' | '.' | '#' | '-')
        }) {
            continue;
        }
        let mut expanded = String::with_capacity(trimmed.len());
        let mut all_ascii_alpha = true;
        for ch in trimmed.chars() {
            if let Some(lig) = expand_ligature(ch) {
                expanded.push_str(lig);
            } else if ch.is_ascii_alphabetic() {
                expanded.push(ch);
            } else {
                all_ascii_alpha = false;
                break;
            }
        }
        if !all_ascii_alpha || expanded.len() < 3 {
            continue;
        }
        // Exempt ALL-CAPS acronyms (HTTPS, POSIX, JSON, PDF, etc.).
        if expanded.bytes().all(|b| b.is_ascii_uppercase()) {
            continue;
        }
        words.push(expanded);
    }
    words
}

fn score_latin_words_with_shift(words: &[String], shift: u8) -> Option<(f32, f32, usize)> {
    let mut total_score = 0u64;
    let mut top256_hits = 0usize;
    let mut bg_count = 0usize;
    for w in words {
        let bytes = w.as_bytes();
        if bytes.len() < 2 {
            continue;
        }
        for pair in bytes.windows(2) {
            let a = ((pair[0].to_ascii_lowercase() - b'a') + shift) % 26 + b'a';
            let b = ((pair[1].to_ascii_lowercase() - b'a') + shift) % 26 + b'a';
            total_score += latin_bigram_score(a, b) as u64;
            if is_common_latin_bigram(a, b) {
                top256_hits += 1;
            }
            bg_count += 1;
        }
    }
    if bg_count == 0 {
        return None;
    }
    Some((
        top256_hits as f32 / bg_count as f32,
        total_score as f32 / bg_count as f32,
        bg_count,
    ))
}

fn detect_raw_ascii_offset_shift(text: &str) -> Option<String> {
    // Raw ASCII +1 shift maps space (0x20) -> '!' (0x21), '.' (0x2E) -> '/' (0x2F), 'z' -> '{'.
    let bang_count = text.bytes().filter(|&b| b == b'!').count();
    let printable_ascii = text.bytes().filter(|b| (0x21..=0x7E).contains(b)).count();
    if printable_ascii < 10 || bang_count < 2 {
        return None;
    }
    let decoded_minus1: String = text
        .chars()
        .map(|c| {
            let cp = c as u32;
            if (0x21..=0x7E).contains(&cp) {
                char::from_u32(cp - 1).unwrap_or(c)
            } else {
                c
            }
        })
        .collect();
    let base_words = collect_eligible_latin_words(text);
    let cand_words = collect_eligible_latin_words(&decoded_minus1);
    let base_score = score_latin_words_with_shift(&base_words, 0)
        .map(|(_, s, _)| s)
        .unwrap_or(0.0);
    if let Some((cand_top256, cand_score, cand_n)) = score_latin_words_with_shift(&cand_words, 0)
        && cand_n >= 6
        && cand_score >= 120.0
        && cand_top256 >= 0.72
        && (cand_score - base_score) >= 40.0
    {
        return Some(format!(
            "caesar_shifted_ascii(+1 score={base_score:.1}->{cand_score:.1} n={cand_n})"
        ));
    }
    None
}

fn hangul_shift_plausibility(syllables: &[u32], delta: i32) -> (f32, f32, f32) {
    let mut score_sum = 0.0f32;
    let mut ksx_ok = 0usize;
    let mut t0_cnt = 0usize;
    for &cp in syllables {
        let shifted = cp as i32 + delta;
        if !(0xAC00..=0xD7A3).contains(&shifted) {
            continue;
        }
        let scp = shifted as u32;
        if let Some(ch) = char::from_u32(scp) {
            if is_ksx1001_syllable(ch) {
                ksx_ok += 1;
                score_sum += 0.65;
            }
            let t = (scp - 0xAC00) % 28;
            if t == 0 {
                t0_cnt += 1;
            }
            score_sum += match t {
                0 => 0.35,
                1 | 4 | 8 | 16 | 17 | 19 | 21 => 0.30,
                20 => 0.20,
                7 | 22 | 23 | 24 | 25 | 26 | 27 => 0.08,
                _ => 0.0,
            };
        }
    }
    let n = syllables.len().max(1) as f32;
    (score_sum / n, ksx_ok as f32 / n, t0_cnt as f32 / n)
}

fn top_han_ratio_shifted(han_cps: &[u32], delta: i32) -> f32 {
    if han_cps.is_empty() {
        return 0.0;
    }
    let hits = han_cps
        .iter()
        .filter(|&&cp| {
            let shifted = cp as i32 + delta;
            (0x3400..=0x9FFF).contains(&shifted)
                && TOP_COMMON_HAN.binary_search(&(shifted as u32)).is_ok()
        })
        .count();
    hits as f32 / han_cps.len() as f32
}

fn check_latin_gibberish_tokens(text: &str) -> (Vec<String>, usize) {
    let mut reasons = Vec::new();
    let mut eligible_words = 0usize;
    let mut total_alpha = 0usize;
    let mut total_vowels = 0usize;
    let mut gib_tokens = 0usize;
    let mut long_consonant_hit = false;

    for raw_tok in text.split_whitespace() {
        let trimmed =
            raw_tok.trim_matches(|c: char| !c.is_alphanumeric() && expand_ligature(c).is_none());
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.chars().any(|c| {
            c.is_ascii_digit() || matches!(c, '/' | '\\' | '_' | '@' | '=' | ':' | '.' | '#' | '-')
        }) {
            continue;
        }
        let mut expanded = String::with_capacity(trimmed.len());
        let mut all_ascii_alpha = true;
        for ch in trimmed.chars() {
            if let Some(lig) = expand_ligature(ch) {
                expanded.push_str(lig);
            } else if ch.is_ascii_alphabetic() {
                expanded.push(ch);
            } else {
                all_ascii_alpha = false;
                break;
            }
        }
        if !all_ascii_alpha || expanded.len() < 4 {
            continue;
        }
        if expanded.bytes().all(|b| b.is_ascii_uppercase()) {
            continue;
        }

        let len = expanded.len();
        let vowels = expanded
            .bytes()
            .filter(|b| {
                matches!(
                    b.to_ascii_lowercase(),
                    b'a' | b'e' | b'i' | b'o' | b'u' | b'y'
                )
            })
            .count();
        eligible_words += 1;
        total_alpha += len;
        total_vowels += vowels;

        let max_cons = max_consonant_run(&expanded);
        let odd_case = has_unusual_case_alternation(&expanded);
        if len >= 8 && max_cons >= 7 {
            long_consonant_hit = true;
        }
        if len >= 6
            && (vowels == 0
                || (len >= 8 && (vowels as f32 / len as f32) < 0.12)
                || max_cons >= 6
                || odd_case)
        {
            gib_tokens += 1;
        }
    }

    if eligible_words >= 6 && total_alpha >= 30 {
        let vr = total_vowels as f32 / total_alpha as f32;
        if !(0.15..=0.72).contains(&vr) {
            reasons.push(format!("latin_vowel_ratio={vr:.3}"));
        }
    }
    if eligible_words >= 6 && gib_tokens >= 3 && gib_tokens * 3 >= eligible_words {
        reasons.push(format!(
            "latin_gibberish_tokens={gib_tokens}/{eligible_words}"
        ));
    } else if long_consonant_hit {
        reasons.push("latin_consonant_run>=7".into());
    }

    (reasons, eligible_words)
}

/// Page-level broken-CMap plausibility check designed for concatenated page text (`>= 12` chars).
/// Returns `(is_broken, ks_x_1001_ratio, reasons)`.
pub fn detect_broken_cmap_page(text: &str) -> (bool, Option<f32>, Vec<String>) {
    let mut reasons = Vec::new();
    let total_chars = text.chars().filter(|c| !c.is_whitespace()).count();
    let mut hangul_syl = 0usize;
    let mut ksx_ok = 0usize;
    let mut has_old_hangul = false;
    let mut han = 0usize;
    let mut top_han_ok = 0usize;
    let mut in_6200_band = 0usize;
    let mut band_counts = [0usize; 216]; // (0x3400..=0x9FFF) in 128-cp buckets

    for ch in text.chars() {
        let cp = ch as u32;
        if (0xAC00..=0xD7A3).contains(&cp) {
            hangul_syl += 1;
            if is_ksx1001_syllable(ch) {
                ksx_ok += 1;
            }
        } else if is_archaic_hangul_jamo(cp) {
            has_old_hangul = true;
        } else if (0x3400..=0x9FFF).contains(&cp) {
            han += 1;
            if is_top_common_han(ch) {
                top_han_ok += 1;
            }
            if (0x6200..=0x629F).contains(&cp) {
                in_6200_band += 1;
            }
            let b = ((cp - 0x3400) / 128) as usize;
            if b < band_counts.len() {
                band_counts[b] += 1;
            }
        }
    }

    let ks_x_1001_ratio = if hangul_syl > 0 {
        Some(ksx_ok as f32 / hangul_syl as f32)
    } else {
        None
    };

    if total_chars < 8 {
        return (false, ks_x_1001_ratio, reasons);
    }

    // 1. Shifted Korean Hangul CMap (KS X 1001 plausibility; skipped when Old Hangul is present).
    if !has_old_hangul
        && hangul_syl >= 8
        && let Some(ratio) = ks_x_1001_ratio
        && ratio < 0.72
    {
        reasons.push(format!("low_ksx1001_ratio={ratio:.3}"));
    }

    // 2. Shifted Latin->Han CMap concentrated in a narrow 128-codepoint rare-Han band or missing Top Han.
    if han >= 12 {
        let ratio_6200 = in_6200_band as f32 / han as f32;
        if in_6200_band >= 6 && ratio_6200 >= 0.25 {
            reasons.push(format!(
                "rare_han_band_6200={in_6200_band}/{han}({ratio_6200:.2})"
            ));
        } else {
            let (max_idx, &max_cnt) = band_counts
                .iter()
                .enumerate()
                .max_by_key(|&(_, c)| c)
                .unwrap_or((0, &0));
            let band_start = 0x3400 + (max_idx as u32) * 128;
            let band_ratio = max_cnt as f32 / han as f32;
            let spaced_han_tokens = text
                .split_whitespace()
                .filter(|tok| {
                    let h = tok
                        .chars()
                        .filter(|&c| (0x3400..=0x9FFF).contains(&(c as u32)))
                        .count();
                    (2..=16).contains(&h)
                })
                .count();
            if band_start != 0x4E00
                && max_cnt >= 12
                && (band_ratio >= 0.30 || (band_ratio >= 0.25 && spaced_han_tokens >= 3))
            {
                reasons.push(format!(
                    "han_band_cluster=0x{band_start:04X}:{max_cnt}/{han}({band_ratio:.2})"
                ));
            }
        }
        let top_han_ratio = top_han_ok as f32 / han as f32;
        if han >= 15 && top_han_ratio < 0.22 {
            reasons.push(format!(
                "low_top_han_ratio={top_han_ratio:.3}({top_han_ok}/{han})"
            ));
        }
    }

    // 3. Shifted Latin-to-Latin gibberish tokens + Top-256 Latin bigram plausibility.
    let (lat_reasons, _) = check_latin_gibberish_tokens(text);
    reasons.extend(lat_reasons);
    if let Some((top256_ratio, _score, bg_count)) = latin_bigram_metrics(text)
        && bg_count >= 24
        && top256_ratio < 0.45
    {
        reasons.push(format!(
            "latin_low_top256_bigrams={top256_ratio:.3}(n={bg_count})"
        ));
    }

    // 4. +1 / Caesar-shifted CMap detector (Latin, Hangul, Han).
    if let Some(shift_reason) = detect_caesar_shifted_cmap(text) {
        reasons.push(shift_reason);
    }

    (!reasons.is_empty(), ks_x_1001_ratio, reasons)
}

pub fn detect_dominant_lang(text: &str) -> LangTag {
    let (ko, ja_kana, han, latin, arabic) = count_script_families(text);
    let total = (ko + ja_kana + han + latin + arabic).max(1);
    let cjk_total = ko + ja_kana + han + latin;
    if is_arabic_dominant_counts(ko, ja_kana, han, latin, arabic) {
        LangTag::Ar
    } else if ko * 4 >= total && ko >= arabic {
        LangTag::Ko
    } else if ja_kana > 0 && (ja_kana + han) * 4 >= total && (ja_kana + han) >= arabic {
        LangTag::Ja
    } else if ko >= 12
        && ko * 5 >= latin
        && ko * 100 >= cjk_total * 15
        && ko >= arabic
        && ko >= ja_kana
    {
        // Bilingual KO/EN papers: 1 Hangul syllable carries ~3.5-5x Latin char density,
        // so 50/50 KO-EN pages (latin up to ~5*ko, >= 15% of CJK+Latin) stay Korean.
        LangTag::Ko
    } else if ja_kana >= 10 && (ja_kana + han) * 4 >= latin && (ja_kana + han) >= arabic {
        LangTag::Ja
    } else if han * 4 >= total || (han >= 15 && han * 4 >= latin && han >= arabic) {
        classify_han_script(text)
    } else {
        LangTag::En
    }
}

fn classify_han_script(text: &str) -> LangTag {
    let mut trad_hits = 0usize;
    let mut simp_hits = 0usize;
    for ch in text.chars() {
        if TRAD_ONLY_HAN.contains(&ch) {
            trad_hits += 1;
        } else if SIMP_ONLY_HAN.contains(&ch) {
            simp_hits += 1;
        }
    }
    if trad_hits > simp_hits && trad_hits >= 1 {
        LangTag::ZhHant
    } else {
        LangTag::ZhHans
    }
}

// ---------- Internal helpers ----------

fn is_arabic_char(cp: u32) -> bool {
    matches!(
        cp,
        0x0600..=0x06FF
            | 0x0750..=0x077F
            | 0x08A0..=0x08FF
            | 0xFB50..=0xFDFF
            | 0xFE70..=0xFEFF
    )
}

fn count_script_families(text: &str) -> (usize, usize, usize, usize, usize) {
    let mut ko = 0usize;
    let mut ja_kana = 0usize;
    let mut han = 0usize;
    let mut latin = 0usize;
    let mut arabic = 0usize;
    for ch in text.chars() {
        let cp = ch as u32;
        if matches!(
            cp,
            0xAC00..=0xD7A3 | 0x1100..=0x11FF | 0x3130..=0x318F | 0xA960..=0xA97F | 0xD7B0..=0xD7FF
        ) {
            ko += 1;
        } else if matches!(cp, 0x3040..=0x30FF | 0x31F0..=0x31FF) {
            ja_kana += 1;
        } else if matches!(cp, 0x4E00..=0x9FFF | 0x3400..=0x4DBF | 0x2F00..=0x2FD5) {
            han += 1;
        } else if is_arabic_char(cp) {
            arabic += 1;
        } else if matches!(cp, 0x0041..=0x005A | 0x0061..=0x007A) {
            latin += 1;
        }
    }
    (ko, ja_kana, han, latin, arabic)
}

fn is_arabic_dominant_counts(
    ko: usize,
    ja_kana: usize,
    han: usize,
    latin: usize,
    arabic: usize,
) -> bool {
    let total = (ko + ja_kana + han + latin + arabic).max(1);
    arabic > 0 && arabic * 4 >= total && arabic >= latin && arabic >= ko && arabic >= ja_kana + han
}

fn is_hangul_jamo_char(cp: u32) -> bool {
    matches!(cp, 0x1100..=0x11FF | 0xA960..=0xA97F | 0xD7B0..=0xD7FF)
}

fn is_modern_conjoining_jamo(cp: u32) -> bool {
    matches!(cp, 0x1100..=0x1112 | 0x1161..=0x1175 | 0x11A8..=0x11C2)
}

fn is_archaic_hangul_jamo(cp: u32) -> bool {
    is_hangul_jamo_char(cp) && !is_modern_conjoining_jamo(cp)
}

fn is_jamo_leading(cp: u32) -> bool {
    matches!(cp, 0x1100..=0x115F | 0xA960..=0xA97F)
}

fn is_jamo_vowel(cp: u32) -> bool {
    matches!(cp, 0x1160..=0x11A7 | 0xD7B0..=0xD7C6)
}

fn is_jamo_trailing(cp: u32) -> bool {
    matches!(cp, 0x11A8..=0x11FF | 0xD7CB..=0xD7FB)
}

fn max_consonant_run(ascii_word: &str) -> usize {
    let mut cur = 0usize;
    let mut best = 0usize;
    for b in ascii_word.bytes() {
        let lb = b.to_ascii_lowercase();
        if lb.is_ascii_alphabetic() && !matches!(lb, b'a' | b'e' | b'i' | b'o' | b'u' | b'y') {
            cur += 1;
            best = best.max(cur);
        } else {
            cur = 0;
        }
    }
    best
}

fn has_unusual_case_alternation(ascii_word: &str) -> bool {
    let bytes = ascii_word.as_bytes();
    if bytes.len() < 6 {
        return false;
    }
    let mut lower_to_upper = 0usize;
    for w in bytes.windows(2) {
        if w[0].is_ascii_lowercase() && w[1].is_ascii_uppercase() {
            lower_to_upper += 1;
        }
    }
    // Reject alternating-case gibberish like `aBcDeF` while sparing normal CamelCase/PascalCase.
    lower_to_upper >= 3 && (bytes.len() as f32 / (lower_to_upper + 1) as f32) <= 2.5
}

fn is_variation_selector(cp: u32) -> bool {
    (0xFE00..=0xFE0F).contains(&cp) || (0xE0100..=0xE01EF).contains(&cp)
}

fn is_han(ch: char) -> bool {
    matches!(
        ch as u32,
        0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xF900..=0xFAFF
            | 0x20000..=0x2A6DF
            | 0x2A700..=0x2B73F
            | 0x2B740..=0x2B81F
            | 0x2B820..=0x2CEAF
            | 0x2CEB0..=0x2EBEF
            | 0x30000..=0x3134F
            | 0x31350..=0x323AF
    )
}

/// Protected Japanese/legal compatibility ideographs that MUST NOT be folded by NFC.
fn is_protected_compat_ideograph(cp: u32) -> bool {
    (0xFA0E..=0xFA2D).contains(&cp) || (0xFA6B..=0xFA6D).contains(&cp)
}

fn map_radical_supplement(cp: u32) -> Option<char> {
    match cp {
        0x2E9F => Some('\u{6BCD}'), // ⺟ -> 母
        0x2EF3 => Some('\u{9F9F}'), // ⻳ -> 龟
        _ => None,
    }
}

fn expand_ligature(ch: char) -> Option<&'static str> {
    match ch {
        '\u{FB00}' => Some("ff"),
        '\u{FB01}' => Some("fi"),
        '\u{FB02}' => Some("fl"),
        '\u{FB03}' => Some("ffi"),
        '\u{FB04}' => Some("ffl"),
        '\u{FB05}' => Some("st"),
        '\u{FB06}' => Some("st"),
        _ => None,
    }
}

/// Normalize vertical presentation forms (`U+FE10..=U+FE19`, `U+FE30..=U+FE4F`) back to
/// standard horizontal Unicode equivalents so CSS `writing-mode: vertical-rl` rotates them cleanly.
/// Sesame emphasis dots `U+FE45`/`U+FE46` are preserved verbatim.
fn normalize_vertical_form(ch: char) -> Option<char> {
    match ch {
        '\u{FE10}' => Some('，'),
        '\u{FE11}' => Some('、'),
        '\u{FE12}' => Some('。'),
        '\u{FE13}' => Some('：'),
        '\u{FE14}' => Some('；'),
        '\u{FE15}' => Some('！'),
        '\u{FE16}' => Some('？'),
        '\u{FE17}' => Some('〖'),
        '\u{FE18}' => Some('〗'),
        '\u{FE19}' => Some('…'),
        '\u{FE30}' => Some('‥'),
        '\u{FE31}' => Some('—'),
        '\u{FE32}' => Some('–'),
        '\u{FE33}' | '\u{FE34}' | '\u{FE4D}'..='\u{FE4F}' => Some('_'),
        '\u{FE35}' => Some('（'),
        '\u{FE36}' => Some('）'),
        '\u{FE37}' => Some('{'),
        '\u{FE38}' => Some('}'),
        '\u{FE39}' => Some('〔'),
        '\u{FE3A}' => Some('〕'),
        '\u{FE3B}' => Some('【'),
        '\u{FE3C}' => Some('】'),
        '\u{FE3D}' => Some('《'),
        '\u{FE3E}' => Some('》'),
        '\u{FE3F}' => Some('〈'),
        '\u{FE40}' => Some('〉'),
        '\u{FE41}' => Some('「'),
        '\u{FE42}' => Some('」'),
        '\u{FE43}' => Some('『'),
        '\u{FE44}' => Some('』'),
        '\u{FE47}' => Some('['),
        '\u{FE48}' => Some(']'),
        _ => None,
    }
}

fn compat_jamo_to_l(cp: u32) -> Option<u32> {
    const L: [u32; 19] = [
        0x3131, 0x3132, 0x3134, 0x3137, 0x3138, 0x3139, 0x3141, 0x3142, 0x3143, 0x3145, 0x3146,
        0x3147, 0x3148, 0x3149, 0x314A, 0x314B, 0x314C, 0x314D, 0x314E,
    ];
    L.iter().position(|&x| x == cp).map(|i| i as u32)
}

fn compat_jamo_to_v(cp: u32) -> Option<u32> {
    if (0x314F..=0x3163).contains(&cp) {
        Some(cp - 0x314F)
    } else {
        None
    }
}

fn compat_jamo_to_t(cp: u32) -> Option<u32> {
    const T: [u32; 27] = [
        0x3131, 0x3132, 0x3133, 0x3134, 0x3135, 0x3136, 0x3137, 0x3139, 0x313A, 0x313B, 0x313C,
        0x313D, 0x313E, 0x313F, 0x3140, 0x3141, 0x3142, 0x3144, 0x3145, 0x3146, 0x3147, 0x3148,
        0x314A, 0x314B, 0x314C, 0x314D, 0x314E,
    ];
    T.iter().position(|&x| x == cp).map(|i| i as u32 + 1)
}

/// Converts Hangul Compatibility Jamo (`U+3131..=U+318E`) runs into precomposed syllables
/// ONLY when they form complete valid `[L][V][T?]` syllables and are either adjacent to Hangul
/// or contain `>= 2` consecutive syllables (preserves standalone `ㅋㅋ`, `ㅇㅇ`, `ㄱ-ㅎ`).
fn repair_compat_jamo(chars: &[char], protected: &[bool]) -> (Vec<(char, bool)>, u32) {
    let mut out = Vec::with_capacity(chars.len());
    let mut repaired = 0u32;
    let mut i = 0;

    while i < chars.len() {
        let cp = chars[i] as u32;
        if !protected[i] && compat_jamo_to_l(cp).is_some() {
            // Try to consume a maximal sequence of valid `[L][V][T?]` compatibility syllables.
            let start = i;
            let mut syls: Vec<char> = Vec::new();
            let mut cur = i;
            while cur + 1 < chars.len() && !protected[cur] && !protected[cur + 1] {
                let (Some(l), Some(v)) = (
                    compat_jamo_to_l(chars[cur] as u32),
                    compat_jamo_to_v(chars[cur + 1] as u32),
                ) else {
                    break;
                };
                cur += 2;
                let mut t = 0u32;
                if cur < chars.len()
                    && !protected[cur]
                    && let Some(t_cand) = compat_jamo_to_t(chars[cur] as u32)
                {
                    // Lookahead: if next char after `t_cand` is a vowel, leave it as next onset.
                    let next_is_v = chars
                        .get(cur + 1)
                        .is_some_and(|&nc| compat_jamo_to_v(nc as u32).is_some());
                    if !next_is_v {
                        t = t_cand;
                        cur += 1;
                    }
                }
                if let Some(s) = char::from_u32(0xAC00 + (l * 21 + v) * 28 + t) {
                    syls.push(s);
                } else {
                    break;
                }
            }

            if !syls.is_empty() {
                let prev_is_hangul = start > 0 && is_hangul_syllable_or_jamo(chars[start - 1]);
                let next_is_hangul = cur < chars.len() && is_hangul_syllable_or_jamo(chars[cur]);
                if syls.len() >= 2 || prev_is_hangul || next_is_hangul {
                    repaired += syls.len() as u32;
                    for s in syls {
                        out.push((s, false));
                    }
                    i = cur;
                    continue;
                }
            }
        }
        out.push((chars[i], protected[i]));
        i += 1;
    }

    (out, repaired)
}

fn flush_nfc_segment(seg: &mut String, out: &mut String, stats: &mut CjkNormStats) {
    if seg.is_empty() {
        return;
    }
    let nfc: String = seg.nfc().collect();
    if nfc != *seg {
        // Estimate repaired cluster count from collapsed scalar difference (floor 1).
        let diff = seg
            .chars()
            .count()
            .saturating_sub(nfc.chars().count())
            .max(1);
        stats.nfd_repaired += diff as u32;
    }
    out.push_str(&nfc);
    seg.clear();
}

fn segment_has_nfc_diff(seg: &str) -> bool {
    if seg.is_empty() {
        return false;
    }
    !seg.chars().eq(seg.nfc())
}

/// Counts Old Hangul (*옛한글*) conjoining jamo clusters surviving post-NFC.
fn count_old_hangul_clusters(s: &str) -> u32 {
    let mut clusters = 0u32;
    let mut in_run = false;
    let mut saw_archaic = false;
    for ch in s.chars() {
        let cp = ch as u32;
        let is_jamo = matches!(cp, 0x1100..=0x11FF | 0xA960..=0xA97F | 0xD7B0..=0xD7FF);
        let is_archaic = matches!(
            cp,
            0x1113..=0x115E | 0x1176..=0x11A7 | 0x11C3..=0x11FF | 0xA960..=0xA97F | 0xD7B0..=0xD7FF
        );
        if is_jamo {
            in_run = true;
            if is_archaic {
                saw_archaic = true;
            }
        } else if in_run {
            if saw_archaic {
                clusters += 1;
            }
            in_run = false;
            saw_archaic = false;
        }
    }
    if in_run && saw_archaic {
        clusters += 1;
    }
    clusters
}

fn is_pua(ch: char) -> bool {
    matches!(
        ch as u32,
        0xE000..=0xF8FF | 0xF0000..=0xFFFFD | 0x100000..=0x10FFFD
    )
}

fn count_suspicious_pua(s: &str) -> u32 {
    let chars: Vec<char> = s.chars().collect();
    let mut count = 0u32;
    for (idx, &ch) in chars.iter().enumerate() {
        if !is_pua(ch) {
            continue;
        }
        // Exempt a lone leading bullet glyph followed by ASCII/ideographic whitespace.
        if idx == 0 && chars.get(1).is_some_and(|c| c.is_whitespace()) {
            continue;
        }
        count += 1;
    }
    count
}

fn is_ksx1001_syllable(ch: char) -> bool {
    let cp = ch as u32;
    if !(0xAC00..=0xD7A3).contains(&cp) {
        return false;
    }
    let idx = (cp - 0xAC00) as usize;
    let word = idx / 64;
    let bit = idx % 64;
    word < KSX1001_HANGUL_BITS.len() && (KSX1001_HANGUL_BITS[word] & (1u64 << bit)) != 0
}

fn script_plausibility_counts(s: &str) -> (usize, usize, usize, usize, usize, usize, usize) {
    let mut hangul_syl = 0usize;
    let mut ksx_ok = 0usize;
    let mut han = 0usize;
    let mut kana = 0usize;
    let mut ascii_alpha = 0usize;
    let mut ascii_vowels = 0usize;
    let mut ascii_sym = 0usize;

    for ch in s.chars() {
        let cp = ch as u32;
        if (0xAC00..=0xD7A3).contains(&cp) {
            hangul_syl += 1;
            if is_ksx1001_syllable(ch) {
                ksx_ok += 1;
            }
        } else if is_han(ch) {
            han += 1;
        } else if matches!(cp, 0x3040..=0x30FF | 0x31F0..=0x31FF) {
            kana += 1;
        } else if ch.is_ascii_alphabetic() {
            ascii_alpha += 1;
            if matches!(ch.to_ascii_lowercase(), 'a' | 'e' | 'i' | 'o' | 'u' | 'y') {
                ascii_vowels += 1;
            }
        } else if ch.is_ascii_graphic() && !ch.is_ascii_digit() {
            ascii_sym += 1;
        }
    }
    (
        hangul_syl,
        ksx_ok,
        han,
        kana,
        ascii_alpha,
        ascii_vowels,
        ascii_sym,
    )
}

fn is_cjk_ideograph_or_kana(ch: char) -> bool {
    is_han(ch)
        || matches!(
            ch as u32,
            0x2F00..=0x2FD5 | 0x3040..=0x30FF | 0x31F0..=0x31FF | 0x3105..=0x312F
        )
}

fn is_hangul_syllable_or_jamo(ch: char) -> bool {
    matches!(
        ch as u32,
        0xAC00..=0xD7A3 | 0x1100..=0x11FF | 0x3130..=0x318F | 0xA960..=0xA97F | 0xD7B0..=0xD7FF
    )
}

fn is_cjk_open_punct(ch: char) -> bool {
    matches!(ch, '（' | '「' | '『' | '【' | '《' | '〈' | '〔' | '〖')
}

fn is_cjk_close_punct(ch: char) -> bool {
    matches!(
        ch,
        '。' | '、'
            | '，'
            | '．'
            | '：'
            | '；'
            | '！'
            | '？'
            | '）'
            | '」'
            | '』'
            | '】'
            | '》'
            | '〉'
            | '〕'
            | '〗'
    )
}

fn decide_hyphen_join(prev_no_sp: &str, next_no_sp: &str) -> JoinDecision {
    let before_hyphen = prev_no_sp
        .trim_end_matches(['-', '\u{2010}'])
        .rsplit(|c: char| !c.is_alphanumeric())
        .next()
        .unwrap_or("");
    if before_hyphen.is_empty() {
        return JoinDecision::StripHyphen;
    }

    // Acronyms / numeric prefixes like `UTF-8`, `HTTP-2`, `X-Ray`, `TCP-IP`.
    let all_upper_or_digit = before_hyphen
        .chars()
        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        && before_hyphen.len() <= 6;
    if all_upper_or_digit {
        return JoinDecision::KeepHyphen;
    }

    let lower = before_hyphen.to_ascii_lowercase();
    if KEEP_HYPHEN_PREFIXES.contains(&lower.as_str()) {
        return JoinDecision::KeepHyphen;
    }

    // `ex-` before a capitalized/noun word (`ex-president`) keeps hyphen, unlike `ex-ample`.
    if lower == "ex"
        && next_no_sp
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_uppercase())
    {
        return JoinDecision::KeepHyphen;
    }

    JoinDecision::StripHyphen
}

fn starts_with_ko_bound_suffix(s: &str) -> bool {
    for &suf in KO_BOUND_SUFFIXES {
        if let Some(rest) = s.strip_prefix(suf)
            && (rest.is_empty()
                || rest.chars().next().is_some_and(|c| {
                    c.is_whitespace() || c.is_ascii_punctuation() || is_cjk_close_punct(c)
                }))
        {
            return true;
        }
    }
    false
}

/// Returns `true` when `prev_last` is a Hangul syllable and `next_trim` begins with a Korean
/// bound particle or verbal sentence-final ending (e.g. `순이었` + `다.`, `이름` + `을 `)
/// that MUST attach directly without inserting a space during cross-page stitching.
pub fn is_ko_attached_continuation(prev_last: char, next_trim: &str) -> bool {
    if !is_hangul_syllable_or_jamo(prev_last) {
        return false;
    }
    if starts_with_ko_bound_suffix(next_trim) {
        return true;
    }
    // Single-syllable Hangul tail immediately followed by punctuation (`다.`, `아,`, `요.`, `까?`)
    // after a non-terminal Hangul syllable (excluding standalone discourse particles like `예,`).
    let mut it = next_trim.chars();
    if let (Some(c0), Some(c1)) = (it.next(), it.next())
        && is_hangul_syllable_or_jamo(c0)
        && !matches!(c0, '예' | '네' | '즉' | '단' | '또' | '더' | '곧')
        && matches!(
            c1,
            ',' | '.' | '!' | '?' | ';' | '，' | '。' | '！' | '？' | '”' | '’' | ')' | '）'
        )
    {
        return true;
    }
    for ending in [
        "었다", "았다", "였다", "했다", "한다", "된다", "지만", "는데", "으며", "으면",
    ] {
        if let Some(rest) = next_trim.strip_prefix(ending)
            && (rest.is_empty()
                || rest.chars().next().is_some_and(|c| {
                    c.is_whitespace() || c.is_ascii_punctuation() || is_cjk_close_punct(c)
                }))
        {
            return true;
        }
    }
    false
}

/// Curated set of common 1-syllable standalone Korean determiners, adverbs, pronouns, nouns,
/// and counters that legitimately precede another Hangul word with a space across a page break
/// (e.g. `새 법이`, `큰 집이`, `한 명이`, `그 날이`, `두 개가`, `이 일이`, `수 있다`, `것 같다`).
const KO_STANDALONE_SINGLE_SYLLABLES: &[char] = &[
    '그', '이', '저', '한', '두', '세', '네', '새', '큰', '옛', '각', '매', '약', '총', '전', '현',
    '신', '구', '제', '못', '안', '잘', '더', '또', '다', '꼭', '늘', '곧', '즉', '단', '및', '등',
    '수', '것', '때', '곳', '점', '중', '내', '외', '위', '앞', '뒤', '옆', '속', '끝', '밖', '일',
    '말', '글', '책', '집', '힘', '몸', '눈', '손', '발', '길', '물', '불', '땅', '해', '달', '별',
    '산', '강', '숲', '꿈', '삶', '밤', '낮', '봄', '돈', '값', '맛', '멋', '빛', '법', '죄', '벌',
    '병', '술', '밥', '국', '빵', '차', '꽃', '잎', '씨', '알', '개', '소', '양', '닭', '쥐', '뱀',
    '용', '곰', '범', '옷', '칼', '창', '활', '배', '방', '문', '벽', '틀', '판', '줄', '선', '원',
    '면', '층', '칸', '쪽', '편', '부', '과', '팀', '반', '조', '군', '시', '도', '동', '읍', '리',
    '촌', '성', '왕', '님', '분', '명', '인', '자', '형', '남', '여', '애', '종', '품', '류', '식',
    '론', '학', '사', '지', '표', '률', '율', '량', '치', '폭', '비', '합', '곱', '몫', '장', '절',
    '항', '호', '목', '건', '회', '번', '년', '월', '주', '초', '살', '만', '억', '권', '대', '척',
    '채', '켤', '쌍', '송', '마', '포', '잔', '나', '너', '왜', '좀', '막', '참', '꽤', '퍽', '썩',
    '영', '덜', '갓', '딱', '쭉', '확', '푹', '싹', '뚝', '탁', '톡', '툭', '열', '백', '천', '본',
    '후', '데', '간', '할', '될', '된', '몇', '첫', '볼', '뿐', '바', '갈', '긴',
];

/// Richer context-aware Korean cross-page seam attachment check:
/// 1. Delegates to `is_ko_attached_continuation(prev_last, next_trim)` for bound particles,
///    sentence-final endings (`었다`, `다.`, `아,`), etc.
/// 2. Detects mid-word splits where `prev_trim` ends with a single isolated non-standalone
///    Hangul syllable (optionally preceded by an opening quote/bracket like `‘생` + `활인구`,
///    or `귀솟음 기` + `법이`, `연` + `구자가`, `청` + `도군`, `진` + `행하는`) immediately
///    followed by a Hangul syllable on the next page.
pub fn is_ko_attached_continuation_pair(prev_trim: &str, next_trim: &str) -> bool {
    let (Some(prev_last), Some(next_first)) =
        (prev_trim.chars().next_back(), next_trim.chars().next())
    else {
        return false;
    };
    if is_ko_attached_continuation(prev_last, next_trim) {
        return true;
    }
    if !is_hangul_syllable_or_jamo(prev_last) || !is_hangul_syllable_or_jamo(next_first) {
        return false;
    }
    let last_tok = prev_trim.split_whitespace().last().unwrap_or("");
    let stripped_open =
        last_tok.trim_start_matches(['\'', '"', '‘', '“', '(', '[', '「', '『', '〈', '《', '【']);
    let mut chars = stripped_open.chars();
    let Some(only_ch) = chars.next() else {
        return false;
    };
    if chars.next().is_some() || !is_hangul_syllable_or_jamo(only_ch) {
        return false;
    }
    // Opening quote/bracket + single Hangul syllable (e.g. `‘생` + `활인구`) is always mid-word.
    let had_opening_punct = stripped_open.len() < last_tok.len();
    if had_opening_punct {
        return true;
    }
    !KO_STANDALONE_SINGLE_SYLLABLES.contains(&only_ch)
}

fn looks_like_mid_word_ko_split(prev_no_sp: &str, next_no_sp: &str) -> bool {
    let next_first_tok = next_no_sp.split_whitespace().next().unwrap_or("");
    let next_syllables = next_first_tok
        .chars()
        .take_while(|&c| is_hangul_syllable_or_jamo(c))
        .count();
    let prev_last_tok = prev_no_sp.split_whitespace().last().unwrap_or("");
    // Single-syllable continuation fragment like `래밍` after `프로그` (non-empty stem + short tail).
    prev_last_tok.chars().count() >= 2
        && matches!(next_syllables, 1 | 2)
        && next_first_tok
            .chars()
            .next()
            .is_some_and(is_hangul_syllable_or_jamo)
}

/// Normalize visual circle glyphs (`○` U+25CB / `◯` U+25EF) to Ideographic Number Zero (`〇` U+3007)
/// strictly inside CJK numeral sequences (e.g., `一八九○年` -> `一八九〇年`, `二○○九年` -> `二〇〇九年`).
/// Standalone circle bullets (`○ 항목`), placeholders (`○○`), and non-numeral uses are untouched.
pub fn normalize_cjk_numeral_zeros(s: &str) -> String {
    if !s.contains('\u{25CB}') && !s.contains('\u{25EF}') {
        return s.to_string();
    }
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let is_cjk_num_strict = |c: char| {
        matches!(
            c,
            '一' | '二' | '三' | '四' | '五' | '六' | '七' | '八' | '九' | '十' | '零' | '〇'
        )
    };
    let is_cjk_num_or_suffix = |c: char| {
        is_cjk_num_strict(c)
            || matches!(
                c,
                '年' | '月'
                    | '日'
                    | '代'
                    | '世'
                    | '至'
                    | '到'
                    | '號'
                    | '号'
                    | '條'
                    | '条'
                    | '—'
                    | '–'
                    | '-'
                    | '~'
                    | '～'
            )
    };
    for i in 0..chars.len() {
        let ch = chars[i];
        if matches!(ch, '\u{25CB}' | '\u{25EF}') {
            let mut l = i;
            while l > 0 && matches!(chars[l - 1], '\u{25CB}' | '\u{25EF}') {
                l -= 1;
            }
            let has_left_num = l > 0 && is_cjk_num_strict(chars[l - 1]);
            let mut r = i + 1;
            while r < chars.len() && matches!(chars[r], '\u{25CB}' | '\u{25EF}') {
                r += 1;
            }
            let has_right_num_or_unit = r < chars.len() && is_cjk_num_or_suffix(chars[r]);
            if has_left_num && has_right_num_or_unit {
                out.push('\u{3007}');
                continue;
            }
        }
        out.push(ch);
    }
    out
}

const TERMINAL_PUNCT_CHARS: [char; 8] = ['.', '!', '?', '。', '！', '？', '\u{FF0E}', '\u{FF61}'];

fn ends_with_terminal_punct_core(s: &str) -> bool {
    if s.ends_with(TERMINAL_PUNCT_CHARS) {
        return true;
    }
    // Closing quote preceded immediately by terminal punctuation (e.g. `했다."`, `終わる。」`, `転用できる．」`).
    let mut it = s.chars().rev();
    if let (Some(last), Some(prev)) = (it.next(), it.next())
        && matches!(last, '"' | '\'' | '”' | '’' | '」' | '』' | ')' | '）')
        && TERMINAL_PUNCT_CHARS.contains(&prev)
    {
        return true;
    }
    false
}

/// Strip a trailing footnote reference marker (`¹`, `[1]`, `*`, `†`, or 1-3 superscript digits
/// directly following sentence-ending punctuation like `以下。1` or `sentence.1`) while never
/// stripping decimal/section numbers like `3.14` or `v2.1`.
fn strip_trailing_footnote_marker(s: &str) -> &str {
    let mut cur = s.trim_end();
    // 1. Unicode superscript digits and footnote daggers/asterisks.
    let stripped_sup = cur.trim_end_matches([
        '⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹', '†', '‡', '*',
    ]);
    if stripped_sup.len() < cur.len() && ends_with_terminal_punct_core(stripped_sup.trim_end()) {
        return stripped_sup.trim_end();
    }
    // 2. Bracketed footnote marker (`[1]`..`[999]` or `(1)`..`(999)`) immediately after terminal punct.
    if let Some((open, inner_end)) = cur
        .strip_suffix(']')
        .map(|rest| ('[', rest))
        .or_else(|| cur.strip_suffix(')').map(|rest| ('(', rest)))
        && let Some(pos) = inner_end.rfind(open)
    {
        let inside = &inner_end[pos + 1..];
        let before = inner_end[..pos].trim_end();
        if (1..=3).contains(&inside.len())
            && inside.bytes().all(|b| b.is_ascii_digit())
            && ends_with_terminal_punct_core(before)
        {
            return before;
        }
    }
    // 3. Plain-text 1..=3 ASCII digits flattened from `<sup>1</sup>` / `NoteRef` directly after
    //    sentence-ending punctuation (never after digit+dot like `3.14` or `v2.1`).
    let bytes = cur.as_bytes();
    let mut digit_start = bytes.len();
    while digit_start > 0 && bytes[digit_start - 1].is_ascii_digit() {
        digit_start -= 1;
    }
    let digit_len = bytes.len() - digit_start;
    if (1..=3).contains(&digit_len) && digit_start > 0 {
        let prefix = &cur[..digit_start];
        if ends_with_terminal_punct_core(prefix) {
            let is_decimal = prefix.ends_with('.')
                && prefix
                    .strip_suffix('.')
                    .and_then(|p| p.chars().next_back())
                    .is_some_and(|c| c.is_ascii_digit());
            if !is_decimal {
                cur = prefix;
            }
        }
    }
    cur
}

pub fn ends_with_terminal_punct(s: &str) -> bool {
    let trimmed = s.trim_end();
    if trimmed.is_empty() {
        return false;
    }
    ends_with_terminal_punct_core(strip_trailing_footnote_marker(trimmed))
}

/// Checks whether a rich inline sequence ends with sentence-terminal punctuation,
/// ignoring trailing `Inline::NoteRef` / `Inline::PageBreak` / whitespace-only nodes
/// before applying `ends_with_terminal_punct` (including `U+FF0E` `．` and `U+FF61` `｡`).
pub fn inlines_end_with_terminal_punct(inlines: &[Inline]) -> bool {
    let mut end = inlines.len();
    while end > 0 {
        match &inlines[end - 1] {
            Inline::NoteRef { .. } | Inline::PageBreak { .. } => {
                end -= 1;
            }
            Inline::Text { text } if text.trim().is_empty() => {
                end -= 1;
            }
            _ => break,
        }
    }
    let text: String = inlines[..end].iter().map(Inline::plain_text).collect();
    ends_with_terminal_punct(text.trim_end())
}

/// Checks whether a `Block` ends with sentence-terminal punctuation (using AST-aware
/// `Inline::NoteRef` stripping for paragraphs).
pub fn block_ends_with_terminal_punct(blk: &Block) -> bool {
    match blk {
        Block::Paragraph { content, .. } => inlines_end_with_terminal_punct(content),
        _ => ends_with_terminal_punct(&blk.plain_text()),
    }
}

fn starts_with_numbered_cjk_label(t: &str, prefix: &str) -> bool {
    t.strip_prefix(prefix).is_some_and(|rest| {
        rest.chars().next().is_some_and(|c| {
            c.is_whitespace()
                || c.is_ascii_digit()
                || ('０'..='９').contains(&c)
                || matches!(c, '.' | ':' | '：' | '-' | '–')
        })
    })
}

fn parse_caption_label_prefix(t: &str) -> Option<(bool, &str)> {
    // Bracketed Korean labels like `<표 1>`, `[그림 2]` carry an explicit closing bracket delimiter.
    for (open, close) in [("<표", '>'), ("[표", ']'), ("<그림", '>'), ("[그림", ']')] {
        if let Some(rest) = t.strip_prefix(open) {
            if let Some(end) = rest.find(close) {
                return Some((true, &rest[end + close.len_utf8()..]));
            }
            return Some((false, rest));
        }
    }

    let after_kw = {
        let lower = t.to_ascii_lowercase();
        if let Some((prefix_len, _)) = [
            "figure ", "fig. ", "fig.", "fig ", "table ", "tab. ", "tab.", "tab ", "chart ",
            "diagram ",
        ]
        .iter()
        .find_map(|&kw| lower.starts_with(kw).then_some((kw.len(), kw)))
        {
            &t[prefix_len..]
        } else {
            ["표", "그림", "表", "図", "图"].iter().find_map(|&kw| {
                starts_with_numbered_cjk_label(t, kw).then(|| t.strip_prefix(kw).unwrap_or(""))
            })?
        }
    };

    let after_ws = after_kw.trim_start();
    // Consume a figure/table identifier token like `1`, `2-1`, `2.1`, `A-1`, `S2`, `IV`.
    let mut num_end = 0usize;
    let mut saw_digit_or_roman = false;
    for (idx, ch) in after_ws.char_indices() {
        let is_num_part = ch.is_ascii_digit()
            || ('０'..='９').contains(&ch)
            || matches!(ch, '-' | '–' | '—' | '.')
            || (num_end == 0 && ch.is_ascii_uppercase())
            || (saw_digit_or_roman && ch.is_ascii_alphabetic());
        if is_num_part {
            if ch.is_ascii_digit() || ('０'..='９').contains(&ch) || matches!(ch, 'I' | 'V' | 'X')
            {
                saw_digit_or_roman = true;
            }
            num_end = idx + ch.len_utf8();
        } else {
            break;
        }
    }
    if !saw_digit_or_roman {
        return None;
    }
    let num_tok = &after_ws[..num_end];
    let mut rest = &after_ws[num_end..];
    // Trailing `.` consumed inside `num_tok` (e.g. `Table 1. Summary`) is an explicit delimiter.
    let mut has_explicit_delim = num_tok.ends_with('.');
    let rest_trim = rest.trim_start();
    if let Some(after_d) = rest_trim
        .strip_prefix(':')
        .or_else(|| rest_trim.strip_prefix('：'))
        .or_else(|| rest_trim.strip_prefix('.'))
        .or_else(|| rest_trim.strip_prefix('—'))
        .or_else(|| rest_trim.strip_prefix('–'))
        .or_else(|| rest_trim.strip_prefix(')'))
        .or_else(|| rest_trim.strip_prefix('）'))
        .or_else(|| rest_trim.strip_prefix(']'))
        .or_else(|| rest_trim.strip_prefix('>'))
    {
        has_explicit_delim = true;
        rest = after_d;
    }
    Some((has_explicit_delim, rest))
}

fn looks_like_prose_reference_continuation(rest: &str) -> bool {
    let mut s = rest.trim_start();
    // Skip optional inline citation right after label, e.g. `그림 1 [4]은 ...`.
    if let Some(after_open) = s.strip_prefix('[')
        && let Some(close) = after_open.find(']')
        && close > 0
        && close <= 12
        && after_open[..close]
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, ',' | '-' | '–' | ' '))
    {
        s = after_open[close + 1..].trim_start();
    }
    if s.is_empty() {
        return false;
    }

    // Chinese / Japanese / Korean grammatical particles and prose reference verbs immediately
    // following a figure/table label with no caption delimiter (e.g. `图 2-1 的现场...`,
    // `그림 1 [4]은 ...`, `図 1 に示すように...`).
    const CJK_PROSE_REF_LEADS: &[&str] = &[
        "的",
        "中",
        "显示",
        "表明",
        "说明",
        "列出",
        "总结",
        "给出",
        "反映",
        "展示",
        "对比",
        "统计",
        "所示",
        "可见",
        "进一步",
        "还",
        "也",
        "是",
        "为",
        "与",
        "和",
        "及",
        "均",
        "已",
        "将",
        "对",
        "可",
        "由",
        "在",
        "按",
        "では",
        "には",
        "から",
        "より",
        "は",
        "が",
        "の",
        "を",
        "に",
        "で",
        "と",
        "も",
        "에서",
        "으로",
        "처럼",
        "보다",
        "까지",
        "부터",
        "은",
        "는",
        "이",
        "가",
        "을",
        "를",
        "의",
        "에",
        "과",
        "와",
        "도",
        "로",
    ];
    if CJK_PROSE_REF_LEADS.iter().any(|&p| s.starts_with(p)) {
        return true;
    }

    // English lowercase prose-reference verbs/function words (e.g. `Figure 2 shows ...`,
    // `Table 1 summarizes ...`, `Fig. 3 is ...`).
    if s.chars().next().is_some_and(|c| c.is_ascii_lowercase()) {
        let first_word: String = s.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
        const EN_PROSE_REF_WORDS: &[&str] = &[
            "shows",
            "show",
            "illustrates",
            "illustrate",
            "presents",
            "present",
            "summarizes",
            "summarize",
            "compares",
            "compare",
            "lists",
            "list",
            "depicts",
            "depict",
            "displays",
            "display",
            "demonstrates",
            "demonstrate",
            "reveals",
            "reveal",
            "confirms",
            "confirm",
            "indicates",
            "indicate",
            "provides",
            "provide",
            "gives",
            "give",
            "reports",
            "report",
            "contains",
            "contain",
            "describes",
            "describe",
            "outlines",
            "outline",
            "highlights",
            "highlight",
            "details",
            "explains",
            "explain",
            "plots",
            "plot",
            "tracks",
            "maps",
            "is",
            "was",
            "are",
            "were",
            "can",
            "will",
            "has",
            "have",
            "had",
            "also",
            "further",
            "furthermore",
            "clearly",
            "above",
            "below",
            "in",
            "of",
            "and",
            "or",
            "to",
            "from",
            "respectively",
        ];
        if EN_PROSE_REF_WORDS.contains(&first_word.as_str()) {
            return true;
        }
    }

    false
}

fn has_multi_sentence_prose(t: &str) -> bool {
    // Check for an internal sentence boundary followed by substantial continuation prose.
    for (idx, ch) in t.char_indices() {
        if matches!(ch, '。' | '！' | '？') {
            let tail = t[idx + ch.len_utf8()..].trim();
            if tail.chars().count() >= 8 {
                return true;
            }
        } else if ch == '.' {
            let tail = &t[idx + 1..];
            if let Some(after_sp) = tail.strip_prefix(' ') {
                let before = t[..idx].trim_end();
                let last_tok = before.split_whitespace().last().unwrap_or("");
                let is_abbrev = last_tok.len() <= 4
                    || last_tok
                        .chars()
                        .all(|c| c.is_ascii_digit() || c == '-' || c == '.');
                if !is_abbrev && after_sp.trim().chars().count() >= 12 {
                    return true;
                }
            }
        }
    }
    false
}

/// Returns true if a short paragraph looks like a standalone table/figure caption label
/// (`Table 1.`, `표 1.`, `그림 1.`, `Figure 1.`, `表 1`, `図 1`, `图 1`), while rejecting
/// body prose sentences that reference a figure/table (`图 2-1 的现场...`, `Figure 2 shows...`,
/// `그림 1 [4]은 ...`).
pub fn is_caption_label_text(text: &str) -> bool {
    let t = text.trim();
    if t.is_empty() || t.chars().count() > 240 {
        return false;
    }
    let Some((has_explicit_delim, rest)) = parse_caption_label_prefix(t) else {
        return false;
    };
    if !has_explicit_delim && looks_like_prose_reference_continuation(rest) {
        return false;
    }
    if has_multi_sentence_prose(rest.trim_start()) {
        return false;
    }
    // Mid-sentence incomplete prose fragments with clause punctuation and no explicit caption
    // delimiter (e.g. `图 2-1 ..., 抓好...热硫`) are body prose, never captions.
    if !has_explicit_delim
        && !ends_with_terminal_punct(t)
        && t.chars().count() >= 20
        && rest.contains(['，', '；', ';'])
    {
        return false;
    }
    true
}

/// Find the byte end of a leading academic journal submission/peer-review date strip
/// (e.g., `Received August 11, 2025 Revised August 22, 2025 Accepted August 25, 2025`,
/// `투고일 2025.08.11 수정일 2025.08.22 게재확정일 2025.08.25`, `收稿日期...录用日期...`).
/// Returns `Some((strip_trimmed, remainder_trimmed))` when `text` starts with such a strip.
pub fn split_leading_journal_submission_strip(text: &str) -> Option<(&str, &str)> {
    let trimmed = text.trim_start();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();

    // English journal date strips: require at least 2 date-event keywords starting at index 0.
    const EN_START_KWS: &[&str] = &[
        "received",
        "submitted",
        "revised",
        "accepted",
        "date received",
        "manuscript received",
    ];
    let starts_en = EN_START_KWS.iter().any(|&kw| {
        lower.starts_with(kw)
            && lower[kw.len()..]
                .chars()
                .next()
                .is_some_and(|c| c.is_whitespace() || matches!(c, ':' | ';'))
    });

    // Korean / Chinese / Japanese journal submission keywords.
    const CJK_START_KWS: &[&str] = &[
        "투고일",
        "접수일",
        "원고접수",
        "논문접수",
        "수정일",
        "심사일",
        "게재확정일",
        "게재 확정일",
        "收稿日期",
        "修回日期",
        "录用日期",
        "受付日",
        "受理日",
    ];
    let starts_cjk = CJK_START_KWS.iter().any(|&kw| trimmed.starts_with(kw));

    if !starts_en && !starts_cjk {
        return None;
    }

    if starts_en {
        // Walk across `Received/Revised/Accepted/Published/Available online ... <year>` clauses.
        // Require at least 2 distinct keywords (or 1 keyword + year when standalone).
        const EN_EVENT_KWS: &[&str] = &[
            "received",
            "submitted",
            "revised",
            "accepted",
            "published online",
            "available online",
            "published",
        ];
        let mut kw_hits = 0usize;
        let mut last_date_end = 0usize;
        let mut scan_pos = 0usize;
        let bytes = lower.as_bytes();
        while scan_pos < lower.len().min(260) {
            let slice = &lower[scan_pos..];
            if let Some(&kw) = EN_EVENT_KWS.iter().find(|&&kw| {
                slice.starts_with(kw)
                    && (scan_pos == 0 || !bytes[scan_pos - 1].is_ascii_alphanumeric())
                    && slice[kw.len()..]
                        .chars()
                        .next()
                        .is_some_and(|c| c.is_whitespace() || matches!(c, ':' | ';'))
            }) {
                let after_kw = scan_pos + kw.len();
                // Look for a 4-digit year (`19xx` or `20xx`) within 40 bytes after the keyword.
                let window_end = trimmed.len().min(after_kw + 48);
                let mut search_end = window_end;
                while search_end > after_kw && !trimmed.is_char_boundary(search_end) {
                    search_end -= 1;
                }
                if let Some(year_end) = find_first_year_end(&trimmed[after_kw..search_end]) {
                    kw_hits += 1;
                    last_date_end = after_kw + year_end;
                    scan_pos = last_date_end;
                    // Skip trailing punctuation/separators between date clauses (`;`, `,`, `·`, `|`, `/`, `.`, spaces).
                    while scan_pos < trimmed.len() {
                        let ch = trimmed[scan_pos..].chars().next().unwrap();
                        if ch.is_whitespace() || matches!(ch, ';' | ',' | '·' | '|' | '/' | '.') {
                            scan_pos += ch.len_utf8();
                        } else {
                            break;
                        }
                    }
                    continue;
                }
            }
            break;
        }
        if kw_hits >= 2 && last_date_end > 0 {
            let strip = trimmed[..last_date_end].trim();
            let rem = trimmed[last_date_end..]
                .trim_start_matches(|c: char| {
                    c.is_whitespace() || matches!(c, ';' | '|' | '·' | '/')
                })
                .trim_start();
            return Some((strip, rem));
        }
        return None;
    }

    // CJK/Korean submission date strip: walk across `투고일/수정일/게재확정일/심사일/접수일 ... <date>` clauses.
    let mut kw_hits = 0usize;
    let mut last_date_end = 0usize;
    let mut scan_pos = 0usize;
    while scan_pos < trimmed.len().min(320) {
        let slice = &trimmed[scan_pos..];
        if let Some(&kw) = CJK_START_KWS.iter().find(|&&kw| slice.starts_with(kw)) {
            let after_kw = scan_pos + kw.len();
            let mut window_end = trimmed.len().min(after_kw + 48);
            while window_end > after_kw && !trimmed.is_char_boundary(window_end) {
                window_end -= 1;
            }
            if let Some(date_end) = find_cjk_date_end(&trimmed[after_kw..window_end]) {
                kw_hits += 1;
                last_date_end = after_kw + date_end;
                scan_pos = last_date_end;
                while scan_pos < trimmed.len() {
                    let ch = trimmed[scan_pos..].chars().next().unwrap();
                    if ch.is_whitespace() || matches!(ch, ';' | ',' | '·' | '|' | '/') {
                        scan_pos += ch.len_utf8();
                    } else {
                        break;
                    }
                }
                continue;
            }
        }
        break;
    }
    if kw_hits >= 2 && last_date_end > 0 {
        let strip = trimmed[..last_date_end].trim();
        let rem = trimmed[last_date_end..]
            .trim_start_matches(|c: char| c.is_whitespace() || matches!(c, ';' | '|' | '·' | '/'))
            .trim_start();
        return Some((strip, rem));
    }
    None
}

fn find_first_year_end(window: &str) -> Option<usize> {
    let b = window.as_bytes();
    if b.len() < 4 {
        return None;
    }
    for i in 0..=b.len() - 4 {
        let is_year = (b[i] == b'1' && b[i + 1] == b'9' || b[i] == b'2' && b[i + 1] == b'0')
            && b[i + 2].is_ascii_digit()
            && b[i + 3].is_ascii_digit();
        let left_ok = i == 0 || !b[i - 1].is_ascii_digit();
        let right_ok = i + 4 == b.len() || !b[i + 4].is_ascii_digit();
        if is_year && left_ok && right_ok {
            // Also include ISO `-MM-DD` / `.MM.DD` / `/MM/DD` if the year comes first (`2025-08-25`).
            let mut end = i + 4;
            let rest = &b[end..];
            if rest.len() >= 4 && matches!(rest[0], b'-' | b'.' | b'/') && rest[1].is_ascii_digit()
            {
                let mut p = 1;
                while p < rest.len()
                    && (rest[p].is_ascii_digit() || matches!(rest[p], b'-' | b'.' | b'/'))
                {
                    p += 1;
                }
                while p > 0 && matches!(rest[p - 1], b'-' | b'.' | b'/') {
                    p -= 1;
                }
                end += p;
            }
            return Some(end);
        }
    }
    None
}

fn find_cjk_date_end(window: &str) -> Option<usize> {
    // Match `YYYY.MM.DD` / `YYYY-MM-DD` / `YYYY년 M월 D일` / `YYYY年M月D日`
    let mut end = 0usize;
    let mut seen_digit = false;
    for (idx, ch) in window.char_indices() {
        if ch.is_ascii_digit() {
            seen_digit = true;
            end = idx + ch.len_utf8();
        } else if !seen_digit && (ch.is_whitespace() || matches!(ch, ':' | '：')) {
            continue;
        } else if seen_digit
            && (ch.is_whitespace()
                || matches!(
                    ch,
                    '.' | '-' | '/' | '년' | '월' | '일' | '年' | '月' | '日'
                ))
        {
            if matches!(ch, '일' | '日') {
                return Some(idx + ch.len_utf8());
            }
            if !ch.is_whitespace() {
                end = idx + ch.len_utf8();
            }
        } else {
            break;
        }
    }
    if seen_digit && end > 0 {
        // Trim trailing `.` / `-` / `/`
        let mut s = &window[..end];
        s = s.trim_end_matches(['.', '-', '/', ' ']);
        (!s.is_empty()).then_some(s.len())
    } else {
        None
    }
}

/// Returns true when the entire paragraph is a standalone academic journal submission/review
/// date strip (`Received ... Revised ... Accepted ...`, `투고일 ... 수정일 ... 게재확정일 ...`, etc.).
pub fn is_journal_submission_strip(text: &str) -> bool {
    let t = text.trim();
    if t.is_empty() || t.chars().count() > 260 {
        return false;
    }
    split_leading_journal_submission_strip(t).is_some_and(|(_, rem)| rem.trim().is_empty())
}

/// Returns true if a short paragraph is an explicit table/figure note, legend, source, or
/// correspondence/copyright/affiliation/submission footer rather than main body prose.
pub fn is_explicit_float_note_text(text: &str) -> bool {
    let t = text.trim();
    if t.is_empty() || t.chars().count() > 320 {
        return false;
    }
    if is_journal_submission_strip(t) {
        return true;
    }
    if t.starts_with(['※', '▲', '▽', '△', '▼', '†', '‡'])
        || t.starts_with("* ")
        || t.starts_with("*Corresponding")
        || t.starts_with("*corresponding")
        || t.starts_with("*교신")
    {
        return true;
    }
    let lower = t.to_ascii_lowercase();
    if lower.starts_with("this is an open access")
        || (lower.contains("open access")
            && (lower.contains("creative commons")
                || lower.contains("distributed under the terms")))
        || (t.chars().count() <= 240
            && (t.contains("현재 소속:")
                || t.contains("현재소속:")
                || lower.contains("current affiliation:")))
    {
        return true;
    }
    if lower.starts_with("note:")
        || lower.starts_with("notes:")
        || lower.starts_with("source:")
        || lower.starts_with("sources:")
        || lower.starts_with("data source:")
        || lower.starts_with("legend:")
        || lower.starts_with("abbreviations:")
        || lower.starts_with("unit:")
        || lower.starts_with("units:")
        || lower.starts_with("adapted from")
        || lower.starts_with("reprinted from")
        || lower.starts_with("corresponding author")
        || lower.starts_with("correspondence:")
        || lower.starts_with("e-mail:")
        || lower.starts_with("email:")
        || lower.starts_with("tel:")
        || lower.starts_with("fax:")
        || lower.starts_with("doi:")
        || lower.starts_with("https://doi.org/")
        || lower.starts_with("copyright ©")
        || lower.starts_with("© 19")
        || lower.starts_with("© 20")
    {
        return true;
    }
    t.starts_with("출처:")
        || t.starts_with("출처 :")
        || t.starts_with("자료:")
        || t.starts_with("자료 :")
        || t.starts_with("주:")
        || t.starts_with("주)")
        || t.starts_with("주 :")
        || t.starts_with("단위:")
        || t.starts_with("단위 :")
        || t.starts_with("범례:")
        || t.starts_with("약어:")
        || t.starts_with("교신저자")
        || t.starts_with("註")
        || t.starts_with("注:")
        || t.starts_with("注：")
        || t.starts_with("注)")
        || t.starts_with("注）")
        || t.starts_with("資料來源")
        || t.starts_with("资料来源")
        || t.starts_with("來源:")
        || t.starts_with("來源：")
        || t.starts_with("来源:")
        || t.starts_with("来源：")
        || t.starts_with("出典")
        || t.starts_with("単位:")
        || t.starts_with("単位：")
        || t.starts_with("单位:")
        || t.starts_with("单位：")
        || t.starts_with("備考")
        || t.starts_with("备注")
}

/// Returns true if a short paragraph directly adjacent to a `Block::Table` or `Block::Figure`
/// looks like a table/figure legend or footnote (e.g. `최대 인력 수임.`, `Values are presented as...`, `▲=증가`).
fn is_attached_table_note_text(text: &str) -> bool {
    let t = text.trim();
    if t.is_empty() {
        return false;
    }
    if is_caption_label_text(t) || is_explicit_float_note_text(t) {
        return true;
    }
    let char_len = t.chars().count();
    if char_len > 120 {
        return false;
    }
    if t.contains('=') || t.contains('±') {
        return true;
    }
    if (t.starts_with('(') && t.ends_with(')')) || (t.starts_with('（') && t.ends_with('）')) {
        return true;
    }
    // Korean nominal table-note endings (`~임.`, `~음.`, `~함.`, `~됨.`).
    if char_len <= 80
        && ["임.", "음.", "함.", "됨.", "임", "음"]
            .iter()
            .any(|sfx| t.ends_with(sfx))
    {
        return true;
    }
    // Short English table-note leads right after a table/figure.
    let lower = t.to_ascii_lowercase();
    if lower.starts_with("values ")
        || lower.starts_with("data ")
        || lower.starts_with("numbers ")
        || lower.starts_with("percentages ")
        || lower.starts_with("totals ")
        || lower.starts_with("statistically ")
        || lower.starts_with("significant ")
        || lower.starts_with("maximum ")
        || lower.starts_with("minimum ")
        || lower.starts_with("all values ")
        || lower.starts_with("p-value")
        || lower.starts_with("p <")
        || lower.starts_with("p<")
    {
        return true;
    }
    // Footnote-keyed legend lines like `a) ...` / `b) ...`.
    let bytes = t.as_bytes();
    if char_len <= 100
        && bytes.len() >= 3
        && bytes[0].is_ascii_lowercase()
        && matches!(bytes[1], b')' | b'.')
        && bytes[2] == b' '
    {
        return true;
    }
    false
}

/// Classify every block in `blocks` as floating/non-prose (`true`) vs main body content (`false`)
/// for cross-page prose seam selection, `BookEditor` skeletons, and `RollingState` tails.
///
/// Unconditionally floating: `Table`, `Figure`, `FootnoteDef`, `PageBreak`, `Callout`, and
/// paragraphs matching explicit caption / source / legend / correspondence patterns.
/// Contextually floating: short table-note paragraphs immediately preceding a `Table`/`Figure`
/// (captions) or chained immediately after a `Table`/`Figure`.
pub fn classify_floating_seam_blocks(blocks: &[Block]) -> Vec<bool> {
    let n = blocks.len();
    let mut is_float = vec![false; n];
    let mut is_float_anchor = vec![false; n];

    for (i, blk) in blocks.iter().enumerate() {
        match blk {
            Block::Table { .. } | Block::Figure { .. } => {
                is_float[i] = true;
                is_float_anchor[i] = true;
            }
            Block::FootnoteDef { .. } | Block::PageBreak { .. } | Block::Callout { .. } => {
                is_float[i] = true;
            }
            Block::Paragraph { .. } => {
                let txt = blk.plain_text();
                if is_caption_label_text(&txt) || is_explicit_float_note_text(&txt) {
                    is_float[i] = true;
                }
            }
            _ => {}
        }
    }

    // Forward propagation: short table-note paragraphs chained immediately after a Table/Figure.
    let mut after_float_anchor = false;
    for i in 0..n {
        if is_float_anchor[i] {
            after_float_anchor = true;
        } else if matches!(
            blocks[i],
            Block::PageBreak { .. } | Block::FootnoteDef { .. }
        ) {
            // Transparent structural marker; keep anchor state.
        } else if after_float_anchor && let Block::Paragraph { .. } = &blocks[i] {
            if is_float[i] || is_attached_table_note_text(&blocks[i].plain_text()) {
                is_float[i] = true;
            } else {
                after_float_anchor = false;
            }
        } else {
            after_float_anchor = false;
        }
    }

    // Backward propagation: caption/legend paragraph immediately before a Table/Figure.
    let mut before_float_anchor = false;
    for i in (0..n).rev() {
        if is_float_anchor[i] {
            before_float_anchor = true;
        } else if matches!(
            blocks[i],
            Block::PageBreak { .. } | Block::FootnoteDef { .. }
        ) {
            // Transparent structural marker; keep anchor state.
        } else if before_float_anchor && let Block::Paragraph { .. } = &blocks[i] {
            if is_float[i] || is_caption_label_text(&blocks[i].plain_text()) {
                is_float[i] = true;
            } else {
                before_float_anchor = false;
            }
        } else {
            before_float_anchor = false;
        }
    }

    is_float
}

/// Index of the first non-floating prose/structural body block in `blocks`.
pub fn find_first_seam_prose_idx(blocks: &[Block]) -> Option<usize> {
    let floats = classify_floating_seam_blocks(blocks);
    floats.iter().position(|&f| !f)
}

/// Index of the last non-floating prose/structural body block in `blocks`.
pub fn find_last_seam_prose_idx(blocks: &[Block]) -> Option<usize> {
    let floats = classify_floating_seam_blocks(blocks);
    floats.iter().rposition(|&f| !f)
}

/// Zero-cost diagnostic detector for mixed Traditional/Simplified Han characters on a page:
/// returns `true` when `>= 10%` of non-whitespace characters are Han AND both `SIMP_ONLY_HAN`
/// and `TRAD_ONLY_HAN` appear (`>= 2` of each), excluding Japanese pages (`>= 5%` Kana with
/// `>= 8` Kana chars) where standard Shinjitai naturally mixes forms from both lists.
pub fn has_tc_sc_mixed_warning(text: &str) -> bool {
    let mut non_ws = 0usize;
    let mut han = 0usize;
    let mut kana = 0usize;
    let mut trad_hits = 0usize;
    let mut simp_hits = 0usize;

    for ch in text.chars() {
        if ch.is_whitespace() {
            continue;
        }
        non_ws += 1;
        let cp = ch as u32;
        if matches!(cp, 0x3040..=0x30FF | 0x31F0..=0x31FF) {
            kana += 1;
        } else if matches!(
            cp,
            0x4E00..=0x9FFF | 0x3400..=0x4DBF | 0x2F00..=0x2FD5 | 0xF900..=0xFAFF
        ) {
            han += 1;
            if TRAD_ONLY_HAN.contains(&ch) {
                trad_hits += 1;
            } else if SIMP_ONLY_HAN.contains(&ch) {
                simp_hits += 1;
            }
        }
    }

    if non_ws == 0 || han * 10 < non_ws {
        return false;
    }
    // Exclude Japanese pages where Shinjitai naturally shares characters with both lists.
    if kana >= 8 && kana * 20 >= non_ws {
        return false;
    }
    trad_hits >= 2 && simp_hits >= 2
}

fn ends_with_ko_connective(s: &str) -> bool {
    for &end in KO_CONNECTIVE_ENDINGS {
        if let Some(prefix) = s.strip_suffix(end)
            && prefix
                .chars()
                .last()
                .is_some_and(|c| is_hangul_syllable_or_jamo(c) || c.is_ascii_alphanumeric())
        {
            return true;
        }
    }
    false
}

fn has_unclosed_opener(s: &str) -> bool {
    let mut paren = 0i32;
    let mut corner = 0i32;
    let mut dbl_corner = 0i32;
    let mut curly = 0i32;
    for ch in s.chars() {
        match ch {
            '(' | '（' => paren += 1,
            ')' | '）' => paren -= 1,
            '「' => corner += 1,
            '」' => corner -= 1,
            '『' => dbl_corner += 1,
            '』' => dbl_corner -= 1,
            '“' => curly += 1,
            '”' => curly -= 1,
            _ => {}
        }
    }
    paren > 0 || corner > 0 || dbl_corner > 0 || curly > 0
}

pub fn is_scene_break(s: &str) -> bool {
    let compact: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    !compact.is_empty()
        && compact
            .chars()
            .all(|c| matches!(c, '*' | '-' | '◇' | '◆' | '※' | '•' | '·'))
        && compact.chars().count() >= 3
}

#[cfg(test)]
mod tests {
    use super::*;

    fn default_ctx(lang: LangTag) -> NormCtx {
        NormCtx {
            lang_hint: lang,
            preserve_ivs: true,
            preserve_old_hangul: true,
        }
    }

    #[test]
    fn normalizes_macos_hangul_nfd_and_detects_recoverable() {
        let nfd = "\u{1112}\u{1161}\u{11AB}\u{1100}\u{1173}\u{11AF} 테스트";
        assert!(has_composable_nfd(nfd));
        let (out, stats) = normalize_span(nfd, &default_ctx(LangTag::Ko));
        assert_eq!(out, "한글 테스트");
        assert!(stats.nfd_repaired > 0);
        assert!(!has_composable_nfd(&out));
        let verdict = detect_broken_cmap(&stats, &FontHealthHint::default(), &out, LangTag::Ko);
        assert_eq!(verdict, CmapVerdict::RecoverableNfd);
    }

    #[test]
    fn preserves_old_hangul_and_avoids_false_nfd_or_broken_cmap() {
        // ᄒᆞᆫ글 using archaic vowel U+119E (arae-a) + modern NFC 글.
        let old = "\u{1112}\u{119E}\u{11AB}글 訓民正音";
        assert!(!has_composable_nfd(old));
        let (out, stats) = normalize_span(old, &default_ctx(LangTag::Ko));
        assert_eq!(out, old);
        assert_eq!(stats.old_hangul_detected, 1);
        assert_eq!(stats.nfd_repaired, 0);
        let verdict = detect_broken_cmap(&stats, &FontHealthHint::default(), &out, LangTag::Ko);
        assert_eq!(verdict, CmapVerdict::Clean);
    }

    #[test]
    fn repairs_compat_jamo_words_but_skips_slang_and_labels() {
        let ctx = default_ctx(LangTag::Ko);
        let (out1, st1) = normalize_span("ㅎㅏㄴㄱㅡㄹ", &ctx);
        assert_eq!(out1, "한글");
        assert_eq!(st1.compat_jamo_repaired, 2);

        let (out2, st2) = normalize_span("재미있다 ㅋㅋ ㄱ-ㅎ", &ctx);
        assert_eq!(out2, "재미있다 ㅋㅋ ㄱ-ㅎ");
        assert_eq!(st2.compat_jamo_repaired, 0);
    }

    #[test]
    fn maps_all_214_kangxi_radicals_and_protects_jis_compat() {
        // ⼀ (U+2F00) -> 一, ⼈ (U+2F08) -> 人, ⼤ (U+2F24) -> 大, ⻳ (U+2EF3) -> 龟
        let raw = "\u{2F00}\u{2F08}\u{2F24}\u{2EF3} \u{FA10} \u{FA6B} \u{F900}";
        assert_eq!(count_kangxi_radicals(raw), 3);
        let (out, stats) = normalize_span(raw, &default_ctx(LangTag::ZhHans));
        assert_eq!(count_kangxi_radicals(&out), 0);
        assert!(out.starts_with("一人大龟"));
        // Protected U+FA10 and U+FA6B remain untouched; safe U+F900 (豈) maps to U+8C48.
        assert!(out.contains('\u{FA10}'));
        assert!(out.contains('\u{FA6B}'));
        assert!(!out.contains('\u{F900}'));
        assert_eq!(stats.kangxi_mapped, 5);
    }

    #[test]
    fn preserves_japanese_ivs_legal_names_and_strips_orphans() {
        // 葛󠄁 (U+845B + U+E0100) and 辻󠄂 (U+8FBB + U+E0101), plus orphan IVS and ZWSP/filler/BOM.
        let raw = "\u{FEFF}葛\u{E0100}城市\u{200B}辻\u{E0101}\u{3164}太郎\u{200D}A\u{E0100}";
        let (out, stats) = normalize_span(raw, &default_ctx(LangTag::Ja));
        assert_eq!(out, "葛\u{E0100}城市辻\u{E0101}太郎\u{200D}A");
        assert_eq!(stats.ivs_preserved, 2);
    }

    #[test]
    fn expands_ligatures_and_normalizes_vertical_forms() {
        let raw = "\u{FB01}nd \u{FB02}ow e\u{FB03}cient \u{FE41}東京\u{FE42}\u{FE12}";
        let (out, stats) = normalize_span(raw, &default_ctx(LangTag::Ja));
        assert_eq!(out, "find flow efficient 「東京」。");
        assert_eq!(stats.ligatures_expanded, 3);
    }

    #[test]
    fn normalizes_japanese_voiced_kana_nfd() {
        let raw = "か\u{3099}は\u{309A}";
        assert!(has_composable_nfd(raw));
        let (out, stats) = normalize_span(raw, &default_ctx(LangTag::Ja));
        assert_eq!(out, "がぱ");
        assert!(stats.nfd_repaired > 0);
    }

    #[test]
    fn joins_lines_across_en_ko_ja_zh_and_mixed() {
        let lb = |text: &str, fill_ratio: f32| LineBoundary {
            text: text.into(),
            fill_ratio,
            ..Default::default()
        };

        // English de-hyphenation vs compound prefixes vs ambiguous prefixes.
        assert_eq!(
            join_lines(&lb("algo-", 0.95), &lb("rithm", 0.5), LangTag::En),
            JoinDecision::StripHyphen
        );
        assert_eq!(
            join_lines(&lb("pre-", 0.95), &lb("vious", 0.5), LangTag::En),
            JoinDecision::StripHyphen
        );
        assert_eq!(
            join_lines(&lb("pro-", 0.95), &lb("gram", 0.5), LangTag::En),
            JoinDecision::StripHyphen
        );
        assert_eq!(
            join_lines(&lb("self-", 0.95), &lb("driving", 0.5), LangTag::En),
            JoinDecision::KeepHyphen
        );
        assert_eq!(
            join_lines(&lb("UTF-", 0.95), &lb("8", 0.5), LangTag::En),
            JoinDecision::KeepHyphen
        );
        assert_eq!(
            join_lines(
                &lb("architec\u{00AD}", 0.95),
                &lb("tural", 0.5),
                LangTag::En
            ),
            JoinDecision::StripHyphen
        );
        assert_eq!(
            join_lines(&lb("React", 0.7), &lb("Native", 0.5), LangTag::En),
            JoinDecision::Space
        );

        // JA/ZH zero-space joins + CJK punctuation protection.
        assert_eq!(
            join_lines(&lb("東京", 0.95), &lb("都", 0.5), LangTag::Ja),
            JoinDecision::NoSpace
        );
        assert_eq!(
            join_lines(&lb("日本語", 0.95), &lb("API", 0.5), LangTag::Ja),
            JoinDecision::NoSpace
        );
        assert_eq!(
            join_lines(&lb("中文", 0.95), &lb("文本", 0.5), LangTag::ZhHans),
            JoinDecision::NoSpace
        );
        assert_eq!(
            join_lines(&lb("「", 0.9), &lb("안녕", 0.5), LangTag::Ko),
            JoinDecision::NoSpace
        );
        assert_eq!(
            join_lines(&lb("안녕", 0.9), &lb("。」", 0.5), LangTag::Ko),
            JoinDecision::NoSpace
        );

        // Korean eojeol vs narrow-col mid-word wrap vs bound particle after Latin/digit.
        assert_eq!(
            join_lines(&lb("나는", 0.70), &lb("학교에", 0.5), LangTag::Ko),
            JoinDecision::Space
        );
        assert_eq!(
            join_lines(&lb("프로그", 0.96), &lb("래밍", 0.5), LangTag::Ko),
            JoinDecision::NoSpace
        );
        assert_eq!(
            join_lines(&lb("API", 0.92), &lb("를", 0.5), LangTag::Ko),
            JoinDecision::NoSpace
        );
        assert_eq!(
            join_lines(&lb("2026", 0.92), &lb("년", 0.5), LangTag::Ko),
            JoinDecision::NoSpace
        );
        assert_eq!(
            join_lines(&lb("새로운", 0.70), &lb("React", 0.5), LangTag::Ko),
            JoinDecision::Space
        );
    }

    #[test]
    fn scores_cross_page_continuations_accurately() {
        let mk = |text: &str, fill_ratio: f32, has_indent: bool, is_hl: bool| LineBoundary {
            text: text.into(),
            fill_ratio,
            has_indent,
            is_heading_or_list: is_hl,
        };
        assert_eq!(
            score_cross_page(
                &mk("because of the", 0.95, false, false),
                &mk("distributed system.", 0.5, false, false)
            ),
            StitchScore::Join
        );
        assert_eq!(
            score_cross_page(
                &mk("이 연구는 기존 방식을 개선하여", 0.90, false, false),
                &mk("새로운 결과를 제시한다.", 0.5, false, false)
            ),
            StitchScore::Join
        );
        assert_eq!(
            score_cross_page(
                &mk("결과는 다음과 같다.", 0.65, false, false),
                &mk("다음 장에서는", 0.5, true, false)
            ),
            StitchScore::Split
        );
        assert_eq!(
            score_cross_page(
                &mk("본문 끝", 0.8, false, false),
                &mk("제2장", 0.3, false, true)
            ),
            StitchScore::Split
        );
        assert_eq!(
            score_cross_page(
                &mk("문장 끝.", 0.8, false, false),
                &mk("* * *", 0.2, false, false)
            ),
            StitchScore::Split
        );
        // Short unpunctuated title/caption tail with low fill ratio must strictly Split.
        assert_eq!(
            score_cross_page(
                &mk("그림 1. 요약", 0.30, false, false),
                &mk("다음 문단이 이어진다.", 0.80, false, false)
            ),
            StitchScore::Split
        );
        // Absent-geometry scan mid-sentence seam (fill_ratio = 0.0) without indent joins cleanly.
        assert_eq!(
            score_cross_page(
                &mk(
                    "근대 국가론의 형성 과정에서 가장 중요한 전환점은",
                    0.0,
                    false,
                    false
                ),
                &mk("종교 개혁 이후 세속 권력의 확립이었다.", 0.0, false, false)
            ),
            StitchScore::Join
        );
        // Digital paragraph ending mid-sentence at fill_ratio = 0.65 yields Uncertain(0.65) >= 0.55.
        assert_eq!(
            score_cross_page(
                &mk(
                    "The committee reviewed every regional submission across",
                    0.65,
                    false,
                    false
                ),
                &mk(
                    "Metropolitan districts during the fiscal quarter.",
                    0.80,
                    false,
                    false
                )
            ),
            StitchScore::Uncertain(0.65)
        );
    }

    #[test]
    fn detects_broken_cmap_invisible_ocr_and_script_gibberish() {
        let tr3 = FontHealthHint {
            tr3_ratio: 0.85,
            ..Default::default()
        };
        assert_eq!(
            detect_broken_cmap(&CjkNormStats::default(), &tr3, "anything", LangTag::Ko),
            CmapVerdict::InvisibleOcr
        );

        let missing = FontHealthHint {
            missing_tounicode: true,
            ..Default::default()
        };
        assert_eq!(
            detect_broken_cmap(&CjkNormStats::default(), &missing, "text", LangTag::Ko),
            CmapVerdict::BrokenCMap
        );

        // Rare non-KS X 1001 Hangul syllables mimicking a shifted HWP CMap (valid UTF-8, 0 FFFD!).
        let shifted_ko =
            "뛣쓁믓햔꼇삻뙨퓐붹엺롑늻튐쯓봂궽섑뻦홯덺뒕좻묾곖앸뜡휪뿯쑗먕꽓뇧컔롚퉻쇁듼몜긿쒄";
        assert_eq!(
            detect_broken_cmap(
                &CjkNormStats::default(),
                &FontHealthHint::default(),
                shifted_ko,
                LangTag::Ko
            ),
            CmapVerdict::BrokenCMap
        );

        // Clean Korean passes cleanly.
        let clean_ko = "한국어 문서는 어절 단위 줄바꿈과 정확한 유니코드 정규화가 반드시 필요합니다. 이 문장은 정상적인 한글 음절로 구성되어 있습니다.";
        assert_eq!(
            detect_broken_cmap(
                &CjkNormStats::default(),
                &FontHealthHint::default(),
                clean_ko,
                LangTag::Ko
            ),
            CmapVerdict::Clean
        );

        // Japanese text with 210 Han chars and zero kana flags BrokenCMap.
        let ja_no_kana: String = std::iter::repeat_n('漢', 210).collect();
        assert_eq!(
            detect_broken_cmap(
                &CjkNormStats::default(),
                &FontHealthHint::default(),
                &ja_no_kana,
                LangTag::Ja
            ),
            CmapVerdict::BrokenCMap
        );

        // Shifted ASCII Latin gibberish with near-zero vowels flags BrokenCMap.
        let gib = "bcdfghjklmnpqrstvwxz bcdfghjklmnpqrstvwxz bcdfghjklmnpqrstvwxz";
        assert_eq!(
            detect_broken_cmap(
                &CjkNormStats::default(),
                &FontHealthHint::default(),
                gib,
                LangTag::En
            ),
            CmapVerdict::BrokenCMap
        );

        // Single leading PUA bullet is exempted; repeated inline PUA triggers PartialTaint/BrokenCMap.
        let (bullet_out, bullet_st) =
            normalize_span("\u{E001} 정상 항목입니다.", &default_ctx(LangTag::Ko));
        assert_eq!(bullet_st.suspicious_pua, 0);
        assert_eq!(bullet_out, "\u{E001} 정상 항목입니다.");

        // Kangxi-heavy text still detects Chinese as dominant language.
        assert_eq!(
            detect_dominant_lang("\u{2F00}\u{2F08}\u{2F24}\u{2F29}"),
            LangTag::ZhHans
        );
    }

    #[test]
    fn nfc_preserving_protected_keeps_jis_old_hangul_and_ivs() {
        // JIS-protected compat ideographs U+FA2D (鶴) and U+FA20 (蘒) normally fold under raw NFC.
        let jis = "鶴見\u{FA2D}町 \u{FA20}野 \u{FA11}山 \u{FA0E}谷 \u{FA6B}";
        assert_eq!(nfc_preserving_protected(jis), jis);

        // Non-protected compat ideograph (U+F90A 金) and modern NFD Hangul normalize to NFC.
        let mixed = "\u{F90A}沢 \u{1112}\u{1161}\u{11AB}\u{1100}\u{1173}\u{11AF}";
        assert_eq!(nfc_preserving_protected(mixed), "金沢 한글");

        // Old Hangul clusters stay verbatim, while neighboring modern NFD composes.
        let old_mix = "\u{1103}\u{1172}\u{11F0} \u{1112}\u{119E}\u{11AB} \u{1112}\u{1161}\u{11AB}";
        assert_eq!(
            nfc_preserving_protected(old_mix),
            "\u{1103}\u{1172}\u{11F0} \u{1112}\u{119E}\u{11AB} 한"
        );

        // Extended-A / Extended-B Old Hangul and IVS/SVS survive verbatim.
        let ivs_ext = "葛\u{E0101}飾区 辻\u{E0100} \u{A960}\u{1161} 神\u{FE00}社";
        assert_eq!(nfc_preserving_protected(ivs_ext), ivs_ext);

        // Orphan variation selector stays verbatim (no silent stripping).
        assert_eq!(nfc_preserving_protected("A\u{E0100}"), "A\u{E0100}");
    }

    #[test]
    fn distinguishes_zh_hant_zh_hans_and_arabic_dominance() {
        let tc =
            "臺灣圖書館排版規範，在臺北的現代出版系統裡，透過繁體字體與專業軟體持續改善閱讀體驗。";
        let sc = "这是一个关于中文排版与汉字编码的简体测试文档，包含图书、学习、国家与软件。";
        let ar = "هذا مستند عربي للاختبار يحتوي على نص واضح مع 2026 PDF.";
        let en_with_ar_quote = "This English technical report briefly quotes the Arabic word كتاب in a glossary entry for completeness.";

        assert_eq!(detect_dominant_lang(tc), LangTag::ZhHant);
        assert_eq!(detect_dominant_lang(sc), LangTag::ZhHans);
        assert_eq!(
            detect_dominant_lang("東京の臺灣図書館は日本語の文書を処理する。"),
            LangTag::Ja
        );

        assert!(is_arabic_dominant(ar));
        assert_eq!(detect_dominant_lang(ar), LangTag::Ar);
        assert!(!is_arabic_dominant(en_with_ar_quote));
        assert_eq!(detect_dominant_lang(en_with_ar_quote), LangTag::En);

        // Bilingual KO+EN academic/gov text (~250 ASCII letters + ~80 Hangul syllables) -> Ko.
        let bilingual_ko = concat!(
            "Public Health Weekly Report abstract summarizes epidemiological surveillance trends across metropolitan regions and compares seasonal incidence rates with previous baseline years including vaccination coverage metrics and laboratory confirmation statistics. ",
            "주간건강과질병 보고서는 국내 감염병 발생 추이와 예방접종률 변화를 분석하고 실험실 확인 결과를 바탕으로 계절별 위험도를 평가한 공중보건 자료입니다. 추가 분석 결과도 함께 수록합니다."
        );
        assert_eq!(detect_dominant_lang(bilingual_ko), LangTag::Ko);

        // 50/50 bilingual KO-EN journal page (~4.5x Latin/Hangul ratio, e.g. phwr_ko_digital_691) -> Ko.
        // 3 * 79 = 237 Latin letters vs 52 Hangul syllables (~4.56x ratio, 18.0% Hangul).
        let bilingual_ko_4_5x = format!(
            "{} {}",
            "Epidemiological surveillance and vaccination coverage evaluation across regional cohorts. "
                .repeat(3),
            "주간건강과질병 감염병 감시와 예방접종률 변화 분석 보고서입니다. 지역 코호트별 발생 추이 평가 결과를 요약합니다. 추가 검토함."
        );
        assert_eq!(detect_dominant_lang(&bilingual_ko_4_5x), LangTag::Ko);

        // Compact bilingual KO-EN title/header with >= 12 Hangul syllables (ko=12, latin=42) -> Ko.
        let short_bilingual_ko =
            "Public Health Weekly Report Surveillance Summary 주간건강과질병감시보고서";
        assert_eq!(detect_dominant_lang(short_bilingual_ko), LangTag::Ko);

        // Pure English paper with 3 CJK author names (< 12 Hangul chars) stays En.
        let en_with_authors = "This benchmark paper evaluates cross-platform document reconstruction quality over multi-column layouts, complex tables, and embedded vector graphics authored by 金철수, 佐藤花子, and 王小明 in 2026.";
        assert_eq!(detect_dominant_lang(en_with_authors), LangTag::En);

        // Pure English paper quoting a brief Korean phrase (< 15% ratio, latin > 5*ko) stays En.
        let en_with_short_ko_quote = format!(
            "{} 한국어짧은인용문구입니다",
            "This English methodology section explains statistical calibration and baseline verification across public datasets. "
                .repeat(2)
        );
        assert_eq!(detect_dominant_lang(&en_with_short_ko_quote), LangTag::En);

        // Bilingual ZH-Hant + EN and JA + EN stay ZhHant / Ja when density-weighted.
        let bilingual_tc = format!(
            "{} {}",
            "This study compares optical layout fidelity, reading order consistency, font fallback recovery, and digital accessibility standards across archival publications in East Asia. ",
            "臺灣圖書館與出版機構針對繁體字體與專業軟體進行長期評估結果，確認閱讀體驗與文字檢索準確率皆大幅提升。"
        );
        assert_eq!(detect_dominant_lang(&bilingual_tc), LangTag::ZhHant);

        let bilingual_ja = format!(
            "{} {}",
            "This technical summary documents vertical typesetting, ruby annotation alignment, glyph normalization, and automated verification checks used across electronic publishing workflows. ",
            "電子書籍の組版と振仮名の検証を実施した。特に縦書き組版や異体字の保持精度を詳細に確認している。"
        );
        assert_eq!(detect_dominant_lang(&bilingual_ja), LangTag::Ja);

        // Chinese paper quoting a short Korean phrase stays ZhHans.
        let zh_quoting_ko = format!(
            "{} 한국어인용구절테스트입니다추가문장",
            "一个人在大山与小河之间行走，心中记录着日、月、水、火、木、石、土的变化与自然规律。"
                .repeat(4)
        );
        assert_eq!(detect_dominant_lang(&zh_quoting_ko), LangTag::ZhHans);
    }

    #[test]
    fn detect_broken_cmap_page_catches_shifts_without_false_positives() {
        // Short shifted Hangul (14 syllables, < 40 chars total!) still caught.
        let short_shifted_ko = "괚괚 봙괅셁 콹딁 먉핶 솵샦잙 뭝셁늹";
        let (broken, ratio, reasons) = detect_broken_cmap_page(short_shifted_ko);
        assert!(broken, "expected short shifted Hangul to fail: {reasons:?}");
        assert!(ratio.unwrap() < 0.72);

        // W3 FM-03 narrow U+6200..=U+629F rare-Han shifted Latin CMap.
        let fm03 = "戵戮戱 扄扡扴扥 扢扵扴扴扯 扨扥扡扤扥扲 扴扯扰扩扣";
        let (broken_fm, _, reasons_fm) = detect_broken_cmap_page(fm03);
        assert!(broken_fm, "expected U+6200 band to fail: {reasons_fm:?}");

        // Shifted Latin gibberish including ligature expansion (`xpslﬂpx` -> `xpslflpx`).
        let lat_gib = "CMap Shift Validation #2 fﬃdjfou xpslﬂpx difdl";
        let (broken_lat, _, reasons_lat) = detect_broken_cmap_page(lat_gib);
        assert!(
            broken_lat,
            "expected Latin gibberish to fail: {reasons_lat:?}"
        );

        // Alternating case + zero-vowel gibberish batch.
        let alt_gib = "aBcDeF xYzAbC pqrstvw bcdfgh jklmnp qrstvw";
        let (broken_alt, _, reasons_alt) = detect_broken_cmap_page(alt_gib);
        assert!(
            broken_alt,
            "expected alternating/zero-vowel gibberish to fail: {reasons_alt:?}"
        );

        // Zero false positives on clean KO, ZH-Hant, ZH-Hans, JA, EN + acronyms/code.
        let clean_ko =
            "한국어 문서는 어절 단위 줄바꿈과 정확한 유니코드 정규화가 반드시 필요합니다.";
        let (b_ko, r_ko, rs_ko) = detect_broken_cmap_page(clean_ko);
        assert!(!b_ko, "clean KO false positive: {rs_ko:?}");
        assert!(r_ko.unwrap() > 0.90);

        let clean_old_ko = "중세 문헌 \u{1102}\u{1161}\u{1105}\u{1161}\u{11BA}\u{1106}\u{1161}\u{11AF}\u{110A}\u{119E} 괚괚봙괅셁콹딁먉핶솵샦잙";
        assert!(!detect_broken_cmap_page(clean_old_ko).0);

        let clean_tc =
            "在臺北的現代出版系統裡，一個人在大山與小河之間記錄日、月、水、火、木、石與土的變化。";
        assert!(!detect_broken_cmap_page(clean_tc).0);

        let clean_sc = "一个人在大山与小河之间行走，心中记录着日、月、水、火、木、石、土的变化。";
        assert!(!detect_broken_cmap_page(clean_sc).0);

        let clean_ja = "東京の研究室では、日本語の文書を美しく電子化する試みが続いている。";
        assert!(!detect_broken_cmap_page(clean_ja).0);

        let clean_en = "HTTPS JSON API uses OAuth2 JWT tokens with Rust Tokio Axum PostgreSQL synchronization. Check src/main.rs, my_snake_case_fn, HttpRequestBuilder, and getElementById.";
        let (b_en, _, rs_en) = detect_broken_cmap_page(clean_en);
        assert!(!b_en, "clean EN/tech false positive: {rs_en:?}");
    }

    #[test]
    fn cjk_tables_invariants_and_caesar_shift_detection() {
        // Verify TOP_COMMON_HAN is strictly sorted without duplicates.
        assert!(TOP_COMMON_HAN.windows(2).all(|w| w[0] < w[1]));
        let top256_popcount: u32 = LATIN_TOP256_BIGRAM_BITS
            .iter()
            .map(|w| w.count_ones())
            .sum();
        assert_eq!(top256_popcount, 256);

        // +1 Latin short & medium Caesar shift.
        assert!(
            detect_caesar_shifted_cmap("Ifmmp Xpsme").is_some(),
            "short +1 Latin must be detected"
        );
        assert!(
            detect_caesar_shifted_cmap(
                "Uif rvjdl cspxo gpy kvnqt pwfs uif mbaz eph jo rvbsufsmz sfqpsu"
            )
            .is_some(),
            "medium +1 Latin must be detected"
        );
        // Raw ASCII +1 shift where space -> '!' and '.' -> '/'.
        assert!(
            detect_caesar_shifted_cmap("Ifmmp!Xpsme!Uijt!jt!b!uftu/").is_some(),
            "raw ASCII +1 shift must be detected"
        );

        // +1 Hangul shift (`안녕하세요 대한민국 경제 보고서` shifted by +1).
        let shifted_hangul: String = "안녕하세요 대한민국 경제 보고서입니다"
            .chars()
            .map(|c| {
                let cp = c as u32;
                if (0xAC00..=0xD7A3).contains(&cp) {
                    char::from_u32(cp + 1).unwrap()
                } else {
                    c
                }
            })
            .collect();
        assert!(
            detect_caesar_shifted_cmap(&shifted_hangul).is_some(),
            "+1 Hangul shift must be detected: {shifted_hangul}"
        );

        // +1 Han shift.
        let shifted_han: String = "這是一個關於國家經濟發展的學術研究報告"
            .chars()
            .map(|c| char::from_u32(c as u32 + 1).unwrap())
            .collect();
        assert!(
            detect_caesar_shifted_cmap(&shifted_han).is_some(),
            "+1 Han shift must be detected: {shifted_han}"
        );

        // Per-font/script dilution immunity: 400 chars of clean English + 12 broken Hangul syllables
        // MUST still trigger `detect_broken_cmap_font`.
        let diluted = format!(
            "{} 괚괚봙괅셁콹딁먉핶솵샦잙",
            "This clean English paragraph describes distributed systems architecture and reliable software engineering practices. "
                .repeat(4)
        );
        let audit = detect_broken_cmap_font(&diluted);
        assert!(
            audit.is_broken,
            "clean English must NOT dilute broken Hangul: {audit:?}"
        );

        // Clean multilingual text has zero false positives.
        for clean in [
            "Hello World from Unspine PDF conversion engine.",
            "PostgreSQL Kubernetes Tokio Axum OAuth JWT HTTPS",
            "안녕하세요 대한민국 경제 성장률 보고서입니다.",
            "這是一個關於國家經濟發展的學術研究報告。",
            "東京の研究室では日本語の文書を電子化している。",
        ] {
            assert!(
                detect_caesar_shifted_cmap(clean).is_none(),
                "false positive Caesar shift on clean text: {clean}"
            );
            let font_audit = detect_broken_cmap_font(clean);
            assert!(
                !font_audit.is_broken,
                "false positive font audit on clean text: {clean} -> {font_audit:?}"
            );
        }
    }

    #[test]
    fn terminal_punct_handles_trailing_footnote_markers_without_decimal_false_positives() {
        assert!(ends_with_terminal_punct("控制环境温度在摄氏四十度以下。"));
        assert!(ends_with_terminal_punct("控制环境温度在摄氏四十度以下。1"));
        assert!(ends_with_terminal_punct("检出率提升至百分之九十六点二。3"));
        assert!(ends_with_terminal_punct(
            "This sentence ends with a footnote.1"
        ));
        assert!(ends_with_terminal_punct("문장이 각주와 함께 끝난다.[12]"));
        assert!(ends_with_terminal_punct("끝났다.\"2"));
        assert!(ends_with_terminal_punct("終わる。」1"));
        assert!(ends_with_terminal_punct("했다.²"));

        // Decimals, section numbers, and mid-sentence CJK clauses must remain false.
        assert!(!ends_with_terminal_punct("Version 2.1"));
        assert!(!ends_with_terminal_punct("safe factor is 1.05"));
        assert!(!ends_with_terminal_punct("抓好变形缝橡胶止水带接头热硫"));
        assert!(!ends_with_terminal_punct("Figure 1"));
    }

    #[test]
    fn cjk_numeral_zero_normalizes_circles_only_inside_numeral_sequences() {
        assert_eq!(
            normalize_cjk_numeral_zeros("於一八七五年至一八九○年間相繼建成"),
            "於一八七五年至一八九〇年間相繼建成"
        );
        assert_eq!(
            normalize_cjk_numeral_zeros("銳減至二○○九年的二百三十八條"),
            "銳減至二〇〇九年的二百三十八條"
        );
        assert_eq!(
            normalize_cjk_numeral_zeros("一八七◯至一八九五年"),
            "一八七〇至一八九五年"
        );
        // Bullets and non-numeral placeholders must stay untouched.
        assert_eq!(
            normalize_cjk_numeral_zeros("○ 첫 번째 항목과 ○○ 기관"),
            "○ 첫 번째 항목과 ○○ 기관"
        );
    }

    #[test]
    fn terminal_punct_u_ff0e_u_ff61_and_noteref_inlines() {
        assert!(ends_with_terminal_punct("本データセットが転用できる．"));
        assert!(ends_with_terminal_punct("本データセットが転用できる．1"));
        assert!(ends_with_terminal_punct("終わり｡"));
        assert!(ends_with_terminal_punct("終わり｡[2]"));
        assert!(ends_with_terminal_punct("「完了した．」"));
        assert!(!ends_with_terminal_punct("本データセットが転用できる"));

        // AST-level Inline::NoteRef stripping handles even non-numeric footnote labels.
        let with_ref = vec![
            Inline::Text {
                text: "将舱内环境温度控制在摄氏四十度以下。".into(),
            },
            Inline::NoteRef {
                note_id: "fn1".into(),
                label: "※1".into(),
                target_href: None,
            },
        ];
        assert!(inlines_end_with_terminal_punct(&with_ref));

        let mid_with_ref = vec![
            Inline::Text {
                text: "본 연구에서는 감염병 대응 인력의".into(),
            },
            Inline::NoteRef {
                note_id: "fn2".into(),
                label: "1".into(),
                target_href: None,
            },
        ];
        assert!(!inlines_end_with_terminal_punct(&mid_with_ref));
    }

    #[test]
    fn tc_sc_mixed_warning_flags_mixed_han_and_excludes_japanese_and_modern_korean() {
        // Mixed 1956 Traditional + Simplified Han (>= 10% Han, >= 2 of each) -> true.
        assert!(has_tc_sc_mixed_warning(
            "漢字簡化第一表：这个表里有简化汉字，原來體系與現代發展並存。"
        ));
        // Pure Traditional -> false.
        assert!(!has_tc_sc_mixed_warning(
            "這是一個關於國家經濟發展與學術研究的歷史報告。"
        ));
        // Pure Simplified -> false.
        assert!(!has_tc_sc_mixed_warning(
            "这是一个关于国家经济发展与学术研究的历史报告。"
        ));
        // Standard Japanese Shinjitai with Hiragana/Katakana -> false!
        assert!(!has_tc_sc_mixed_warning(
            "本研究では視覚的質問応答のデータセットを用いて学術的な問題と時間の関連性を議論する。"
        ));
        // Modern Korean (< 10% Han) -> false.
        assert!(!has_tc_sc_mixed_warning(
            "대한민국의 감염병 대응 인력 현황에 대한 연구 결과입니다."
        ));
    }

    #[test]
    fn classify_floating_seam_blocks_skips_tables_notes_captions_callouts_and_correspondence() {
        use crate::ir::{CalloutKind, OriginTier, TableRenderMode};
        let mk_p = |id: &str, text: &str| Block::Paragraph {
            id: id.into(),
            content: vec![Inline::Text { text: text.into() }],
            source_page: 1,
            origin: OriginTier::VlmPrimary,
            human_locked: false,
        };
        let blocks = vec![
            mk_p("cap", "표 1. 감염병 대응 인력 현황"),
            Block::Table {
                id: "t1".into(),
                caption: None,
                headers: vec![],
                rows: vec![],
                render_mode: TableRenderMode::NativeHtml,
                fallback_asset_id: None,
                original_bbox: None,
                source_page: 1,
            },
            mk_p("n1", "▲=증가, ▽=감소."),
            mk_p("n2", "최대 인력 수임."),
            Block::Callout {
                id: "c1".into(),
                callout_kind: CalloutKind::Sidebar,
                title: Some("Key messages".into()),
                blocks: vec![],
                source_page: 1,
            },
            mk_p("prose", "알 수 있었다. 지자체의 법정 감염병 대응 인력은"),
            mk_p("corr", "* Corresponding author: research@example.org"),
        ];
        assert_eq!(find_first_seam_prose_idx(&blocks), Some(5));
        assert_eq!(find_last_seam_prose_idx(&blocks), Some(5));
    }

    #[test]
    fn caption_label_distinguishes_true_captions_from_prose_figure_references() {
        // Real captions -> true
        assert!(is_caption_label_text(
            "图 2-1 国内二十四条运营管廊渗漏隐患部位分布统计 (%)"
        ));
        assert!(is_caption_label_text(
            "表 1-1 典型四舱式干线综合管廊断面净尺寸与收纳管线配置标准"
        ));
        assert!(is_caption_label_text(
            "Table 1. Summary of baseline metrics, 2020–2025"
        ));
        assert!(is_caption_label_text("그림 1. 세계보건기구의 모형"));
        assert!(is_caption_label_text("<표 1> 연도별 현황"));

        // Prose sentences referencing a figure/table -> false (regression guard for v2d_zhs_book_digital!)
        assert!(!is_caption_label_text(
            "图 2-1 的现场普查结果进一步印证，抓好变形缝橡胶止水带接头热硫"
        ));
        assert!(!is_caption_label_text(
            "그림 1 [4]은 연구를 통해 도출된 지역의 낮은 걷기실천율과 관련된 요인이다."
        ));
        assert!(!is_caption_label_text(
            "Figure 2 shows the error distribution across all cohorts."
        ));
        assert!(!is_caption_label_text(
            "Table 1 summarizes the baseline results across languages."
        ));
        assert!(!is_caption_label_text(
            "図 1 に示すように、誤差は大幅に減少した。"
        ));
    }

    #[test]
    fn journal_submission_strip_splits_inline_and_marks_float_notes() {
        let inline = "Received August 11, 2025 Revised August 22, 2025 Accepted August 25, 2025 아, 뎅기열, 장티푸스";
        let (strip, rem) = split_leading_journal_submission_strip(inline).expect("strip found");
        assert_eq!(
            strip,
            "Received August 11, 2025 Revised August 22, 2025 Accepted August 25, 2025"
        );
        assert_eq!(rem, "아, 뎅기열, 장티푸스");
        assert!(is_journal_submission_strip(strip));
        assert!(is_explicit_float_note_text(strip));

        let ko_strip = "투고일: 2025.08.11 수정일: 2025.08.22 게재확정일: 2025.08.25";
        assert!(is_journal_submission_strip(ko_strip));
        assert!(is_explicit_float_note_text(ko_strip));

        assert!(is_explicit_float_note_text(
            "주효준 현재 소속: 질병관리청 기획조정관 정보통계데이터담당관"
        ));
        assert!(is_explicit_float_note_text(
            "Hyojun Ju’s current affiliation: Division of Information, Statistics and Data"
        ));
        assert!(is_explicit_float_note_text(
            "This is an Open Access aritcle distributed under the terms of the Creative Commons Attribution License"
        ));
        assert!(is_ko_attached_continuation('리', "아, 뎅기열"));
        assert!(is_ko_attached_continuation('있', "다. 지역사회건강조사의"));
        assert!(is_ko_attached_continuation('되', "었다. 강한"));
        assert!(is_ko_attached_continuation_pair(
            "모서리 기둥을 중앙 기둥보다 12센티미터 높게 세우는 귀솟음 기",
            "법이 더해져, 구조적 안전과 시각적 웅장함이 완벽히 일치한다."
        ));
        assert!(is_ko_attached_continuation_pair(
            "지역사회 ‘생",
            "활인구’라는 개념을 도입하였다."
        ));
        assert!(is_ko_attached_continuation_pair(
            "치유농업 프로그램을 연",
            "구자가 직접 설계하였다."
        ));
        // Genuine 1-syllable standalone Korean words MUST keep their word space!
        assert!(!is_ko_attached_continuation_pair("새", "법이 제정되었다."));
        assert!(!is_ko_attached_continuation_pair("큰", "집이 보였다."));
        assert!(!is_ko_attached_continuation_pair("한", "명이 참여하였다."));
        assert!(!is_ko_attached_continuation_pair("그", "날이 다가왔다."));
        assert!(!is_ko_attached_continuation_pair("체험할 수", "있는 공간"));
        for (prev, next) in [
            ("본", "연구에서는"),
            ("후", "조치를 취하였다."),
            ("데", "필요한 자료이다."),
            ("간", "차이가 나타났다."),
            ("할", "수 있다."),
            ("될", "것이다."),
            ("된", "결과를 보고한다."),
            ("몇", "가지 기준을"),
            ("첫", "번째 단계"),
            ("볼", "수 있다."),
            ("뿐", "아니라"),
            ("바", "있다."),
            ("갈", "수 있다."),
            ("긴", "시간 동안"),
        ] {
            assert!(
                !is_ko_attached_continuation_pair(prev, next),
                "standalone monosyllable should stay spaced: ({prev:?}, {next:?})"
            );
        }
        // Bound suffixes after standalone-listed monosyllables MUST still attach.
        assert!(is_ko_attached_continuation_pair("뿐", "이다."));
        assert!(is_ko_attached_continuation_pair("바", "를 "));
        assert!(is_ko_attached_continuation_pair("데", "에 "));
    }
}
