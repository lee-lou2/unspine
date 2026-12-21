//! 7-layer built-in pure-Rust EPUB 3.3 structural & CJK content-integrity validator
//! plus optional W3C EPUBCheck 5.x CLI integration.

use image::ImageReader;
use regex::Regex;
use roxmltree::{Document, Node, ParsingOptions};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::{Cursor, Read};
use std::path::Path;
use std::process::Command;
use std::sync::LazyLock;
use unspine_core::{EpubCheckStatus, ReaderProfile};
use zip::ZipArchive;

use crate::pack::{detect_mime_from_magic, is_valid_dcterms_modified};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IssueSeverity {
    Error,
    Warning,
    Hint,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationIssue {
    pub code: String,
    pub layer: u8,
    pub severity: IssueSeverity,
    pub location: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationReport {
    pub valid: bool,
    pub issues: Vec<ValidationIssue>,
    pub chapter_count: usize,
    pub asset_count: usize,
    pub epubcheck: EpubCheckStatus,
}

struct ManifestItem {
    zip_path: String,
    media_type: String,
    properties: BTreeSet<String>,
}

struct ParsedOpf {
    opf_path: String,
    pub_id: Option<String>,
    manifest_by_id: BTreeMap<String, ManifestItem>,
    manifest_by_path: HashMap<String, String>,
    spine_idrefs: Vec<String>,
    toc_ncx_id: Option<String>,
    has_page_break_source: bool,
}

static NAMED_ENTITY_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"&([A-Za-z][A-Za-z0-9]*);").expect("valid entity regex"));
static CSS_URL_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"url\(\s*['"]?([^'")\s]+)['"]?\s*\)"#).expect("valid css url regex")
});
static DOT_LEADER_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\.{4,}|·{4,}|…{3,}").expect("valid dot leader regex"));
static CSS_ROOT_BLOCK_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)([^{}]+)\{([^{}]*)\}").expect("valid css block regex"));
static CSS_COLOR_PROP_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?im)(?:^|;)\s*(background(?:-color)?|color)\s*:").expect("valid css color regex")
});
static CSS_VERTICAL_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)writing-mode\s*:\s*vertical-rl").expect("valid vertical regex")
});
static CSS_IMPORT_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)@import\b").expect("valid css import regex"));
static CSS_EXPRESSION_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)expression\s*\(").expect("valid css expression regex"));
static CSS_JS_SCHEME_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)javascript\s*:").expect("valid css js scheme regex"));
static CSS_UNSAFE_URL_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)url\(\s*['"]?\s*(?:https?:|//|vbscript:|data:\s*text/html)"#)
        .expect("valid css unsafe url regex")
});
static XHTML_SCRIPT_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)<script[\s>/]").expect("valid xhtml script regex"));

fn is_event_handler_attr(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.len() > 2
        && lower.starts_with("on")
        && lower[2..].bytes().all(|b| b.is_ascii_alphabetic())
}

fn is_dangerous_uri(raw: &str) -> bool {
    let cleaned: String = raw.chars().filter(|c| !c.is_ascii_control()).collect();
    let lower = cleaned.trim().to_ascii_lowercase();
    lower.starts_with("javascript:")
        || lower.starts_with("vbscript:")
        || lower.starts_with("data:text/html")
}

fn xml_opts<'a>(allow_dtd: bool) -> ParsingOptions<'a> {
    ParsingOptions {
        allow_dtd,
        ..Default::default()
    }
}

fn push_issue(
    issues: &mut Vec<ValidationIssue>,
    code: &str,
    layer: u8,
    severity: IssueSeverity,
    location: impl Into<String>,
    message: impl Into<String>,
) {
    issues.push(ValidationIssue {
        code: code.to_string(),
        layer,
        severity,
        location: location.into(),
        message: message.into(),
    });
}

/// Run all 7 pure-Rust validation layers against an EPUB byte slice.
pub fn validate_epub_bytes(bytes: &[u8], profile: ReaderProfile) -> ValidationReport {
    let mut issues = Vec::new();
    let mut chapter_count = 0usize;
    let mut asset_count = 0usize;

    // ── Layer 1: OCF / ZIP binary checks ─────────────────────────────────────
    let Some((entries, opf_path)) = validate_layer1_ocf(bytes, &mut issues) else {
        return ValidationReport {
            valid: false,
            issues,
            chapter_count,
            asset_count,
            epubcheck: EpubCheckStatus::SkippedNotInstalled,
        };
    };

    // ── Layer 2: XML well-formedness & entity safety ─────────────────────────
    let mut xml_sources: BTreeMap<String, String> = BTreeMap::new();
    validate_layer2_xml(&entries, &mut xml_sources, &mut issues);

    // ── Layer 3: OPF 3.0 manifest / spine / metadata integrity ───────────────
    let Some(opf) = validate_layer3_opf(&opf_path, &entries, &xml_sources, &mut issues) else {
        return ValidationReport {
            valid: false,
            issues,
            chapter_count,
            asset_count,
            epubcheck: EpubCheckStatus::SkippedNotInstalled,
        };
    };

    // Count chapters (spine XHTML items excluding cover wrapper) and image assets in manifest.
    for idref in &opf.spine_idrefs {
        if opf
            .manifest_by_id
            .get(idref)
            .is_some_and(|m| m.media_type == "application/xhtml+xml" && idref != "cover-page")
        {
            chapter_count += 1;
        }
    }
    asset_count = opf
        .manifest_by_id
        .values()
        .filter(|m| m.media_type.starts_with("image/"))
        .count();

    // Collect all XML IDs + structural metadata per XHTML document for Layers 4, 5, 7.
    let mut doc_ids: HashMap<String, HashSet<String>> = HashMap::new();
    let mut pagebreak_ids_by_doc: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut noterefs: Vec<(String, String)> = Vec::new(); // (source_doc, target_href)
    let mut note_targets: HashSet<(String, String)> = HashSet::new(); // (doc_path, id)
    let mut referenced_notes: HashSet<(String, String)> = HashSet::new();

    for item in opf.manifest_by_id.values() {
        if item.media_type != "application/xhtml+xml" {
            continue;
        }
        let Some(xml) = xml_sources.get(&item.zip_path) else {
            continue;
        };
        let opts = ParsingOptions {
            allow_dtd: true,
            ..Default::default()
        };
        let Ok(doc) = Document::parse_with_options(xml, opts) else {
            continue;
        };

        // Check manifest svg/mathml property sync.
        let has_svg = doc.descendants().any(|n| n.has_tag_name("svg"));
        let has_math = doc.descendants().any(|n| n.has_tag_name("math"));
        if has_svg && !item.properties.contains("svg") {
            push_issue(
                &mut issues,
                "OPF-009",
                3,
                IssueSeverity::Error,
                &item.zip_path,
                "document contains <svg> but manifest item lacks properties=\"svg\"",
            );
        }
        if has_math && !item.properties.contains("mathml") {
            push_issue(
                &mut issues,
                "OPF-010",
                3,
                IssueSeverity::Error,
                &item.zip_path,
                "document contains <math> but manifest item lacks properties=\"mathml\"",
            );
        }

        // Collect unique XML IDs and note definitions / pagebreaks.
        let mut ids = HashSet::new();
        for node in doc.descendants().filter(|n| n.is_element()) {
            if let Some(id) = node.attribute("id") {
                if !ids.insert(id.to_string()) {
                    push_issue(
                        &mut issues,
                        "LINK-001",
                        5,
                        IssueSeverity::Error,
                        &item.zip_path,
                        format!("duplicate XML id '{id}'"),
                    );
                }
                let etype = epub_type_attr(node).unwrap_or("");
                if has_token(etype, "footnote")
                    || has_token(etype, "endnote")
                    || has_token(etype, "rearnote")
                {
                    note_targets.insert((item.zip_path.clone(), id.to_string()));
                }
                if has_token(etype, "pagebreak") || node.attribute("role") == Some("doc-pagebreak")
                {
                    pagebreak_ids_by_doc
                        .entry(item.zip_path.clone())
                        .or_default()
                        .push(id.to_string());
                }
            }
        }
        doc_ids.insert(item.zip_path.clone(), ids);
    }

    // ── Layer 4: Navigation (`nav.xhtml` & `toc.ncx`) ────────────────────────
    validate_layer4_nav(
        &opf,
        &xml_sources,
        &doc_ids,
        &pagebreak_ids_by_doc,
        &mut issues,
    );

    // ── Layer 5: Links, fragments & footnote bijection ───────────────────────
    validate_layer5_links_and_footnotes(
        &opf,
        &entries,
        &xml_sources,
        &doc_ids,
        &mut noterefs,
        &note_targets,
        &mut referenced_notes,
        &mut issues,
    );

    // ── Layer 6: Media integrity ─────────────────────────────────────────────
    validate_layer6_media(&opf, &entries, profile, &mut issues);

    // ── Layer 7: A11y, Theme & CJK content integrity ─────────────────────────
    validate_layer7_a11y_theme_cjk(&opf, &entries, &xml_sources, profile, &mut issues);

    let valid = !issues.iter().any(|i| i.severity == IssueSeverity::Error);
    ValidationReport {
        valid,
        issues,
        chapter_count,
        asset_count,
        epubcheck: EpubCheckStatus::SkippedNotInstalled,
    }
}

