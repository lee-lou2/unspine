//! Single-renderer `BookIr -> XHTML5` chapter renderer for both Axum Preview and EPUB 3.3 export.

use std::collections::{HashMap, HashSet};
use unicode_normalization::UnicodeNormalization;
use unspine_core::{
    AssetEntry, Block, BookIr, CalloutKind, Chapter, DarkModeHint, FigurePlacement, Inline,
    NoteKind, ReaderProfile, TableRenderMode, TableRow, WritingDirection,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderTarget {
    Preview,
    Epub,
}

/// Collected TOC entry extracted from a chapter during rendering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TocHeading {
    pub id: String,
    pub level: u8,
    pub title: String,
}

/// Collected pagebreak anchor extracted from a chapter during rendering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageBreakAnchor {
    pub id: String,
    pub original_page: u32,
    pub label: String,
}

/// Internal render result capturing both XHTML and extracted structural indices so
/// `pack.rs` gets guaranteed 1:1 ID parity for `nav.xhtml`, `toc.ncx`, and cross-chapter footnotes.
pub(crate) struct RenderedChapter {
    pub xhtml: String,
    pub headings: Vec<TocHeading>,
    pub page_breaks: Vec<PageBreakAnchor>,
    pub has_svg: bool,
    pub has_mathml: bool,
    pub noteref_first_ids: HashMap<String, String>,
    pub local_note_ids: HashSet<String>,
}

/// Cross-chapter footnote lookup table:
/// - `targets`: maps `note_id` -> `(chapter_filename /* e.g. "ch-002.xhtml" */, dom_id)`.
/// - `backlinks`: maps `note_id` -> `(ref_chapter_filename, ref_dom_id)` for first resolved `NoteRef`.
#[derive(Debug, Default)]
pub(crate) struct FootnoteIndex {
    pub targets: HashMap<String, (String, String)>,
    pub backlinks: HashMap<String, (String, String)>,
}

struct RenderCtx<'a> {
    ir: &'a BookIr,
    target: RenderTarget,
    profile: ReaderProfile,
    asset_url_prefix: &'a str,
    emit_ruby_rb: bool,
    current_chapter_file: Option<&'a str>,
    footnote_index: Option<&'a FootnoteIndex>,
    used_ids: HashSet<String>,
    /// Maps normalized `note_id` -> emitted backlink `ref-*` element ID (first occurrence).
    noteref_first_ids: HashMap<String, String>,
    /// Maps normalized `note_id` -> emitted `<aside id="...">` DOM ID.
    note_dom_ids: HashMap<String, String>,
    /// Maps `(chapter_file, dom_id)` presence cache when resolving explicit `#frag` / `ch-NNN.xhtml#frag` hrefs.
    deferred_footnotes: Vec<Block>,
    headings: Vec<TocHeading>,
    page_breaks: Vec<PageBreakAnchor>,
    has_svg: bool,
    has_mathml: bool,
}

impl<'a> RenderCtx<'a> {
    fn new(
        ir: &'a BookIr,
        target: RenderTarget,
        profile: ReaderProfile,
        asset_url_prefix: &'a str,
    ) -> Self {
        Self {
            ir,
            target,
            profile,
            asset_url_prefix,
            emit_ruby_rb: true,
            current_chapter_file: None,
            footnote_index: None,
            used_ids: HashSet::new(),
            noteref_first_ids: HashMap::new(),
            note_dom_ids: HashMap::new(),
            deferred_footnotes: Vec::new(),
            headings: Vec::new(),
            page_breaks: Vec::new(),
            has_svg: false,
            has_mathml: false,
        }
    }

    fn alloc_id(&mut self, raw: &str, fallback: &str) -> String {
        let base = sanitize_id(raw, fallback);
        if self.used_ids.insert(base.clone()) {
            return base;
        }
        let mut n = 2usize;
        loop {
            let candidate = format!("{base}-{n}");
            if self.used_ids.insert(candidate.clone()) {
                return candidate;
            }
            n += 1;
        }
    }

    fn note_dom_id(&mut self, note_id: &str) -> String {
        if let Some(existing) = self.note_dom_ids.get(note_id) {
            return existing.clone();
        }
        let id = self.alloc_id(&format!("fn-{note_id}"), "fn-note");
        self.note_dom_ids.insert(note_id.to_string(), id.clone());
        id
    }

    fn preview_attrs(&self, page: u32, block_id: &str) -> String {
        if self.target == RenderTarget::Preview {
            format!(
                " data-page=\"{page}\" data-block-id=\"{}\"",
                escape_xml_attr(block_id)
            )
        } else {
            String::new()
        }
    }

    fn asset_src(&self, asset: &AssetEntry) -> String {
        join_asset_url(self.asset_url_prefix, &asset.filename)
    }

    fn img_class_for_hint(hint: DarkModeHint) -> Option<&'static str> {
        match hint {
            DarkModeHint::NaturalPhoto => None,
            DarkModeHint::AddLightPlate => Some("dark-plate"),
            DarkModeHint::LineArtInvert => Some("dark-invert"),
        }
    }
}

/// Render a full chapter as valid EPUB 3.3 XHTML5 (or preview XHTML with sync hooks).
pub fn render_chapter_xhtml(
    ir: &BookIr,
    chapter: &Chapter,
    target: RenderTarget,
    profile: ReaderProfile,
    asset_url_prefix: &str,
) -> String {
    render_chapter_internal(
        ir,
        chapter,
        target,
        profile,
        asset_url_prefix,
        true,
        None,
        None,
    )
    .xhtml
}

/// Render a slice of blocks as an XHTML fragment (used for live streaming page preview).
pub fn render_blocks_fragment(
    blocks: &[Block],
    ir: &BookIr,
    target: RenderTarget,
    profile: ReaderProfile,
    asset_url_prefix: &str,
) -> String {
    let mut ctx = RenderCtx::new(ir, target, profile, asset_url_prefix);
    let mut body = String::new();
    for block in blocks {
        render_block(&mut ctx, block, &mut body, false);
    }
    if !ctx.deferred_footnotes.is_empty() {
        let notes = std::mem::take(&mut ctx.deferred_footnotes);
        render_footnotes_section(&mut ctx, &notes, &mut body);
    }
    body
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_chapter_internal(
    ir: &BookIr,
    chapter: &Chapter,
    target: RenderTarget,
    profile: ReaderProfile,
    asset_url_prefix: &str,
    emit_ruby_rb: bool,
    current_chapter_file: Option<&str>,
    footnote_index: Option<&FootnoteIndex>,
) -> RenderedChapter {
    let mut ctx = RenderCtx::new(ir, target, profile, asset_url_prefix);
    ctx.emit_ruby_rb = emit_ruby_rb;
    ctx.current_chapter_file = current_chapter_file;
    ctx.footnote_index = footnote_index;

    let lang = chapter
        .language
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| ir.metadata.language.as_bcp47());
    let dir = chapter
        .writing_direction
        .unwrap_or(ir.metadata.writing_direction);

    // Pre-register chapter footnote definitions so `noteref` hrefs resolve deterministically.
    for fn_block in &chapter.footnotes {
        if let Block::FootnoteDef { note_id, .. } = fn_block {
            ctx.note_dom_id(note_id);
        }
    }
    for b in &chapter.blocks {
        preregister_footnotes(&mut ctx, b);
    }

    let mut body = String::with_capacity(4096);
    for block in &chapter.blocks {
        render_block(&mut ctx, block, &mut body, false);
    }

    // Emit chapter footnotes + any FootnoteDef blocks collected inline from chapter.blocks.
    let mut all_notes = Vec::with_capacity(chapter.footnotes.len() + ctx.deferred_footnotes.len());
    let mut seen_note_ids = HashSet::new();
    for note in std::mem::take(&mut ctx.deferred_footnotes)
        .into_iter()
        .chain(chapter.footnotes.iter().cloned())
    {
        if let Block::FootnoteDef {
            ref note_id,
            note_kind,
            ..
        } = note
        {
            if note_kind == NoteKind::Marginalia {
                render_marginalia(&mut ctx, &note, &mut body);
            } else if seen_note_ids.insert(note_id.clone()) {
                all_notes.push(note);
            }
        }
    }
    if !all_notes.is_empty() {
        render_footnotes_section(&mut ctx, &all_notes, &mut body);
    }

    let is_arabic = lang.eq_ignore_ascii_case("ar") || lang.to_ascii_lowercase().starts_with("ar-");
    let html_dir = if dir == WritingDirection::RtlHorizontal
        || (dir != WritingDirection::VerticalRl && is_arabic)
    {
        " dir=\"rtl\""
    } else {
        ""
    };
    let html_class = if dir == WritingDirection::VerticalRl {
        " class=\"vertical-rl\""
    } else {
        ""
    };
    let body_class = if dir == WritingDirection::VerticalRl {
        " class=\"vertical-rl\""
    } else {
        ""
    };
    let stylesheet_link = if target == RenderTarget::Epub {
        "\n    <link rel=\"stylesheet\" type=\"text/css\" href=\"../styles/unspine.css\"/>"
    } else {
        ""
    };
    let title_clean = normalize_text_for_epub(&chapter.title);
    let section_epub_type = if chapter.is_titlepage {
        "frontmatter titlepage"
    } else {
        "bodymatter chapter"
    };

    let xhtml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE html>\n\
         <html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\" xml:lang=\"{lang_esc}\" lang=\"{lang_esc}\"{html_dir}{html_class}>\n\
         <head>\n\
           <meta charset=\"utf-8\"/>\n\
           <title>{title_esc}</title>{stylesheet_link}\n\
         </head>\n\
         <body{body_class}>\n\
           <section epub:type=\"{section_epub_type}\">\n\
         {body}\
           </section>\n\
         </body>\n\
         </html>\n",
        lang_esc = escape_xml_attr(lang),
        title_esc = escape_xml_text(&title_clean),
    );

    let local_note_ids: HashSet<String> = ctx.note_dom_ids.keys().cloned().collect();
    RenderedChapter {
        xhtml,
        headings: ctx.headings,
        page_breaks: ctx.page_breaks,
        has_svg: ctx.has_svg,
        has_mathml: ctx.has_mathml,
        noteref_first_ids: ctx.noteref_first_ids,
        local_note_ids,
    }
}

