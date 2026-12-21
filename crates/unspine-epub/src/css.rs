//! Theme-neutral CJK-first e-reader typography CSS bundle.
//!
//! Hard rule: never hardcode `background`/`background-color`/`color` on `html`, `body`,
//! `p`, `h1..h6`, `table`, or `aside`. All surfaces use translucent neutral tints so
//! Apple Books, Kindle, Kobo, Readium, Foliate, and the Axum studio render Light, Sepia,
//! and Dark themes natively without fighting reader overrides.

use unspine_core::{BookIr, ReaderProfile, StyleOverrides, StyleTextAlign, WritingDirection};

/// Render safe, allowlisted typography CSS from `StyleOverrides`.
///
/// Emits ONLY font-size, line-height, horizontal margins, text-align, paragraph margin-bottom,
/// heading scale, and compact table padding — zero `color`/`background`, zero `url()`,
/// zero `@import`, and zero `writing-mode`.
pub fn render_style_overrides(overrides: &StyleOverrides) -> String {
    let ov = overrides.sanitized();
    if ov.is_empty() {
        return String::new();
    }

    let mut out = String::with_capacity(256);
    out.push_str("\n/* User style overrides (safe allowlist) */\n");

    let mut body_decls = Vec::new();
    if let Some(fs) = ov.font_size_em {
        body_decls.push(format!("  font-size: {fs:.2}em;"));
    }
    if let Some(lh) = ov.line_height {
        body_decls.push(format!("  line-height: {lh:.2};"));
    }
    if let Some(mh) = ov.margin_h_pct {
        body_decls.push(format!("  margin-left: {mh:.2}%;"));
        body_decls.push(format!("  margin-right: {mh:.2}%;"));
    }
    if let Some(align) = ov.text_align {
        let val = match align {
            StyleTextAlign::Start => "start",
            StyleTextAlign::Justify => "justify",
        };
        body_decls.push(format!("  text-align: {val};"));
    }
    if !body_decls.is_empty() {
        out.push_str("html:lang(ko) body, html:lang(ja) body, html:lang(zh) body, body {\n");
        for decl in body_decls {
            out.push_str(&decl);
            out.push('\n');
        }
        out.push_str("}\n");
    }
    if let Some(lh) = ov.line_height {
        out.push_str(&format!(
            "html:lang(ko) p, html:lang(ja) p, html:lang(zh) p, p {{\n  line-height: {lh:.2};\n}}\n"
        ));
    }

    if let Some(ps) = ov.paragraph_spacing_em {
        out.push_str(&format!("p {{\n  margin-bottom: {ps:.2}em;\n}}\n"));
    }

    if let Some(scale) = ov.heading_scale {
        out.push_str(&format!(
            "h1 {{ font-size: {:.2}em; }}\nh2 {{ font-size: {:.2}em; }}\nh3 {{ font-size: {:.2}em; }}\n",
            1.62 * scale,
            1.32 * scale,
            1.14 * scale,
        ));
    }

    if let Some(compact) = ov.table_compact {
        if compact {
            out.push_str(
                "table {\n  font-size: 0.76em;\n  line-height: 1.35;\n}\nth, td {\n  padding: 0.28em 0.32em;\n}\n",
            );
        } else {
            out.push_str(
                "table {\n  font-size: 0.86em;\n  line-height: 1.42;\n}\nth, td {\n  padding: 0.42em 0.50em;\n}\n",
            );
        }
    }

    out
}

/// Build the exact CSS bundle embedded at `OEBPS/styles/unspine.css` and served to
/// the Axum preview iframe (single source of truth).
pub fn build_css_bundle(ir: &BookIr, profile: ReaderProfile) -> String {
    let has_vertical = ir.metadata.writing_direction == WritingDirection::VerticalRl
        || ir
            .chapters
            .iter()
            .any(|c| c.writing_direction == Some(WritingDirection::VerticalRl));
    let is_kindle = profile == ReaderProfile::KindleFriendly;
    let is_strict = profile == ReaderProfile::StrictEpub3;

    let mut out = String::with_capacity(6144);
    out.push_str(BASE_CSS);

    if !is_kindle {
        out.push_str(DARK_MEDIA_CSS);
    }

    if is_strict {
        out.push_str(STRICT_TYPOGRAPHY_CSS);
    }

    out.push_str(CJK_KO_CSS);
    out.push_str(CJK_JA_CSS);
    out.push_str(CJK_ZH_CSS);

    if has_vertical {
        out.push_str(VERTICAL_RL_CSS);
    }

    if let Some(ov) = ir.style_overrides.as_ref().filter(|o| !o.is_empty()) {
        out.push_str(&render_style_overrides(ov));
    }

    out
}

const BASE_CSS: &str = r#"@charset "UTF-8";

