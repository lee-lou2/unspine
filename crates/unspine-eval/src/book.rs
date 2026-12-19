//! Full multi-page book evaluator (`eval-book`) for long-form PDF-to-EPUB quality auditing.

use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;
use roxmltree::Document as XmlDoc;
use scraper::{Html, Selector};
use serde::{Deserialize, Serialize};
use unspine_core::{AppError, EpubCheckStatus, LangTag, ReaderProfile};
use unspine_epub::validate::validate_epub_bytes;
use zip::ZipArchive;

use crate::adapter::{EvalBlockKind, parse_epub_to_eval_doc};
use crate::metrics::{canonicalize_cjk_text, compute_cer_and_nes};
use crate::teds::hungarian_max_weight;

static CHAPTER_PREFIX_RE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:chapter|ch\.?|part|section)\s+[0-9ivxlcdm]+[\s.:：\-–—]*").ok()
});

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrossPageSeam {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub page_from: Option<u32>,
    #[serde(default)]
    pub page_to: Option<u32>,
    pub tail: String,
    pub head: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReferenceTextPage {
    #[serde(alias = "page")]
    pub page_num: u32,
    pub text: String,
}

/// Truth specification loaded from `<book_id>.book_truth.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BookTruthDoc {
    pub book_id: String,
    pub lang: LangTag,
    pub pages: u32,
    #[serde(default)]
    pub is_scanned: bool,
    #[serde(default)]
    pub expected_chapters: Vec<String>,
    #[serde(default)]
    pub running_hf_patterns: Vec<String>,
    #[serde(default)]
    pub min_expected_figures: usize,
    #[serde(default)]
    pub min_expected_tables: usize,
    #[serde(default)]
    pub expected_footnotes: usize,
    #[serde(default)]
    pub sample_cross_page_seams: Vec<CrossPageSeam>,
    #[serde(default)]
    pub reference_text_pages: Vec<ReferenceTextPage>,
}

/// Deterministic multi-page EPUB3 quality score card.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BookScore {
    pub book_id: String,
    pub lang: LangTag,
    pub pages: u32,
    pub toc_chapter_f1: f64,
    pub cross_page_stitch_rate: f64,
    pub hf_leak_rate: f64,
    pub hf_leak_hits: usize,
    pub footnote_bijection_rate: f64,
    pub figure_preservation_rate: f64,
    pub caption_or_alt_rate: f64,
    pub actual_figures: usize,
    pub actual_tables: usize,
    pub table_preservation_rate: f64,
    pub sampled_text_nes: f64,
    pub epubcheck_passed: bool,
    pub epubcheck_status: EpubCheckStatus,
    pub tier_a_valid: bool,
    pub book_composite_100: f64,
    #[serde(default)]
    pub notes: Vec<String>,
}

/// Execution telemetry + optional `BookScore` for one tool running on one multi-page book.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BookRunLedger {
    pub tool: String,
    pub tool_version: String,
    #[serde(default)]
    pub model_id: Option<String>,
    #[serde(default)]
    pub provider: Option<String>,
    pub book_id: String,
    pub pages: u32,
    pub total_ms: u64,
    pub api_usd: f64,
    #[serde(default)]
    pub native_fast_pages: Option<u32>,
    #[serde(default)]
    pub tokens: u64,
    pub exit_code: i32,
    #[serde(default)]
    pub score: Option<BookScore>,
}

/// Load a `<book_id>.book_truth.json` file from disk.
pub fn load_book_truth(path: &Path) -> Result<BookTruthDoc, AppError> {
    let raw = fs::read_to_string(path)?;
    serde_json::from_str(&raw).map_err(|e| {
        AppError::Eval(format!(
            "failed to parse book truth {}: {e}",
            path.display()
        ))
    })
}