/// Render a Kindle-safe responsive SVG cover page (`OEBPS/text/cover.xhtml`).
pub(crate) fn render_cover_xhtml(
    ir: &BookIr,
    cover: &AssetEntry,
    asset_url_prefix: &str,
) -> String {
    let lang = ir.metadata.language.as_bcp47();
    let title = normalize_text_for_epub(&ir.metadata.title);
    let w = cover.width_px.max(1);
    let h = cover.height_px.max(1);
    let href = join_asset_url(asset_url_prefix, &cover.filename);
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE html>\n\
         <html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\" xml:lang=\"{lang_esc}\" lang=\"{lang_esc}\">\n\
         <head>\n\
           <meta charset=\"utf-8\"/>\n\
           <title>{title_esc}</title>\n\
           <link rel=\"stylesheet\" type=\"text/css\" href=\"../styles/unspine.css\"/>\n\
         </head>\n\
         <body epub:type=\"cover\">\n\
           <section>\n\
             <svg class=\"cover-svg\" role=\"img\" aria-label=\"{title_attr}\" xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" version=\"1.1\" width=\"100%\" height=\"100%\" viewBox=\"0 0 {w} {h}\" preserveAspectRatio=\"xMidYMid meet\">\n\
               <image width=\"{w}\" height=\"{h}\" xlink:href=\"{href_esc}\"/>\n\
             </svg>\n\
           </section>\n\
         </body>\n\
         </html>\n",
        lang_esc = escape_xml_attr(lang),
        title_esc = escape_xml_text(&title),
        title_attr = escape_xml_attr(&title),
        href_esc = escape_xml_attr(&href),
    )
}

fn preregister_footnotes(ctx: &mut RenderCtx<'_>, block: &Block) {
    match block {
        Block::FootnoteDef { note_id, .. } => {
            ctx.note_dom_id(note_id);
        }
        Block::Blockquote { blocks, .. } | Block::Callout { blocks, .. } => {
            for b in blocks {
                preregister_footnotes(ctx, b);
            }
        }
        _ => {}
    }
}

