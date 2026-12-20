//! Pure-Rust EPUB 3.3 OCF/ZIP packager (`mimetype` uncompressed with zero extra fields,
//! `META-INF/container.xml`, `OEBPS/content.opf`, `OEBPS/nav.xhtml`, `OEBPS/toc.ncx`,
//! theme-neutral CSS, XHTML5 chapters, and stored image assets).

use chrono::Utc;
use image::ImageReader;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{Cursor, Write};
use unspine_core::{AppError, AssetEntry, Block, BookIr, Inline, ReaderProfile, WritingDirection};
use uuid::Uuid;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::css::build_css_bundle;
use crate::render::{
    FootnoteIndex, PageBreakAnchor, RenderTarget, RenderedChapter, TocHeading, escape_xml_attr,
    escape_xml_text, normalize_text_for_epub, render_chapter_internal, render_cover_xhtml,
    sanitize_id,
};

#[derive(Debug, Clone)]
pub struct PackOptions {
    pub profile: ReaderProfile,
    pub emit_page_list: bool,
    pub emit_ncx: bool,
    pub reproducible: bool,
}

impl Default for PackOptions {
    fn default() -> Self {
        Self {
            profile: ReaderProfile::Universal,
            emit_page_list: true,
            emit_ncx: true,
            reproducible: false,
        }
    }
}

struct PreparedChapter {
    manifest_id: String,
    href: String, // relative to OEBPS/, e.g. "text/ch-001.xhtml"
    title: String,
    is_titlepage: bool,
    rendered: RenderedChapter,
}

struct PreparedAsset {
    manifest_id: String,
    href: String, // "images/<filename>"
    media_type: String,
    bytes: Vec<u8>,
    is_cover: bool,
}