fn validate_layer1_ocf(
    bytes: &[u8],
    issues: &mut Vec<ValidationIssue>,
) -> Option<(BTreeMap<String, Vec<u8>>, String)> {
    if bytes.len() < 58 || &bytes[0..4] != b"PK\x03\x04" {
        push_issue(
            issues,
            "OCF-001",
            1,
            IssueSeverity::Error,
            "archive",
            "not a valid ZIP archive (missing local file header)",
        );
        return None;
    }

    let method = u16::from_le_bytes([bytes[8], bytes[9]]);
    let name_len = u16::from_le_bytes([bytes[26], bytes[27]]) as usize;
    let extra_len = u16::from_le_bytes([bytes[28], bytes[29]]) as usize;
    if name_len != 8 || bytes.len() < 30 + name_len || &bytes[30..38] != b"mimetype" {
        push_issue(
            issues,
            "OCF-002",
            1,
            IssueSeverity::Error,
            "mimetype",
            "first ZIP entry must be 'mimetype'",
        );
    }
    if method != 0 {
        push_issue(
            issues,
            "OCF-003",
            1,
            IssueSeverity::Error,
            "mimetype",
            format!("mimetype compression method must be 0 (Stored), got {method}"),
        );
    }
    if extra_len != 0 {
        push_issue(
            issues,
            "OCF-004",
            1,
            IssueSeverity::Error,
            "mimetype",
            format!("mimetype local header must have zero extra-field bytes, got {extra_len}"),
        );
    }

    let mut archive = match ZipArchive::new(Cursor::new(bytes)) {
        Ok(a) => a,
        Err(e) => {
            push_issue(
                issues,
                "OCF-001",
                1,
                IssueSeverity::Error,
                "archive",
                format!("corrupt ZIP archive: {e}"),
            );
            return None;
        }
    };

    if archive.is_empty() {
        push_issue(
            issues,
            "OCF-001",
            1,
            IssueSeverity::Error,
            "archive",
            "ZIP is empty",
        );
        return None;
    }

    let mut entries = BTreeMap::new();
    for i in 0..archive.len() {
        let mut file = match archive.by_index(i) {
            Ok(f) => f,
            Err(e) => {
                push_issue(
                    issues,
                    "OCF-005",
                    1,
                    IssueSeverity::Error,
                    format!("entry#{i}"),
                    format!("unreadable ZIP entry: {e}"),
                );
                continue;
            }
        };
        let name = match file.name() {
            Ok(cow) => cow.into_owned(),
            Err(e) => {
                push_issue(
                    issues,
                    "OCF-005",
                    1,
                    IssueSeverity::Error,
                    format!("entry#{i}"),
                    format!("invalid UTF-8 ZIP filename: {e}"),
                );
                continue;
            }
        };
        if i == 0 && name != "mimetype" {
            push_issue(
                issues,
                "OCF-002",
                1,
                IssueSeverity::Error,
                &name,
                "ZIP index 0 is not 'mimetype'",
            );
        }
        if name.starts_with('/') || name.contains('\\') || name.split('/').any(|s| s == "..") {
            push_issue(
                issues,
                "OCF-006",
                1,
                IssueSeverity::Error,
                &name,
                "unsafe ZIP path (absolute, backslash, or '..')",
            );
            continue;
        }
        if file.is_dir() {
            continue;
        }
        let mut data = Vec::new();
        if let Err(e) = file.read_to_end(&mut data) {
            push_issue(
                issues,
                "OCF-005",
                1,
                IssueSeverity::Error,
                &name,
                format!("failed to read entry: {e}"),
            );
            continue;
        }
        if name == "mimetype" && data != b"application/epub+zip" {
            push_issue(
                issues,
                "OCF-003",
                1,
                IssueSeverity::Error,
                "mimetype",
                format!(
                    "mimetype must be exact 20 bytes 'application/epub+zip', got {} bytes",
                    data.len()
                ),
            );
        }
        if entries.insert(name.clone(), data).is_some() {
            push_issue(
                issues,
                "OCF-006",
                1,
                IssueSeverity::Error,
                &name,
                "duplicate ZIP entry path",
            );
        }
    }

    let Some(container_bytes) = entries.get("META-INF/container.xml") else {
        push_issue(
            issues,
            "OCF-007",
            1,
            IssueSeverity::Error,
            "META-INF/container.xml",
            "missing required META-INF/container.xml",
        );
        return None;
    };
    let Ok(container_str) = std::str::from_utf8(container_bytes) else {
        push_issue(
            issues,
            "OCF-007",
            1,
            IssueSeverity::Error,
            "META-INF/container.xml",
            "container.xml is not valid UTF-8",
        );
        return None;
    };
    let opts = ParsingOptions {
        allow_dtd: false,
        ..Default::default()
    };
    let Ok(doc) = Document::parse_with_options(container_str, opts) else {
        push_issue(
            issues,
            "OCF-007",
            1,
            IssueSeverity::Error,
            "META-INF/container.xml",
            "container.xml is not well-formed XML",
        );
        return None;
    };
    let opf_path = doc
        .descendants()
        .find(|n| {
            n.has_tag_name("rootfile")
                && n.attribute("media-type") == Some("application/oebps-package+xml")
        })
        .and_then(|n| n.attribute("full-path"))
        .map(str::to_string);

    let Some(opf_path) = opf_path else {
        push_issue(
            issues,
            "OCF-007",
            1,
            IssueSeverity::Error,
            "META-INF/container.xml",
            "no rootfile with media-type=\"application/oebps-package+xml\"",
        );
        return None;
    };
    if !entries.contains_key(&opf_path) {
        push_issue(
            issues,
            "OCF-007",
            1,
            IssueSeverity::Error,
            &opf_path,
            "OPF rootfile referenced in container.xml does not exist in ZIP",
        );
        return None;
    }

    Some((entries, opf_path))
}