/// Score a full converted EPUB3 book deterministically against `BookTruthDoc`.
pub fn score_book_epub(
    truth: &BookTruthDoc,
    epub_path: &Path,
    epubcheck: EpubCheckStatus,
) -> Result<BookScore, AppError> {
    let mut notes = Vec::new();
    let epub_bytes = fs::read(epub_path)?;
    let val = validate_epub_bytes(&epub_bytes, ReaderProfile::Universal);
    let tier_a_valid = val.valid;
    if !tier_a_valid {
        notes.push(format!("tier_a_issues={}", val.issues.len()));
    }

    let doc = parse_epub_to_eval_doc(epub_path, &truth.book_id, truth.lang)?;
    let extras = scan_epub_book_extras(epub_path)?;

    // 1. TOC / Chapter F1 (weight 20)
    let toc_candidates: Vec<String> = if !doc.toc_entries.is_empty() {
        doc.toc_entries.clone()
    } else {
        notes.push("toc_fallback=headings".into());
        doc.blocks
            .iter()
            .filter(|b| b.kind == EvalBlockKind::Heading && b.level.unwrap_or(1) <= 2)
            .map(|b| b.text.clone())
            .collect()
    };
    let toc_chapter_f1 = compute_toc_f1(&truth.expected_chapters, &toc_candidates, truth.lang);

    // 2. Cross-page stitching rate (weight 20)
    let body_paragraphs: Vec<&str> = doc
        .blocks
        .iter()
        .filter(|b| b.kind == EvalBlockKind::Paragraph)
        .map(|b| b.text.as_str())
        .collect();
    let cross_page_stitch_rate = compute_cross_page_stitch_rate(
        &truth.sample_cross_page_seams,
        &body_paragraphs,
        truth.lang,
    );

    // 3. Running header/footer leak rate (weight 15, lower is better)
    let (hf_leak_hits, hf_leak_rate) =
        compute_hf_leak_rate(&truth.running_hf_patterns, &body_paragraphs, truth.pages);
    if hf_leak_hits > 0 {
        notes.push(format!("hf_leak_hits={hf_leak_hits}"));
    }

    // 4. Whole-book footnote bijection rate
    let footnote_bijection_rate = if extras.noteref_total == 0 {
        if truth.expected_footnotes == 0 {
            1.0
        } else {
            notes.push(format!("missing_footnotes=0/{}", truth.expected_footnotes));
            0.0
        }
    } else {
        let rate = extras.noteref_resolved as f64 / extras.noteref_total as f64;
        if extras.noteref_resolved < extras.noteref_total {
            notes.push(format!(
                "footnote_bijection={}/{}",
                extras.noteref_resolved, extras.noteref_total
            ));
        }
        rate
    };

    // 5. Figure & Table preservation (weight 15)
    let actual_figures = doc.figures.iter().filter(|f| !f.is_cover).count();
    let figure_preservation_rate = if truth.min_expected_figures == 0 {
        1.0
    } else {
        (actual_figures.min(truth.min_expected_figures) as f64) / truth.min_expected_figures as f64
    };
    let caption_or_alt_rate = if extras.body_img_total == 0 {
        1.0
    } else {
        let fig_cap_hits = doc
            .figures
            .iter()
            .filter(|f| !f.is_cover && f.caption.as_deref().is_some_and(|c| !c.trim().is_empty()))
            .count();
        (extras.body_img_with_alt.max(fig_cap_hits) as f64 / extras.body_img_total as f64)
            .clamp(0.0, 1.0)
    };
    let actual_tables = doc.tables.len();
    let table_preservation_rate = if truth.min_expected_tables == 0 {
        1.0
    } else {
        (actual_tables.min(truth.min_expected_tables) as f64) / truth.min_expected_tables as f64
    };

    // 6. Sampled text fidelity (weight 20)
    let sampled_text_nes = if truth.reference_text_pages.is_empty() {
        notes.push("reference_text_pages=none".into());
        1.0
    } else {
        compute_sampled_text_nes(&truth.reference_text_pages, &body_paragraphs, truth.lang)
    };

    // 7. EPUB3 validity (weight 10)
    let epubcheck_passed = matches!(epubcheck, EpubCheckStatus::Passed);
    let epub_validity_score = match &epubcheck {
        EpubCheckStatus::Passed => {
            if tier_a_valid {
                1.0
            } else {
                0.75
            }
        }
        EpubCheckStatus::SkippedNotInstalled => {
            notes.push("epubcheck=skipped_not_installed".into());
            if tier_a_valid { 0.80 } else { 0.0 }
        }
        EpubCheckStatus::Failed { errors, warnings } => {
            notes.push(format!("epubcheck_failed=e{errors}/w{warnings}"));
            if tier_a_valid { 0.25 } else { 0.0 }
        }
    };

    let media_score = match (
        truth.min_expected_figures > 0,
        truth.min_expected_tables > 0,
    ) {
        (false, false) => 1.0,
        (true, false) => 0.85 * figure_preservation_rate + 0.15 * caption_or_alt_rate,
        (false, true) => table_preservation_rate,
        (true, true) => {
            0.55 * figure_preservation_rate
                + 0.10 * caption_or_alt_rate
                + 0.35 * table_preservation_rate
        }
    };

    let mut weighted_num = 0.0_f64;
    let mut weight_den = 0.0_f64;
    if !truth.expected_chapters.is_empty() {
        weighted_num += 20.0 * toc_chapter_f1;
        weight_den += 20.0;
    }
    if !truth.sample_cross_page_seams.is_empty() {
        weighted_num += 20.0 * cross_page_stitch_rate;
        weight_den += 20.0;
    }
    if !truth.running_hf_patterns.is_empty() {
        weighted_num += 15.0 * (1.0 - hf_leak_rate).clamp(0.0, 1.0);
        weight_den += 15.0;
    }
    if !truth.reference_text_pages.is_empty() {
        weighted_num += 20.0 * sampled_text_nes;
        weight_den += 20.0;
    }
    if truth.min_expected_figures > 0 || truth.min_expected_tables > 0 {
        weighted_num += 15.0 * media_score;
        weight_den += 15.0;
    }
    weighted_num += 10.0 * epub_validity_score;
    weight_den += 10.0;
    let book_composite_100 = ((weighted_num / weight_den.max(1e-9)) * 100.0).clamp(0.0, 100.0);

    Ok(BookScore {
        book_id: truth.book_id.clone(),
        lang: truth.lang,
        pages: truth.pages,
        toc_chapter_f1,
        cross_page_stitch_rate,
        hf_leak_rate,
        hf_leak_hits,
        footnote_bijection_rate,
        figure_preservation_rate,
        caption_or_alt_rate,
        actual_figures,
        actual_tables,
        table_preservation_rate,
        sampled_text_nes,
        epubcheck_passed,
        epubcheck_status: epubcheck,
        tier_a_valid,
        book_composite_100,
        notes,
    })
}

fn normalize_chapter_label(raw: &str, lang: LangTag) -> String {
    let canon = canonicalize_cjk_text(raw, lang);
    let stripped = CHAPTER_PREFIX_RE
        .as_ref()
        .map(|re| re.replace(&canon, "").into_owned())
        .unwrap_or(canon.clone());
    let s = stripped.trim();
    if s.is_empty() {
        canon.to_lowercase()
    } else {
        s.to_lowercase()
    }
}