/* Theme-neutral root: reader controls Light / Sepia / Dark canvas and ink. */
html {
  -webkit-text-size-adjust: 100%;
  text-size-adjust: 100%;
}

body {
  margin: 0 5%;
  padding: 0;
  line-height: 1.62;
  orphans: 2;
  widows: 2;
}

h1, h2, h3, h4, h5, h6 {
  font-weight: 700;
  line-height: 1.28;
  text-align: start;
  hyphens: none;
  -webkit-hyphens: none;
  break-after: avoid;
  page-break-after: avoid;
  margin: 1.7em 0 0.6em 0;
}

h1 { font-size: 1.62em; margin-top: 1.1em; }
h2 { font-size: 1.32em; }
h3 { font-size: 1.14em; }
h4, h5, h6 { font-size: 1em; }

p {
  margin: 0 0 0.78em 0;
  text-indent: 0;
}

ul, ol {
  margin: 0.7em 0 0.9em 0;
  padding-inline-start: 1.6em;
}

li {
  margin: 0.28em 0;
}

a {
  text-decoration: underline;
  text-decoration-thickness: 0.06em;
  text-underline-offset: 0.14em;
}

blockquote {
  margin: 1.15em 0;
  padding: 0.55em 0 0.55em 1em;
  border-left: 3px solid rgba(128, 128, 128, 0.45);
  opacity: 0.92;
}

aside.callout {
  margin: 1.25em 0;
  padding: 0.8em 1em;
  background-color: rgba(128, 128, 128, 0.08);
  border-left: 3px solid rgba(128, 128, 128, 0.55);
  border-radius: 3px;
  break-inside: avoid;
  page-break-inside: avoid;
}

aside.callout-warning {
  border-left-width: 4px;
  border-left-style: double;
}

aside.callout-pull-quote {
  background-color: transparent;
  border-left: 2px solid rgba(128, 128, 128, 0.4);
  font-size: 1.08em;
  font-style: italic;
  margin: 1.3em 6%;
}

aside.callout > .callout-title {
  font-weight: 700;
  font-size: 0.92em;
  margin: 0 0 0.35em 0;
}

aside.margin-note {
  margin: 0.9em 0 0.9em 1.2em;
  padding: 0.45em 0.75em;
  font-size: 0.86em;
  line-height: 1.5;
  border-left: 2px solid rgba(128, 128, 128, 0.35);
  opacity: 0.88;
}

code {
  font-family: ui-monospace, "SF Mono", Menlo, Consolas, monospace;
  font-size: 0.88em;
  background-color: rgba(128, 128, 128, 0.10);
  padding: 0.08em 0.24em;
  border-radius: 2px;
  white-space: pre-wrap;
  word-break: normal;
  overflow-wrap: anywhere;
}

pre {
  margin: 1.1em 0;
  padding: 0.75em 0.9em;
  background-color: rgba(128, 128, 128, 0.08);
  border: 1px solid rgba(128, 128, 128, 0.22);
  border-radius: 3px;
  font-family: ui-monospace, "SF Mono", Menlo, Consolas, monospace;
  font-size: 0.82em;
  line-height: 1.48;
  white-space: pre-wrap;
  word-break: normal;
  overflow-wrap: anywhere;
  overflow-x: auto;
  break-inside: avoid;
  page-break-inside: avoid;
}

pre code {
  background-color: transparent;
  padding: 0;
  font-size: inherit;
}

.underline { text-decoration: underline; }
.small-caps { font-variant: small-caps; }

.em-dot {
  text-emphasis-style: filled dot;
  -webkit-text-emphasis: filled dot;
  text-emphasis-position: over right;
  -webkit-text-emphasis-position: over right;
}

.tcy {
  text-combine-upright: all;
  -webkit-text-combine: horizontal;
}

figure {
  margin: 1.25em 0;
  padding: 0;
  text-align: center;
  break-inside: avoid;
  page-break-inside: avoid;
}

figure.figure-full {
  margin: 1.4em 0;
}

img {
  max-width: 100%;
  height: auto;
}

figure img {
  max-width: 100%;
  max-height: 85vh;
  width: auto;
  height: auto;
  display: block;
  margin: 0 auto;
}

span.inline-figure img,
img.inline-icon {
  display: inline;
  height: 1.1em;
  width: auto;
  vertical-align: -0.15em;
}

figcaption {
  margin-top: 0.45em;
  font-size: 0.85em;
  line-height: 1.45;
  opacity: 0.78;
  text-align: start;
}

figure.table-wrap {
  margin: 1.2em 0;
  text-align: start;
  break-inside: auto;
  page-break-inside: auto;
}