/// Pack a `BookIr` + raw asset byte map into a spec-compliant EPUB 3.3 byte vector.
pub fn pack_epub_bytes(
    ir: &BookIr,
    asset_bytes: &HashMap<String, Vec<u8>>,
    opts: &PackOptions,
) -> Result<Vec<u8>, AppError> {
    if ir.chapters.is_empty() {
        return Err(AppError::Epub(
            "cannot package EPUB with zero chapters".into(),
        ));
    }

    // Clone IR so we can safely transcode WebP -> PNG/JPEG and normalize filenames/metadata
    // under Universal/KindleFriendly profiles without mutating caller state.
    let mut pkg_ir = ir.clone();
    let referenced_ids = collect_referenced_asset_ids(&pkg_ir);
    let prepared_assets = prepare_assets(&mut pkg_ir, &referenced_ids, asset_bytes, opts.profile)?;

    let pub_id = resolve_pub_id(&pkg_ir, opts.reproducible);
    let modified_utc = resolve_modified_utc(&pkg_ir, opts.reproducible);
    let lang = pkg_ir.metadata.language.as_bcp47().to_string();

    // Build book-wide footnote definition index BEFORE rendering so cross-chapter
    // footnotes/endnotes emit `ch-NNN.xhtml#fn-...` and dangling refs degrade cleanly.
    let mut footnote_index = FootnoteIndex::default();
    for (idx, chapter) in pkg_ir.chapters.iter().enumerate() {
        let ch_file = format!("ch-{:03}.xhtml", idx + 1);
        let mut used_ids = BTreeSet::new();
        for fn_block in &chapter.footnotes {
            register_footnote_target(fn_block, &ch_file, &mut used_ids, &mut footnote_index);
        }
        for b in &chapter.blocks {
            register_footnote_target(b, &ch_file, &mut used_ids, &mut footnote_index);
        }
    }

    // Pass 1: render all chapters using the exact same single renderer as the Axum preview.
    let mut chapters = Vec::with_capacity(pkg_ir.chapters.len());
    let mut all_page_breaks: Vec<(String, PageBreakAnchor)> = Vec::new();
    let mut used_page_ids = BTreeSet::new();

    for (idx, chapter) in pkg_ir.chapters.iter().enumerate() {
        let num = idx + 1;
        let manifest_id = format!("ch-{num:03}");
        let ch_file = format!("ch-{num:03}.xhtml");
        let href = format!("text/{ch_file}");
        let rendered = render_chapter_internal(
            &pkg_ir,
            chapter,
            RenderTarget::Epub,
            opts.profile,
            "../images",
            true,
            Some(&ch_file),
            Some(&footnote_index),
        );
        for (note_id, ref_id) in &rendered.noteref_first_ids {
            footnote_index
                .backlinks
                .entry(note_id.clone())
                .or_insert_with(|| (ch_file.clone(), ref_id.clone()));
        }
        chapters.push(PreparedChapter {
            manifest_id,
            href,
            title: normalize_text_for_epub(&chapter.title),
            is_titlepage: chapter.is_titlepage,
            rendered,
        });
    }

    // Pass 2: re-render any chapter hosting a footnote/endnote referenced from another chapter
    // so its doc-backlink points to `ch-NNN.xhtml#ref-fn-...` with guaranteed ID parity.
    for (idx, chapter) in pkg_ir.chapters.iter().enumerate() {
        let ch_file = format!("ch-{:03}.xhtml", idx + 1);
        let needs_cross_backlink = chapters[idx].rendered.local_note_ids.iter().any(|nid| {
            footnote_index
                .backlinks
                .get(nid)
                .is_some_and(|(ref_ch, _)| ref_ch != &ch_file)
        });
        if needs_cross_backlink {
            chapters[idx].rendered = render_chapter_internal(
                &pkg_ir,
                chapter,
                RenderTarget::Epub,
                opts.profile,
                "../images",
                true,
                Some(&ch_file),
                Some(&footnote_index),
            );
        }
        let href = chapters[idx].href.clone();
        for pb in &chapters[idx].rendered.page_breaks {
            if used_page_ids.insert((href.clone(), pb.id.clone())) {
                all_page_breaks.push((href.clone(), pb.clone()));
            }
        }
    }

    let cover_asset = pkg_ir
        .metadata
        .cover_asset_id
        .as_deref()
        .and_then(|cid| pkg_ir.find_asset(cid))
        .cloned();
    let cover_xhtml = cover_asset
        .as_ref()
        .map(|a| render_cover_xhtml(&pkg_ir, a, "../images"));

    let css_bundle = build_css_bundle(&pkg_ir, opts.profile);
    let include_page_list = opts.emit_page_list && !all_page_breaks.is_empty();

    let nav_xhtml = build_nav_xhtml(
        &pkg_ir,
        &lang,
        &chapters,
        cover_xhtml.is_some(),
        if include_page_list {
            &all_page_breaks
        } else {
            &[]
        },
    );

    let toc_ncx = if opts.emit_ncx {
        Some(build_toc_ncx(&pub_id, &pkg_ir, &chapters))
    } else {
        None
    };

    let content_opf = build_content_opf(
        &pkg_ir,
        &pub_id,
        &lang,
        &modified_utc,
        &chapters,
        &prepared_assets,
        cover_xhtml.is_some(),
        include_page_list,
        opts.emit_ncx,
    );

    let container_xml = build_container_xml();

    let mut out = Cursor::new(Vec::with_capacity(64 * 1024));
    {
        let mut zip = ZipWriter::new(&mut out);

        // 1. Entry 0: `mimetype` MUST be uncompressed (Stored), exact 20 bytes, NO extra field.
        let mimetype_opts = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Stored)
            .large_file(false);
        zip.start_file("mimetype", mimetype_opts)
            .map_err(|e| AppError::Epub(format!("zip mimetype start failed: {e}")))?;
        zip.write_all(b"application/epub+zip")?;

        let deflated = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .large_file(false);
        let stored = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Stored)
            .large_file(false);

        // 2. META-INF/container.xml
        write_zip_entry(
            &mut zip,
            "META-INF/container.xml",
            deflated,
            container_xml.as_bytes(),
        )?;

        // 3. OEBPS/content.opf, nav.xhtml, optional toc.ncx, CSS
        write_zip_entry(
            &mut zip,
            "OEBPS/content.opf",
            deflated,
            content_opf.as_bytes(),
        )?;
        write_zip_entry(&mut zip, "OEBPS/nav.xhtml", deflated, nav_xhtml.as_bytes())?;
        if let Some(ncx) = &toc_ncx {
            write_zip_entry(&mut zip, "OEBPS/toc.ncx", deflated, ncx.as_bytes())?;
        }
        write_zip_entry(
            &mut zip,
            "OEBPS/styles/unspine.css",
            deflated,
            css_bundle.as_bytes(),
        )?;

        // 4. Optional SVG cover page
        if let Some(cx) = &cover_xhtml {
            write_zip_entry(&mut zip, "OEBPS/text/cover.xhtml", deflated, cx.as_bytes())?;
        }

        // 5. Chapters in spine order
        for ch in &chapters {
            let zip_path = format!("OEBPS/{}", ch.href);
            write_zip_entry(&mut zip, &zip_path, deflated, ch.rendered.xhtml.as_bytes())?;
        }

        // 6. Assets (already compressed JPEG/PNG stored without double-compression)
        for asset in &prepared_assets {
            let zip_path = format!("OEBPS/{}", asset.href);
            write_zip_entry(&mut zip, &zip_path, stored, &asset.bytes)?;
        }

        zip.finish()
            .map_err(|e| AppError::Epub(format!("zip finish failed: {e}")))?;
    }

    let bytes = out.into_inner();
    assert_ocf_mimetype_header(&bytes)?;
    Ok(bytes)
}