fn compute_toc_f1(expected: &[String], actual: &[String], lang: LangTag) -> f64 {
    if expected.is_empty() {
        return 1.0;
    }
    if actual.is_empty() {
        return 0.0;
    }

    let exp_norm: Vec<String> = expected
        .iter()
        .map(|s| normalize_chapter_label(s, lang))
        .collect();
    let act_norm: Vec<String> = actual
        .iter()
        .map(|s| normalize_chapter_label(s, lang))
        .collect();

    let weights: Vec<Vec<f64>> = exp_norm
        .iter()
        .map(|e| {
            act_norm
                .iter()
                .map(|a| {
                    let sim = compute_cer_and_nes(e, a).1;
                    let contains_bonus = {
                        let (short, long) = if e.chars().count() <= a.chars().count() {
                            (e.as_str(), a.as_str())
                        } else {
                            (a.as_str(), e.as_str())
                        };
                        if short.chars().count() >= 4 && long.contains(short) {
                            0.80
                        } else {
                            0.0
                        }
                    };
                    let best = sim.max(contains_bonus);
                    if best >= 0.65 { best } else { 0.0 }
                })
                .collect()
        })
        .collect();

    let pairs = hungarian_max_weight(&weights);
    let tp = pairs
        .iter()
        .filter(|&&(ei, ai)| weights[ei][ai] >= 0.65)
        .count();
    (2.0 * tp as f64) / (expected.len() + actual.len()) as f64
}

fn compact_text(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_whitespace() && *c != '\u{00AD}' && *c != '-')
        .collect()
}

fn compute_cross_page_stitch_rate(
    seams: &[CrossPageSeam],
    body_paragraphs: &[&str],
    lang: LangTag,
) -> f64 {
    if seams.is_empty() {
        return 1.0;
    }
    let para_canons: Vec<(String, String)> = body_paragraphs
        .iter()
        .map(|p| {
            let c = canonicalize_cjk_text(p, lang);
            let cmp = compact_text(&c);
            (c, cmp)
        })
        .collect();

    let mut hits = 0usize;
    for seam in seams {
        let tail_c = canonicalize_cjk_text(&seam.tail, lang);
        let head_c = canonicalize_cjk_text(&seam.head, lang);
        if tail_c.is_empty() || head_c.is_empty() {
            continue;
        }
        let tail_cmp = compact_text(&tail_c);
        let head_cmp = compact_text(&head_c);

        let matched = para_canons.iter().any(|(pc, pcmp)| {
            if let Some(ti) = pc.find(&tail_c) {
                let after = &pc[ti + tail_c.len()..];
                if let Some(hi) = after.find(&head_c)
                    && hi <= 40
                {
                    return true;
                }
            }
            if !tail_cmp.is_empty()
                && !head_cmp.is_empty()
                && let Some(ti) = pcmp.find(&tail_cmp)
            {
                let after = &pcmp[ti + tail_cmp.len()..];
                if let Some(hi) = after.find(&head_cmp)
                    && hi <= 20
                {
                    return true;
                }
            }
            false
        });
        if matched {
            hits += 1;
        }
    }
    hits as f64 / seams.len() as f64
}

fn looks_like_regex(pattern: &str) -> bool {
    pattern.contains(r"\.")
        || pattern.contains(r"\d")
        || pattern.contains(r"\s")
        || pattern.contains(r"\w")
        || pattern.contains('^')
        || pattern.contains('$')
        || pattern.contains('|')
        || pattern.contains('[')
        || pattern.contains('(')
        || pattern.contains(".*")
        || pattern.contains(".+")
}

fn compute_hf_leak_rate(patterns: &[String], body_paragraphs: &[&str], pages: u32) -> (usize, f64) {
    if patterns.is_empty() {
        return (0, 0.0);
    }
    let standalone_page_re = Regex::new(r"^\s*[-–—]?\s*\d{1,4}\s*[-–—]?\s*$").ok();
    let mut hits = 0usize;
    for raw in patterns {
        let pat = raw.trim();
        if pat.is_empty() {
            continue;
        }
        if pat == r"\d+" || pat == r"^\d+$" {
            if let Some(re) = &standalone_page_re {
                hits += body_paragraphs.iter().filter(|p| re.is_match(p)).count();
            }
        } else if looks_like_regex(pat)
            && let Ok(re) = Regex::new(pat)
        {
            hits += body_paragraphs.iter().filter(|p| re.is_match(p)).count();
        } else {
            let needle = pat.to_lowercase();
            hits += body_paragraphs
                .iter()
                .filter(|p| p.to_lowercase().contains(&needle))
                .count();
        }
    }
    let rate = (hits as f64 / pages.max(1) as f64).clamp(0.0, 1.0);
    (hits, rate)
}

fn compute_sampled_text_nes(
    ref_pages: &[ReferenceTextPage],
    body_paragraphs: &[&str],
    lang: LangTag,
) -> f64 {
    let para_canons: Vec<String> = body_paragraphs
        .iter()
        .map(|p| canonicalize_cjk_text(p, lang))
        .filter(|s| !s.is_empty())
        .collect();
    if para_canons.is_empty() {
        return 0.0;
    }
    let full_book = para_canons.join(" ");

    let mut page_scores = Vec::with_capacity(ref_pages.len());
    for rp in ref_pages {
        let segments: Vec<String> = rp
            .text
            .split('\n')
            .map(|line| canonicalize_cjk_text(line, lang))
            .filter(|s| s.chars().count() >= 4)
            .collect();
        let segs = if segments.is_empty() {
            let whole = canonicalize_cjk_text(&rp.text, lang);
            if whole.is_empty() {
                continue;
            }
            vec![whole]
        } else {
            segments
        };

        let mut weighted_sim = 0.0_f64;
        let mut total_w = 0.0_f64;
        for seg in &segs {
            let w = seg.chars().count().max(1) as f64;
            let best = if full_book.contains(seg.as_str()) {
                1.0
            } else {
                let seg_len = seg.chars().count();
                let mut best_local = 0.0_f64;
                for p in &para_canons {
                    // Quick length sanity window to keep large books fast.
                    let pl = p.chars().count();
                    if pl * 4 < seg_len || seg_len * 6 < pl {
                        continue;
                    }
                    let sim = compute_cer_and_nes(seg, p).1;
                    if sim > best_local {
                        best_local = sim;
                    }
                }
                if best_local == 0.0 {
                    // Fallback: check sliding window over full book only for short segments.
                    best_substring_window_sim(seg, &para_canons)
                } else {
                    best_local
                }
            };
            weighted_sim += best * w;
            total_w += w;
        }
        if total_w > 0.0 {
            page_scores.push(weighted_sim / total_w);
        }
    }

    if page_scores.is_empty() {
        1.0
    } else {
        page_scores.iter().sum::<f64>() / page_scores.len() as f64
    }
}