table {
  width: 100%;
  border-collapse: collapse;
  font-size: 0.86em;
  line-height: 1.42;
  margin: 0.45em 0;
  font-variant-numeric: tabular-nums;
}

table caption {
  caption-side: top;
  text-align: start;
  font-size: 0.92em;
  font-weight: 600;
  margin-bottom: 0.4em;
  opacity: 0.85;
}

thead {
  display: table-header-group;
}

tr {
  break-inside: avoid;
  page-break-inside: avoid;
}

th, td {
  padding: 0.42em 0.5em;
  border-bottom: 1px solid rgba(128, 128, 128, 0.28);
  text-align: start;
  vertical-align: top;
  word-break: normal;
  overflow-wrap: anywhere;
}

th {
  font-weight: 700;
  background-color: rgba(128, 128, 128, 0.10);
  border-bottom: 1.5px solid rgba(128, 128, 128, 0.45);
}

tbody tr:nth-child(even) {
  background-color: rgba(128, 128, 128, 0.04);
}

table.compact {
  font-size: 0.76em;
  line-height: 1.35;
}

table.compact th,
table.compact td {
  padding: 0.28em 0.32em;
}

details.table-fallback-text {
  margin-top: 0.5em;
  font-size: 0.82em;
  opacity: 0.9;
}

details.table-fallback-text > summary {
  cursor: pointer;
  font-weight: 600;
}

div.equation {
  margin: 1.1em 0;
  text-align: center;
  break-inside: avoid;
  page-break-inside: avoid;
  overflow-x: auto;
}

div.equation img.eq-img {
  display: block;
  margin: 0 auto;
  max-width: 94%;
  height: auto;
}

div.equation span.eq-label {
  margin-inline-start: 0.75em;
  font-size: 0.92em;
  opacity: 0.85;
  white-space: nowrap;
}

.math-fallback {
  font-family: ui-monospace, "SF Mono", Menlo, Consolas, monospace;
  font-size: 0.9em;
}

hr.scene-break {
  border: 0;
  border-top: 1px solid rgba(128, 128, 128, 0.35);
  width: 35%;
  margin: 1.6em auto;
}

a.noteref {
  font-size: 0.74em;
  vertical-align: super;
  line-height: 0;
  text-decoration: none;
  padding: 0 0.12em;
}

section.footnotes {
  margin-top: 2.2em;
  padding-top: 0.8em;
  border-top: 1px solid rgba(128, 128, 128, 0.32);
  font-size: 0.86em;
  line-height: 1.55;
}

aside.footnote {
  margin: 0.55em 0;
}

aside.footnote p {
  margin: 0 0 0.35em 0;
}

.pagebreak-hidden {
  display: inline;
  width: 0;
  height: 0;
  overflow: hidden;
  font-size: 0;
  line-height: 0;
}

svg.cover-svg {
  display: block;
  width: 100%;
  height: 100%;
  margin: 0;
  padding: 0;
}
"#;

const DARK_MEDIA_CSS: &str = r#"
@media (prefers-color-scheme: dark) {
  img.dark-invert {
    filter: invert(0.92) hue-rotate(180deg);
  }
  img.dark-plate {
    background-color: #f4f4f2;
    padding: 0.38em;
    border-radius: 4px;
  }
}
"#;

const STRICT_TYPOGRAPHY_CSS: &str = r#"
p {
  hanging-punctuation: allow-end;
}
"#;

const CJK_KO_CSS: &str = r#"
:lang(ko) {
  word-break: keep-all;
  -webkit-word-break: keep-all;
  overflow-wrap: anywhere;
  line-break: strict;
  line-height: 1.74;
  letter-spacing: -0.01em;
  text-align: start;
}

:lang(ko) h1,
:lang(ko) h2,
:lang(ko) h3 {
  word-break: keep-all;
  line-height: 1.34;
}

:lang(ko) td,
:lang(ko) th {
  word-break: normal;
  overflow-wrap: anywhere;
}

:lang(ko) pre,
:lang(ko) code {
  word-break: normal;
  overflow-wrap: anywhere;
  white-space: pre-wrap;
}
"#;

const CJK_JA_CSS: &str = r#"
:lang(ja) {
  word-break: normal;
  line-break: strict;
  line-height: 1.78;
}

ruby {
  ruby-position: over;
  -webkit-ruby-position: before;
  ruby-align: center;
}

rt {
  font-size: 0.5em;
  line-height: 1.1;
  letter-spacing: 0;
}
"#;

const CJK_ZH_CSS: &str = r#"
:lang(zh) {
  word-break: normal;
  line-break: strict;
  line-height: 1.76;
}
"#;

const VERTICAL_RL_CSS: &str = r#"
/* Vertical CJK mode must only apply at root (html/body) for Apple Books compliance. */
html.vertical-rl,
body.vertical-rl {
  writing-mode: vertical-rl;
  -webkit-writing-mode: vertical-rl;
  text-orientation: mixed;
  -webkit-text-orientation: mixed;
  line-height: 1.76;
}