fn render_block(ctx: &mut RenderCtx<'_>, block: &Block, out: &mut String, inside_aside: bool) {
    match block {
        Block::Heading {
            id,
            level,
            content,
            source_page,
            ..
        } => {
            let lv = (*level).clamp(1, 6);
            let dom_id = ctx.alloc_id(id, "heading");
            let pattrs = ctx.preview_attrs(*source_page, id);
            let title_plain = normalize_text_for_epub(
                &content.iter().map(Inline::plain_text).collect::<String>(),
            );
            ctx.headings.push(TocHeading {
                id: dom_id.clone(),
                level: lv,
                title: title_plain.trim().to_string(),
            });
            out.push_str(&format!("<h{lv} id=\"{dom_id}\"{pattrs}>"));
            render_inlines(ctx, content, out);
            out.push_str(&format!("</h{lv}>\n"));
        }
        Block::Paragraph {
            id,
            content,
            source_page,
            ..
        } => {
            let dom_id = ctx.alloc_id(id, "p");
            let pattrs = ctx.preview_attrs(*source_page, id);
            out.push_str(&format!("<p id=\"{dom_id}\" class=\"prose\"{pattrs}>"));
            render_inlines(ctx, content, out);
            out.push_str("</p>\n");
        }
        Block::List {
            id,
            ordered,
            items,
            source_page,
            ..
        } => {
            let tag = if *ordered { "ol" } else { "ul" };
            let dom_id = ctx.alloc_id(id, "list");
            let pattrs = ctx.preview_attrs(*source_page, id);
            out.push_str(&format!("<{tag} id=\"{dom_id}\"{pattrs}>\n"));
            for item in items {
                out.push_str("  <li>");
                render_inlines(ctx, item, out);
                out.push_str("</li>\n");
            }
            out.push_str(&format!("</{tag}>\n"));
        }
        Block::Blockquote {
            id,
            blocks,
            source_page,
        } => {
            let dom_id = ctx.alloc_id(id, "bq");
            let pattrs = ctx.preview_attrs(*source_page, id);
            out.push_str(&format!("<blockquote id=\"{dom_id}\"{pattrs}>\n"));
            for b in blocks {
                render_block(ctx, b, out, inside_aside);
            }
            out.push_str("</blockquote>\n");
        }
        Block::CodeBlock {
            id,
            language,
            code,
            source_page,
        } => {
            let dom_id = ctx.alloc_id(id, "code");
            let pattrs = ctx.preview_attrs(*source_page, id);
            let clean_code = normalize_text_for_epub(code);
            let class_attr = language
                .as_deref()
                .map(|l| sanitize_id(l, "text"))
                .filter(|l| !l.is_empty())
                .map(|l| format!(" class=\"language-{l}\""))
                .unwrap_or_default();
            out.push_str(&format!(
                "<pre id=\"{dom_id}\"{pattrs}><code{class_attr}>{}</code></pre>\n",
                escape_xml_text(&clean_code)
            ));
        }
        Block::Table {
            id,
            caption,
            headers,
            rows,
            render_mode,
            fallback_asset_id,
            source_page,
            ..
        } => {
            render_table(
                ctx,
                id,
                caption.as_deref(),
                headers,
                rows,
                *render_mode,
                fallback_asset_id.as_deref(),
                *source_page,
                out,
            );
        }
        Block::Figure {
            id,
            asset_id,
            alt,
            caption,
            placement,
            source_page,
            ..
        } => {
            render_figure(
                ctx,
                id,
                asset_id,
                alt,
                caption.as_deref(),
                *placement,
                *source_page,
                out,
            );
        }
        Block::Equation {
            id,
            latex,
            label,
            fallback_asset_id,
            source_page,
            ..
        } => {
            render_equation(
                ctx,
                id,
                latex,
                label.as_deref(),
                fallback_asset_id.as_deref(),
                *source_page,
                out,
            );
        }
        Block::Callout {
            id,
            callout_kind,
            title,
            blocks,
            source_page,
        } => {
            let dom_id = ctx.alloc_id(id, "callout");
            let pattrs = ctx.preview_attrs(*source_page, id);
            let (css_class, epub_type, aria_role) = match callout_kind {
                CalloutKind::Note => ("callout callout-note", "sidebar", Some("note")),
                CalloutKind::Tip => ("callout callout-tip", "tip", Some("note")),
                CalloutKind::Warning => ("callout callout-warning", "warning", Some("note")),
                CalloutKind::Sidebar => {
                    ("callout callout-sidebar", "sidebar", Some("complementary"))
                }
                CalloutKind::PullQuote => ("callout callout-pull-quote", "pullquote", None),
            };
            let role_attr = aria_role
                .map(|r| format!(" role=\"{r}\""))
                .unwrap_or_default();
            out.push_str(&format!(
                "<aside id=\"{dom_id}\" class=\"{css_class}\" epub:type=\"{epub_type}\"{role_attr}{pattrs}>\n"
            ));
            if let Some(t) = title.as_deref().filter(|s| !s.trim().is_empty()) {
                let clean_t = normalize_text_for_epub(t);
                out.push_str(&format!(
                    "  <p class=\"callout-title\">{}</p>\n",
                    escape_xml_text(&clean_t)
                ));
            }
            for b in blocks {
                render_block(ctx, b, out, true);
            }
            out.push_str("</aside>\n");
        }
        Block::FootnoteDef { note_kind, .. } => {
            if *note_kind == NoteKind::Marginalia && !inside_aside {
                render_marginalia(ctx, block, out);
            } else {
                // Always defer footnotes to chapter-end <section class="footnotes"> so
                // <aside epub:type="footnote"> is never nested inside <p> or interrupts prose.
                ctx.deferred_footnotes.push(block.clone());
            }
        }
        Block::ThematicBreak { id, source_page } => {
            let dom_id = ctx.alloc_id(id, "hr");
            let pattrs = ctx.preview_attrs(*source_page, id);
            out.push_str(&format!(
                "<hr id=\"{dom_id}\" class=\"scene-break\"{pattrs}/>\n"
            ));
        }
        Block::PageBreak {
            id,
            original_page,
            label,
        } => {
            emit_page_break(ctx, id, *original_page, label, out);
            out.push('\n');
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_table(
    ctx: &mut RenderCtx<'_>,
    id: &str,
    caption: Option<&[Inline]>,
    headers: &[TableRow],
    rows: &[TableRow],
    render_mode: TableRenderMode,
    fallback_asset_id: Option<&str>,
    source_page: u32,
    out: &mut String,
) {
    let dom_id = ctx.alloc_id(id, "tbl");
    let pattrs = ctx.preview_attrs(source_page, id);

    let fallback_asset = fallback_asset_id
        .and_then(|aid| ctx.ir.find_asset(aid))
        .cloned();
    if render_mode == TableRenderMode::ImageWithAccessibleFallback
        && let Some(asset) = fallback_asset
    {
        let src = ctx.asset_src(&asset);
        let alt_text = caption
            .map(|c| normalize_text_for_epub(&c.iter().map(Inline::plain_text).collect::<String>()))
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("Table from page {source_page}"));
        let cls = match asset.dark_mode_hint {
            DarkModeHint::LineArtInvert => " class=\"dark-invert\"",
            DarkModeHint::AddLightPlate | DarkModeHint::NaturalPhoto => " class=\"dark-plate\"",
        };
        out.push_str(&format!(
            "<figure id=\"{dom_id}\" class=\"table-wrap\"{pattrs}>\n  <img src=\"{}\" alt=\"{}\"{cls}/>\n",
            escape_xml_attr(&src),
            escape_xml_attr(&alt_text),
        ));
        if let Some(cap) = caption {
            out.push_str("  <figcaption>");
            render_inlines(ctx, cap, out);
            out.push_str("</figcaption>\n");
        }
        out.push_str("</figure>\n");
        if !headers.is_empty() || !rows.is_empty() {
            let lang = ctx.ir.metadata.language.as_bcp47().to_ascii_lowercase();
            let summary_label = if lang.starts_with("ko") {
                "표 원본 텍스트"
            } else if lang.starts_with("ja") {
                "表のテキスト"
            } else {
                "Table text"
            };
            out.push_str(&format!(
                "<details class=\"table-fallback-text\"{pattrs}>\n  <summary>{summary_label}</summary>\n"
            ));
            render_html_table_inner(ctx, None, headers, rows, true, out);
            out.push_str("</details>\n");
        }
        return;
    }

    let compact = render_mode == TableRenderMode::CompactHtml
        || (render_mode == TableRenderMode::ImageWithAccessibleFallback);
    out.push_str(&format!(
        "<figure id=\"{dom_id}\" class=\"table-wrap\"{pattrs}>\n"
    ));
    render_html_table_inner(ctx, caption, headers, rows, compact, out);
    out.push_str("</figure>\n");
}

fn render_html_table_inner(
    ctx: &mut RenderCtx<'_>,
    caption: Option<&[Inline]>,
    headers: &[TableRow],
    rows: &[TableRow],
    compact: bool,
    out: &mut String,
) {
    let cls = if compact { " class=\"compact\"" } else { "" };
    out.push_str(&format!("  <table{cls}>\n"));
    if let Some(cap) = caption {
        out.push_str("    <caption>");
        render_inlines(ctx, cap, out);
        out.push_str("</caption>\n");
    }
    if !headers.is_empty() {
        out.push_str("    <thead>\n");
        let sanitized = sanitize_table_section(headers);
        for row in sanitized {
            render_table_row(ctx, &row, true, out);
        }
        out.push_str("    </thead>\n");
    }
    if !rows.is_empty() {
        out.push_str("    <tbody>\n");
        let sanitized = sanitize_table_section(rows);
        for row in sanitized {
            render_table_row(ctx, &row, false, out);
        }
        out.push_str("    </tbody>\n");
    }
    out.push_str("  </table>\n");
}

struct SanitizedTableCell<'a> {
    cell: &'a unspine_core::TableCell,
    colspan: u16,
    rowspan: u16,
}

fn cell_is_whitespace_only(cell: &unspine_core::TableCell) -> bool {
    cell.content
        .iter()
        .all(|inl| matches!(inl, Inline::Text { text } if text.trim().is_empty()))
}

fn sanitize_table_section<'a>(rows: &'a [TableRow]) -> Vec<Vec<SanitizedTableCell<'a>>> {
    let total_rows = rows.len();
    if total_rows == 0 {
        return Vec::new();
    }
    let mut section_width: usize = rows[0]
        .cells
        .iter()
        .map(|c| c.colspan.max(1) as usize)
        .sum();
    let mut occ: Vec<Vec<bool>> = vec![Vec::new(); total_rows];
    let mut out_rows = Vec::with_capacity(total_rows);

    let ensure_col = |occ_row: &mut Vec<bool>, target: usize| {
        if occ_row.len() <= target {
            occ_row.resize(target + 1, false);
        }
    };

    for (r, row) in rows.iter().enumerate() {
        let occupied_in_row = occ[r].iter().filter(|&&used| used).count();
        let raw_colspan_sum: usize = row.cells.iter().map(|c| c.colspan.max(1) as usize).sum();
        if occupied_in_row == 0 {
            section_width = section_width.max(raw_colspan_sum);
        }
        let drop_placeholders =
            occupied_in_row > 0 && section_width > 0 && raw_colspan_sum == section_width;

        let mut out_cells = Vec::with_capacity(row.cells.len());
        let mut col = 0usize;
        let mut raw_col = 0usize;
        for cell in &row.cells {
            let raw_c = cell.colspan.max(1) as usize;
            let raw_r = cell.rowspan.max(1) as usize;
            if drop_placeholders
                && raw_c == 1
                && raw_r == 1
                && occ[r].get(raw_col).copied().unwrap_or(false)
                && cell_is_whitespace_only(cell)
            {
                raw_col += 1;
                continue;
            }
            if drop_placeholders && col < raw_col {
                col = raw_col;
            }
            while occ[r].get(col).copied().unwrap_or(false) {
                col += 1;
            }
            let mut eff_c = raw_c;
            for offset in 1..raw_c {
                if occ[r].get(col + offset).copied().unwrap_or(false) {
                    eff_c = offset;
                    break;
                }
            }
            let eff_r = raw_r.min(total_rows - r);
            for occ_row in occ.iter_mut().skip(r).take(eff_r) {
                ensure_col(occ_row, col + eff_c - 1);
                for slot in occ_row.iter_mut().skip(col).take(eff_c) {
                    *slot = true;
                }
            }
            out_cells.push(SanitizedTableCell {
                cell,
                colspan: eff_c as u16,
                rowspan: eff_r as u16,
            });
            col += eff_c;
            raw_col += raw_c;
        }
        out_rows.push(out_cells);
    }
    out_rows
}