fn write_zip_entry<W: Write + std::io::Seek>(
    zip: &mut ZipWriter<W>,
    path: &str,
    opts: SimpleFileOptions,
    data: &[u8],
) -> Result<(), AppError> {
    zip.start_file(path, opts)
        .map_err(|e| AppError::Epub(format!("zip start '{path}' failed: {e}")))?;
    zip.write_all(data)?;
    Ok(())
}

/// Binary sanity guard on entry 0 local file header per OCF 3.3 §4.2.
fn assert_ocf_mimetype_header(buf: &[u8]) -> Result<(), AppError> {
    if buf.len() < 58 || &buf[0..4] != b"PK\x03\x04" {
        return Err(AppError::Epub(
            "invalid ZIP local header for mimetype".into(),
        ));
    }
    let method = u16::from_le_bytes([buf[8], buf[9]]);
    let name_len = u16::from_le_bytes([buf[26], buf[27]]);
    let extra_len = u16::from_le_bytes([buf[28], buf[29]]);
    if method != 0 {
        return Err(AppError::Epub(format!(
            "OCF violation: mimetype compression method {method} != 0 (Stored)"
        )));
    }
    if name_len != 8 || &buf[30..38] != b"mimetype" {
        return Err(AppError::Epub(
            "OCF violation: first entry is not 'mimetype'".into(),
        ));
    }
    if extra_len != 0 {
        return Err(AppError::Epub(format!(
            "OCF violation: mimetype local header extra_field_len={extra_len} (must be 0)"
        )));
    }
    if &buf[38..58] != b"application/epub+zip" {
        return Err(AppError::Epub(
            "OCF violation: mimetype payload != 'application/epub+zip'".into(),
        ));
    }
    Ok(())
}

fn alloc_unique_id(used: &mut BTreeSet<String>, raw: &str, fallback: &str) -> String {
    let base = sanitize_id(raw, fallback);
    if used.insert(base.clone()) {
        return base;
    }
    let mut n = 2usize;
    loop {
        let candidate = format!("{base}-{n}");
        if used.insert(candidate.clone()) {
            return candidate;
        }
        n += 1;
    }
}

fn register_footnote_target(
    block: &Block,
    ch_file: &str,
    used_ids: &mut BTreeSet<String>,
    index: &mut FootnoteIndex,
) {
    match block {
        Block::FootnoteDef { note_id, .. } => {
            if !index.targets.contains_key(note_id) {
                let dom_id = alloc_unique_id(used_ids, &format!("fn-{note_id}"), "fn-note");
                index
                    .targets
                    .insert(note_id.clone(), (ch_file.to_string(), dom_id));
            }
        }
        Block::Blockquote { blocks, .. } | Block::Callout { blocks, .. } => {
            for b in blocks {
                register_footnote_target(b, ch_file, used_ids, index);
            }
        }
        _ => {}
    }
}

fn collect_referenced_asset_ids(ir: &BookIr) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    if let Some(cover_id) = &ir.metadata.cover_asset_id {
        ids.insert(cover_id.clone());
    }
    for ch in &ir.chapters {
        for b in ch.blocks.iter().chain(ch.footnotes.iter()) {
            collect_block_assets(b, &mut ids);
        }
    }
    ids
}

fn collect_block_assets(block: &Block, ids: &mut BTreeSet<String>) {
    match block {
        Block::Heading { content, .. }
        | Block::Paragraph { content, .. }
        | Block::FootnoteDef { content, .. } => {
            for inl in content {
                collect_inline_assets(inl, ids);
            }
        }
        Block::List { items, .. } => {
            for item in items {
                for inl in item {
                    collect_inline_assets(inl, ids);
                }
            }
        }
        Block::Blockquote { blocks, .. } | Block::Callout { blocks, .. } => {
            for b in blocks {
                collect_block_assets(b, ids);
            }
        }
        Block::Table {
            caption,
            headers,
            rows,
            fallback_asset_id,
            ..
        } => {
            if let Some(cap) = caption {
                for inl in cap {
                    collect_inline_assets(inl, ids);
                }
            }
            if let Some(fid) = fallback_asset_id {
                ids.insert(fid.clone());
            }
            for r in headers.iter().chain(rows.iter()) {
                for c in &r.cells {
                    for inl in &c.content {
                        collect_inline_assets(inl, ids);
                    }
                }
            }
        }
        Block::Figure {
            asset_id, caption, ..
        } => {
            ids.insert(asset_id.clone());
            if let Some(cap) = caption {
                for inl in cap {
                    collect_inline_assets(inl, ids);
                }
            }
        }
        Block::Equation {
            fallback_asset_id: Some(fid),
            ..
        } => {
            ids.insert(fid.clone());
        }
        Block::Equation { .. }
        | Block::CodeBlock { .. }
        | Block::ThematicBreak { .. }
        | Block::PageBreak { .. } => {}
    }
}