fn best_substring_window_sim(seg: &str, paras: &[String]) -> f64 {
    let seg_chars: Vec<char> = seg.chars().collect();
    if seg_chars.is_empty() {
        return 1.0;
    }
    let mut best = 0.0_f64;
    let needle_len = seg_chars.len();
    for p in paras {
        let p_chars: Vec<char> = p.chars().collect();
        if p_chars.len() <= needle_len {
            let s = compute_cer_and_nes(seg, p).1;
            if s > best {
                best = s;
            }
            continue;
        }
        let step = (needle_len / 3).max(1);
        let mut start = 0usize;
        while start + needle_len <= p_chars.len() {
            let win: String = p_chars[start..start + needle_len].iter().collect();
            let s = compute_cer_and_nes(seg, &win).1;
            if s > best {
                best = s;
            }
            start += step;
        }
    }
    best
}

struct EpubBookExtras {
    noteref_total: usize,
    noteref_resolved: usize,
    body_img_total: usize,
    body_img_with_alt: usize,
}

fn scan_epub_book_extras(epub_path: &Path) -> Result<EpubBookExtras, AppError> {
    let file = File::open(epub_path)?;
    let mut archive = ZipArchive::new(file).map_err(|e| {
        AppError::Eval(format!("invalid EPUB archive {}: {e}", epub_path.display()))
    })?;

    let container_xml = read_zip_utf8(&mut archive, "META-INF/container.xml")?;
    let container_doc = XmlDoc::parse(&container_xml)
        .map_err(|e| AppError::Eval(format!("invalid container.xml: {e}")))?;
    let opf_path = container_doc
        .descendants()
        .find(|n| n.has_tag_name("rootfile"))
        .and_then(|n| n.attribute("full-path"))
        .ok_or_else(|| AppError::Eval("container.xml missing rootfile full-path".into()))?
        .to_string();
    let opf_dir = opf_path.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
    let opf_xml = read_zip_utf8(&mut archive, &opf_path)?;
    let opf_doc =
        XmlDoc::parse(&opf_xml).map_err(|e| AppError::Eval(format!("invalid OPF XML: {e}")))?;

    let mut cover_hrefs = HashSet::new();
    let mut cover_meta_id = None;
    for node in opf_doc.descendants() {
        if node.has_tag_name("meta") && node.attribute("name") == Some("cover") {
            cover_meta_id = node.attribute("content").map(str::to_string);
        }
    }

    let mut manifest: BTreeMap<String, (String, String)> = BTreeMap::new();
    for node in opf_doc.descendants() {
        if node.has_tag_name("item")
            && let (Some(id), Some(href)) = (node.attribute("id"), node.attribute("href"))
        {
            let resolved = resolve_href(opf_dir, href);
            let props = node.attribute("properties").unwrap_or("").to_string();
            if props.split_whitespace().any(|p| p == "cover-image")
                || cover_meta_id.as_deref() == Some(id)
            {
                cover_hrefs.insert(resolved.clone());
            }
            manifest.insert(id.to_string(), (resolved, props));
        }
    }

    let mut spine_hrefs = Vec::new();
    for node in opf_doc.descendants() {
        if node.has_tag_name("itemref")
            && let Some(idref) = node.attribute("idref")
            && let Some((href, props)) = manifest.get(idref)
            && !props.split_whitespace().any(|p| p == "nav")
        {
            spine_hrefs.push(href.clone());
        }
    }

    let a_sel = Selector::parse("a").ok();
    let aside_sel = Selector::parse("aside").ok();
    let img_sel = Selector::parse("img").ok();

    let mut noteref_targets: Vec<String> = Vec::new();
    let mut footnote_ids: HashSet<String> = HashSet::new();
    let mut body_img_total = 0usize;
    let mut body_img_with_alt = 0usize;

    for href in spine_hrefs {
        let Ok(xhtml) = read_zip_utf8(&mut archive, &href) else {
            continue;
        };
        let doc_dir = href.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
        let dom = Html::parse_document(&xhtml);

        if let Some(sel) = &aside_sel {
            for aside in dom.select(sel) {
                let epub_type = aside.value().attr("epub:type").unwrap_or("");
                let role = aside.value().attr("role").unwrap_or("");
                let is_fn = epub_type
                    .split_whitespace()
                    .any(|t| matches!(t, "footnote" | "endnote" | "rearnote"))
                    || matches!(role, "doc-footnote" | "doc-endnote");
                if is_fn
                    && let Some(id) = aside.value().attr("id")
                    && !id.is_empty()
                {
                    footnote_ids.insert(id.to_string());
                }
            }
        }

        if let Some(sel) = &a_sel {
            for a in dom.select(sel) {
                let epub_type = a.value().attr("epub:type").unwrap_or("");
                let role = a.value().attr("role").unwrap_or("");
                let is_ref =
                    epub_type.split_whitespace().any(|t| t == "noteref") || role == "doc-noteref";
                if is_ref {
                    let target = a
                        .value()
                        .attr("href")
                        .and_then(|h| h.rsplit_once('#').map(|(_, f)| f.to_string()))
                        .unwrap_or_default();
                    noteref_targets.push(target);
                }
            }
        }

        if let Some(sel) = &img_sel {
            for img in dom.select(sel) {
                let src = img.value().attr("src").unwrap_or("");
                let resolved = resolve_href(doc_dir, src);
                if cover_hrefs.contains(&resolved) {
                    continue;
                }
                body_img_total += 1;
                if img
                    .value()
                    .attr("alt")
                    .is_some_and(|alt| !alt.trim().is_empty())
                {
                    body_img_with_alt += 1;
                }
            }
        }
    }

    let noteref_resolved = noteref_targets
        .iter()
        .filter(|t| !t.is_empty() && footnote_ids.contains(t.as_str()))
        .count();

    Ok(EpubBookExtras {
        noteref_total: noteref_targets.len(),
        noteref_resolved,
        body_img_total,
        body_img_with_alt,
    })
}