fn render_table_row(
    ctx: &mut RenderCtx<'_>,
    cells: &[SanitizedTableCell<'_>],
    in_head: bool,
    out: &mut String,
) {
    out.push_str("      <tr>");
    for sc in cells {
        let cell = sc.cell;
        let is_th = in_head || cell.is_header;
        let tag = if is_th { "th" } else { "td" };
        let scope = if in_head {
            " scope=\"col\""
        } else if cell.is_header {
            " scope=\"row\""
        } else {
            ""
        };
        let colspan = if sc.colspan > 1 {
            format!(" colspan=\"{}\"", sc.colspan)
        } else {
            String::new()
        };
        let rowspan = if sc.rowspan > 1 {
            format!(" rowspan=\"{}\"", sc.rowspan)
        } else {
            String::new()
        };
        out.push_str(&format!("<{tag}{scope}{colspan}{rowspan}>"));
        render_inlines(ctx, &cell.content, out);
        out.push_str(&format!("</{tag}>"));
    }
    out.push_str("</tr>\n");
}

#[allow(clippy::too_many_arguments)]
fn render_figure(
    ctx: &mut RenderCtx<'_>,
    id: &str,
    asset_id: &str,
    alt: &str,
    caption: Option<&[Inline]>,
    placement: FigurePlacement,
    source_page: u32,
    out: &mut String,
) {
    let dom_id = ctx.alloc_id(id, "fig");
    let pattrs = ctx.preview_attrs(source_page, id);
    let clean_alt = normalize_text_for_epub(alt);
    let alt_attrs = if clean_alt.trim().is_empty() {
        " alt=\"\" role=\"presentation\"".to_string()
    } else {
        format!(" alt=\"{}\"", escape_xml_attr(clean_alt.trim()))
    };

    let Some(asset) = ctx.ir.find_asset(asset_id).cloned() else {
        // Never emit a dangling broken <img>; preserve accessible fallback description.
        out.push_str(&format!(
            "<figure id=\"{dom_id}\"{pattrs}>\n  <figcaption>[{}]</figcaption>\n</figure>\n",
            escape_xml_text(if clean_alt.trim().is_empty() {
                asset_id
            } else {
                clean_alt.trim()
            })
        ));
        return;
    };

    let src = ctx.asset_src(&asset);
    let hint_cls = RenderCtx::img_class_for_hint(asset.dark_mode_hint)
        .map(|c| format!(" class=\"{c}\""))
        .unwrap_or_default();

    if placement == FigurePlacement::InlineIcon {
        out.push_str(&format!(
            "<span id=\"{dom_id}\" class=\"inline-figure\"{pattrs}><img src=\"{}\"{alt_attrs} class=\"inline-icon\"/></span>\n",
            escape_xml_attr(&src),
        ));
        return;
    }

    let fig_cls = if placement == FigurePlacement::FullWidth {
        "figure figure-full"
    } else {
        "figure"
    };
    out.push_str(&format!(
        "<figure id=\"{dom_id}\" class=\"{fig_cls}\"{pattrs}>\n  <img src=\"{}\"{alt_attrs}{hint_cls}/>\n",
        escape_xml_attr(&src),
    ));
    if let Some(cap) = caption {
        out.push_str("  <figcaption>");
        render_inlines(ctx, cap, out);
        out.push_str("</figcaption>\n");
    }
    out.push_str("</figure>\n");
}

#[allow(clippy::too_many_arguments)]
fn render_equation(
    ctx: &mut RenderCtx<'_>,
    id: &str,
    latex: &str,
    label: Option<&str>,
    fallback_asset_id: Option<&str>,
    source_page: u32,
    out: &mut String,
) {
    let dom_id = ctx.alloc_id(id, "eq");
    let pattrs = ctx.preview_attrs(source_page, id);
    let clean_latex = normalize_text_for_epub(latex);
    let label_html = label
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|l| {
            format!(
                " <span class=\"eq-label\">{}</span>",
                escape_xml_text(&normalize_text_for_epub(l))
            )
        })
        .unwrap_or_default();

    // Kindle-safe and universal: prefer verified cropped raster asset over unverified MathML.
    // Never emit raw `<menclose>` or unvalidated XML fragments.
    if let Some(asset) = fallback_asset_id
        .and_then(|aid| ctx.ir.find_asset(aid))
        .cloned()
    {
        let src = ctx.asset_src(&asset);
        let alt_text = if clean_latex.trim().is_empty() {
            "Mathematical equation"
        } else {
            clean_latex.trim()
        };
        let cls = match (ctx.profile, asset.dark_mode_hint) {
            (ReaderProfile::KindleFriendly, _) => "eq-img",
            (_, DarkModeHint::AddLightPlate) => "eq-img dark-plate",
            _ => "eq-img dark-invert",
        };
        out.push_str(&format!(
            "<div id=\"{dom_id}\" class=\"equation\"{pattrs}><img class=\"{cls}\" src=\"{}\" alt=\"{}\"/>{label_html}</div>\n",
            escape_xml_attr(&src),
            escape_xml_attr(alt_text),
        ));
    } else if let Some(math_html) = render_simple_latex_to_html(&clean_latex) {
        out.push_str(&format!(
            "<div id=\"{dom_id}\" class=\"equation\"{pattrs}><span class=\"math-inline\">{math_html}</span>{label_html}</div>\n",
        ));
    } else {
        out.push_str(&format!(
            "<div id=\"{dom_id}\" class=\"equation\"{pattrs}><span class=\"math-fallback\">{}</span>{label_html}</div>\n",
            escape_xml_text(&clean_latex),
        ));
    }
}

fn render_marginalia(ctx: &mut RenderCtx<'_>, block: &Block, out: &mut String) {
    if let Block::FootnoteDef {
        id,
        note_id,
        label,
        content,
        source_page,
        ..
    } = block
    {
        let dom_id = ctx.note_dom_id(note_id);
        let pattrs = ctx.preview_attrs(*source_page, id);
        let clean_label = normalize_text_for_epub(label);
        out.push_str(&format!(
            "<aside id=\"{dom_id}\" class=\"margin-note\" epub:type=\"sidebar\"{pattrs}><p>"
        ));
        if !clean_label.trim().is_empty() {
            out.push_str(&format!(
                "<strong>{}</strong> ",
                escape_xml_text(&clean_label)
            ));
        }
        render_inlines(ctx, content, out);
        out.push_str("</p></aside>\n");
    }
}

fn render_footnotes_section(ctx: &mut RenderCtx<'_>, notes: &[Block], out: &mut String) {
    out.push_str("<section class=\"footnotes\" epub:type=\"footnotes\" role=\"doc-endnotes\">\n");
    for note in notes {
        if let Block::FootnoteDef {
            id,
            note_id,
            label,
            content,
            source_page,
            ..
        } = note
        {
            let dom_id = ctx.note_dom_id(note_id);
            let pattrs = ctx.preview_attrs(*source_page, id);
            let clean_label = normalize_text_for_epub(label);
            let aria = format!("Return to reference {}", clean_label.trim());
            out.push_str(&format!(
                "  <aside id=\"{dom_id}\" class=\"footnote\" epub:type=\"footnote\" role=\"doc-footnote\"{pattrs}><p>"
            ));
            if let Some(ref_id) = ctx.noteref_first_ids.get(note_id).cloned() {
                out.push_str(&format!(
                    "<a href=\"#{ref_id}\" role=\"doc-backlink\" aria-label=\"{}\">{}</a> ",
                    escape_xml_attr(&aria),
                    escape_xml_text(if clean_label.trim().is_empty() {
                        "↩"
                    } else {
                        clean_label.trim()
                    }),
                ));
            } else if let Some((ref_ch, ref_id)) = ctx
                .footnote_index
                .and_then(|idx| idx.backlinks.get(note_id))
            {
                let back_href = if Some(ref_ch.as_str()) == ctx.current_chapter_file {
                    format!("#{ref_id}")
                } else {
                    format!("{ref_ch}#{ref_id}")
                };
                out.push_str(&format!(
                    "<a href=\"{}\" role=\"doc-backlink\" aria-label=\"{}\">{}</a> ",
                    escape_xml_attr(&back_href),
                    escape_xml_attr(&aria),
                    escape_xml_text(if clean_label.trim().is_empty() {
                        "↩"
                    } else {
                        clean_label.trim()
                    }),
                ));
            } else if !clean_label.trim().is_empty() {
                out.push_str(&format!(
                    "<span>{}</span> ",
                    escape_xml_text(clean_label.trim())
                ));
            }
            render_inlines(ctx, content, out);
            out.push_str("</p></aside>\n");
        }
    }
    out.push_str("</section>\n");
}

fn emit_page_break(
    ctx: &mut RenderCtx<'_>,
    raw_id: &str,
    original_page: u32,
    raw_label: &str,
    out: &mut String,
) {
    let bare = strip_page_prefix(&normalize_text_for_epub(raw_label), original_page);
    let fallback_id = format!("page-{original_page}");
    let target_id = if raw_id.trim().is_empty() {
        fallback_id.as_str()
    } else {
        raw_id
    };
    let dom_id = ctx.alloc_id(target_id, &fallback_id);
    ctx.page_breaks.push(PageBreakAnchor {
        id: dom_id.clone(),
        original_page,
        label: bare.clone(),
    });
    let pattrs = if ctx.target == RenderTarget::Preview {
        format!(" data-page=\"{original_page}\"")
    } else {
        String::new()
    };
    out.push_str(&format!(
        "<span id=\"{dom_id}\" class=\"pagebreak-hidden\" epub:type=\"pagebreak\" role=\"doc-pagebreak\" aria-label=\"{}\"{pattrs}></span>",
        escape_xml_attr(&bare),
    ));
}

fn normalize_noteref_marker(s: &str) -> String {
    s.trim()
        .trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | '（' | '）'))
        .trim()
        .to_string()
}