fn collect_inline_assets(inline: &Inline, ids: &mut BTreeSet<String>) {
    match inline {
        Inline::InlineFigure { asset_id, .. } => {
            ids.insert(asset_id.clone());
        }
        Inline::InlineMath {
            fallback_asset_id: Some(fid),
            ..
        } => {
            ids.insert(fid.clone());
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
                collect_inline_assets(c, ids);
            }
        }
        _ => {}
    }
}

fn prepare_assets(
    ir: &mut BookIr,
    referenced_ids: &BTreeSet<String>,
    asset_bytes: &HashMap<String, Vec<u8>>,
    profile: ReaderProfile,
) -> Result<Vec<PreparedAsset>, AppError> {
    let mut prepared_by_href: BTreeMap<String, PreparedAsset> = BTreeMap::new();
    let mut used_filenames: BTreeSet<String> = BTreeSet::new();
    let cover_id = ir.metadata.cover_asset_id.clone();

    let mut idx = 0usize;
    for asset in &mut ir.assets {
        if !referenced_ids.contains(&asset.id) {
            continue;
        }
        let raw_bytes = asset_bytes
            .get(&asset.id)
            .ok_or_else(|| AppError::Epub(format!("missing asset bytes for '{}'", asset.id)))?;
        if raw_bytes.is_empty() {
            return Err(AppError::Epub(format!(
                "empty asset bytes for '{}'",
                asset.id
            )));
        }

        let (bytes, mut media_type) = normalize_asset_bytes(raw_bytes, asset, profile)?;
        if media_type.is_empty() {
            media_type = asset.media_type.clone();
        }
        let ext = ext_for_mime(&media_type);
        let stem = sanitize_id(
            asset
                .filename
                .rsplit_once('.')
                .map(|(s, _)| s)
                .unwrap_or(&asset.filename),
            &format!("img-{}", idx + 1),
        );
        let mut filename = format!("{stem}.{ext}");
        let mut collision = 2usize;
        while !used_filenames.insert(filename.to_ascii_lowercase()) {
            filename = format!("{stem}-{collision}.{ext}");
            collision += 1;
        }

        // Refresh pixel dimensions from actual encoded bytes when possible.
        if let Ok(reader) = ImageReader::new(Cursor::new(&bytes)).with_guessed_format()
            && let Ok((w, h)) = reader.into_dimensions()
        {
            asset.width_px = w;
            asset.height_px = h;
        }
        asset.filename = filename.clone();
        asset.media_type = media_type.clone();

        idx += 1;
        let is_cover = cover_id.as_deref() == Some(asset.id.as_str());
        let manifest_id = if is_cover {
            "cover-img".to_string()
        } else {
            format!("img-{idx:04}")
        };
        let href = format!("images/{filename}");
        prepared_by_href.insert(
            href.clone(),
            PreparedAsset {
                manifest_id,
                href,
                media_type,
                bytes,
                is_cover,
            },
        );
    }

    Ok(prepared_by_href.into_values().collect())
}

fn normalize_asset_bytes(
    raw: &[u8],
    asset: &AssetEntry,
    profile: ReaderProfile,
) -> Result<(Vec<u8>, String), AppError> {
    let detected = detect_mime_from_magic(raw).unwrap_or(asset.media_type.as_str());
    let forbid_webp = matches!(
        profile,
        ReaderProfile::Universal | ReaderProfile::KindleFriendly
    );
    if forbid_webp && detected == "image/webp" {
        let img = ImageReader::new(Cursor::new(raw))
            .with_guessed_format()
            .map_err(|e| AppError::Epub(format!("failed to decode WebP '{}': {e}", asset.id)))?
            .decode()
            .map_err(|e| AppError::Epub(format!("failed to decode WebP '{}': {e}", asset.id)))?;
        let mut png = Cursor::new(Vec::new());
        img.write_to(&mut png, image::ImageFormat::Png)
            .map_err(|e| AppError::Epub(format!("failed to transcode WebP to PNG: {e}")))?;
        return Ok((png.into_inner(), "image/png".to_string()));
    }
    Ok((raw.to_vec(), detected.to_string()))
}

pub(crate) fn detect_mime_from_magic(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(b"\xFF\xD8\xFF") {
        Some("image/jpeg")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        let head = std::str::from_utf8(&bytes[..bytes.len().min(256)]).ok()?;
        let trimmed = head.trim_start();
        if trimmed.starts_with("<svg") || (trimmed.starts_with("<?xml") && head.contains("<svg")) {
            Some("image/svg+xml")
        } else {
            None
        }
    }
}