body.vertical-rl {
  margin: 5% 0;
}

body.vertical-rl h1,
body.vertical-rl h2,
body.vertical-rl h3 {
  margin: 0 1.2em 0 0.7em;
}

body.vertical-rl figure img {
  max-height: 85vh;
  max-width: 85vw;
}
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use unspine_core::{BookMetadata, Chapter, LangTag};

    fn sample_ir(lang: LangTag, dir: WritingDirection) -> BookIr {
        BookIr {
            schema_version: 1,
            metadata: BookMetadata {
                identifier: "urn:uuid:00000000-0000-0000-0000-000000000001".into(),
                title: "Test".into(),
                subtitle: None,
                authors: vec!["Author".into()],
                language: lang,
                writing_direction: dir,
                cover_asset_id: None,
                source_filename: "test.pdf".into(),
                source_pages: 1,
                modified_utc: "2026-01-01T00:00:00Z".into(),
            },
            chapters: vec![Chapter {
                id: "ch-001".into(),
                title: "One".into(),
                language: None,
                writing_direction: None,
                start_page: 1,
                end_page: 1,
                blocks: vec![],
                footnotes: vec![],
                is_titlepage: false,
            }],
            assets: vec![],
            style_overrides: None,
        }
    }

    #[test]
    fn css_bundle_is_theme_neutral_for_root_and_text() {
        let ir = sample_ir(LangTag::Ko, WritingDirection::LtrHorizontal);
        let css = build_css_bundle(&ir, ReaderProfile::Universal);
        assert!(css.contains(":lang(ko)"));
        assert!(css.contains("word-break: keep-all"));
        assert!(css.contains("overflow-wrap: anywhere"));
        assert!(css.contains("white-space: pre-wrap"));
        assert!(css.contains(".tcy"));
        assert!(css.contains(".em-dot"));
        assert!(css.contains("img.dark-plate"));
        assert!(css.contains("table.compact"));
        assert!(!css.contains("writing-mode: vertical-rl"));

        // Verify no hardcoded colors on html/body/p/table/aside blocks.
        let lower = css.to_ascii_lowercase();
        for forbidden in [
            "#fff",
            "#ffffff",
            "#000",
            "#000000",
            "#111",
            "color: black",
            "background: white",
        ] {
            assert!(
                !lower.contains(forbidden),
                "found hardcoded color {forbidden}"
            );
        }
    }

    #[test]
    fn css_bundle_emits_vertical_rl_only_when_used() {
        let ir = sample_ir(LangTag::Ja, WritingDirection::VerticalRl);
        let css = build_css_bundle(&ir, ReaderProfile::Universal);
        assert!(css.contains("writing-mode: vertical-rl"));
        assert!(css.contains("-webkit-writing-mode: vertical-rl"));
        assert!(css.contains("text-combine-upright: all"));
        assert!(css.contains("-webkit-text-combine: horizontal"));
    }

    #[test]
    fn style_overrides_render_only_allowlisted_safe_css() {
        assert_eq!(render_style_overrides(&StyleOverrides::default()), "");

        let ov = StyleOverrides {
            font_size_em: Some(5.0),
            line_height: Some(1.85),
            margin_h_pct: Some(25.0),
            text_align: Some(StyleTextAlign::Justify),
            paragraph_spacing_em: Some(1.1),
            heading_scale: Some(1.2),
            table_compact: Some(true),
        };
        let snippet = render_style_overrides(&ov);
        assert!(snippet.contains("font-size: 2.00em;"));
        assert!(snippet.contains("line-height: 1.85;"));
        assert!(snippet.contains("margin-left: 15.00%;"));
        assert!(snippet.contains("margin-right: 15.00%;"));
        assert!(snippet.contains("text-align: justify;"));
        assert!(snippet.contains("margin-bottom: 1.10em;"));
        assert!(snippet.contains("h1 { font-size: 1.94em; }"));
        assert!(snippet.contains("padding: 0.28em 0.32em;"));

        let lower = snippet.to_ascii_lowercase();
        for banned in ["color", "background", "url(", "@import", "writing-mode"] {
            assert!(
                !lower.contains(banned),
                "unexpected token {banned} in:\n{snippet}"
            );
        }

        let mut ir = sample_ir(LangTag::Ko, WritingDirection::LtrHorizontal);
        ir.style_overrides = Some(ov);
        let full = build_css_bundle(&ir, ReaderProfile::Universal);
        assert!(full.contains("/* User style overrides (safe allowlist) */"));
        assert!(full.contains("font-size: 2.00em;"));
    }
}