fn resolve_noteref_href(
    ctx: &mut RenderCtx<'_>,
    note_id: &str,
    target_href: Option<&str>,
) -> Option<String> {
    if let Some(raw_href) = target_href.map(str::trim).filter(|s| !s.is_empty()) {
        // SEC-10 defense-in-depth: block unsafe URI schemes on NoteRef just like Link.
        if !is_safe_href(raw_href) {
            return None;
        }
        let lower = raw_href.to_ascii_lowercase();
        if lower.starts_with("http://")
            || lower.starts_with("https://")
            || lower.starts_with("mailto:")
        {
            return Some(raw_href.to_string());
        }
        if let Some(idx) = ctx.footnote_index {
            if let Some(frag) = raw_href.strip_prefix('#') {
                // Local fragment: resolve against book-wide index to avoid RSC-012.
                if let Some((ch_file, dom_id)) = idx.targets.get(note_id) {
                    return Some(if Some(ch_file.as_str()) == ctx.current_chapter_file {
                        format!("#{dom_id}")
                    } else {
                        format!("{ch_file}#{dom_id}")
                    });
                }
                if let Some((ch_file, dom_id)) = idx.targets.values().find(|(_, d)| d == frag) {
                    return Some(if Some(ch_file.as_str()) == ctx.current_chapter_file {
                        format!("#{dom_id}")
                    } else {
                        format!("{ch_file}#{dom_id}")
                    });
                }
                return None;
            }
            if let Some((file_part, frag)) = raw_href.split_once('#') {
                let target_file = file_part.rsplit('/').next().unwrap_or(file_part);
                if idx
                    .targets
                    .values()
                    .any(|(f, d)| f == target_file && d == frag)
                {
                    return Some(raw_href.to_string());
                }
                return None;
            }
        }
        return Some(raw_href.to_string());
    }

    if let Some(idx) = ctx.footnote_index {
        let (ch_file, dom_id) = idx.targets.get(note_id)?;
        return Some(if Some(ch_file.as_str()) == ctx.current_chapter_file {
            format!("#{dom_id}")
        } else {
            format!("{ch_file}#{dom_id}")
        });
    }

    let dom_id = ctx.note_dom_id(note_id);
    Some(format!("#{dom_id}"))
}

fn render_inlines(ctx: &mut RenderCtx<'_>, inlines: &[Inline], out: &mut String) {
    let mut i = 0usize;
    while i < inlines.len() {
        let inline = &inlines[i];
        // Deduplicate adjacent `<sup>1</sup>` immediately preceding `<a class="noteref">1</a>` (or `1)`).
        if let Inline::Sup { children } = inline
            && let Some(Inline::NoteRef { label, .. }) = inlines.get(i + 1)
        {
            let sup_txt = children.iter().map(Inline::plain_text).collect::<String>();
            let sup_norm = normalize_noteref_marker(&sup_txt);
            let lbl_norm = normalize_noteref_marker(label);
            if !sup_norm.is_empty() && sup_norm == lbl_norm {
                i += 1;
                continue;
            }
        }
        i += 1;
        match inline {
            Inline::Text { text } => {
                out.push_str(&escape_xml_text(&normalize_text_for_epub(text)));
            }
            Inline::Strong { children } => {
                out.push_str("<strong>");
                render_inlines(ctx, children, out);
                out.push_str("</strong>");
            }
            Inline::Emphasis { children } => {
                out.push_str("<em>");
                render_inlines(ctx, children, out);
                out.push_str("</em>");
            }
            Inline::Underline { children } => {
                out.push_str("<span class=\"underline\">");
                render_inlines(ctx, children, out);
                out.push_str("</span>");
            }
            Inline::Strike { children } => {
                out.push_str("<s>");
                render_inlines(ctx, children, out);
                out.push_str("</s>");
            }
            Inline::Code { text } => {
                out.push_str("<code>");
                out.push_str(&escape_xml_text(&normalize_text_for_epub(text)));
                out.push_str("</code>");
            }
            Inline::Sup { children } => {
                out.push_str("<sup>");
                render_inlines(ctx, children, out);
                out.push_str("</sup>");
            }
            Inline::Sub { children } => {
                out.push_str("<sub>");
                render_inlines(ctx, children, out);
                out.push_str("</sub>");
            }
            Inline::SmallCaps { children } => {
                out.push_str("<span class=\"small-caps\">");
                render_inlines(ctx, children, out);
                out.push_str("</span>");
            }
            Inline::Ruby { segments, emit_rp } => {
                out.push_str("<ruby>");
                for seg in segments {
                    let base = escape_xml_text(&normalize_text_for_epub(&seg.base));
                    let rt = escape_xml_text(&normalize_text_for_epub(&seg.rt));
                    if ctx.emit_ruby_rb {
                        out.push_str(&format!("<rb>{base}</rb>"));
                    } else {
                        out.push_str(&base);
                    }
                    if *emit_rp {
                        out.push_str(&format!("<rp>(</rp><rt>{rt}</rt><rp>)</rp>"));
                    } else {
                        out.push_str(&format!("<rt>{rt}</rt>"));
                    }
                }
                out.push_str("</ruby>");
            }
            Inline::Tcy { text } => {
                out.push_str(&format!(
                    "<span class=\"tcy\">{}</span>",
                    escape_xml_text(&normalize_text_for_epub(text))
                ));
            }
            Inline::EmDot { text } => {
                out.push_str(&format!(
                    "<span class=\"em-dot\">{}</span>",
                    escape_xml_text(&normalize_text_for_epub(text))
                ));
            }
            Inline::Bidi { rtl, children } => {
                let dir = if *rtl { "rtl" } else { "ltr" };
                out.push_str(&format!("<bdi dir=\"{dir}\">"));
                render_inlines(ctx, children, out);
                out.push_str("</bdi>");
            }
            Inline::Lang { lang, children } => {
                let l = escape_xml_attr(lang);
                out.push_str(&format!("<span xml:lang=\"{l}\" lang=\"{l}\">"));
                render_inlines(ctx, children, out);
                out.push_str("</span>");
            }
            Inline::NoteRef {
                note_id,
                label,
                target_href,
            } => {
                let clean_label = escape_xml_text(&normalize_text_for_epub(label));
                let Some(resolved_href) =
                    resolve_noteref_href(ctx, note_id, target_href.as_deref())
                else {
                    out.push_str(&format!(
                        "<sup class=\"noteref-unresolved\">{clean_label}</sup>"
                    ));
                    continue;
                };
                let ref_id = ctx.alloc_id(&format!("ref-fn-{note_id}"), "ref-fn");
                ctx.noteref_first_ids
                    .entry(note_id.clone())
                    .or_insert_with(|| ref_id.clone());
                out.push_str(&format!(
                    "<a id=\"{ref_id}\" class=\"noteref\" epub:type=\"noteref\" role=\"doc-noteref\" href=\"{}\">{clean_label}</a>",
                    escape_xml_attr(&resolved_href),
                ));
            }
            Inline::Link { text, href } => {
                let clean_text = escape_xml_text(&normalize_text_for_epub(text));
                if is_safe_href(href) {
                    out.push_str(&format!(
                        "<a href=\"{}\">{clean_text}</a>",
                        escape_xml_attr(href.trim())
                    ));
                } else {
                    out.push_str(&clean_text);
                }
            }
            Inline::InlineFigure { asset_id, alt } => {
                let clean_alt = normalize_text_for_epub(alt);
                if let Some(asset) = ctx.ir.find_asset(asset_id).cloned() {
                    let src = ctx.asset_src(&asset);
                    let alt_attr = if clean_alt.trim().is_empty() {
                        " alt=\"\" role=\"presentation\"".to_string()
                    } else {
                        format!(" alt=\"{}\"", escape_xml_attr(clean_alt.trim()))
                    };
                    out.push_str(&format!(
                        "<img class=\"inline-icon\" src=\"{}\"{alt_attr}/>",
                        escape_xml_attr(&src)
                    ));
                } else {
                    out.push_str(&escape_xml_text(&clean_alt));
                }
            }
            Inline::InlineMath {
                latex,
                fallback_asset_id,
            } => {
                let clean_latex = normalize_text_for_epub(latex);
                if let Some(asset) = fallback_asset_id
                    .as_deref()
                    .and_then(|aid| ctx.ir.find_asset(aid))
                    .cloned()
                {
                    let src = ctx.asset_src(&asset);
                    out.push_str(&format!(
                        "<img class=\"inline-icon\" src=\"{}\" alt=\"{}\"/>",
                        escape_xml_attr(&src),
                        escape_xml_attr(clean_latex.trim()),
                    ));
                } else if let Some(math_html) = render_simple_latex_to_html(&clean_latex) {
                    out.push_str(&format!("<span class=\"math-inline\">{math_html}</span>",));
                } else {
                    out.push_str(&format!(
                        "<span class=\"math-fallback\">{}</span>",
                        escape_xml_text(&clean_latex),
                    ));
                }
            }
            Inline::PageBreak {
                id,
                original_page,
                label,
            } => {
                emit_page_break(ctx, id, *original_page, label, out);
            }
        }
    }
}

fn is_xml10_valid_char(c: char) -> bool {
    let code = c as u32;
    matches!(c, '\t' | '\n' | '\r')
        || (0x20..=0xD7FF).contains(&code)
        || (0xE000..=0xFFFD).contains(&code)
        || (0x10000..=0x10FFFF).contains(&code)
}

fn is_jis_protected_compat(cp: u32) -> bool {
    (0xFA0E..=0xFA2D).contains(&cp) || (0xFA6B..=0xFA6D).contains(&cp)
}

fn is_variation_selector(cp: u32) -> bool {
    (0xFE00..=0xFE0F).contains(&cp) || (0xE0100..=0xE01EF).contains(&cp)
}