fn ext_for_mime(mime: &str) -> &'static str {
    match mime {
        "image/jpeg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "image/svg+xml" => "svg",
        _ => "png",
    }
}

fn resolve_pub_id(ir: &BookIr, reproducible: bool) -> String {
    let trimmed = ir.metadata.identifier.trim();
    if !trimmed.is_empty() {
        return trimmed.to_string();
    }
    if reproducible {
        use sha2::{Digest, Sha256};
        let mut h = Sha256::new();
        h.update(ir.metadata.title.as_bytes());
        h.update(ir.metadata.source_filename.as_bytes());
        let digest = h.finalize();
        let hex_str = hex::encode(&digest[..16]);
        format!(
            "urn:uuid:{}-{}-{}-{}-{}",
            &hex_str[0..8],
            &hex_str[8..12],
            &hex_str[12..16],
            &hex_str[16..20],
            &hex_str[20..32]
        )
    } else {
        format!("urn:uuid:{}", Uuid::new_v4())
    }
}

fn resolve_modified_utc(ir: &BookIr, reproducible: bool) -> String {
    let m = ir.metadata.modified_utc.trim();
    if is_valid_dcterms_modified(m) {
        return m.to_string();
    }
    if reproducible {
        "2026-01-01T00:00:00Z".to_string()
    } else {
        Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()
    }
}

pub(crate) fn is_valid_dcterms_modified(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 20
        && b[4] == b'-'
        && b[7] == b'-'
        && b[10] == b'T'
        && b[13] == b':'
        && b[16] == b':'
        && b[19] == b'Z'
        && b.iter()
            .enumerate()
            .all(|(i, c)| matches!(i, 4 | 7 | 10 | 13 | 16 | 19) || c.is_ascii_digit())
}

fn build_container_xml() -> String {
    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
     <container version=\"1.0\" xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\">\n\
       <rootfiles>\n\
         <rootfile full-path=\"OEBPS/content.opf\" media-type=\"application/oebps-package+xml\"/>\n\
       </rootfiles>\n\
     </container>\n"
        .to_string()
}

