//! Unified document adapter converting EPUB3, Markdown, and Ground Truth JSON into `EvalDoc`.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{Cursor, Read};
use std::path::Path;
use std::sync::LazyLock;

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use regex::Regex;
use roxmltree::Document as XmlDoc;
use scraper::{ElementRef, Html, Node};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use unicode_normalization::UnicodeNormalization;
use unspine_core::{AppError, LangTag};
use zip::ZipArchive;

static DOT_LEADER_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\.{4,}|·{4,}|…{3,}|․{4,}|⋯{3,})").expect("valid regex"));
static RAW_FIG_PLACEHOLDER_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\{\{FIGURE:[^}]+\}\}").expect("valid regex"));

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum EvalBlockKind {
    #[serde(
        alias = "h1",
        alias = "h2",
        alias = "h3",
        alias = "h4",
        alias = "h5",
        alias = "h6"
    )]
    Heading,
    #[serde(alias = "p")]
    Paragraph,
    ListItem,
    Blockquote,
    CodeBlock,
    #[serde(alias = "figure", alias = "table")]
    Caption,
    Footnote,
    Callout,
    Math,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvalBlock {
    pub id: String,
    pub kind: EvalBlockKind,
    #[serde(default)]
    pub level: Option<u8>,
    pub text: String,
    #[serde(default)]
    pub page: Option<u32>,
    #[serde(default)]
    pub col: Option<u8>,
    #[serde(default)]
    pub raw_has_nfd: bool,
    #[serde(default)]
    pub raw_has_kangxi: bool,
    #[serde(default)]
    pub raw_has_pua: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvalTable {
    pub id: String,
    pub html: String,
    #[serde(default)]
    pub from_markdown: bool,
    #[serde(default)]
    pub cross_page: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvalFigure {
    pub id: String,
    pub src: String,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub caption: Option<String>,
    #[serde(default)]
    pub anchor_block_idx: Option<usize>,
    #[serde(default)]
    pub source_kind: Option<String>,
    #[serde(default)]
    pub is_cover: bool,
    #[serde(default)]
    pub data_sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FootnoteEdge {
    pub ref_id: String,
    pub target_id: String,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub resolved: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct RubyPair {
    pub base: String,
    pub rt: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TocEntry {
    pub level: u8,
    pub title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvalDoc {
    pub doc_id: String,
    pub lang: LangTag,
    pub source_format: String,
    pub blocks: Vec<EvalBlock>,
    pub tables: Vec<EvalTable>,
    pub figures: Vec<EvalFigure>,
    pub footnotes: Vec<FootnoteEdge>,
    #[serde(default)]
    pub ruby_pairs: Vec<RubyPair>,
    #[serde(default)]
    pub pagebreaks: Vec<String>,
    #[serde(default)]
    pub raw_nfd_jamo_count: usize,
    #[serde(default)]
    pub raw_pua_count: usize,
    #[serde(default)]
    pub raw_fffd_count: usize,
    #[serde(default)]
    pub raw_kangxi_count: usize,
    #[serde(default)]
    pub raw_dot_leader_hits: usize,
    #[serde(default)]
    pub raw_figure_placeholder_hits: usize,
    #[serde(default)]
    pub toc_entries: Vec<String>,
    #[serde(default)]
    pub toc_hierarchy: Vec<TocEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoiseItem {
    pub kind: String,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub regex: Option<String>,
    #[serde(default = "default_one")]
    pub count: usize,
}

fn default_one() -> usize {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GtBlock {
    pub id: String,
    #[serde(alias = "type")]
    pub kind: EvalBlockKind,
    #[serde(default)]
    pub level: Option<u8>,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub caption: Option<String>,
    #[serde(default)]
    pub page: Option<u32>,
    #[serde(default)]
    pub col: Option<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GtTable {
    pub id: String,
    pub html: String,
    #[serde(default)]
    pub cross_page: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GtFigure {
    pub id: String,
    #[serde(default = "default_raster")]
    pub source_kind: String,
    #[serde(default)]
    pub caption: Option<String>,
    #[serde(default)]
    pub anchor_block: Option<String>,
    #[serde(default)]
    pub ref_png: Option<String>,
}

fn default_raster() -> String {
    "raster".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GtFootnote {
    pub id: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GtAssertion {
    pub kind: String,
    #[serde(default)]
    pub a: Option<String>,
    #[serde(default)]
    pub b: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroundTruthDoc {
    pub doc_id: String,
    pub lang: LangTag,
    pub split: String,
    pub pages: u32,
    #[serde(default)]
    pub has_tables: bool,
    #[serde(default)]
    pub has_figures: bool,
    #[serde(default)]
    pub noise_items: Vec<NoiseItem>,
    pub blocks: Vec<GtBlock>,
    #[serde(default)]
    pub reading_order: Vec<String>,
    #[serde(default)]
    pub critical_tokens: Vec<String>,
    #[serde(default)]
    pub tables: Vec<GtTable>,
    #[serde(default)]
    pub figures: Vec<GtFigure>,
    #[serde(default)]
    pub footnotes: Vec<GtFootnote>,
    #[serde(default)]
    pub ruby_pairs: Vec<RubyPair>,
    #[serde(default)]
    pub assertions: Vec<GtAssertion>,
}

#[derive(Default)]
struct RawHygieneCounts {
    nfd_jamo: usize,
    pua: usize,
    fffd: usize,
    kangxi: usize,
    dot_leaders: usize,
    fig_placeholders: usize,
}

impl RawHygieneCounts {
    fn scan(&mut self, text: &str) {
        let mut has_composable_jamo = false;
        for ch in text.chars() {
            let cp = ch as u32;
            match cp {
                0x1100..=0x11FF | 0x3099..=0x309A => has_composable_jamo = true,
                0xE000..=0xF8FF => self.pua += 1,
                0xFFFD => self.fffd += 1,
                0x2E80..=0x2FDF => self.kangxi += 1,
                _ => {}
            }
        }
        // Only flag conjoining jamo that actually collapse under NFC so legal Old Hangul survives.
        if has_composable_jamo {
            let nfc: String = text.nfc().collect();
            if nfc != text {
                let raw_j = text
                    .chars()
                    .filter(|c| matches!(*c as u32, 0x1100..=0x11FF | 0x3099..=0x309A))
                    .count();
                let nfc_j = nfc
                    .chars()
                    .filter(|c| matches!(*c as u32, 0x1100..=0x11FF | 0x3099..=0x309A))
                    .count();
                self.nfd_jamo += raw_j.saturating_sub(nfc_j);
            }
        }
        self.dot_leaders += DOT_LEADER_RE.find_iter(text).count();
        self.fig_placeholders += RAW_FIG_PLACEHOLDER_RE.find_iter(text).count();
    }
}

fn char_flags(text: &str) -> (bool, bool, bool) {
    let mut has_jamo_candidate = false;
    let mut kangxi = false;
    let mut pua = false;
    for ch in text.chars() {
        match ch as u32 {
            0x1100..=0x11FF | 0x3099..=0x309A => has_jamo_candidate = true,
            0x2E80..=0x2FDF => kangxi = true,
            0xE000..=0xF8FF => pua = true,
            _ => {}
        }
    }
    let nfd = if has_jamo_candidate {
        let nfc: String = text.nfc().collect();
        let raw_j = text
            .chars()
            .filter(|c| matches!(*c as u32, 0x1100..=0x11FF | 0x3099..=0x309A))
            .count();
        let nfc_j = nfc
            .chars()
            .filter(|c| matches!(*c as u32, 0x1100..=0x11FF | 0x3099..=0x309A))
            .count();
        raw_j > nfc_j
    } else {
        false
    };
    (nfd, kangxi, pua)
}

/// Load a ground-truth JSON document from disk.
pub fn load_ground_truth(path: &Path) -> Result<GroundTruthDoc, AppError> {
    let data = fs::read_to_string(path)?;
    let mut gt: GroundTruthDoc = serde_json::from_str(&data).map_err(|e| {
        AppError::Eval(format!(
            "failed to parse ground truth {}: {e}",
            path.display()
        ))
    })?;
    if !gt.tables.is_empty() {
        gt.has_tables = true;
    }
    let mut promoted_figs = Vec::new();
    for b in &mut gt.blocks {
        if b.text.is_empty()
            && let Some(cap) = b.caption.clone()
        {
            b.text = cap.clone();
            if gt.figures.iter().all(|f| f.id != b.id) {
                promoted_figs.push(GtFigure {
                    id: b.id.clone(),
                    source_kind: "raster".into(),
                    caption: Some(cap),
                    anchor_block: None,
                    ref_png: None,
                });
            }
        }
    }
    if !promoted_figs.is_empty() {
        gt.figures.extend(promoted_figs);
    }
    if !gt.figures.is_empty() {
        gt.has_figures = true;
    }
    gt.blocks.retain(|b| !b.text.trim().is_empty());
    Ok(gt)
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn posix_resolve(base_dir: &str, rel: &str) -> String {
    let clean = rel.split('#').next().unwrap_or(rel);
    let clean = clean.split('?').next().unwrap_or(clean);
    let decoded = percent_decode(clean);
    if decoded.starts_with('/') {
        return normalize_posix_parts(decoded.trim_start_matches('/'));
    }
    let joined = if base_dir.is_empty() {
        decoded
    } else {
        format!("{base_dir}/{decoded}")
    };
    normalize_posix_parts(&joined)
}

fn normalize_posix_parts(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for seg in path.split('/') {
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

fn posix_dirname(path: &str) -> &str {
    match path.rsplit_once('/') {
        Some((dir, _)) => dir,
        None => "",
    }
}

fn read_zip_entry(archive: &mut ZipArchive<File>, name: &str) -> Result<Vec<u8>, AppError> {
    let mut file = archive
        .by_name(name)
        .map_err(|e| AppError::Eval(format!("EPUB missing entry `{name}`: {e}")))?;
    let mut buf = Vec::new();
    file.read_to_end(&mut buf)?;
    Ok(buf)
}

struct ManifestEntry {
    href: String,
    properties: String,
}

#[derive(Default)]
struct EpubExtractCtx {
    doc_dir: String,
    blocks: Vec<EvalBlock>,
    tables: Vec<EvalTable>,
    figures: Vec<EvalFigure>,
    noterefs: Vec<(String, String)>,
    footnote_defs: HashMap<String, String>,
    ruby_pairs: Vec<RubyPair>,
    pagebreaks: Vec<String>,
    hygiene: RawHygieneCounts,
    cover_hrefs: HashSet<String>,
    image_meta: HashMap<String, (Option<u32>, Option<u32>, String)>,
}

/// Unzip an EPUB3 archive, follow OPF spine order, extract blocks/tables/figures/footnotes,
/// and collect pre-NFC hygiene counts (NFD Hangul jamo, Kangxi radicals, PUA, U+FFFD).
pub fn parse_epub_to_eval_doc(
    epub_path: &Path,
    doc_id: &str,
    lang: LangTag,
) -> Result<EvalDoc, AppError> {
    let file = File::open(epub_path)?;
    let mut archive = ZipArchive::new(file).map_err(|e| {
        AppError::Eval(format!("invalid EPUB archive {}: {e}", epub_path.display()))
    })?;

    let container_bytes = read_zip_entry(&mut archive, "META-INF/container.xml")?;
    let container_xml = String::from_utf8(container_bytes)
        .map_err(|e| AppError::Eval(format!("container.xml not UTF-8: {e}")))?;
    let container_doc = XmlDoc::parse(&container_xml)
        .map_err(|e| AppError::Eval(format!("invalid container.xml: {e}")))?;
    let opf_path = container_doc
        .descendants()
        .find(|n| n.has_tag_name("rootfile"))
        .and_then(|n| n.attribute("full-path"))
        .ok_or_else(|| AppError::Eval("container.xml missing rootfile full-path".into()))?
        .to_string();

    let opf_dir = posix_dirname(&opf_path).to_string();
    let opf_bytes = read_zip_entry(&mut archive, &opf_path)?;
    let opf_xml =
        String::from_utf8(opf_bytes).map_err(|e| AppError::Eval(format!("OPF not UTF-8: {e}")))?;
    let opf_doc =
        XmlDoc::parse(&opf_xml).map_err(|e| AppError::Eval(format!("invalid OPF XML: {e}")))?;

    let mut manifest: HashMap<String, ManifestEntry> = HashMap::new();
    let mut cover_hrefs: HashSet<String> = HashSet::new();
    let mut cover_id_meta: Option<String> = None;

    for node in opf_doc.descendants() {
        if node.has_tag_name("meta") && node.attribute("name") == Some("cover") {
            cover_id_meta = node.attribute("content").map(str::to_string);
        }
    }
    for node in opf_doc.descendants() {
        if node.has_tag_name("item")
            && let (Some(id), Some(href)) = (node.attribute("id"), node.attribute("href"))
        {
            let resolved = posix_resolve(&opf_dir, href);
            let props = node.attribute("properties").unwrap_or("").to_string();
            if props.split_whitespace().any(|p| p == "cover-image")
                || cover_id_meta.as_deref() == Some(id)
            {
                cover_hrefs.insert(resolved.clone());
            }
            manifest.insert(
                id.to_string(),
                ManifestEntry {
                    href: resolved,
                    properties: props,
                },
            );
        }
    }

    let mut spine_items: Vec<(String, String)> = Vec::new();
    for node in opf_doc.descendants() {
        if node.has_tag_name("itemref")
            && let Some(idref) = node.attribute("idref")
            && let Some(entry) = manifest.get(idref)
        {
            spine_items.push((entry.href.clone(), entry.properties.clone()));
        }
    }

    // Pre-index image dimensions and SHA-256 hashes from archive entries.
    let mut image_meta: HashMap<String, (Option<u32>, Option<u32>, String)> = HashMap::new();
    for i in 0..archive.len() {
        let Ok(mut entry) = archive.by_index(i) else {
            continue;
        };
        let Ok(name) = entry.name().map(|c| c.into_owned()) else {
            continue;
        };
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".png")
            || lower.ends_with(".jpg")
            || lower.ends_with(".jpeg")
            || lower.ends_with(".webp")
            || lower.ends_with(".gif")
        {
            let mut bytes = Vec::new();
            if entry.read_to_end(&mut bytes).is_ok() {
                let sha = hex::encode(Sha256::digest(&bytes));
                let dims = image::ImageReader::new(Cursor::new(&bytes))
                    .with_guessed_format()
                    .ok()
                    .and_then(|r| r.into_dimensions().ok());
                image_meta.insert(name, (dims.map(|d| d.0), dims.map(|d| d.1), sha));
            }
        }
    }

    let mut ctx = EpubExtractCtx {
        cover_hrefs,
        image_meta,
        ..Default::default()
    };
    let mut toc_hierarchy = Vec::new();

    // Extract TOC labels and nesting depth strictly from the `toc` <nav> element
    // (never `page-list` or `landmarks`). Depth 1 = top-level <ol>/<li>, 2 = nested <ol>/<li>, etc.
    for entry in manifest.values() {
        if entry.properties.split_whitespace().any(|p| p == "nav")
            && let Ok(bytes) = read_zip_entry(&mut archive, &entry.href)
        {
            let nav_html = String::from_utf8_lossy(&bytes);
            let dom = Html::parse_document(&nav_html);
            if let Ok(nav_sel) = scraper::Selector::parse("nav") {
                let navs: Vec<ElementRef<'_>> = dom.select(&nav_sel).collect();
                let toc_navs: Vec<ElementRef<'_>> = navs
                    .iter()
                    .copied()
                    .filter(|n| {
                        let et = n.value().attr("epub:type").unwrap_or("");
                        let role = n.value().attr("role").unwrap_or("");
                        et.split_whitespace().any(|t| t == "toc") || role == "doc-toc"
                    })
                    .collect();
                let chosen: Vec<ElementRef<'_>> = if !toc_navs.is_empty() {
                    toc_navs
                } else {
                    // Fallback to the first <nav> ONLY if none declares `epub:type` or `role`.
                    let any_typed = navs.iter().any(|n| {
                        n.value().attr("epub:type").is_some() || n.value().attr("role").is_some()
                    });
                    if any_typed {
                        Vec::new()
                    } else {
                        navs.into_iter().take(1).collect()
                    }
                };
                for nav in chosen {
                    collect_nav_toc_entries(nav, 0, &mut toc_hierarchy);
                }
            }
        }
    }
    let toc_entries: Vec<String> = toc_hierarchy.iter().map(|e| e.title.clone()).collect();

    for (href, props) in spine_items {
        if props.split_whitespace().any(|p| p == "nav") {
            continue;
        }
        let Ok(bytes) = read_zip_entry(&mut archive, &href) else {
            continue;
        };
        let xhtml = String::from_utf8_lossy(&bytes);
        ctx.doc_dir = posix_dirname(&href).to_string();
        let dom = Html::parse_document(&xhtml);
        let body = dom
            .select(&scraper::Selector::parse("body").expect("valid selector"))
            .next();
        if let Some(body_el) = body {
            walk_html_children(body_el, &mut ctx, false);
        } else {
            walk_html_children(dom.root_element(), &mut ctx, false);
        }
    }

    let mut footnotes = Vec::with_capacity(ctx.noterefs.len());
    let mut matched_targets = HashSet::new();
    for (ref_id, target_id) in ctx.noterefs {
        let def = ctx.footnote_defs.get(&target_id).cloned();
        let resolved = def.is_some();
        if resolved {
            matched_targets.insert(target_id.clone());
        }
        footnotes.push(FootnoteEdge {
            ref_id,
            target_id,
            text: def,
            resolved,
        });
    }
    // Surface orphan footnote definitions so bijection checks fail honestly.
    let mut orphan_keys: Vec<_> = ctx
        .footnote_defs
        .keys()
        .filter(|k| !matched_targets.contains(*k))
        .cloned()
        .collect();
    orphan_keys.sort();
    for orphan in orphan_keys {
        footnotes.push(FootnoteEdge {
            ref_id: String::new(),
            target_id: orphan.clone(),
            text: ctx.footnote_defs.get(&orphan).cloned(),
            resolved: false,
        });
    }

    Ok(EvalDoc {
        doc_id: doc_id.to_string(),
        lang,
        source_format: "epub".into(),
        blocks: ctx.blocks,
        tables: ctx.tables,
        figures: ctx.figures,
        footnotes,
        ruby_pairs: ctx.ruby_pairs,
        pagebreaks: ctx.pagebreaks,
        raw_nfd_jamo_count: ctx.hygiene.nfd_jamo,
        raw_pua_count: ctx.hygiene.pua,
        raw_fffd_count: ctx.hygiene.fffd,
        raw_kangxi_count: ctx.hygiene.kangxi,
        raw_dot_leader_hits: ctx.hygiene.dot_leaders,
        raw_figure_placeholder_hits: ctx.hygiene.fig_placeholders,
        toc_entries,
        toc_hierarchy,
    })
}

fn collect_nav_toc_entries(el: ElementRef<'_>, ol_depth: u8, out: &mut Vec<TocEntry>) {
    for child in el.children() {
        let Some(child_ref) = ElementRef::wrap(child) else {
            continue;
        };
        match child_ref.value().name() {
            "ol" => {
                let next_depth = ol_depth.saturating_add(1).max(1);
                collect_nav_toc_entries(child_ref, next_depth, out);
            }
            "a" => {
                let t = child_ref
                    .text()
                    .collect::<String>()
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");
                if !t.is_empty() {
                    out.push(TocEntry {
                        level: ol_depth.max(1),
                        title: t,
                    });
                }
            }
            _ => {
                collect_nav_toc_entries(child_ref, ol_depth, out);
            }
        }
    }
}

fn is_footnote_aside(el: ElementRef<'_>) -> bool {
    let epub_type = el.value().attr("epub:type").unwrap_or("");
    let role = el.value().attr("role").unwrap_or("");
    let class = el.value().attr("class").unwrap_or("");
    epub_type
        .split_whitespace()
        .any(|t| matches!(t, "footnote" | "endnote" | "rearnote"))
        || matches!(role, "doc-footnote" | "doc-endnote")
        || class.split_whitespace().any(|c| c == "footnote")
}

fn is_noteref(el: ElementRef<'_>) -> bool {
    let epub_type = el.value().attr("epub:type").unwrap_or("");
    let role = el.value().attr("role").unwrap_or("");
    epub_type.split_whitespace().any(|t| t == "noteref") || role == "doc-noteref"
}

fn is_pagebreak(el: ElementRef<'_>) -> bool {
    let epub_type = el.value().attr("epub:type").unwrap_or("");
    let role = el.value().attr("role").unwrap_or("");
    epub_type.split_whitespace().any(|t| t == "pagebreak") || role == "doc-pagebreak"
}

fn extract_clean_text_and_meta(
    el: ElementRef<'_>,
    ctx: &mut EpubExtractCtx,
    preserve_ws: bool,
    collect_ruby_and_refs: bool,
) -> String {
    let mut out = String::new();
    collect_inline_text(el, &mut out, ctx, preserve_ws, collect_ruby_and_refs);
    out
}

fn collect_inline_text(
    el: ElementRef<'_>,
    out: &mut String,
    ctx: &mut EpubExtractCtx,
    preserve_ws: bool,
    collect_meta: bool,
) {
    for child in el.children() {
        match child.value() {
            Node::Text(t) => {
                if collect_meta {
                    ctx.hygiene.scan(t);
                }
                out.push_str(t);
            }
            Node::Element(child_el) => {
                let Some(child_ref) = ElementRef::wrap(child) else {
                    continue;
                };
                let tag = child_el.name();
                if matches!(tag, "rt" | "rp" | "script" | "style") {
                    continue;
                }
                if tag == "ruby" {
                    let (base, rt) = extract_ruby(child_ref);
                    if collect_meta && !base.is_empty() && !rt.is_empty() {
                        ctx.hygiene.scan(&base);
                        ctx.hygiene.scan(&rt);
                        ctx.ruby_pairs.push(RubyPair {
                            base: base.clone(),
                            rt,
                        });
                    }
                    out.push_str(&base);
                    continue;
                }
                if tag == "br" {
                    out.push(if preserve_ws { '\n' } else { ' ' });
                    continue;
                }
                if is_pagebreak(child_ref) {
                    if collect_meta {
                        let label = child_el
                            .attr("aria-label")
                            .or_else(|| child_el.attr("title"))
                            .or_else(|| child_el.attr("id"))
                            .unwrap_or("")
                            .to_string();
                        if !label.is_empty() {
                            ctx.pagebreaks.push(label);
                        }
                    }
                    continue;
                }
                if tag == "a" && is_noteref(child_ref) {
                    if collect_meta {
                        let ref_id = child_el.attr("id").unwrap_or("").to_string();
                        let target = child_el
                            .attr("href")
                            .and_then(|h| h.rsplit_once('#').map(|(_, frag)| frag))
                            .unwrap_or("")
                            .to_string();
                        if !target.is_empty() {
                            ctx.noterefs.push((ref_id, target));
                        }
                    }
                    // Exclude superscript marker digits from prose stream to prevent CER distortion.
                    continue;
                }
                collect_inline_text(child_ref, out, ctx, preserve_ws, collect_meta);
            }
            _ => {}
        }
    }
}

fn extract_ruby(ruby_el: ElementRef<'_>) -> (String, String) {
    let mut base = String::new();
    let mut rt = String::new();
    for child in ruby_el.children() {
        match child.value() {
            Node::Text(t) => base.push_str(t),
            Node::Element(el) => {
                let Some(r) = ElementRef::wrap(child) else {
                    continue;
                };
                match el.name() {
                    "rt" => rt.push_str(&r.text().collect::<String>()),
                    "rp" => {}
                    _ => base.push_str(&r.text().collect::<String>()),
                }
            }
            _ => {}
        }
    }
    (base.trim().to_string(), rt.trim().to_string())
}

fn push_block(
    ctx: &mut EpubExtractCtx,
    kind: EvalBlockKind,
    level: Option<u8>,
    text: String,
    el_id: Option<&str>,
) {
    let is_code = kind == EvalBlockKind::CodeBlock;
    let cleaned = if is_code {
        text.trim_end_matches('\n').to_string()
    } else {
        text.trim().to_string()
    };
    if cleaned.is_empty() {
        return;
    }
    let (raw_has_nfd, raw_has_kangxi, raw_has_pua) = char_flags(&cleaned);
    let id = el_id
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("b{}", ctx.blocks.len() + 1));
    ctx.blocks.push(EvalBlock {
        id,
        kind,
        level,
        text: cleaned,
        page: None,
        col: None,
        raw_has_nfd,
        raw_has_kangxi,
        raw_has_pua,
    });
}

fn walk_html_children(el: ElementRef<'_>, ctx: &mut EpubExtractCtx, in_footnote: bool) {
    for child in el.children() {
        let Some(child_ref) = ElementRef::wrap(child) else {
            continue;
        };
        let tag = child_ref.value().name();
        let el_id = child_ref.value().attr("id");

        if is_pagebreak(child_ref) {
            let label = child_ref
                .value()
                .attr("aria-label")
                .or_else(|| child_ref.value().attr("title"))
                .or(el_id)
                .unwrap_or("")
                .to_string();
            if !label.is_empty() {
                ctx.pagebreaks.push(label);
            }
            continue;
        }

        match tag {
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                let lvl = tag[1..].parse::<u8>().ok();
                let text = extract_clean_text_and_meta(child_ref, ctx, false, true);
                push_block(ctx, EvalBlockKind::Heading, lvl, text, el_id);
            }
            "p" => {
                // Also extract inline images placed directly inside a <p>.
                if let Ok(img_sel) = scraper::Selector::parse("img") {
                    for img in child_ref.select(&img_sel) {
                        record_html_img(img, None, ctx);
                    }
                }
                let text = extract_clean_text_and_meta(child_ref, ctx, false, true);
                let kind = if in_footnote {
                    EvalBlockKind::Footnote
                } else {
                    EvalBlockKind::Paragraph
                };
                push_block(ctx, kind, None, text, el_id);
            }
            "li" => {
                let text = extract_clean_text_and_meta(child_ref, ctx, false, true);
                push_block(ctx, EvalBlockKind::ListItem, None, text, el_id);
            }
            "blockquote" => {
                let has_inner_blocks = child_ref.children().any(|c| {
                    ElementRef::wrap(c).is_some_and(|e| {
                        matches!(e.value().name(), "p" | "ul" | "ol" | "table" | "pre")
                    })
                });
                if has_inner_blocks {
                    walk_html_children(child_ref, ctx, in_footnote);
                } else {
                    let text = extract_clean_text_and_meta(child_ref, ctx, false, true);
                    push_block(ctx, EvalBlockKind::Blockquote, None, text, el_id);
                }
            }
            "pre" => {
                let text = extract_clean_text_and_meta(child_ref, ctx, true, true);
                push_block(ctx, EvalBlockKind::CodeBlock, None, text, el_id);
            }
            "math" => {
                let text = child_ref
                    .value()
                    .attr("alttext")
                    .map(str::to_string)
                    .unwrap_or_else(|| child_ref.text().collect::<String>());
                push_block(ctx, EvalBlockKind::Math, None, text, el_id);
            }
            "table" => {
                let html = child_ref.html();
                ctx.hygiene.scan(&html_visible_text(child_ref));
                let id = el_id
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| format!("t{}", ctx.tables.len() + 1));
                ctx.tables.push(EvalTable {
                    id,
                    html,
                    from_markdown: false,
                    cross_page: false,
                });
            }
            "figure" => {
                let is_table_wrap = child_ref
                    .value()
                    .attr("class")
                    .unwrap_or("")
                    .split_whitespace()
                    .any(|c| c == "table-wrap");
                let caption = scraper::Selector::parse("figcaption")
                    .ok()
                    .and_then(|sel| child_ref.select(&sel).next())
                    .map(|cap| extract_clean_text_and_meta(cap, ctx, false, true))
                    .filter(|s| !s.trim().is_empty());
                if !is_table_wrap && let Ok(img_sel) = scraper::Selector::parse("img") {
                    for img in child_ref.select(&img_sel) {
                        record_html_img(img, caption.clone(), ctx);
                    }
                }
                if let Ok(tbl_sel) = scraper::Selector::parse("table") {
                    for tbl in child_ref.select(&tbl_sel) {
                        let html = tbl.html();
                        let id = tbl
                            .value()
                            .attr("id")
                            .filter(|s| !s.is_empty())
                            .map(str::to_string)
                            .unwrap_or_else(|| format!("t{}", ctx.tables.len() + 1));
                        ctx.tables.push(EvalTable {
                            id,
                            html,
                            from_markdown: false,
                            cross_page: false,
                        });
                    }
                }
                if let Some(cap_text) = caption {
                    push_block(ctx, EvalBlockKind::Caption, None, cap_text, None);
                }
            }
            "figcaption" => {
                let text = extract_clean_text_and_meta(child_ref, ctx, false, true);
                push_block(ctx, EvalBlockKind::Caption, None, text, el_id);
            }
            "img" => {
                record_html_img(child_ref, None, ctx);
            }
            "aside" => {
                if is_footnote_aside(child_ref) {
                    let text = extract_clean_text_and_meta(child_ref, ctx, false, true);
                    let id = el_id.unwrap_or("").to_string();
                    if !id.is_empty() {
                        ctx.footnote_defs
                            .insert(id.clone(), text.trim().to_string());
                    }
                    push_block(ctx, EvalBlockKind::Footnote, None, text, el_id);
                } else {
                    walk_html_children(child_ref, ctx, in_footnote);
                }
            }
            "script" | "style" | "head" => {}
            _ => {
                walk_html_children(child_ref, ctx, in_footnote);
            }
        }
    }
}

fn html_visible_text(el: ElementRef<'_>) -> String {
    el.text().collect::<Vec<_>>().join(" ")
}

fn record_html_img(img: ElementRef<'_>, caption: Option<String>, ctx: &mut EpubExtractCtx) {
    let Some(raw_src) = img.value().attr("src") else {
        return;
    };
    let resolved = posix_resolve(&ctx.doc_dir, raw_src);
    let is_cover = ctx.cover_hrefs.contains(&resolved)
        || img
            .value()
            .attr("epub:type")
            .is_some_and(|t| t.contains("cover"));
    let (width, height, sha) = ctx
        .image_meta
        .get(&resolved)
        .map(|(w, h, s)| (*w, *h, Some(s.clone())))
        .unwrap_or((None, None, None));
    let id = format!("f{}", ctx.figures.len() + 1);
    ctx.figures.push(EvalFigure {
        id,
        src: resolved,
        width,
        height,
        caption,
        anchor_block_idx: Some(ctx.blocks.len()),
        source_kind: None,
        is_cover,
        data_sha256: sha,
    });
}

/// Parse Markdown output (from Marker, Docling, MinerU, PyMuPDF4LLM, Pandoc) into `EvalDoc`.
pub fn parse_markdown_to_eval_doc(
    md_path: &Path,
    doc_id: &str,
    lang: LangTag,
) -> Result<EvalDoc, AppError> {
    let content = fs::read_to_string(md_path)?;
    let base_dir = md_path.parent();
    Ok(parse_markdown_str_to_eval_doc(
        &content, base_dir, doc_id, lang,
    ))
}

/// Parse an in-memory Markdown string into `EvalDoc` (resolving optional sidecar image paths).
pub fn parse_markdown_str_to_eval_doc(
    content: &str,
    base_dir: Option<&Path>,
    doc_id: &str,
    lang: LangTag,
) -> EvalDoc {
    let mut ctx = EpubExtractCtx::default();
    let opts = Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS;
    let parser = Parser::new_ext(content, opts);

    let mut cur_kind: Option<EvalBlockKind> = None;
    let mut cur_level: Option<u8> = None;
    let mut cur_text = String::new();
    let mut cur_fn_id: Option<String> = None;
    let mut in_table = false;
    let mut in_table_head = false;
    let mut table_rows: Vec<(bool, Vec<String>)> = Vec::new();
    let mut cur_row: Vec<String> = Vec::new();
    let mut cur_cell = String::new();
    let mut in_table_cell = false;
    let mut in_image = false;
    let mut img_src = String::new();
    let mut img_alt = String::new();
    let mut in_footnote = false;
    let mut fn_ref_counter = 0usize;
    let mut raw_html_buf = String::new();

    for ev in parser {
        match ev {
            Event::Start(tag) => match tag {
                Tag::Heading { level, .. } => {
                    flush_md_block(
                        &mut ctx,
                        &mut cur_kind,
                        &mut cur_level,
                        &mut cur_text,
                        cur_fn_id.as_deref(),
                    );
                    cur_kind = Some(EvalBlockKind::Heading);
                    cur_level = Some(heading_level_num(level));
                }
                Tag::Paragraph => {
                    if !in_table_cell && cur_kind.is_none() {
                        cur_kind = Some(if in_footnote {
                            EvalBlockKind::Footnote
                        } else {
                            EvalBlockKind::Paragraph
                        });
                    }
                }
                Tag::Item => {
                    flush_md_block(&mut ctx, &mut cur_kind, &mut cur_level, &mut cur_text, None);
                    cur_kind = Some(EvalBlockKind::ListItem);
                }
                Tag::BlockQuote(_) => {
                    flush_md_block(&mut ctx, &mut cur_kind, &mut cur_level, &mut cur_text, None);
                    cur_kind = Some(EvalBlockKind::Blockquote);
                }
                Tag::CodeBlock(_) => {
                    flush_md_block(&mut ctx, &mut cur_kind, &mut cur_level, &mut cur_text, None);
                    cur_kind = Some(EvalBlockKind::CodeBlock);
                }
                Tag::Table(_) => {
                    flush_md_block(&mut ctx, &mut cur_kind, &mut cur_level, &mut cur_text, None);
                    in_table = true;
                    table_rows.clear();
                }
                Tag::TableHead => {
                    in_table_head = true;
                    cur_row.clear();
                }
                Tag::TableRow => {
                    in_table_head = false;
                    cur_row.clear();
                }
                Tag::TableCell => {
                    in_table_cell = true;
                    cur_cell.clear();
                }
                Tag::Image { dest_url, .. } => {
                    in_image = true;
                    img_src = dest_url.to_string();
                    img_alt.clear();
                }
                Tag::FootnoteDefinition(label) => {
                    flush_md_block(&mut ctx, &mut cur_kind, &mut cur_level, &mut cur_text, None);
                    in_footnote = true;
                    cur_fn_id = Some(label.to_string());
                }
                _ => {}
            },
            Event::End(tag_end) => match tag_end {
                TagEnd::Heading(_) | TagEnd::Item | TagEnd::BlockQuote(_) | TagEnd::CodeBlock => {
                    flush_md_block(&mut ctx, &mut cur_kind, &mut cur_level, &mut cur_text, None);
                }
                TagEnd::Paragraph => {
                    if !in_table_cell {
                        if in_footnote {
                            if let Some(id) = cur_fn_id.clone() {
                                let trimmed = cur_text.trim().to_string();
                                ctx.footnote_defs
                                    .entry(id)
                                    .and_modify(|s| {
                                        s.push(' ');
                                        s.push_str(&trimmed);
                                    })
                                    .or_insert(trimmed);
                            }
                            flush_md_block(
                                &mut ctx,
                                &mut cur_kind,
                                &mut cur_level,
                                &mut cur_text,
                                cur_fn_id.as_deref(),
                            );
                        } else if cur_kind == Some(EvalBlockKind::Paragraph) {
                            flush_md_block(
                                &mut ctx,
                                &mut cur_kind,
                                &mut cur_level,
                                &mut cur_text,
                                None,
                            );
                        }
                    }
                }
                TagEnd::TableCell => {
                    in_table_cell = false;
                    cur_row.push(cur_cell.trim().to_string());
                    cur_cell.clear();
                }
                TagEnd::TableHead => {
                    if !cur_row.is_empty() {
                        table_rows.push((true, std::mem::take(&mut cur_row)));
                    }
                    in_table_head = false;
                }
                TagEnd::TableRow => {
                    if !cur_row.is_empty() {
                        table_rows.push((in_table_head, std::mem::take(&mut cur_row)));
                    }
                }
                TagEnd::Table => {
                    in_table = false;
                    let html = render_md_table_to_html(&table_rows);
                    let id = format!("t{}", ctx.tables.len() + 1);
                    ctx.tables.push(EvalTable {
                        id,
                        html,
                        from_markdown: true,
                        cross_page: false,
                    });
                    table_rows.clear();
                }
                TagEnd::Image => {
                    in_image = false;
                    let (w, h, sha) = base_dir
                        .map(|d| d.join(&img_src))
                        .filter(|p| p.is_file())
                        .and_then(|p| fs::read(p).ok())
                        .map(|bytes| {
                            let sha = hex::encode(Sha256::digest(&bytes));
                            let dims = image::ImageReader::new(Cursor::new(&bytes))
                                .with_guessed_format()
                                .ok()
                                .and_then(|r| r.into_dimensions().ok());
                            (dims.map(|d| d.0), dims.map(|d| d.1), Some(sha))
                        })
                        .unwrap_or((None, None, None));
                    let cap = if img_alt.trim().is_empty() {
                        None
                    } else {
                        Some(img_alt.trim().to_string())
                    };
                    let id = format!("f{}", ctx.figures.len() + 1);
                    ctx.figures.push(EvalFigure {
                        id,
                        src: std::mem::take(&mut img_src),
                        width: w,
                        height: h,
                        caption: cap,
                        anchor_block_idx: Some(ctx.blocks.len()),
                        source_kind: None,
                        is_cover: false,
                        data_sha256: sha,
                    });
                    img_alt.clear();
                }
                TagEnd::FootnoteDefinition => {
                    flush_md_block(
                        &mut ctx,
                        &mut cur_kind,
                        &mut cur_level,
                        &mut cur_text,
                        cur_fn_id.as_deref(),
                    );
                    in_footnote = false;
                    cur_fn_id = None;
                }
                _ => {}
            },
            Event::Text(t) | Event::Code(t) => {
                ctx.hygiene.scan(&t);
                if in_image {
                    img_alt.push_str(&t);
                } else if in_table_cell {
                    cur_cell.push_str(&t);
                } else if cur_kind.is_some() {
                    cur_text.push_str(&t);
                } else if in_table {
                    // Stray text inside table ignored
                } else {
                    cur_kind = Some(EvalBlockKind::Paragraph);
                    cur_text.push_str(&t);
                }
            }
            Event::SoftBreak => {
                let sep = match lang {
                    LangTag::Ja | LangTag::ZhHans | LangTag::ZhHant => "",
                    _ => " ",
                };
                if in_table_cell {
                    cur_cell.push_str(sep);
                } else if cur_kind == Some(EvalBlockKind::CodeBlock) {
                    cur_text.push('\n');
                } else if cur_kind.is_some() {
                    cur_text.push_str(sep);
                }
            }
            Event::HardBreak => {
                let sep = if cur_kind == Some(EvalBlockKind::CodeBlock) {
                    "\n"
                } else {
                    " "
                };
                if in_table_cell {
                    cur_cell.push_str(sep);
                } else if cur_kind.is_some() {
                    cur_text.push_str(sep);
                }
            }
            Event::FootnoteReference(label) => {
                fn_ref_counter += 1;
                ctx.noterefs
                    .push((format!("fnref-{fn_ref_counter}"), label.to_string()));
            }
            Event::Html(html) => {
                raw_html_buf.push_str(&html);
                let in_open_container = (raw_html_buf.contains("<table")
                    && !raw_html_buf.contains("</table>"))
                    || (raw_html_buf.contains("<figure") && !raw_html_buf.contains("</figure>"))
                    || (raw_html_buf.contains("<ruby") && !raw_html_buf.contains("</ruby>"))
                    || (raw_html_buf.contains("<aside") && !raw_html_buf.contains("</aside>"));
                if !in_open_container
                    && (raw_html_buf.contains("</table>")
                        || raw_html_buf.contains("</figure>")
                        || raw_html_buf.contains("</ruby>")
                        || raw_html_buf.contains("</aside>")
                        || raw_html_buf.contains("<img")
                        || html.trim_end().ends_with('>'))
                {
                    let frag = Html::parse_fragment(&raw_html_buf);
                    walk_html_children(frag.root_element(), &mut ctx, in_footnote);
                    raw_html_buf.clear();
                }
            }
            Event::InlineHtml(html) => {
                if html.contains("<ruby") || html.contains("</ruby") || html.contains("<rt") {
                    raw_html_buf.push_str(&html);
                    if html.contains("</ruby>") {
                        let frag = Html::parse_fragment(&raw_html_buf);
                        if let Ok(sel) = scraper::Selector::parse("ruby") {
                            for r in frag.select(&sel) {
                                let (base, rt) = extract_ruby(r);
                                if !base.is_empty() && !rt.is_empty() {
                                    ctx.ruby_pairs.push(RubyPair {
                                        base: base.clone(),
                                        rt,
                                    });
                                    cur_text.push_str(&base);
                                }
                            }
                        }
                        raw_html_buf.clear();
                    }
                } else if html.contains("<img") {
                    let frag = Html::parse_fragment(&html);
                    if let Ok(sel) = scraper::Selector::parse("img") {
                        for img in frag.select(&sel) {
                            record_html_img(img, None, &mut ctx);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    flush_md_block(
        &mut ctx,
        &mut cur_kind,
        &mut cur_level,
        &mut cur_text,
        cur_fn_id.as_deref(),
    );
    if !raw_html_buf.trim().is_empty() {
        let frag = Html::parse_fragment(&raw_html_buf);
        walk_html_children(frag.root_element(), &mut ctx, in_footnote);
    }

    let mut footnotes = Vec::with_capacity(ctx.noterefs.len());
    let mut matched = HashSet::new();
    for (ref_id, target_id) in ctx.noterefs {
        let def = ctx.footnote_defs.get(&target_id).cloned();
        let resolved = def.is_some();
        if resolved {
            matched.insert(target_id.clone());
        }
        footnotes.push(FootnoteEdge {
            ref_id,
            target_id,
            text: def,
            resolved,
        });
    }
    let mut orphans: Vec<_> = ctx
        .footnote_defs
        .keys()
        .filter(|k| !matched.contains(*k))
        .cloned()
        .collect();
    orphans.sort();
    for orphan in orphans {
        footnotes.push(FootnoteEdge {
            ref_id: String::new(),
            target_id: orphan.clone(),
            text: ctx.footnote_defs.get(&orphan).cloned(),
            resolved: false,
        });
    }

    EvalDoc {
        doc_id: doc_id.to_string(),
        lang,
        source_format: "markdown".into(),
        blocks: ctx.blocks,
        tables: ctx.tables,
        figures: ctx.figures,
        footnotes,
        ruby_pairs: ctx.ruby_pairs,
        pagebreaks: ctx.pagebreaks,
        raw_nfd_jamo_count: ctx.hygiene.nfd_jamo,
        raw_pua_count: ctx.hygiene.pua,
        raw_fffd_count: ctx.hygiene.fffd,
        raw_kangxi_count: ctx.hygiene.kangxi,
        raw_dot_leader_hits: ctx.hygiene.dot_leaders,
        raw_figure_placeholder_hits: ctx.hygiene.fig_placeholders,
        toc_entries: Vec::new(),
        toc_hierarchy: Vec::new(),
    }
}

fn flush_md_block(
    ctx: &mut EpubExtractCtx,
    kind: &mut Option<EvalBlockKind>,
    level: &mut Option<u8>,
    text: &mut String,
    id: Option<&str>,
) {
    if let Some(k) = kind.take() {
        let lvl = level.take();
        let t = std::mem::take(text);
        push_block(ctx, k, lvl, t, id);
    } else {
        level.take();
        text.clear();
    }
}

fn heading_level_num(lvl: HeadingLevel) -> u8 {
    match lvl {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

fn render_md_table_to_html(rows: &[(bool, Vec<String>)]) -> String {
    let mut out = String::from("<table>");
    let mut in_body = false;
    for (is_head, cells) in rows {
        if *is_head {
            out.push_str("<thead><tr>");
            for c in cells {
                out.push_str("<th>");
                out.push_str(&escape_html(c));
                out.push_str("</th>");
            }
            out.push_str("</tr></thead>");
        } else {
            if !in_body {
                out.push_str("<tbody>");
                in_body = true;
            }
            out.push_str("<tr>");
            for c in cells {
                out.push_str("<td>");
                out.push_str(&escape_html(c));
                out.push_str("</td>");
            }
            out.push_str("</tr>");
        }
    }
    if in_body {
        out.push_str("</tbody>");
    }
    out.push_str("</table>");
    out
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