fn validate_layer2_xml(
    entries: &BTreeMap<String, Vec<u8>>,
    xml_sources: &mut BTreeMap<String, String>,
    issues: &mut Vec<ValidationIssue>,
) {
    for (path, data) in entries {
        let lower = path.to_ascii_lowercase();
        let is_xml = lower.ends_with(".opf")
            || lower.ends_with(".xhtml")
            || lower.ends_with(".ncx")
            || lower.ends_with(".xml")
            || lower.ends_with(".svg");
        if !is_xml {
            continue;
        }
        let Ok(text) = std::str::from_utf8(data) else {
            push_issue(
                issues,
                "XML-001",
                2,
                IssueSeverity::Error,
                path,
                "XML file is not valid UTF-8",
            );
            continue;
        };
        if text.contains("<!ENTITY") {
            push_issue(
                issues,
                "XML-002",
                2,
                IssueSeverity::Error,
                path,
                "custom DTD <!ENTITY> declaration is forbidden",
            );
        }
        for cap in NAMED_ENTITY_RE.captures_iter(text) {
            let name = &cap[1];
            if !matches!(name, "amp" | "lt" | "gt" | "quot" | "apos") {
                push_issue(
                    issues,
                    "XML-003",
                    2,
                    IssueSeverity::Error,
                    path,
                    format!("illegal named HTML entity '&{name};' in XML/XHTML5"),
                );
            }
        }
        if let Some(bad) = text.chars().find(|&c| {
            let code = c as u32;
            (code < 0x20 && !matches!(c, '\t' | '\n' | '\r')) || matches!(code, 0xFFFE | 0xFFFF)
        }) {
            push_issue(
                issues,
                "XML-004",
                2,
                IssueSeverity::Error,
                path,
                format!("illegal XML 1.0 control character U+{:04X}", bad as u32),
            );
        }
        if let Err(e) = Document::parse_with_options(text, xml_opts(true)) {
            push_issue(
                issues,
                "XML-001",
                2,
                IssueSeverity::Error,
                path,
                format!("XML parse error: {e}"),
            );
            continue;
        }
        xml_sources.insert(path.clone(), text.to_string());
    }
}