#[allow(clippy::too_many_arguments)]
fn build_content_opf(
    ir: &BookIr,
    pub_id: &str,
    lang: &str,
    modified_utc: &str,
    chapters: &[PreparedChapter],
    assets: &[PreparedAsset],
    has_cover_page: bool,
    has_page_list: bool,
    emit_ncx: bool,
) -> String {
    let title = normalize_text_for_epub(if ir.metadata.title.trim().is_empty() {
        "Untitled"
    } else {
        &ir.metadata.title
    });
    let mut meta = String::with_capacity(1024);
    meta.push_str(&format!(
        "    <dc:identifier id=\"pub-id\">{}</dc:identifier>\n",
        escape_xml_text(pub_id)
    ));
    meta.push_str(&format!(
        "    <dc:title id=\"title-main\">{}</dc:title>\n\
         \x20   <meta refines=\"#title-main\" property=\"title-type\">main</meta>\n",
        escape_xml_text(&title)
    ));
    if let Some(sub) = ir
        .metadata
        .subtitle
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    {
        meta.push_str(&format!(
            "    <dc:title id=\"title-sub\">{}</dc:title>\n\
             \x20   <meta refines=\"#title-sub\" property=\"title-type\">subtitle</meta>\n",
            escape_xml_text(&normalize_text_for_epub(sub))
        ));
    }
    meta.push_str(&format!(
        "    <dc:language>{}</dc:language>\n",
        escape_xml_text(lang)
    ));
    for (i, author) in ir.metadata.authors.iter().enumerate() {
        if author.trim().is_empty() {
            continue;
        }
        let cid = format!("creator-{}", i + 1);
        meta.push_str(&format!(
            "    <dc:creator id=\"{cid}\">{}</dc:creator>\n\
             \x20   <meta refines=\"#{cid}\" property=\"role\" scheme=\"marc:relators\">aut</meta>\n",
            escape_xml_text(&normalize_text_for_epub(author))
        ));
    }
    meta.push_str(&format!(
        "    <meta property=\"dcterms:modified\">{}</meta>\n",
        escape_xml_text(modified_utc)
    ));
    meta.push_str("    <meta property=\"schema:accessMode\">textual</meta>\n");
    if !assets.is_empty() {
        meta.push_str("    <meta property=\"schema:accessMode\">visual</meta>\n");
    }
    meta.push_str("    <meta property=\"schema:accessModeSufficient\">textual</meta>\n");
    meta.push_str("    <meta property=\"schema:accessibilityFeature\">readingOrder</meta>\n");
    meta.push_str(
        "    <meta property=\"schema:accessibilityFeature\">structuralNavigation</meta>\n",
    );
    meta.push_str("    <meta property=\"schema:accessibilityFeature\">tableOfContents</meta>\n");
    if has_page_list {
        meta.push_str(
            "    <meta property=\"schema:accessibilityFeature\">pageBreakMarkers</meta>\n",
        );
        meta.push_str("    <meta property=\"pageBreakSource\">none</meta>\n");
    }
    meta.push_str("    <meta property=\"schema:accessibilityHazard\">none</meta>\n");
    if ir.metadata.writing_direction == WritingDirection::VerticalRl {
        meta.push_str("    <meta name=\"primary-writing-mode\" content=\"vertical-rl\"/>\n");
    }
    if has_cover_page {
        meta.push_str("    <meta name=\"cover\" content=\"cover-img\"/>\n");
    }

    let mut manifest = String::with_capacity(1024);
    manifest.push_str(
        "    <item id=\"nav\" href=\"nav.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/>\n",
    );
    if emit_ncx {
        manifest.push_str(
            "    <item id=\"ncx\" href=\"toc.ncx\" media-type=\"application/x-dtbncx+xml\"/>\n",
        );
    }
    manifest.push_str(
        "    <item id=\"style-main\" href=\"styles/unspine.css\" media-type=\"text/css\"/>\n",
    );
    if has_cover_page {
        manifest.push_str(
            "    <item id=\"cover-page\" href=\"text/cover.xhtml\" media-type=\"application/xhtml+xml\" properties=\"svg\"/>\n",
        );
    }
    for ch in chapters {
        let mut props = Vec::new();
        if ch.rendered.has_svg {
            props.push("svg");
        }
        if ch.rendered.has_mathml {
            props.push("mathml");
        }
        let prop_attr = if props.is_empty() {
            String::new()
        } else {
            format!(" properties=\"{}\"", props.join(" "))
        };
        manifest.push_str(&format!(
            "    <item id=\"{}\" href=\"{}\" media-type=\"application/xhtml+xml\"{prop_attr}/>\n",
            ch.manifest_id, ch.href
        ));
    }
    for asset in assets {
        let prop_attr = if asset.is_cover {
            " properties=\"cover-image\""
        } else {
            ""
        };
        manifest.push_str(&format!(
            "    <item id=\"{}\" href=\"{}\" media-type=\"{}\"{prop_attr}/>\n",
            asset.manifest_id,
            escape_xml_attr(&asset.href),
            escape_xml_attr(&asset.media_type),
        ));
    }

    let is_rtl_lang =
        lang.eq_ignore_ascii_case("ar") || lang.to_ascii_lowercase().starts_with("ar-");
    let ppd = if is_rtl_lang
        || matches!(
            ir.metadata.writing_direction,
            WritingDirection::RtlHorizontal | WritingDirection::VerticalRl
        ) {
        "rtl"
    } else {
        "ltr"
    };
    let toc_attr = if emit_ncx { " toc=\"ncx\"" } else { "" };
    let mut spine = String::with_capacity(512);
    if has_cover_page {
        spine.push_str("    <itemref idref=\"cover-page\" linear=\"yes\"/>\n");
    }
    for ch in chapters {
        spine.push_str(&format!("    <itemref idref=\"{}\"/>\n", ch.manifest_id));
    }

    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" xml:lang=\"{lang_esc}\" unique-identifier=\"pub-id\">\n\
         \x20 <metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n\
         {meta}\
         \x20 </metadata>\n\
         \x20 <manifest>\n\
         {manifest}\
         \x20 </manifest>\n\
         \x20 <spine{toc_attr} page-progression-direction=\"{ppd}\">\n\
         {spine}\
         \x20 </spine>\n\
         </package>\n",
        lang_esc = escape_xml_attr(lang),
    )
}

fn has_leading_numbering(s: &str) -> bool {
    let t = s.trim_start();
    t.starts_with(|c: char| c.is_ascii_digit())
        || t.starts_with('第')
        || t.to_ascii_lowercase().starts_with("ch")
}

fn is_cjk_hangul_or_kana(c: char) -> bool {
    matches!(
        c as u32,
        0x3040..=0x30FF
            | 0x31F0..=0x31FF
            | 0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xAC00..=0xD7AF
            | 0xF900..=0xFAFF
    )
}