fn read_zip_utf8(archive: &mut ZipArchive<File>, name: &str) -> Result<String, AppError> {
    let mut entry = archive
        .by_name(name)
        .map_err(|e| AppError::Eval(format!("EPUB missing entry `{name}`: {e}")))?;
    let mut buf = Vec::new();
    entry.read_to_end(&mut buf)?;
    String::from_utf8(buf).map_err(|e| AppError::Eval(format!("entry `{name}` not UTF-8: {e}")))
}

fn resolve_href(base_dir: &str, rel: &str) -> String {
    let clean = rel.split('#').next().unwrap_or(rel);
    let clean = clean.split('?').next().unwrap_or(clean);
    let joined = if clean.starts_with('/') || base_dir.is_empty() {
        clean.trim_start_matches('/').to_string()
    } else {
        format!("{base_dir}/{clean}")
    };
    let mut parts = Vec::new();
    for seg in joined.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    parts.join("/")
}

fn format_duration_s(total_s: f64) -> String {
    if total_s >= 60.0 {
        let mins = (total_s / 60.0).floor() as u64;
        let secs = total_s - (mins as f64 * 60.0);
        format!("{mins}m {secs:04.1}s")
    } else {
        format!("{total_s:.1}s")
    }
}

fn is_unspine_tool(tool: &str) -> bool {
    let t = tool.to_ascii_lowercase();
    t == "unspine" || t.starts_with("unspine-") || t.starts_with("unspine_")
}

fn book_packaging_badge(tool: &str) -> &'static str {
    let t = tool.to_ascii_lowercase();
    if is_unspine_tool(&t) || matches!(t.as_str(), "pdf_craft" | "pdf-craft" | "calibre") {
        "`Native EPUB3`"
    } else {
        "`(+pandoc wrap)`"
    }
}

fn sanitize_md_cell(s: &str) -> String {
    s.replace('|', "/")
}

fn book_display_tool(tool: &str, model_id: Option<&str>) -> String {
    let base = if let Some(b) = tool.strip_suffix("_epub_wrap") {
        format!("{b} (+pandoc wrap)")
    } else {
        tool.to_string()
    };
    match model_id {
        Some(m) if !m.is_empty() && m != "none" => {
            format!("{} [`{}`]", sanitize_md_cell(&base), sanitize_md_cell(m))
        }
        _ => sanitize_md_cell(&base),
    }
}