fn is_hangul_jamo_cluster_char(cp: u32) -> bool {
    matches!(
        cp,
        0x1100..=0x11FF | 0x302E..=0x302F | 0xA960..=0xA97C | 0xD7B0..=0xD7FB
    )
}

fn is_archaic_hangul_jamo(cp: u32) -> bool {
    matches!(
        cp,
        0x1113..=0x1160
            | 0x1176..=0x11A7
            | 0x11C3..=0x11FF
            | 0x302E..=0x302F
            | 0xA960..=0xA97C
            | 0xD7B0..=0xD7FB
    )
}

/// Segment-aware Unicode NFC normalization while stripping illegal XML 1.0 control characters.
/// Preserves verbatim:
/// - JIS-protected CJK Compatibility Ideographs (`U+FA0E..=U+FA2D`, `U+FA6B..=U+FA6D`)
/// - Old Hangul Jamo clusters containing archaic Jamo outside modern `L`/`V`/`T` blocks
/// - Variation selectors (`U+FE00..=U+FE0F`, `U+E0100..=U+E01EF`) and their preceding base char
pub fn normalize_text_for_epub(s: &str) -> String {
    let chars: Vec<char> = s.chars().filter(|&c| is_xml10_valid_char(c)).collect();
    let mut out = String::with_capacity(s.len());
    let mut seg = String::new();
    let mut i = 0usize;

    while i < chars.len() {
        let ch = chars[i];
        let cp = ch as u32;
        let followed_by_vs = chars
            .get(i + 1)
            .is_some_and(|n| is_variation_selector(*n as u32));

        if is_jis_protected_compat(cp) || is_variation_selector(cp) || followed_by_vs {
            if !seg.is_empty() {
                out.extend(seg.nfc());
                seg.clear();
            }
            out.push(ch);
            i += 1;
            continue;
        }

        if is_hangul_jamo_cluster_char(cp) {
            if !seg.is_empty() {
                out.extend(seg.nfc());
                seg.clear();
            }
            let start = i;
            let mut has_archaic = false;
            while i < chars.len() && is_hangul_jamo_cluster_char(chars[i] as u32) {
                if is_archaic_hangul_jamo(chars[i] as u32) {
                    has_archaic = true;
                }
                i += 1;
            }
            if has_archaic {
                out.extend(&chars[start..i]);
            } else {
                let cluster: String = chars[start..i].iter().collect();
                out.extend(cluster.nfc());
            }
            continue;
        }

        let mapped = unspine_core::cjk::normalize_kangxi_radical(ch).unwrap_or(ch);
        seg.push(mapped);
        i += 1;
    }

    if !seg.is_empty() {
        out.extend(seg.nfc());
    }
    out
}

/// Escape text node content using ONLY XML predefined entities (zero HTML named entities).
pub fn escape_xml_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Escape XML attribute value (double-quoted) using ONLY XML predefined entities.
pub fn escape_xml_attr(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Convert arbitrary string into an XML-safe NCName ID (`[A-Za-z_][A-Za-z0-9._-]*`).
pub fn sanitize_id(raw: &str, fallback: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.') {
            out.push(ch);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let trimmed = out.trim_matches(|c| c == '-' || c == '.');
    if trimmed.is_empty() {
        return fallback.to_string();
    }
    if trimmed.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
        trimmed.to_string()
    } else {
        format!("id-{trimmed}")
    }
}

/// Strip leading `"page"`, `"pg."`, `"p."` labels and trailing `"/ N"` page totals
/// so `aria-label` contains only the bare folio.
pub(crate) fn strip_page_prefix(label: &str, original_page: u32) -> String {
    let t = label.trim();
    let lower = t.to_ascii_lowercase();
    let no_prefix = if lower.starts_with("page") {
        t[4..].trim_start_matches(|c: char| c.is_whitespace() || c == '.' || c == ':')
    } else if lower.starts_with("pg") {
        t[2..].trim_start_matches(|c: char| c.is_whitespace() || c == '.' || c == ':')
    } else if lower.starts_with("p.") {
        t[2..].trim_start()
    } else if let Some(rest) = lower.strip_prefix('p')
        && rest.starts_with(|c: char| c.is_ascii_digit() || c.is_whitespace())
    {
        t[1..].trim_start()
    } else {
        t
    };
    let stripped = match no_prefix.rsplit_once('/') {
        Some((lhs, rhs))
            if !rhs.trim().is_empty()
                && rhs.trim().chars().all(|c| c.is_ascii_digit())
                && !lhs.trim().is_empty() =>
        {
            lhs.trim()
        }
        _ => no_prefix.trim(),
    };
    if stripped.is_empty() {
        original_page.to_string()
    } else {
        stripped.to_string()
    }
}

pub(crate) fn join_asset_url(prefix: &str, filename: &str) -> String {
    let clean_name = filename.trim_start_matches("./").trim_start_matches('/');
    let encoded = percent_encode_path(clean_name);
    let p = prefix.trim_end_matches('/');
    if p.is_empty() {
        encoded
    } else {
        format!("{p}/{encoded}")
    }
}

fn percent_encode_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'.' | b'-' | b'_' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn is_safe_href(href: &str) -> bool {
    let cleaned: String = href.chars().filter(|c| !c.is_ascii_control()).collect();
    let t = cleaned.trim();
    if t.is_empty() || t.starts_with("//") {
        return false;
    }
    if t.starts_with('#') || !t.contains(':') {
        return true;
    }
    let lower = t.to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("mailto:")
}

/// Pure-Rust, zero-dependency, XHTML5-safe converter for simple inline/display LaTeX expressions.
/// Returns `None` on complex/nested constructs (`\frac`, `\begin`, `\matrix`, `\sqrt`, unknown
/// commands, unbalanced braces) so callers fall back cleanly to escaped `<span class="math-fallback">`.
pub fn render_simple_latex_to_html(latex: &str) -> Option<String> {
    let trimmed = latex.trim();
    if trimmed.is_empty() {
        return None;
    }
    let chars: Vec<char> = trimmed.chars().collect();
    let mut pos = 0usize;
    let out = parse_latex_seq(&chars, &mut pos, false, 0, false)?;
    if pos != chars.len() {
        return None;
    }
    Some(out)
}

fn latex_symbol_to_unicode(cmd: &str) -> Option<&'static str> {
    Some(match cmd {
        // Lowercase Greek
        "alpha" => "α",
        "beta" => "β",
        "gamma" => "γ",
        "delta" => "δ",
        "epsilon" => "ϵ",
        "varepsilon" => "ε",
        "zeta" => "ζ",
        "eta" => "η",
        "theta" => "θ",
        "vartheta" => "ϑ",
        "iota" => "ι",
        "kappa" => "κ",
        "lambda" => "λ",
        "mu" => "μ",
        "nu" => "ν",
        "xi" => "ξ",
        "omicron" => "ο",
        "pi" => "π",
        "varpi" => "ϖ",
        "rho" => "ρ",
        "varrho" => "ϱ",
        "sigma" => "σ",
        "varsigma" => "ς",
        "tau" => "τ",
        "upsilon" => "υ",
        "phi" => "ϕ",
        "varphi" => "φ",
        "chi" => "χ",
        "psi" => "ψ",
        "omega" => "ω",
        // Uppercase Greek
        "Alpha" => "Α",
        "Beta" => "Β",
        "Gamma" => "Γ",
        "Delta" => "Δ",
        "Epsilon" => "Ε",
        "Zeta" => "Ζ",
        "Eta" => "Η",
        "Theta" => "Θ",
        "Iota" => "Ι",
        "Kappa" => "Κ",
        "Lambda" => "Λ",
        "Mu" => "Μ",
        "Nu" => "Ν",
        "Xi" => "Ξ",
        "Omicron" => "Ο",
        "Pi" => "Π",
        "Rho" => "Ρ",
        "Sigma" => "Σ",
        "Tau" => "Τ",
        "Upsilon" => "Υ",
        "Phi" => "Φ",
        "Chi" => "Χ",
        "Psi" => "Ψ",
        "Omega" => "Ω",
        // Common math symbols & operators
        "hbar" => "ℏ",
        "le" | "leq" => "≤",
        "ge" | "geq" => "≥",
        "ne" | "neq" => "≠",
        "times" => "×",
        "cdot" => "·",
        "pm" => "±",
        "mp" => "∓",
        "approx" => "≈",
        "sim" => "∼",
        "equiv" => "≡",
        "in" => "∈",
        "notin" => "∉",
        "subset" => "⊂",
        "subseteq" => "⊆",
        "supset" => "⊃",
        "supseteq" => "⊇",
        "cup" => "∪",
        "cap" => "∩",
        "infty" => "∞",
        "partial" => "∂",
        "nabla" => "∇",
        "to" | "rightarrow" => "→",
        "leftarrow" => "←",
        "leftrightarrow" => "↔",
        "Rightarrow" => "⇒",
        "Leftarrow" => "⇐",
        "Leftrightarrow" => "⇔",
        "langle" => "⟨",
        "rangle" => "⟩",
        "cdots" => "⋯",
        "ldots" | "dots" => "…",
        "forall" => "∀",
        "exists" => "∃",
        "emptyset" | "varnothing" => "∅",
        "propto" => "∝",
        "perp" => "⊥",
        "parallel" => "∥",
        "angle" => "∠",
        "prime" => "′",
        "ell" => "ℓ",
        "oplus" => "⊕",
        "otimes" => "⊗",
        "setminus" => "∖",
        "ll" => "≪",
        "gg" => "≫",
        "mid" => "∣",
        // Standard upright operator/function names
        "log" => "log",
        "ln" => "ln",
        "exp" => "exp",
        "sin" => "sin",
        "cos" => "cos",
        "tan" => "tan",
        "max" => "max",
        "min" => "min",
        "arg" => "arg",
        "Pr" => "Pr",
        _ => return None,
    })
}