fn is_valid_toc_subheading(raw: &str) -> bool {
    let s = raw.trim();
    if s.is_empty() {
        return false;
    }
    let char_len = s.chars().count();
    if char_len > 120 {
        return false;
    }
    // Reject pure numbers/punctuation (require at least one non-digit alphanumeric letter/ideograph).
    if !s
        .chars()
        .any(|c| c.is_alphanumeric() && !c.is_ascii_digit())
    {
        return false;
    }
    // Reject sentence-like lines ending in terminal punctuation.
    if s.ends_with(['.', '。', '?', '!', '？', '！', '\u{FF0E}', '\u{FF61}']) {
        return false;
    }
    // Reject table-header-like fragments (`<= 3` chars without chapter numbering, or pipe/tab rows),
    // while allowing genuine 2–3 char CJK/Korean section headings (`초 록`, `서 론`, `引言`, `結論`).
    if s.contains(" | ") || s.chars().filter(|&c| c == '|' || c == '\t').count() >= 2 {
        return false;
    }
    let cjk_letters = s.chars().filter(|&c| is_cjk_hangul_or_kana(c)).count();
    if char_len <= 3 && !has_leading_numbering(s) && cjk_letters < 2 {
        return false;
    }
    true
}

fn norm_toc_title(s: &str) -> String {
    let trimmed = s.trim();
    // Strip leading section numbering such as "1 ", "2.1 ", "1. ", "A. " for duplicate checks.
    let without_num = trimmed
        .trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ')' || c == ' ')
        .trim();
    let base = if without_num.is_empty() {
        trimmed
    } else {
        without_num
    };
    base.chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

fn build_nav_xhtml(
    ir: &BookIr,
    lang: &str,
    chapters: &[PreparedChapter],
    has_cover_page: bool,
    page_breaks: &[(String, PageBreakAnchor)],
) -> String {
    let book_title = normalize_text_for_epub(&ir.metadata.title);
    let toc_heading = match ir.metadata.language {
        unspine_core::LangTag::Ko => "목차",
        unspine_core::LangTag::Ja => "目次",
        unspine_core::LangTag::ZhHans => "目录",
        unspine_core::LangTag::ZhHant => "目錄",
        _ => "Table of Contents",
    };

    let has_non_titlepage = chapters.iter().any(|c| !c.is_titlepage);

    let mut toc_items = String::with_capacity(1024);
    for ch in chapters {
        if has_non_titlepage && ch.is_titlepage {
            continue;
        }
        let label = if ch.title.trim().is_empty() {
            ch.manifest_id.as_str()
        } else {
            ch.title.as_str()
        };
        let norm_parent = norm_toc_title(label);
        toc_items.push_str(&format!(
            "        <li><a href=\"{}\">{}</a>",
            escape_xml_attr(&ch.href),
            escape_xml_text(label),
        ));
        let mut seen_sub: BTreeSet<String> = BTreeSet::new();
        let mut last_sub_norm: Option<String> = None;
        let sub_headings: Vec<&TocHeading> = ch
            .rendered
            .headings
            .iter()
            .filter(|h| {
                if !(2..=3).contains(&h.level) || !is_valid_toc_subheading(&h.title) {
                    return false;
                }
                if h.level == 3 && h.title.trim().ends_with([':', '：']) {
                    return false;
                }
                let nh = norm_toc_title(&h.title);
                if nh.is_empty() || nh == norm_parent {
                    return false;
                }
                if last_sub_norm.as_deref() == Some(nh.as_str()) {
                    return false;
                }
                let inserted = seen_sub.insert(nh.clone());
                if inserted {
                    last_sub_norm = Some(nh);
                }
                inserted
            })
            .collect();

        // Emit proper W3C EPUB 3.3 3-level nested `<ol>` (`H1 -> ol -> H2 -> ol -> H3`).
        let mut l2_groups: Vec<(&TocHeading, Vec<&TocHeading>)> = Vec::new();
        for sh in sub_headings {
            if sh.level == 3 {
                if let Some((_, children)) = l2_groups.last_mut() {
                    children.push(sh);
                } else {
                    // Orphan H3 before any H2 stays at L2 so `<ol>` nesting remains valid.
                    l2_groups.push((sh, Vec::new()));
                }
            } else {
                l2_groups.push((sh, Vec::new()));
            }
        }

        if !l2_groups.is_empty() {
            toc_items.push_str("\n          <ol>\n");
            for (h2, h3s) in l2_groups {
                toc_items.push_str(&format!(
                    "            <li><a href=\"{}#{}\">{}</a>",
                    escape_xml_attr(&ch.href),
                    escape_xml_attr(&h2.id),
                    escape_xml_text(&h2.title),
                ));
                if !h3s.is_empty() {
                    toc_items.push_str("\n              <ol>\n");
                    for h3 in h3s {
                        toc_items.push_str(&format!(
                            "                <li><a href=\"{}#{}\">{}</a></li>\n",
                            escape_xml_attr(&ch.href),
                            escape_xml_attr(&h3.id),
                            escape_xml_text(&h3.title),
                        ));
                    }
                    toc_items.push_str("              </ol>\n            </li>\n");
                } else {
                    toc_items.push_str("</li>\n");
                }
            }
            toc_items.push_str("          </ol>\n        </li>\n");
        } else {
            toc_items.push_str("</li>\n");
        }
    }

    // Landmarks must reference spine resources only (RSC-011 in EPUBCheck 5.x).
    let mut landmarks = String::with_capacity(256);
    if has_cover_page {
        landmarks.push_str(
            "        <li><a epub:type=\"cover\" href=\"text/cover.xhtml\">Cover</a></li>\n",
        );
    }
    if let Some(tp) = chapters.iter().find(|c| c.is_titlepage) {
        landmarks.push_str(&format!(
            "        <li><a epub:type=\"titlepage\" href=\"{}\">Title Page</a></li>\n",
            escape_xml_attr(&tp.href)
        ));
    }
    if let Some(first_body) = chapters
        .iter()
        .find(|c| !c.is_titlepage)
        .or_else(|| chapters.first())
    {
        landmarks.push_str(&format!(
            "        <li><a epub:type=\"bodymatter\" href=\"{}\">Start</a></li>\n",
            escape_xml_attr(&first_body.href)
        ));
    }

    let page_list_nav = if page_breaks.is_empty() {
        String::new()
    } else {
        let mut items = String::with_capacity(page_breaks.len() * 64);
        for (href, pb) in page_breaks {
            items.push_str(&format!(
                "        <li><a href=\"{href}#{}\">{}</a></li>\n",
                escape_xml_attr(&pb.id),
                escape_xml_text(&pb.label),
            ));
        }
        format!(
            "    <nav epub:type=\"page-list\" role=\"doc-pagelist\" hidden=\"\">\n\
             \x20     <ol>\n\
             {items}\
             \x20     </ol>\n\
             \x20   </nav>\n"
        )
    };

    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE html>\n\
         <html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\" xml:lang=\"{lang_esc}\" lang=\"{lang_esc}\">\n\
         <head>\n\
           <meta charset=\"utf-8\"/>\n\
           <title>{title_esc}</title>\n\
           <link rel=\"stylesheet\" type=\"text/css\" href=\"styles/unspine.css\"/>\n\
         </head>\n\
         <body>\n\
           <nav id=\"toc\" epub:type=\"toc\" role=\"doc-toc\">\n\
             <h1 id=\"toc-heading\">{toc_heading_esc}</h1>\n\
             <ol>\n\
         {toc_items}\
             </ol>\n\
           </nav>\n\
           <nav epub:type=\"landmarks\" role=\"navigation\" hidden=\"\">\n\
             <ol>\n\
         {landmarks}\
             </ol>\n\
           </nav>\n\
         {page_list_nav}\
         </body>\n\
         </html>\n",
        lang_esc = escape_xml_attr(lang),
        title_esc = escape_xml_text(&book_title),
        toc_heading_esc = escape_xml_text(toc_heading),
    )
}