fn validate_layer3_opf(
    opf_path: &str,
    entries: &BTreeMap<String, Vec<u8>>,
    xml_sources: &BTreeMap<String, String>,
    issues: &mut Vec<ValidationIssue>,
) -> Option<ParsedOpf> {
    let opf_xml = xml_sources.get(opf_path)?;
    let doc = Document::parse(opf_xml).ok()?;
    let pkg = doc.root_element();
    if !pkg.has_tag_name("package") {
        push_issue(
            issues,
            "OPF-001",
            3,
            IssueSeverity::Error,
            opf_path,
            "root element is not <package>",
        );
        return None;
    }
    let version = pkg.attribute("version").unwrap_or("");
    if !version.starts_with("3.") {
        push_issue(
            issues,
            "OPF-001",
            3,
            IssueSeverity::Error,
            opf_path,
            format!("expected EPUB package version 3.x, got '{version}'"),
        );
    }

    let opf_dir = parent_dir(opf_path);
    let unique_id_ref = pkg.attribute("unique-identifier").unwrap_or("");
    let mut pub_id = None;
    let mut has_title = false;
    let mut has_lang = false;
    let mut modified_count = 0usize;
    let mut has_page_break_source = false;

    if let Some(meta_node) = pkg.children().find(|n| n.has_tag_name("metadata")) {
        for child in meta_node.children().filter(|n| n.is_element()) {
            let text = child.text().unwrap_or("").trim();
            match child.tag_name().name() {
                "identifier" => {
                    if child.attribute("id") == Some(unique_id_ref) && !text.is_empty() {
                        pub_id = Some(text.to_string());
                    }
                }
                "title" => {
                    if text.is_empty() {
                        push_issue(
                            issues,
                            "OPF-003",
                            3,
                            IssueSeverity::Error,
                            opf_path,
                            "<dc:title> must not be empty or whitespace-only (RSC-005)",
                        );
                    } else {
                        has_title = true;
                    }
                }
                "language" if !text.is_empty() => has_lang = true,
                "meta" => match child.attribute("property") {
                    Some("dcterms:modified") => {
                        modified_count += 1;
                        if !is_valid_dcterms_modified(text) {
                            push_issue(
                                issues,
                                "OPF-004",
                                3,
                                IssueSeverity::Error,
                                opf_path,
                                format!(
                                    "invalid dcterms:modified format '{text}' (need YYYY-MM-DDThh:mm:ssZ)"
                                ),
                            );
                        }
                    }
                    Some("pageBreakSource") => has_page_break_source = true,
                    _ => {}
                },
                _ => {}
            }
        }
    }

    if pub_id.is_none() {
        push_issue(
            issues,
            "OPF-002",
            3,
            IssueSeverity::Error,
            opf_path,
            "unique-identifier does not match a non-empty <dc:identifier>",
        );
    }
    if !has_title {
        push_issue(
            issues,
            "OPF-003",
            3,
            IssueSeverity::Error,
            opf_path,
            "missing dc:title",
        );
    }
    if !has_lang {
        push_issue(
            issues,
            "OPF-003",
            3,
            IssueSeverity::Error,
            opf_path,
            "missing dc:language",
        );
    }
    if modified_count != 1 {
        push_issue(
            issues,
            "OPF-004",
            3,
            IssueSeverity::Error,
            opf_path,
            format!("expected exactly 1 dcterms:modified meta element, found {modified_count}"),
        );
    }

    let mut manifest_by_id = BTreeMap::new();
    let mut manifest_by_path = HashMap::new();
    let mut lower_hrefs = HashSet::new();
    let mut nav_count = 0usize;
    let mut cover_img_count = 0usize;

    if let Some(manifest_node) = pkg.children().find(|n| n.has_tag_name("manifest")) {
        for item in manifest_node.children().filter(|n| n.has_tag_name("item")) {
            let id = item.attribute("id").unwrap_or("").to_string();
            let href = item.attribute("href").unwrap_or("").to_string();
            let media_type = item.attribute("media-type").unwrap_or("").to_string();
            let properties: BTreeSet<String> = item
                .attribute("properties")
                .unwrap_or("")
                .split_whitespace()
                .map(str::to_string)
                .collect();
            if id.is_empty() || href.is_empty() || media_type.is_empty() {
                push_issue(
                    issues,
                    "OPF-005",
                    3,
                    IssueSeverity::Error,
                    opf_path,
                    "manifest <item> missing id, href, or media-type",
                );
                continue;
            }
            let zip_path = resolve_rel_path(&opf_dir, &percent_decode(&href));
            if !lower_hrefs.insert(zip_path.to_ascii_lowercase()) {
                push_issue(
                    issues,
                    "OPF-005",
                    3,
                    IssueSeverity::Error,
                    &zip_path,
                    "duplicate/case-colliding manifest href",
                );
            }
            if !entries.contains_key(&zip_path) {
                push_issue(
                    issues,
                    "OPF-006",
                    3,
                    IssueSeverity::Error,
                    &zip_path,
                    format!("manifest item '{id}' missing from archive"),
                );
            }
            if properties.contains("nav") {
                nav_count += 1;
            }
            if properties.contains("cover-image") {
                cover_img_count += 1;
            }
            manifest_by_path.insert(zip_path.clone(), id.clone());
            manifest_by_id.insert(
                id.clone(),
                ManifestItem {
                    zip_path,
                    media_type,
                    properties,
                },
            );
        }
    }

    if nav_count != 1 {
        push_issue(
            issues,
            "OPF-007",
            3,
            IssueSeverity::Error,
            opf_path,
            format!("manifest must contain exactly 1 properties=\"nav\" item, found {nav_count}"),
        );
    }
    if cover_img_count > 1 {
        push_issue(
            issues,
            "OPF-007",
            3,
            IssueSeverity::Error,
            opf_path,
            format!("manifest may contain at most 1 cover-image item, found {cover_img_count}"),
        );
    }

    // Orphan check: every non-META-INF, non-mimetype, non-OPF entry must appear in manifest.
    for path in entries.keys() {
        if path == "mimetype" || path == opf_path || path.starts_with("META-INF/") {
            continue;
        }
        if !manifest_by_path.contains_key(path) {
            push_issue(
                issues,
                "OPF-008",
                3,
                IssueSeverity::Warning,
                path,
                "unmanifested orphan file in archive",
            );
        }
    }

    let mut spine_idrefs = Vec::new();
    let mut toc_ncx_id = None;
    let mut linear_yes_count = 0usize;
    if let Some(spine_node) = pkg.children().find(|n| n.has_tag_name("spine")) {
        toc_ncx_id = spine_node.attribute("toc").map(str::to_string);
        if let Some(ppd) = spine_node.attribute("page-progression-direction")
            && !matches!(ppd, "ltr" | "rtl" | "default")
        {
            push_issue(
                issues,
                "OPF-008",
                3,
                IssueSeverity::Error,
                opf_path,
                format!("invalid page-progression-direction '{ppd}'"),
            );
        }
        for itemref in spine_node.children().filter(|n| n.has_tag_name("itemref")) {
            let idref = itemref.attribute("idref").unwrap_or("");
            if !manifest_by_id.contains_key(idref) {
                push_issue(
                    issues,
                    "OPF-008",
                    3,
                    IssueSeverity::Error,
                    opf_path,
                    format!("spine idref '{idref}' does not exist in manifest"),
                );
                continue;
            }
            if itemref.attribute("linear") != Some("no") {
                linear_yes_count += 1;
            }
            spine_idrefs.push(idref.to_string());
        }
    }
    if linear_yes_count == 0 {
        push_issue(
            issues,
            "OPF-008",
            3,
            IssueSeverity::Error,
            opf_path,
            "spine must contain at least one linear=\"yes\" item",
        );
    }

    Some(ParsedOpf {
        opf_path: opf_path.to_string(),
        pub_id,
        manifest_by_id,
        manifest_by_path,
        spine_idrefs,
        toc_ncx_id,
        has_page_break_source,
    })
}