/// Render a crisp multi-page book comparison Markdown report (`eval-book`) with
/// per-tool summary, paired bootstrap 95% CI, and per-book detail rows.
pub fn generate_book_markdown_report(runs: &[BookRunLedger]) -> String {
    if runs.is_empty() {
        return "# Full-Book Evaluation Report\n\nNo multi-page book runs recorded.\n".into();
    }

    let mut out = String::new();
    out.push_str("# Full-Book Evaluation Report (`eval-book`)\n\n");
    out.push_str(
        "> Weights: TOC/Chapters 20 + Cross-Page Stitching 20 + HF Cleanliness 15 + Text Fidelity 20 + Figures/Tables 15 + EPUB3 Validity 10.\n",
    );
    out.push_str("> Failed runs remain in the denominator scored as `0.0`.\n\n");

    // 1. Summary by Tool
    let mut by_tool: BTreeMap<(String, String), Vec<&BookRunLedger>> = BTreeMap::new();
    for r in runs {
        let model = r.model_id.clone().unwrap_or_default();
        by_tool.entry((r.tool.clone(), model)).or_default().push(r);
    }

    struct BookToolAgg {
        tool: String,
        model: String,
        books: usize,
        ok_books: usize,
        pages: usize,
        comp: f64,
        toc: f64,
        stitch: f64,
        hf_leak: f64,
        text_nes: f64,
        fig: f64,
        epub_pass: usize,
        total_ms: u64,
        api_usd: f64,
        native_fast_sum: usize,
        has_native_fast: bool,
        book_scores: BTreeMap<String, f64>,
    }

    let mut aggs: Vec<BookToolAgg> = Vec::new();
    for ((tool, model), rows) in by_tool {
        let n = rows.len().max(1) as f64;
        let mut ok_books = 0usize;
        let mut pages = 0usize;
        let mut comp = 0.0;
        let mut toc = 0.0;
        let mut stitch = 0.0;
        let mut hf_leak = 0.0;
        let mut text_nes = 0.0;
        let mut fig = 0.0;
        let mut epub_pass = 0usize;
        let mut total_ms = 0u64;
        let mut api_usd = 0.0;
        let mut native_fast_sum = 0usize;
        let mut has_native_fast = false;
        let mut book_scores = BTreeMap::new();

        for r in &rows {
            pages += r.pages as usize;
            total_ms += r.total_ms;
            api_usd += r.api_usd;
            if let Some(nf) = r.native_fast_pages {
                native_fast_sum += nf as usize;
                has_native_fast = true;
            }
            let sc_val = if r.exit_code == 0
                && let Some(sc) = &r.score
            {
                ok_books += 1;
                comp += sc.book_composite_100;
                toc += sc.toc_chapter_f1;
                stitch += sc.cross_page_stitch_rate;
                hf_leak += sc.hf_leak_rate;
                text_nes += sc.sampled_text_nes;
                fig += sc.figure_preservation_rate;
                if matches!(sc.epubcheck_status, EpubCheckStatus::Passed) {
                    epub_pass += 1;
                }
                sc.book_composite_100
            } else {
                0.0
            };
            book_scores.insert(r.book_id.clone(), sc_val);
        }
        aggs.push(BookToolAgg {
            tool,
            model,
            books: rows.len(),
            ok_books,
            pages,
            comp: comp / n,
            toc: toc / n,
            stitch: stitch / n,
            hf_leak: hf_leak / n,
            text_nes: text_nes / n,
            fig: fig / n,
            epub_pass,
            total_ms,
            api_usd,
            native_fast_sum,
            has_native_fast,
            book_scores,
        });
    }
    aggs.sort_by(|a, b| b.comp.total_cmp(&a.comp).then_with(|| a.tool.cmp(&b.tool)));

    out.push_str("## 1. Summary by Tool (Full Multi-Page Books)\n\n");
    out.push_str(
        "| Tool | Packaging | Books | Pages | **Mean Book/100** | TOC F1 | Stitch% | HF Leak% | Text NES | Fig% | EPUBCheck | Total Time | Sec/Page | API $/100p | NativeFast% |\n",
    );
    out.push_str("|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|\n");
    for a in &aggs {
        let label = book_display_tool(&a.tool, Some(&a.model));
        let pkg = book_packaging_badge(&a.tool);
        let total_s = a.total_ms as f64 / 1000.0;
        let denom_pages = a.pages.max(1) as f64;
        let sec_per_page = total_s / denom_pages;
        let usd_100p = (a.api_usd / denom_pages) * 100.0;
        let nf = if a.has_native_fast {
            format!("{:.1}%", (a.native_fast_sum as f64 / denom_pages) * 100.0)
        } else {
            "N/A".into()
        };
        out.push_str(&format!(
            "| {label} | {pkg} | {}/{} | {} | **{:.2}** | {:.3} | {:.1}% | {:.1}% | {:.3} | {:.1}% | {}/{} | {} | {:.2}s | ${:.3} | {} |\n",
            a.ok_books,
            a.books,
            a.pages,
            a.comp,
            a.toc,
            a.stitch * 100.0,
            a.hf_leak * 100.0,
            a.text_nes,
            a.fig * 100.0,
            a.epub_pass,
            a.books,
            format_duration_s(total_s),
            sec_per_page,
            usd_100p,
            nf,
        ));
    }
    out.push('\n');

    // 2. Paired Bootstrap 95% CI on Book Comp/100
    if aggs.len() >= 2 {
        out.push_str("## 2. Paired Statistical Comparison (Book Comp/100)\n\n");
        out.push_str(
            "> Paired bootstrap 95% CI (10,000 deterministic resamples) over matched `book_id`s. Tie band: `|Δ| < 0.5`. Whenever the 95% CI crosses 0, the verdict is **`Statistically Tied (동급)`**.\n\n",
        );
        out.push_str(
            "| Comparison | Paired Books | Mean Δ (Book/100) | 95% Bootstrap CI | W-T-L | Verdict |\n",
        );
        out.push_str("|---|---:|---:|---:|---:|---|\n");
        let u_idx = aggs
            .iter()
            .position(|a| is_unspine_tool(&a.tool))
            .unwrap_or(0);
        for (oi, b) in aggs.iter().enumerate() {
            if oi == u_idx {
                continue;
            }
            let a = &aggs[u_idx];
            let mut xs = Vec::new();
            let mut ys = Vec::new();
            let mut wins = 0usize;
            let mut ties = 0usize;
            let mut losses = 0usize;
            for (bid, &sa) in &a.book_scores {
                if let Some(&sb) = b.book_scores.get(bid) {
                    xs.push(sa);
                    ys.push(sb);
                    let d = sa - sb;
                    if d >= 0.5 {
                        wins += 1;
                    } else if d <= -0.5 {
                        losses += 1;
                    } else {
                        ties += 1;
                    }
                }
            }
            if xs.is_empty() {
                continue;
            }
            let seed = 0x554E_5350_424F_4F4Bu64 ^ ((oi as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
            let (mean_d, lo, hi) = crate::metrics::bootstrap_ci_95(&xs, &ys, 10_000, seed);
            let verdict = if b.ok_books == 0 && b.books > 0 {
                "Unmeasured (0 completed — excluded from quality verdict)"
            } else if lo > 0.0 {
                "Significantly Higher (95% CI > 0)"
            } else if hi < 0.0 {
                "Significantly Lower (95% CI < 0)"
            } else {
                "Statistically Tied (동급)"
            };
            out.push_str(&format!(
                "| `{}` vs `{}` | {} | {:+.2} | [{:+.2}, {:+.2}] | {}-{}-{} | **{}** |\n",
                book_display_tool(&a.tool, Some(&a.model)),
                book_display_tool(&b.tool, Some(&b.model)),
                xs.len(),
                mean_d,
                lo,
                hi,
                wins,
                ties,
                losses,
                verdict,
            ));
        }
        out.push('\n');
    }

    // 3. Per-Book Detail
    let mut ordered: Vec<&BookRunLedger> = runs.iter().collect();
    ordered.sort_by(|a, b| {
        let sa = if a.exit_code == 0 {
            a.score
                .as_ref()
                .map(|s| s.book_composite_100)
                .unwrap_or(0.0)
        } else {
            0.0
        };
        let sb = if b.exit_code == 0 {
            b.score
                .as_ref()
                .map(|s| s.book_composite_100)
                .unwrap_or(0.0)
        } else {
            0.0
        };
        a.book_id
            .cmp(&b.book_id)
            .then_with(|| sb.total_cmp(&sa))
            .then_with(|| a.tool.cmp(&b.tool))
    });

    out.push_str("## 3. Per-Book Detailed Results\n\n");
    out.push_str(
        "| Tool | Book | Pages | **Book Comp/100** | TOC F1 | Stitch% | HF Leak% | NES | FN% | Fig% | EPUBCheck | Total Time | Sec/Page | API $/Book | $/100p | NativeFast% |\n",
    );
    out.push_str(
        "|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|\n",
    );

    for r in ordered {
        let pages = r.pages.max(1);
        let total_s = r.total_ms as f64 / 1000.0;
        let time_str = format_duration_s(total_s);
        let sec_per_page = total_s / pages as f64;
        let usd_per_100p = (r.api_usd / pages as f64) * 100.0;
        let native_pct = r
            .native_fast_pages
            .map(|n| format!("{:.1}%", (n as f64 / pages as f64) * 100.0))
            .unwrap_or_else(|| "N/A".into());
        let label = book_display_tool(&r.tool, r.model_id.as_deref());

        if r.exit_code == 0
            && let Some(sc) = &r.score
        {
            let ec = match &sc.epubcheck_status {
                EpubCheckStatus::Passed => "PASS".to_string(),
                EpubCheckStatus::Failed { errors, warnings } => {
                    format!("FAIL({errors}e/{warnings}w)")
                }
                EpubCheckStatus::SkippedNotInstalled => "SKIP".to_string(),
            };
            out.push_str(&format!(
                "| {label} | `{}` | {} | **{:.2}** | {:.3} | {:.1}% | {:.1}% | {:.3} | {:.1}% | {:.1}% | {} | {} | {:.2}s | ${:.4} | ${:.3} | {} |\n",
                r.book_id,
                r.pages,
                sc.book_composite_100,
                sc.toc_chapter_f1,
                sc.cross_page_stitch_rate * 100.0,
                sc.hf_leak_rate * 100.0,
                sc.sampled_text_nes,
                sc.footnote_bijection_rate * 100.0,
                sc.figure_preservation_rate * 100.0,
                ec,
                time_str,
                sec_per_page,
                r.api_usd,
                usd_per_100p,
                native_pct,
            ));
        } else {
            out.push_str(&format!(
                "| {label} | `{}` | {} | **0.00** | 0.000 | 0.0% | 0.0% | 0.000 | 0.0% | 0.0% | FAIL(exit {}) | {} | {:.2}s | ${:.4} | ${:.3} | {} |\n",
                r.book_id,
                r.pages,
                r.exit_code,
                time_str,
                sec_per_page,
                r.api_usd,
                usd_per_100p,
                native_pct,
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    use zip::{CompressionMethod, ZipWriter};

    fn write_test_book_epub(path: &Path) -> Result<(), Box<dyn std::error::Error>> {
        let file = File::create(path)?;
        let mut zip = ZipWriter::new(file);
        let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

        zip.start_file("mimetype", stored)?;
        zip.write_all(b"application/epub+zip")?;

        zip.start_file("META-INF/container.xml", deflated)?;
        zip.write_all(
            br#"<?xml version="1.0" encoding="utf-8"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#,
        )?;

        zip.start_file("OEBPS/content.opf", deflated)?;
        zip.write_all(
            br#"<?xml version="1.0" encoding="utf-8"?>
<package version="3.0" xmlns="http://www.idpf.org/2007/opf" unique-identifier="uid">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:identifier id="uid">urn:uuid:book-eval-test</dc:identifier>
    <dc:title>Eval Book</dc:title>
    <dc:language>en</dc:language>
    <meta property="dcterms:modified">2026-12-19T00:00:00Z</meta>
  </metadata>
  <manifest>
    <item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
    <item id="ch1" href="ch1.xhtml" media-type="application/xhtml+xml"/>
    <item id="ch2" href="ch2.xhtml" media-type="application/xhtml+xml"/>
    <item id="fig1" href="images/fig1.png" media-type="image/png"/>
  </manifest>
  <spine>
    <itemref idref="ch1"/>
    <itemref idref="ch2"/>
  </spine>
</package>"#,
        )?;

        zip.start_file("OEBPS/nav.xhtml", deflated)?;
        zip.write_all(
            br#"<?xml version="1.0" encoding="utf-8"?>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">
  <head><title>TOC</title></head>
  <body>
    <nav epub:type="toc"><ol>
      <li><a href="ch1.xhtml">Chapter 1: Foundations</a></li>
      <li><a href="ch2.xhtml">Chapter 2: Synthesis</a></li>
    </ol></nav>
  </body>
</html>"#,
        )?;

        zip.start_file("OEBPS/ch1.xhtml", deflated)?;
        zip.write_all(
            br##"<?xml version="1.0" encoding="utf-8"?>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">
  <head><title>Foundations</title></head>
  <body>
    <h1>Chapter 1: Foundations</h1>
    <p>This opening paragraph continues smoothly across the original boundary into the next sentence.<a id="r1" href="#fn1" epub:type="noteref">1</a></p>
    <p>Broken seam tail ending here</p>
    <p>Broken seam head starting separately</p>
    <p>Annual Report 2026 Running Header</p>
    <figure><img src="images/fig1.png" alt="Architecture chart"/><figcaption>Fig 1. Pipeline</figcaption></figure>
    <table><thead><tr><th>Metric</th><th>Value</th></tr></thead><tbody><tr><td>Speed</td><td>12ms</td></tr></tbody></table>
    <aside id="fn1" epub:type="footnote"><p>Valid note body.</p></aside>
  </body>
</html>"##,
        )?;

        zip.start_file("OEBPS/ch2.xhtml", deflated)?;
        zip.write_all(
            br##"<?xml version="1.0" encoding="utf-8"?>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">
  <head><title>Synthesis</title></head>
  <body>
    <h1>Chapter 2: Synthesis</h1>
    <p>Reference sample sentence preserved accurately.<a id="r2" href="#fn_missing" epub:type="noteref">2</a></p>
  </body>
</html>"##,
        )?;

        // Minimal valid 1x1 PNG
        zip.start_file("OEBPS/images/fig1.png", deflated)?;
        let png_1x1: &[u8] = &[
            137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1,
            8, 6, 0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 156, 99, 248, 255,
            255, 63, 0, 5, 254, 2, 254, 167, 53, 129, 132, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96,
            130,
        ];
        zip.write_all(png_1x1)?;
        zip.finish()?;
        Ok(())
    }

    #[test]
    fn score_book_epub_evaluates_toc_stitch_hf_footnotes_figs_and_text()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!("unspine_book_eval_{}", std::process::id()));
        fs::create_dir_all(&dir)?;
        let epub = dir.join("sample_book.epub");
        write_test_book_epub(&epub)?;

        let truth = BookTruthDoc {
            book_id: "sample_book".into(),
            lang: LangTag::En,
            pages: 10,
            is_scanned: false,
            expected_chapters: vec!["Foundations".into(), "Synthesis".into()],
            running_hf_patterns: vec!["Annual Report 2026 Running Header".into()],
            min_expected_figures: 1,
            min_expected_tables: 1,
            expected_footnotes: 2,
            sample_cross_page_seams: vec![
                CrossPageSeam {
                    id: Some("s1".into()),
                    page_from: Some(1),
                    page_to: Some(2),
                    tail: "continues smoothly across".into(),
                    head: "into the next sentence.".into(),
                },
                CrossPageSeam {
                    id: Some("s2".into()),
                    page_from: Some(3),
                    page_to: Some(4),
                    tail: "Broken seam tail ending here".into(),
                    head: "Broken seam head starting separately".into(),
                },
            ],
            reference_text_pages: vec![ReferenceTextPage {
                page_num: 9,
                text: "Reference sample sentence preserved accurately.".into(),
            }],
        };

        let score = score_book_epub(&truth, &epub, EpubCheckStatus::Passed)?;
        let _ = fs::remove_dir_all(&dir);

        assert!((score.toc_chapter_f1 - 1.0).abs() < 1e-9);
        assert!((score.cross_page_stitch_rate - 0.5).abs() < 1e-9);
        assert_eq!(score.hf_leak_hits, 1);
        assert!((score.hf_leak_rate - 0.1).abs() < 1e-9);
        assert!((score.footnote_bijection_rate - 0.5).abs() < 1e-9);
        assert!((score.figure_preservation_rate - 1.0).abs() < 1e-9);
        assert!((score.caption_or_alt_rate - 1.0).abs() < 1e-9);
        assert!((score.table_preservation_rate - 1.0).abs() < 1e-9);
        assert!((score.sampled_text_nes - 1.0).abs() < 1e-9);
        assert!(score.epubcheck_passed);
        assert!(score.book_composite_100 > 85.0 && score.book_composite_100 < 90.0);

        let md = generate_book_markdown_report(&[
            BookRunLedger {
                tool: "unspine".into(),
                tool_version: "0.1.0".into(),
                model_id: Some("d1.3-ultra".into()),
                provider: Some("liquid".into()),
                book_id: "sample_book".into(),
                pages: 10,
                total_ms: 12_400,
                api_usd: 0.015,
                native_fast_pages: Some(6),
                tokens: 18_000,
                exit_code: 0,
                score: Some(score),
            },
            BookRunLedger {
                tool: "crash_tool".into(),
                tool_version: "0.9".into(),
                model_id: None,
                provider: Some("local".into()),
                book_id: "sample_book".into(),
                pages: 10,
                total_ms: 4_000,
                api_usd: 0.0,
                native_fast_pages: None,
                tokens: 0,
                exit_code: 1,
                score: None,
            },
        ]);
        for col in [
            "Book Comp/100",
            "TOC F1",
            "Stitch%",
            "HF Leak%",
            "NES",
            "FN%",
            "Fig%",
            "EPUBCheck",
            "Total Time",
            "Sec/Page",
            "API $/Book",
            "$/100p",
            "NativeFast%",
            "60.0%",
            "FAIL(exit 1)",
            "PASS",
        ] {
            assert!(md.contains(col), "missing `{col}` in report:\n{md}");
        }
        Ok(())
    }

    #[test]
    fn score_book_epub_excludes_empty_optional_truth_from_composite()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir =
            std::env::temp_dir().join(format!("unspine_book_eval_empty_{}", std::process::id()));
        fs::create_dir_all(&dir)?;
        let epub = dir.join("sparse_book.epub");
        write_test_book_epub(&epub)?;

        // Only `expected_chapters` (weight 20) + `epubcheck` (weight 10) are active.
        // With expected_chapters missing ("NoMatch" -> 0.0) and epubcheck Failed (tier_a_valid=false -> 0.0),
        // composite MUST be 0.0 — NOT inflated by vacuous 1.0s on empty seams/HF/ref_pages/media!
        let sparse_truth = BookTruthDoc {
            book_id: "sparse_book".into(),
            lang: LangTag::En,
            pages: 10,
            is_scanned: false,
            expected_chapters: vec!["Completely Different Heading".into()],
            running_hf_patterns: Vec::new(),
            min_expected_figures: 0,
            min_expected_tables: 0,
            expected_footnotes: 0,
            sample_cross_page_seams: Vec::new(),
            reference_text_pages: Vec::new(),
        };
        let sc = score_book_epub(
            &sparse_truth,
            &epub,
            EpubCheckStatus::Failed {
                errors: 1,
                warnings: 0,
            },
        )?;
        let _ = fs::remove_dir_all(&dir);
        assert!(
            sc.book_composite_100 < 0.01,
            "empty optional truth arrays must not inflate composite; got {}",
            sc.book_composite_100
        );
        Ok(())
    }

    #[test]
    fn looks_like_regex_handles_escaped_dot_and_parens() {
        assert!(looks_like_regex(r"Vol\.19"));
        assert!(looks_like_regex(r"Page \d+"));
        assert!(looks_like_regex(r"Section (A)"));
        assert!(!looks_like_regex("Annual Report 2026"));
    }
}