fn build_toc_ncx(pub_id: &str, ir: &BookIr, chapters: &[PreparedChapter]) -> String {
    let title = normalize_text_for_epub(&ir.metadata.title);
    let mut nav_points = String::with_capacity(1024);
    let mut order = 0usize;

    let has_non_titlepage = chapters.iter().any(|c| !c.is_titlepage);
    for ch in chapters {
        if has_non_titlepage && ch.is_titlepage {
            continue;
        }
        order += 1;
        let label = if ch.title.trim().is_empty() {
            ch.manifest_id.as_str()
        } else {
            ch.title.as_str()
        };
        nav_points.push_str(&format!(
            "    <navPoint id=\"np-{order}\" playOrder=\"{order}\">\n\
             \x20     <navLabel><text>{}</text></navLabel>\n\
             \x20     <content src=\"{}\"/>\n\
             \x20   </navPoint>\n",
            escape_xml_text(label),
            escape_xml_attr(&ch.href),
        ));
    }

    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <ncx xmlns=\"http://www.daisy.org/z3986/2005/ncx/\" version=\"2005-1\">\n\
         \x20 <head>\n\
         \x20   <meta name=\"dtb:uid\" content=\"{}\"/>\n\
         \x20   <meta name=\"dtb:depth\" content=\"1\"/>\n\
         \x20   <meta name=\"dtb:totalPageCount\" content=\"0\"/>\n\
         \x20   <meta name=\"dtb:maxPageNumber\" content=\"0\"/>\n\
         \x20 </head>\n\
         \x20 <docTitle><text>{}</text></docTitle>\n\
         \x20 <navMap>\n\
         {nav_points}\
         \x20 </navMap>\n\
         </ncx>\n",
        escape_xml_attr(pub_id),
        escape_xml_text(&title),
    )
}