fn validate_layer4_nav(
    opf: &ParsedOpf,
    xml_sources: &BTreeMap<String, String>,
    doc_ids: &HashMap<String, HashSet<String>>,
    pagebreak_ids_by_doc: &BTreeMap<String, Vec<String>>,
    issues: &mut Vec<ValidationIssue>,
) {
    let nav_item = opf
        .manifest_by_id
        .values()
        .find(|m| m.properties.contains("nav"));
    let Some(nav_item) = nav_item else {
        return;
    };
    let Some(nav_xml) = xml_sources.get(&nav_item.zip_path) else {
        return;
    };
    let opts = ParsingOptions {
        allow_dtd: true,
        ..Default::default()
    };
    let Ok(doc) = Document::parse_with_options(nav_xml, opts) else {
        return;
    };
    let nav_dir = parent_dir(&nav_item.zip_path);

    let mut has_toc_nav = false;
    let mut has_page_list = false;
    let mut indexed_pagebreaks: HashSet<(String, String)> = HashSet::new();

    for nav in doc.descendants().filter(|n| n.has_tag_name("nav")) {
        let etype = epub_type_attr(nav).unwrap_or("");
        let is_toc = has_token(etype, "toc");
        let is_pagelist = has_token(etype, "page-list");
        if is_toc {
            has_toc_nav = true;
        }
        if is_pagelist {
            has_page_list = true;
        }
        for a in nav.descendants().filter(|n| n.has_tag_name("a")) {
            let Some(href) = a.attribute("href") else {
                continue;
            };
            if is_external_href(href) {
                continue;
            }
            let (path_part, frag) = split_href(href);
            let target_path = if path_part.is_empty() {
                nav_item.zip_path.clone()
            } else {
                resolve_rel_path(&nav_dir, &percent_decode(path_part))
            };
            if !opf.manifest_by_path.contains_key(&target_path) {
                push_issue(
                    issues,
                    "NAV-002",
                    4,
                    IssueSeverity::Error,
                    &nav_item.zip_path,
                    format!("nav href '{href}' points to unmanifested file '{target_path}'"),
                );
                continue;
            }
            if let Some(id) = frag
                && !doc_ids
                    .get(&target_path)
                    .is_some_and(|set| set.contains(id))
            {
                push_issue(
                    issues,
                    "NAV-003",
                    4,
                    IssueSeverity::Error,
                    &nav_item.zip_path,
                    format!("nav fragment '{href}' target id '#{id}' not found"),
                );
            } else if is_pagelist && let Some(id) = frag {
                indexed_pagebreaks.insert((target_path, id.to_string()));
            }
        }
    }

    if !has_toc_nav {
        push_issue(
            issues,
            "NAV-001",
            4,
            IssueSeverity::Error,
            &nav_item.zip_path,
            "nav.xhtml missing <nav epub:type=\"toc\">",
        );
    }

    let total_pb: usize = pagebreak_ids_by_doc.values().map(Vec::len).sum();
    if total_pb > 0 && has_page_list {
        for (doc_path, ids) in pagebreak_ids_by_doc {
            for id in ids {
                if !indexed_pagebreaks.contains(&(doc_path.clone(), id.clone())) {
                    push_issue(
                        issues,
                        "NAV-004",
                        4,
                        IssueSeverity::Warning,
                        doc_path,
                        format!("pagebreak '#{id}' is missing from nav page-list"),
                    );
                }
            }
        }
        if !opf.has_page_break_source {
            push_issue(
                issues,
                "NAV-005",
                4,
                IssueSeverity::Warning,
                &opf.opf_path,
                "page-list present without OPF pageBreakSource metadata",
            );
        }
    }

    // Legacy toc.ncx uid & target parity.
    if let Some(ncx_id) = &opf.toc_ncx_id
        && let Some(ncx_item) = opf.manifest_by_id.get(ncx_id)
        && let Some(ncx_xml) = xml_sources.get(&ncx_item.zip_path)
        && let Ok(ncx_doc) = Document::parse(ncx_xml)
    {
        let ncx_uid = ncx_doc
            .descendants()
            .find(|n| n.has_tag_name("meta") && n.attribute("name") == Some("dtb:uid"))
            .and_then(|n| n.attribute("content"))
            .unwrap_or("");
        if let Some(pub_id) = &opf.pub_id
            && ncx_uid != pub_id
        {
            push_issue(
                issues,
                "NAV-006",
                4,
                IssueSeverity::Error,
                &ncx_item.zip_path,
                format!(
                    "toc.ncx dtb:uid '{ncx_uid}' does not match OPF unique-identifier '{pub_id}'"
                ),
            );
        }
        let ncx_dir = parent_dir(&ncx_item.zip_path);
        for c in ncx_doc.descendants().filter(|n| n.has_tag_name("content")) {
            if let Some(src) = c.attribute("src") {
                let (path_part, _) = split_href(src);
                let target_path = resolve_rel_path(&ncx_dir, &percent_decode(path_part));
                if !opf.manifest_by_path.contains_key(&target_path) {
                    push_issue(
                        issues,
                        "NAV-006",
                        4,
                        IssueSeverity::Error,
                        &ncx_item.zip_path,
                        format!("toc.ncx src '{src}' does not resolve in manifest"),
                    );
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn validate_layer5_links_and_footnotes(
    opf: &ParsedOpf,
    entries: &BTreeMap<String, Vec<u8>>,
    xml_sources: &BTreeMap<String, String>,
    doc_ids: &HashMap<String, HashSet<String>>,
    noterefs: &mut Vec<(String, String)>,
    note_targets: &HashSet<(String, String)>,
    referenced_notes: &mut HashSet<(String, String)>,
    issues: &mut Vec<ValidationIssue>,
) {
    for item in opf.manifest_by_id.values() {
        if item.media_type == "text/css" {
            if let Some(raw) = entries.get(&item.zip_path)
                && let Ok(css) = std::str::from_utf8(raw)
            {
                let css_dir = parent_dir(&item.zip_path);
                for cap in CSS_URL_RE.captures_iter(css) {
                    let target = &cap[1];
                    if is_external_href(target) || target.starts_with("data:") {
                        continue;
                    }
                    let target_path = resolve_rel_path(&css_dir, &percent_decode(target));
                    if !entries.contains_key(&target_path) {
                        push_issue(
                            issues,
                            "LINK-002",
                            5,
                            IssueSeverity::Error,
                            &item.zip_path,
                            format!("CSS url('{target}') missing in archive"),
                        );
                    }
                }
            }
            continue;
        }
        if item.media_type != "application/xhtml+xml" {
            continue;
        }
        let Some(xml) = xml_sources.get(&item.zip_path) else {
            continue;
        };
        let Ok(doc) = Document::parse_with_options(xml, xml_opts(true)) else {
            continue;
        };
        let doc_dir = parent_dir(&item.zip_path);

        for node in doc.descendants().filter(|n| n.is_element()) {
            // Check forbidden <aside> nested inside <p>.
            if node.has_tag_name("aside") && node.ancestors().any(|a| a.has_tag_name("p")) {
                push_issue(
                    issues,
                    "LINK-005",
                    5,
                    IssueSeverity::Error,
                    &item.zip_path,
                    "<aside> must never be nested inside <p>",
                );
            }
            // Check deprecated DPUB-ARIA 1.1 role="doc-endnote".
            if node.attribute("role") == Some("doc-endnote") {
                push_issue(
                    issues,
                    "LINK-005",
                    5,
                    IssueSeverity::Error,
                    &item.zip_path,
                    "deprecated role=\"doc-endnote\"; use role=\"doc-endnotes\" on wrapper or role=\"doc-footnote\" on <aside>",
                );
            }

            let tag = node.tag_name().name();
            let raw_ref = match tag {
                "a" => node.attribute("href"),
                "link" => node.attribute("href"),
                "img" => node.attribute("src"),
                "image" => node
                    .attribute(("http://www.w3.org/1999/xlink", "href"))
                    .or_else(|| node.attribute("href")),
                _ => None,
            };
            let Some(href) = raw_ref else {
                continue;
            };
            if is_external_href(href) || href.starts_with("data:") {
                continue;
            }
            let (path_part, frag) = split_href(href);
            let target_path = if path_part.is_empty() {
                item.zip_path.clone()
            } else {
                resolve_rel_path(&doc_dir, &percent_decode(path_part))
            };
            if !entries.contains_key(&target_path) {
                push_issue(
                    issues,
                    "LINK-002",
                    5,
                    IssueSeverity::Error,
                    &item.zip_path,
                    format!("broken internal reference '{href}' -> '{target_path}'"),
                );
                continue;
            }
            if let Some(id) = frag
                && matches!(tag, "a")
                && !doc_ids
                    .get(&target_path)
                    .is_some_and(|set| set.contains(id))
            {
                push_issue(
                    issues,
                    "LINK-003",
                    5,
                    IssueSeverity::Error,
                    &item.zip_path,
                    format!(
                        "broken fragment link '{href}' (id '#{id}' missing in '{target_path}')"
                    ),
                );
            }

            let etype = epub_type_attr(node).unwrap_or("");
            if tag == "a" && has_token(etype, "noteref") {
                noterefs.push((item.zip_path.clone(), href.to_string()));
                if let Some(id) = frag {
                    let key = (target_path, id.to_string());
                    if !note_targets.contains(&key) {
                        push_issue(
                            issues,
                            "LINK-004",
                            5,
                            IssueSeverity::Error,
                            &item.zip_path,
                            format!("noteref '{href}' does not target a footnote/endnote element"),
                        );
                    } else {
                        referenced_notes.insert(key);
                    }
                }
            }
        }
    }

    for (doc_path, id) in note_targets {
        if !referenced_notes.contains(&(doc_path.clone(), id.clone())) {
            push_issue(
                issues,
                "LINK-004",
                5,
                IssueSeverity::Warning,
                doc_path,
                format!("unreferenced footnote definition '#{id}'"),
            );
        }
    }
    let _ = opf.manifest_by_id.len();
}

fn validate_layer6_media(
    opf: &ParsedOpf,
    entries: &BTreeMap<String, Vec<u8>>,
    profile: ReaderProfile,
    issues: &mut Vec<ValidationIssue>,
) {
    let forbid_webp = matches!(
        profile,
        ReaderProfile::Universal | ReaderProfile::KindleFriendly
    );
    for item in opf.manifest_by_id.values() {
        if !item.media_type.starts_with("image/") {
            continue;
        }
        let Some(data) = entries.get(&item.zip_path) else {
            continue;
        };
        if forbid_webp && matches!(item.media_type.as_str(), "image/webp" | "image/avif") {
            push_issue(
                issues,
                "MEDIA-004",
                6,
                IssueSeverity::Error,
                &item.zip_path,
                format!(
                    "image format '{}' forbidden under {profile:?} profile",
                    item.media_type
                ),
            );
        }
        match detect_mime_from_magic(data) {
            Some(actual) if actual != item.media_type => {
                push_issue(
                    issues,
                    "MEDIA-001",
                    6,
                    IssueSeverity::Error,
                    &item.zip_path,
                    format!(
                        "MIME mismatch: OPF declares '{}', magic bytes indicate '{actual}'",
                        item.media_type
                    ),
                );
            }
            None => {
                push_issue(
                    issues,
                    "MEDIA-001",
                    6,
                    IssueSeverity::Error,
                    &item.zip_path,
                    format!(
                        "unrecognized image magic bytes for declared '{}'",
                        item.media_type
                    ),
                );
            }
            _ => {}
        }

        if item.media_type != "image/svg+xml" {
            match ImageReader::new(Cursor::new(data)).with_guessed_format() {
                Ok(reader) => match reader.into_dimensions() {
                    Ok((w, h)) => {
                        if w == 0 || h == 0 {
                            push_issue(
                                issues,
                                "MEDIA-002",
                                6,
                                IssueSeverity::Error,
                                &item.zip_path,
                                "image has zero width or height",
                            );
                        } else if u64::from(w) * u64::from(h) > 4_000_000 {
                            push_issue(
                                issues,
                                "MEDIA-003",
                                6,
                                IssueSeverity::Warning,
                                &item.zip_path,
                                format!("large image {w}x{h} (>4 MP) may strain e-ink RAM"),
                            );
                        }
                    }
                    Err(e) => {
                        push_issue(
                            issues,
                            "MEDIA-002",
                            6,
                            IssueSeverity::Error,
                            &item.zip_path,
                            format!("corrupt image header: {e}"),
                        );
                    }
                },
                Err(e) => {
                    push_issue(
                        issues,
                        "MEDIA-002",
                        6,
                        IssueSeverity::Error,
                        &item.zip_path,
                        format!("unreadable image format: {e}"),
                    );
                }
            }
        }
        if data.len() > 2_000_000 {
            push_issue(
                issues,
                "MEDIA-003",
                6,
                IssueSeverity::Warning,
                &item.zip_path,
                format!("asset exceeds 2 MB ({} bytes)", data.len()),
            );
        }
    }
    let _ = opf.manifest_by_path.len();
}

fn validate_layer7_a11y_theme_cjk(
    opf: &ParsedOpf,
    entries: &BTreeMap<String, Vec<u8>>,
    xml_sources: &BTreeMap<String, String>,
    profile: ReaderProfile,
    issues: &mut Vec<ValidationIssue>,
) {
    // CSS checks: THEME-001 (no hardcoded colors on html/body) and CJK-002 (no non-root vertical-rl).
    for item in opf.manifest_by_id.values() {
        if item.media_type != "text/css" {
            continue;
        }
        let Some(raw) = entries.get(&item.zip_path) else {
            continue;
        };
        let Ok(css) = std::str::from_utf8(raw) else {
            continue;
        };
        let stripped = strip_css_comments(css);
        if CSS_IMPORT_RE.is_match(&stripped) {
            push_issue(
                issues,
                "SEC-CSS-001",
                7,
                IssueSeverity::Error,
                &item.zip_path,
                "CSS @import is forbidden for security and offline EPUB integrity",
            );
        }
        if CSS_EXPRESSION_RE.is_match(&stripped) {
            push_issue(
                issues,
                "SEC-CSS-002",
                7,
                IssueSeverity::Error,
                &item.zip_path,
                "CSS expression() is forbidden",
            );
        }
        if CSS_JS_SCHEME_RE.is_match(&stripped) {
            push_issue(
                issues,
                "SEC-CSS-003",
                7,
                IssueSeverity::Error,
                &item.zip_path,
                "CSS javascript: URI is forbidden",
            );
        }
        if CSS_UNSAFE_URL_RE.is_match(&stripped) {
            push_issue(
                issues,
                "SEC-CSS-004",
                7,
                IssueSeverity::Error,
                &item.zip_path,
                "CSS external or data:text/html url() is forbidden",
            );
        }
        for cap in CSS_ROOT_BLOCK_RE.captures_iter(&stripped) {
            let selectors = cap[1].trim();
            let decls = &cap[2];
            let targets_root = selectors.split(',').any(|s| {
                let t = s.trim();
                t == "html" || t == "body" || t == "html.vertical-rl" || t == "body.vertical-rl"
            });
            if targets_root && CSS_COLOR_PROP_RE.is_match(decls) {
                push_issue(
                    issues,
                    "THEME-001",
                    7,
                    IssueSeverity::Error,
                    &item.zip_path,
                    format!(
                        "hardcoded color/background on root selector '{selectors}' breaks Light/Sepia/Dark themes"
                    ),
                );
            }
            if CSS_VERTICAL_RE.is_match(decls) && !targets_root {
                push_issue(
                    issues,
                    "CJK-002",
                    7,
                    IssueSeverity::Warning,
                    &item.zip_path,
                    format!(
                        "writing-mode: vertical-rl on non-root selector '{selectors}' breaks Apple Books"
                    ),
                );
            }
        }
    }

    for item in opf.manifest_by_id.values() {
        if item.media_type != "application/xhtml+xml" {
            continue;
        }
        let Some(xml) = xml_sources.get(&item.zip_path) else {
            continue;
        };
        if XHTML_SCRIPT_RE.is_match(xml) {
            push_issue(
                issues,
                "SEC-XSS-001",
                7,
                IssueSeverity::Error,
                &item.zip_path,
                "forbidden <script> element detected in XHTML",
            );
        }
        let Ok(doc) = Document::parse_with_options(xml, xml_opts(true)) else {
            continue;
        };
        let is_nav = item.properties.contains("nav");

        if let Some(head) = doc.descendants().find(|n| n.has_tag_name("head")) {
            let titles: Vec<_> = head
                .children()
                .filter(|n| n.is_element() && n.has_tag_name("title"))
                .collect();
            if titles.is_empty() {
                push_issue(
                    issues,
                    "RSC-005",
                    7,
                    IssueSeverity::Error,
                    &item.zip_path,
                    "<head> is missing required <title> element",
                );
            } else {
                for title_node in titles {
                    let title_text: String =
                        title_node.descendants().filter_map(|d| d.text()).collect();
                    if title_text.trim().is_empty() {
                        push_issue(
                            issues,
                            "RSC-005",
                            7,
                            IssueSeverity::Error,
                            &item.zip_path,
                            "<title> must not be empty or whitespace-only",
                        );
                    }
                }
            }
        }

        for node in doc.descendants().filter(|n| n.is_element()) {
            let tag = node.tag_name().name();
            if tag.eq_ignore_ascii_case("script") {
                push_issue(
                    issues,
                    "SEC-XSS-001",
                    7,
                    IssueSeverity::Error,
                    &item.zip_path,
                    "forbidden <script> element detected in XHTML DOM",
                );
            }
            for attr in node.attributes() {
                if is_event_handler_attr(attr.name()) {
                    push_issue(
                        issues,
                        "SEC-XSS-002",
                        7,
                        IssueSeverity::Error,
                        &item.zip_path,
                        format!("forbidden inline event handler attribute '{}'", attr.name()),
                    );
                }
                if matches!(attr.name(), "href" | "src") && is_dangerous_uri(attr.value()) {
                    push_issue(
                        issues,
                        "SEC-XSS-003",
                        7,
                        IssueSeverity::Error,
                        &item.zip_path,
                        format!(
                            "forbidden dangerous URI scheme in '{}' attribute",
                            attr.name()
                        ),
                    );
                }
            }
            if tag == "img" {
                match node.attribute("alt") {
                    None => push_issue(
                        issues,
                        "A11Y-001",
                        7,
                        IssueSeverity::Error,
                        &item.zip_path,
                        "<img> is missing required alt attribute",
                    ),
                    Some("") if node.attribute("role") != Some("presentation") => push_issue(
                        issues,
                        "A11Y-001",
                        7,
                        IssueSeverity::Warning,
                        &item.zip_path,
                        "empty alt=\"\" without role=\"presentation\"",
                    ),
                    _ => {}
                }
            }
            if node.attribute("role") == Some("doc-pagebreak") {
                match node.attribute("aria-label") {
                    None | Some("") => push_issue(
                        issues,
                        "A11Y-002",
                        7,
                        IssueSeverity::Error,
                        &item.zip_path,
                        "doc-pagebreak missing aria-label",
                    ),
                    Some(lbl) => {
                        let low = lbl.trim().to_ascii_lowercase();
                        if low.starts_with("p.")
                            || low.starts_with("page ")
                            || low.starts_with("pg.")
                        {
                            push_issue(
                                issues,
                                "A11Y-002",
                                7,
                                IssueSeverity::Warning,
                                &item.zip_path,
                                format!(
                                    "doc-pagebreak aria-label '{lbl}' should omit 'p.'/'page' prefix"
                                ),
                            );
                        }
                    }
                }
            }
            if tag == "menclose" {
                let sev = if profile == ReaderProfile::KindleFriendly {
                    IssueSeverity::Error
                } else {
                    IssueSeverity::Warning
                };
                push_issue(
                    issues,
                    "KINDLE-001",
                    7,
                    sev,
                    &item.zip_path,
                    "MathML <menclose> forces fixed-layout rendering on Send-to-Kindle",
                );
            }
            if tag == "svg" {
                let vb = node.attribute("viewBox").unwrap_or("");
                let parts: Vec<&str> = vb.split_whitespace().collect();
                let valid_vb = parts.len() == 4
                    && parts[0] == "0"
                    && parts[1] == "0"
                    && parts[2].parse::<u32>().is_ok()
                    && parts[3].parse::<u32>().is_ok();
                if !valid_vb {
                    push_issue(
                        issues,
                        "KINDLE-002",
                        7,
                        IssueSeverity::Warning,
                        &item.zip_path,
                        format!("inline <svg> viewBox '{vb}' should be integer '0 0 W H'"),
                    );
                }
                if node.descendants().any(|d| d.has_tag_name("text")) {
                    let sev = if profile == ReaderProfile::KindleFriendly {
                        IssueSeverity::Error
                    } else {
                        IssueSeverity::Warning
                    };
                    push_issue(
                        issues,
                        "KINDLE-002",
                        7,
                        sev,
                        &item.zip_path,
                        "inline <svg> contains <text>, which fails on Kindle KFX",
                    );
                }
            }
            if tag == "h1" && !is_nav {
                let text: String = node.descendants().filter_map(|d| d.text()).collect();
                let trimmed = text.trim();
                if trimmed.chars().count() == 1 && trimmed.chars().all(|c| c.is_ascii_alphabetic())
                {
                    push_issue(
                        issues,
                        "CJK-004",
                        7,
                        IssueSeverity::Warning,
                        &item.zip_path,
                        format!(
                            "single-letter <h1> '{trimmed}' looks like a misclassified drop cap"
                        ),
                    );
                }
            }
        }

        // Body text integrity scan (dangling placeholders, NFD, Kangxi, FFFD, PUA, dot leaders).
        let mut body_text = String::new();
        if let Some(body) = doc.descendants().find(|n| n.has_tag_name("body")) {
            for t in body.descendants().filter_map(|d| d.text()) {
                body_text.push_str(t);
            }
        }
        if body_text.contains("{{FIGURE:") {
            push_issue(
                issues,
                "CJK-004",
                7,
                IssueSeverity::Error,
                &item.zip_path,
                "dangling raw '{{FIGURE:' placeholder leaked into XHTML output",
            );
        }
        if !is_nav && DOT_LEADER_RE.is_match(&body_text) {
            push_issue(
                issues,
                "CJK-004",
                7,
                IssueSeverity::Warning,
                &item.zip_path,
                "raw TOC dot-leader sequence detected in chapter text",
            );
        }
        scan_cjk_text_anomalies(&body_text, &item.zip_path, issues);
    }
}

fn scan_cjk_text_anomalies(text: &str, location: &str, issues: &mut Vec<ValidationIssue>) {
    let chars: Vec<char> = text.chars().collect();
    let mut composable_nfd = false;
    let mut kana_combining = false;
    let mut kangxi = false;
    let mut fffd = false;
    let mut pua = false;
    let mut orphan_vs = false;

    for (i, &ch) in chars.iter().enumerate() {
        let code = ch as u32;
        if (0x1100..=0x1112).contains(&code)
            && i + 1 < chars.len()
            && (0x1161..=0x1175).contains(&(chars[i + 1] as u32))
        {
            composable_nfd = true;
        }
        if matches!(code, 0x3099 | 0x309A) {
            kana_combining = true;
        }
        if (0x2F00..=0x2FDF).contains(&code) {
            kangxi = true;
        }
        if code == 0xFFFD {
            fffd = true;
        }
        if (0xE000..=0xF8FF).contains(&code) {
            pua = true;
        }
        if (0xE0100..=0xE01EF).contains(&code) || (0xFE00..=0xFE0F).contains(&code) {
            let prev_is_han = i > 0 && is_han_ideograph(chars[i - 1]);
            if !prev_is_han && (0xE0100..=0xE01EF).contains(&code) {
                orphan_vs = true;
            }
        }
    }

    if composable_nfd {
        push_issue(
            issues,
            "CJK-001",
            7,
            IssueSeverity::Error,
            location,
            "composable Hangul NFD jamo leaked into emitted XHTML (must be NFC)",
        );
    }
    if kana_combining {
        push_issue(
            issues,
            "CJK-001",
            7,
            IssueSeverity::Error,
            location,
            "decomposed kana combining voice mark (U+3099/U+309A) leaked into XHTML",
        );
    }
    if kangxi {
        push_issue(
            issues,
            "CJK-003",
            7,
            IssueSeverity::Error,
            location,
            "Kangxi radical (U+2F00..U+2FDF) leaked into emitted XHTML",
        );
    }
    if fffd {
        push_issue(
            issues,
            "CJK-003",
            7,
            IssueSeverity::Error,
            location,
            "replacement character U+FFFD leaked into emitted XHTML",
        );
    }
    if pua {
        push_issue(
            issues,
            "CJK-003",
            7,
            IssueSeverity::Warning,
            location,
            "unresolved Private Use Area glyph (U+E000..U+F8FF) found in XHTML",
        );
    }
    if orphan_vs {
        push_issue(
            issues,
            "CJK-003",
            7,
            IssueSeverity::Warning,
            location,
            "orphaned Ideographic Variation Selector (IVS) not following a Han ideograph",
        );
    }
}

fn is_han_ideograph(c: char) -> bool {
    matches!(
        c as u32,
        0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x2CEAF | 0x2CEB0..=0x2EBEF | 0x30000..=0x3134F
    )
}

#[derive(Deserialize)]
struct EpubCheckJson {
    checker: Option<EpubCheckChecker>,
    #[serde(default)]
    messages: Vec<EpubCheckMessage>,
}

#[derive(Deserialize)]
struct EpubCheckMessage {
    #[serde(default)]
    severity: String,
    #[serde(default)]
    locations: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
struct EpubCheckChecker {
    #[serde(rename = "nFatal", default)]
    n_fatal: usize,
    #[serde(rename = "nError", default)]
    n_error: usize,
    #[serde(rename = "nWarning", default)]
    n_warning: usize,
}

/// Probe and run official W3C EPUBCheck 5.x CLI when installed locally.
/// Checks `epubcheck` in PATH, then `EPUBCHECK_JAR`, then `bench/.tools/epubcheck*/epubcheck.jar`.
pub fn run_epubcheck_cli(epub_path: &Path) -> EpubCheckStatus {
    if let Ok(output) = Command::new("epubcheck")
        .arg("--json")
        .arg("-")
        .arg(epub_path)
        .output()
    {
        return parse_epubcheck_output(&output.stdout, output.status.success());
    }

    let jar = std::env::var("EPUBCHECK_JAR")
        .ok()
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_file())
        .or_else(find_bench_epubcheck_jar);

    if let Some(jar_path) = jar
        && let Ok(output) = Command::new("java")
            .arg("-jar")
            .arg(jar_path)
            .arg("--json")
            .arg("-")
            .arg(epub_path)
            .output()
    {
        return parse_epubcheck_output(&output.stdout, output.status.success());
    }

    EpubCheckStatus::SkippedNotInstalled
}

fn find_bench_epubcheck_jar() -> Option<std::path::PathBuf> {
    for base in [Path::new("bench/.tools"), Path::new("../../bench/.tools")] {
        let Ok(entries) = std::fs::read_dir(base) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("epubcheck") {
                let candidate = entry.path().join("epubcheck.jar");
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

fn parse_epubcheck_output(stdout: &[u8], ok: bool) -> EpubCheckStatus {
    if let Ok(parsed) = serde_json::from_slice::<EpubCheckJson>(stdout)
        && let Some(c) = parsed.checker
    {
        let mut msg_errors = 0usize;
        let mut msg_warnings = 0usize;
        for msg in &parsed.messages {
            let occ = msg.locations.len().max(1);
            if msg.severity.eq_ignore_ascii_case("ERROR")
                || msg.severity.eq_ignore_ascii_case("FATAL")
            {
                msg_errors += occ;
            } else if msg.severity.eq_ignore_ascii_case("WARNING") {
                msg_warnings += occ;
            }
        }
        let errors = msg_errors.max(c.n_fatal + c.n_error);
        let warnings = msg_warnings.max(c.n_warning);
        if errors == 0 {
            return EpubCheckStatus::Passed;
        }
        return EpubCheckStatus::Failed { errors, warnings };
    }
    if ok {
        EpubCheckStatus::Passed
    } else {
        EpubCheckStatus::Failed {
            errors: 1,
            warnings: 0,
        }
    }
}

fn epub_type_attr<'a>(node: Node<'a, 'a>) -> Option<&'a str> {
    node.attribute(("http://www.idpf.org/2007/ops", "type"))
        .or_else(|| node.attribute("epub:type"))
}

fn has_token(attr: &str, token: &str) -> bool {
    attr.split_whitespace().any(|t| t == token)
}

fn strip_css_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut chars = css.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '/' && chars.peek() == Some(&'*') {
            chars.next();
            while let Some(n) = chars.next() {
                if n == '*' && chars.peek() == Some(&'/') {
                    chars.next();
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn is_external_href(href: &str) -> bool {
    let l = href.trim().to_ascii_lowercase();
    l.starts_with("http://") || l.starts_with("https://") || l.starts_with("mailto:")
}

fn split_href(href: &str) -> (&str, Option<&str>) {
    match href.split_once('#') {
        Some((p, f)) => (p, if f.is_empty() { None } else { Some(f) }),
        None => (href, None),
    }
}

fn parent_dir(path: &str) -> String {
    match path.rsplit_once('/') {
        Some((d, _)) => d.to_string(),
        None => String::new(),
    }
}

fn resolve_rel_path(base_dir: &str, rel: &str) -> String {
    let mut parts: Vec<&str> = if rel.starts_with('/') || base_dir.is_empty() {
        Vec::new()
    } else {
        base_dir.split('/').filter(|s| !s.is_empty()).collect()
    };
    for seg in rel.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_epubcheck_output_counts_grouped_locations() {
        let json = br#"{
            "checker": {"nFatal": 0, "nError": 1, "nWarning": 1},
            "messages": [
                {
                    "ID": "RSC-012",
                    "severity": "ERROR",
                    "locations": [{"path":"a.xhtml"},{"path":"b.xhtml"},{"path":"c.xhtml"},{"path":"d.xhtml"}]
                },
                {
                    "ID": "OPF-099",
                    "severity": "WARNING",
                    "locations": [{"path":"a.xhtml"},{"path":"b.xhtml"}]
                }
            ]
        }"#;
        assert!(matches!(
            parse_epubcheck_output(json, false),
            EpubCheckStatus::Failed {
                errors: 4,
                warnings: 2,
            }
        ));
    }
}