fn latex_accent_mark(cmd: &str) -> Option<char> {
    match cmd {
        "hat" => Some('\u{0302}'),
        "tilde" => Some('\u{0303}'),
        "bar" => Some('\u{0304}'),
        "vec" => Some('\u{20D7}'),
        _ => None,
    }
}

fn skip_latex_ws(chars: &[char], pos: &mut usize) {
    while *pos < chars.len() && chars[*pos].is_whitespace() {
        *pos += 1;
    }
}

fn parse_latex_script_arg(
    chars: &[char],
    pos: &mut usize,
    depth: u8,
    in_sup: bool,
) -> Option<String> {
    skip_latex_ws(chars, pos);
    if *pos >= chars.len() || depth > 2 {
        return None;
    }
    match chars[*pos] {
        '{' => {
            *pos += 1;
            parse_latex_seq(chars, pos, true, depth + 1, in_sup)
        }
        '\\' => parse_latex_command(chars, pos, depth + 1, in_sup),
        '}' => None,
        c => {
            *pos += 1;
            if in_sup && c == '-' {
                Some("−".into())
            } else {
                Some(escape_xml_text(&c.to_string()))
            }
        }
    }
}

fn parse_latex_command(chars: &[char], pos: &mut usize, depth: u8, in_sup: bool) -> Option<String> {
    debug_assert_eq!(chars[*pos], '\\');
    *pos += 1;
    if *pos >= chars.len() {
        return None;
    }
    let next = chars[*pos];
    if !next.is_ascii_alphabetic() {
        *pos += 1;
        return match next {
            ',' | ';' | '!' | ' ' | ':' => Some(String::new()),
            '{' => Some("{".into()),
            '}' => Some("}".into()),
            '%' => Some("%".into()),
            '_' => Some("_".into()),
            '$' => Some("$".into()),
            '|' => Some("∥".into()),
            _ => None,
        };
    }

    let start = *pos;
    while *pos < chars.len() && chars[*pos].is_ascii_alphabetic() {
        *pos += 1;
    }
    let cmd: String = chars[start..*pos].iter().collect();

    if matches!(cmd.as_str(), "quad" | "qquad") {
        return Some(" ".into());
    }
    if cmd == "sum" {
        let mut look = *pos;
        skip_latex_ws(chars, &mut look);
        if look < chars.len() && matches!(chars[look], '_' | '^') {
            return None;
        }
        return Some("∑".into());
    }
    if matches!(
        cmd.as_str(),
        "mathrm" | "text" | "mathbf" | "mathit" | "mathsf" | "mathcal" | "mathtt" | "mathbb"
    ) {
        skip_latex_ws(chars, pos);
        if chars.get(*pos) != Some(&'{') {
            return None;
        }
        *pos += 1;
        return parse_latex_seq(chars, pos, true, depth + 1, in_sup);
    }
    if let Some(mark) = latex_accent_mark(&cmd) {
        let inner = parse_latex_script_arg(chars, pos, depth, in_sup)?;
        if inner.is_empty() {
            return None;
        }
        let mut out = inner;
        out.push(mark);
        return Some(out);
    }
    latex_symbol_to_unicode(&cmd).map(str::to_string)
}

fn parse_latex_seq(
    chars: &[char],
    pos: &mut usize,
    stop_on_brace: bool,
    depth: u8,
    in_sup: bool,
) -> Option<String> {
    if depth > 3 {
        return None;
    }
    let mut out = String::new();
    while *pos < chars.len() {
        let ch = chars[*pos];
        match ch {
            '}' => {
                if stop_on_brace {
                    *pos += 1;
                    return Some(out);
                }
                return None;
            }
            '{' => {
                *pos += 1;
                out.push_str(&parse_latex_seq(chars, pos, true, depth + 1, in_sup)?);
            }
            '\\' => {
                out.push_str(&parse_latex_command(chars, pos, depth, in_sup)?);
            }
            '^' => {
                *pos += 1;
                let inner = parse_latex_script_arg(chars, pos, depth + 1, true)?;
                out.push_str("<sup>");
                out.push_str(&inner);
                out.push_str("</sup>");
            }
            '_' => {
                *pos += 1;
                let inner = parse_latex_script_arg(chars, pos, depth + 1, false)?;
                out.push_str("<sub>");
                out.push_str(&inner);
                out.push_str("</sub>");
            }
            '-' if in_sup => {
                *pos += 1;
                out.push('−');
            }
            c => {
                *pos += 1;
                match c {
                    '&' => out.push_str("&amp;"),
                    '<' => out.push_str("&lt;"),
                    '>' => out.push_str("&gt;"),
                    _ => out.push(c),
                }
            }
        }
    }
    if stop_on_brace { None } else { Some(out) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pack::{PackOptions, pack_epub_bytes};
    use crate::validate::validate_epub_bytes;
    use unspine_core::{BookMetadata, LangTag, OriginTier, TableCell};

    fn tc(text: &str, colspan: u16, rowspan: u16) -> TableCell {
        TableCell {
            content: if text.is_empty() {
                Vec::new()
            } else {
                vec![Inline::Text { text: text.into() }]
            },
            colspan,
            rowspan,
            is_header: false,
        }
    }

    fn make_ir(blocks: Vec<Block>) -> BookIr {
        BookIr {
            schema_version: 1,
            metadata: BookMetadata {
                identifier: "urn:uuid:test-render".into(),
                title: "Render Test".into(),
                subtitle: None,
                authors: vec!["Author".into()],
                language: LangTag::Ko,
                writing_direction: WritingDirection::LtrHorizontal,
                cover_asset_id: None,
                source_filename: "test.pdf".into(),
                source_pages: 1,
                modified_utc: "2026-01-01T00:00:00Z".into(),
            },
            chapters: vec![Chapter {
                id: "ch-001".into(),
                title: "Ch 1".into(),
                language: None,
                writing_direction: None,
                start_page: 1,
                end_page: 1,
                blocks,
                footnotes: Vec::new(),
                is_titlepage: false,
            }],
            assets: Vec::new(),
            style_overrides: None,
        }
    }

    #[test]
    fn table_sanitizer_fixes_ko_table4_placeholders_sparse_rows_and_clamps() {
        // (a) KO Table 4: rowspan=2 at cols 0,4,5 + polluted row 2 with 3 empty "" placeholders.
        let ko_tbl = Block::Table {
            id: "tbl-4".into(),
            caption: None,
            headers: vec![
                TableRow {
                    cells: vec![
                        tc("구분", 1, 2),
                        tc("연도별 현황", 3, 1),
                        tc("합계", 1, 2),
                        tc("비고", 1, 2),
                    ],
                },
                TableRow {
                    cells: vec![
                        tc("", 1, 1),
                        tc("2022", 1, 1),
                        tc("2023", 1, 1),
                        tc("2024", 1, 1),
                        tc("", 1, 1),
                        tc("", 1, 1),
                    ],
                },
            ],
            rows: vec![TableRow {
                cells: vec![
                    tc("계", 1, 1),
                    tc("1", 1, 1),
                    tc("2", 1, 1),
                    tc("3", 1, 1),
                    tc("6", 1, 1),
                    tc("-", 1, 1),
                ],
            }],
            render_mode: TableRenderMode::NativeHtml,
            fallback_asset_id: None,
            original_bbox: None,
            source_page: 1,
        };
        let ir = make_ir(vec![ko_tbl]);
        let html = render_blocks_fragment(
            &ir.chapters[0].blocks,
            &ir,
            RenderTarget::Epub,
            ReaderProfile::Universal,
            "",
        );
        let thead_start = html.find("<thead>").unwrap();
        let thead_end = html.find("</thead>").unwrap();
        let thead = &html[thead_start..thead_end];
        let trs: Vec<&str> = thead.split("<tr>").skip(1).collect();
        assert_eq!(trs.len(), 2);
        assert_eq!(
            trs[1].matches("<th ").count(),
            3,
            "row 2 must emit exact 3 <th> cells (zero 9-col overflow): {thead}"
        );
        assert!(trs[1].contains(">2022</th>"));
        assert!(trs[1].contains(">2023</th>"));
        assert!(trs[1].contains(">2024</th>"));

        // (b) Valid sparse row 2 stays intact.
        let sparse_headers = vec![
            TableRow {
                cells: vec![tc("Group", 2, 1), tc("Total", 1, 2)],
            },
            TableRow {
                cells: vec![tc("Q1", 1, 1), tc("Q2", 1, 1)],
            },
        ];
        let san_sparse = sanitize_table_section(&sparse_headers);
        assert_eq!(san_sparse[1].len(), 2);
        assert_eq!(san_sparse[1][0].colspan, 1);

        // (c) thead rowspan=99 clamped to thead.len().
        let overflow_head = vec![
            TableRow {
                cells: vec![tc("A", 1, 99), tc("B", 1, 1)],
            },
            TableRow {
                cells: vec![tc("B2", 1, 1)],
            },
        ];
        let san_head = sanitize_table_section(&overflow_head);
        assert_eq!(san_head[0][0].rowspan, 2);

        // (d) tbody spanning collision clamped cleanly.
        let collide_body = vec![
            TableRow {
                cells: vec![
                    tc("a0", 1, 1),
                    tc("a1", 1, 1),
                    tc("a2", 1, 2),
                    tc("a3", 1, 1),
                ],
            },
            TableRow {
                cells: vec![tc("b0", 1, 1), tc("wide", 3, 1)],
            },
        ];
        let san_body = sanitize_table_section(&collide_body);
        assert_eq!(
            san_body[1][1].colspan, 1,
            "colspan colliding with row 0's rowspan at col 2 must clamp to 1"
        );
    }

    #[test]
    fn simple_latex_renders_xhtml_safe_and_passes_validator() {
        assert_eq!(
            render_simple_latex_to_html(r"\hat{M}_i \le 10^{-3}").as_deref(),
            Some("M\u{0302}<sub>i</sub> ≤ 10<sup>−3</sup>")
        );
        assert_eq!(
            render_simple_latex_to_html(r"\alpha + \beta = \Delta \Psi").as_deref(),
            Some("α + β = Δ Ψ")
        );
        assert_eq!(
            render_simple_latex_to_html(r"\mathrm{p} < 0.05").as_deref(),
            Some("p &lt; 0.05")
        );
        assert_eq!(
            render_simple_latex_to_html(r"\tilde{x} + \bar{y} + \vec{v}").as_deref(),
            Some("x\u{0303} + y\u{0304} + v\u{20D7}")
        );
        assert_eq!(
            render_simple_latex_to_html(r"\mathcal{D} \in \mathbb{R}, \mathtt{id}").as_deref(),
            Some("D ∈ R, id")
        );
        assert_eq!(
            render_simple_latex_to_html(r"\log \ln \exp \sin \cos \tan \max \min \arg \Pr")
                .as_deref(),
            Some("log ln exp sin cos tan max min arg Pr")
        );
        assert_eq!(
            render_simple_latex_to_html(r"\sum x_i").as_deref(),
            Some("∑ x<sub>i</sub>")
        );
        assert!(render_simple_latex_to_html(r"\frac{1}{N}\sum_{i=1}^{N} x_i").is_none());
        assert!(render_simple_latex_to_html(r"\begin{matrix}1&2\\3&4\end{matrix}").is_none());
        assert!(render_simple_latex_to_html(r"\sqrt{x + 1}").is_none());
        assert!(render_simple_latex_to_html(r"\sum_{i=1}^{n} x_i").is_none());

        let ir = make_ir(vec![
            Block::Paragraph {
                id: "p-math".into(),
                content: vec![
                    Inline::Text {
                        text: "Result: ".into(),
                    },
                    Inline::InlineMath {
                        latex: r"\hat{M}_i \le 10^{-3}".into(),
                        fallback_asset_id: None,
                    },
                ],
                source_page: 1,
                origin: OriginTier::VlmPrimary,
                human_locked: false,
            },
            Block::Equation {
                id: "eq-complex".into(),
                latex: r"\frac{1}{N}\sum_{i=1}^{N} x_i".into(),
                label: Some("(1)".into()),
                fallback_asset_id: None,
                original_bbox: None,
                source_page: 1,
            },
        ]);
        let epub = pack_epub_bytes(&ir, &HashMap::new(), &PackOptions::default()).unwrap();
        let report = validate_epub_bytes(&epub, ReaderProfile::Universal);
        assert!(report.valid, "validation errors: {:?}", report.issues);
        assert!(
            report.issues.iter().all(|i| i.layer != 7),
            "expected zero L7 NFC/CJK warnings, got: {:?}",
            report.issues
        );
    }

    #[test]
    fn normalize_text_for_epub_maps_kangxi_and_preserves_protected_glyphs() {
        let sample = "\u{2F8F}\u{2F45}\u{FA0E}\u{FA2D}\u{FA6B}葛\u{E0100}\u{1100}\u{1161} \u{1113}\u{119E}\u{11AB}";
        let normalized = normalize_text_for_epub(sample);
        assert!(normalized.starts_with("行方"), "got {normalized:?}");
        assert!(normalized.contains('\u{FA0E}'));
        assert!(normalized.contains('\u{FA2D}'));
        assert!(normalized.contains('\u{FA6B}'));
        assert!(normalized.contains("葛\u{E0100}"));
        assert!(
            normalized.contains('가'),
            "modern Hangul must compose to NFC"
        );
        assert!(
            normalized.contains("\u{1113}\u{119E}\u{11AB}"),
            "Old Hangul archaic jamo cluster must be preserved verbatim"
        );

        let ir = make_ir(vec![Block::Paragraph {
            id: "p-kx".into(),
            content: vec![Inline::Text {
                text: "본문 \u{2F8F}\u{2F45} 예시 \u{FA0E} 葛\u{E0100}".into(),
            }],
            source_page: 1,
            origin: OriginTier::VlmPrimary,
            human_locked: false,
        }]);
        let epub = pack_epub_bytes(&ir, &HashMap::new(), &PackOptions::default()).unwrap();
        let report = validate_epub_bytes(&epub, ReaderProfile::Universal);
        assert!(report.valid, "EPUB must be valid: {:?}", report.issues);
        assert!(
            report.issues.iter().all(|i| i.code != "CJK-003"),
            "zero CJK-003 Kangxi errors allowed: {:?}",
            report.issues
        );
    }

    #[test]
    fn table_fallback_text_emits_preview_hooks_only_in_preview() {
        let mut ir = make_ir(vec![Block::Table {
            id: "tbl-fb".into(),
            caption: None,
            headers: vec![TableRow {
                cells: vec![tc("Col", 1, 1)],
            }],
            rows: vec![TableRow {
                cells: vec![tc("Val", 1, 1)],
            }],
            render_mode: TableRenderMode::ImageWithAccessibleFallback,
            fallback_asset_id: Some("a-tbl".into()),
            original_bbox: None,
            source_page: 4,
        }]);
        ir.assets.push(AssetEntry {
            id: "a-tbl".into(),
            filename: "tbl.png".into(),
            media_type: "image/png".into(),
            width_px: 100,
            height_px: 50,
            sha256: "0".repeat(64),
            dark_mode_hint: DarkModeHint::AddLightPlate,
            source_page: 4,
            original_bbox: None,
            storage_path: String::new(),
        });

        let preview = render_chapter_xhtml(
            &ir,
            &ir.chapters[0],
            RenderTarget::Preview,
            ReaderProfile::Universal,
            "/api/assets",
        );
        assert!(
            preview.contains(
                "<details class=\"table-fallback-text\" data-page=\"4\" data-block-id=\"tbl-fb\">"
            ),
            "missing preview attrs on fallback details:\n{preview}"
        );

        let epub = render_chapter_xhtml(
            &ir,
            &ir.chapters[0],
            RenderTarget::Epub,
            ReaderProfile::Universal,
            "../images",
        );
        assert!(epub.contains("<details class=\"table-fallback-text\">"));
        assert!(!epub.contains("data-block-id="));
    }

    #[test]
    fn is_safe_href_blocks_protocol_relative_and_control_char_schemes() {
        assert!(is_safe_href("#sec-1"));
        assert!(is_safe_href("ch-002.xhtml#p1"));
        assert!(is_safe_href("https://example.org/docs"));
        assert!(is_safe_href("http://example.org"));
        assert!(is_safe_href("mailto:user@example.org"));

        assert!(!is_safe_href(""));
        assert!(!is_safe_href("   "));
        assert!(!is_safe_href("//evil.example/x"));
        assert!(!is_safe_href("\t//evil.example/x"));
        assert!(!is_safe_href("javascript:alert(1)"));
        assert!(!is_safe_href("java\tscript:alert(1)"));
        assert!(!is_safe_href("\x01JaVa\nScRiPt:alert(1)"));
        assert!(!is_safe_href("vbscript:msgbox(1)"));
        assert!(!is_safe_href("data:text/html,<script>alert(1)</script>"));
    }
}
