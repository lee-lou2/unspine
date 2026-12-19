//! Run ledger persistence, frozen corpus SHA-256 verification, Markdown tables, and Pareto SVG.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Component, Path};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use unspine_core::AppError;

use crate::metrics::DocScore;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunLedger {
    pub tool: String,
    pub tool_version: String,
    #[serde(default)]
    pub model_id: Option<String>,
    #[serde(default)]
    pub provider: Option<String>,
    pub split: String,
    pub doc_id: String,
    pub cold_ms: u64,
    pub warm_ms: u64,
    pub api_usd: f64,
    pub tokens: u64,
    pub exit_code: i32,
    #[serde(default)]
    pub score: Option<DocScore>,
}

/// Verify every file listed in `<corpus_dir>/FROZEN.sha256` AND ensure no unhashed files
/// were quietly added under `<corpus_dir>/test/`.
pub fn verify_frozen_sha256(corpus_dir: &Path) -> Result<(), AppError> {
    let manifest_path = corpus_dir.join("FROZEN.sha256");
    let content = fs::read_to_string(&manifest_path).map_err(|e| {
        AppError::Eval(format!(
            "missing or unreadable frozen lockfile {}: {e}",
            manifest_path.display()
        ))
    })?;

    let mut errors = Vec::new();
    let mut listed_test_files: HashSet<String> = HashSet::new();
    let mut entries_checked = 0usize;

    for (line_no, raw_line) in content.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((expected_hex, rel_raw)) = line
            .split_once("  ")
            .or_else(|| line.split_once(' '))
            .map(|(h, p)| (h.trim(), p.trim()))
        else {
            errors.push(format!("line {}: malformed entry `{line}`", line_no + 1));
            continue;
        };
        if expected_hex.len() != 64 || !expected_hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            errors.push(format!(
                "line {}: invalid SHA-256 hex `{expected_hex}`",
                line_no + 1
            ));
            continue;
        }
        let rel_path = Path::new(rel_raw);
        if rel_path.is_absolute()
            || rel_path
                .components()
                .any(|c| matches!(c, Component::ParentDir))
        {
            errors.push(format!("line {}: unsafe path `{rel_raw}`", line_no + 1));
            continue;
        }
        if rel_raw.starts_with("test/") {
            listed_test_files.insert(rel_raw.to_string());
        }
        let full = corpus_dir.join(rel_path);
        match fs::read(&full) {
            Ok(bytes) => {
                let actual = hex::encode(Sha256::digest(&bytes));
                if !actual.eq_ignore_ascii_case(expected_hex) {
                    errors.push(format!(
                        "hash mismatch `{rel_raw}`: expected {expected_hex}, got {actual}"
                    ));
                }
                entries_checked += 1;
            }
            Err(e) => errors.push(format!("missing frozen file `{rel_raw}`: {e}")),
        }
    }

    if entries_checked == 0 {
        return Err(AppError::Eval("FROZEN.sha256 contains zero entries".into()));
    }

    let test_dir = corpus_dir.join("test");
    if test_dir.is_dir() {
        let mut disk_test_files = Vec::new();
        collect_relative_files(corpus_dir, &test_dir, &mut disk_test_files)?;
        for f in disk_test_files {
            if !listed_test_files.contains(&f) {
                errors.push(format!("unhashed file inside frozen test/: `{f}`"));
            }
        }
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(AppError::Eval(format!(
            "frozen corpus integrity check failed:\n- {}",
            errors.join("\n- ")
        )))
    }
}

fn collect_relative_files(root: &Path, dir: &Path, out: &mut Vec<String>) -> Result<(), AppError> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            collect_relative_files(root, &path, out)?;
        } else if path.is_file() {
            let rel = path
                .strip_prefix(root)
                .map_err(|e| AppError::Eval(format!("strip prefix error: {e}")))?;
            let posix = rel.to_string_lossy().replace('\\', "/");
            if !posix.ends_with(".DS_Store") {
                out.push(posix);
            }
        }
    }
    Ok(())
}

#[derive(Clone)]
struct ToolKey {
    tool: String,
    version: String,
    model: String,
    provider: String,
}

impl ToolKey {
    fn from_ledger(l: &RunLedger) -> Self {
        Self {
            tool: l.tool.clone(),
            version: l.tool_version.clone(),
            model: l.model_id.clone().unwrap_or_else(|| "none".into()),
            provider: l.provider.clone().unwrap_or_else(|| "local".into()),
        }
    }

    fn sort_key(&self) -> (&str, &str, &str, &str) {
        (&self.tool, &self.version, &self.model, &self.provider)
    }

    fn display_label(&self) -> String {
        if self.model == "none" {
            format!("{} ({})", self.tool, self.version)
        } else {
            format!("{} [{}]", self.tool, self.model)
        }
    }
}

struct ToolAgg {
    key: ToolKey,
    total_docs: usize,
    ok_docs: usize,
    m1: f64,
    cer: f64,
    crit: f64,
    m2: f64,
    m3: f64,
    m4: f64,
    m5: f64,
    m6: f64,
    core_90: f64,
    comp_100: f64,
    cost_usd: f64,
    cold_ms_avg: f64,
    warm_ms_avg: f64,
    tokens: u64,
    assertions_pass: usize,
    has_epub_score: bool,
}

fn aggregate_tools(ledgers: &[RunLedger]) -> Vec<ToolAgg> {
    let mut groups: BTreeMap<(String, String, String, String), Vec<&RunLedger>> = BTreeMap::new();
    for l in ledgers {
        let k = ToolKey::from_ledger(l);
        groups
            .entry((k.tool, k.version, k.model, k.provider))
            .or_default()
            .push(l);
    }
    let mut aggs = Vec::new();
    for ((tool, version, model, provider), rows) in groups {
        let total = rows.len().max(1) as f64;
        let mut ok = 0usize;
        let mut m1 = 0.0;
        let mut cer = 0.0;
        let mut crit = 0.0;
        let mut m2 = 0.0;
        let mut m3 = 0.0;
        let mut m4 = 0.0;
        let mut m5 = 0.0;
        let mut m6 = 0.0;
        let mut core = 0.0;
        let mut comp = 0.0;
        let mut asserts = 0usize;
        let mut has_epub = false;

        // Failed/missing docs stay in denominator as 0.0 (no silent exclusion!).
        for r in &rows {
            if r.exit_code == 0
                && let Some(sc) = &r.score
            {
                ok += 1;
                m1 += sc.m1_text;
                cer += sc.cer;
                crit += sc.crit_tok_f1;
                m2 += sc.m2_reading_order;
                m3 += sc.m3_structure;
                m4 += sc.m4_tables;
                m5 += sc.m5_figures;
                m6 += sc.m6_epub_valid;
                core += sc.core_score_90;
                comp += sc.composite_100;
                if sc.m6_epub_valid > 0.0 {
                    has_epub = true;
                }
                if sc.binary_assertions.all_pass() {
                    asserts += 1;
                }
            }
        }
        let cost_usd: f64 = rows.iter().map(|r| r.api_usd).sum();
        let cold_ms_avg: f64 = rows.iter().map(|r| r.cold_ms as f64).sum::<f64>() / total;
        let warm_ms_avg: f64 = rows.iter().map(|r| r.warm_ms as f64).sum::<f64>() / total;
        let tokens: u64 = rows.iter().map(|r| r.tokens).sum();

        aggs.push(ToolAgg {
            key: ToolKey {
                tool,
                version,
                model,
                provider,
            },
            total_docs: rows.len(),
            ok_docs: ok,
            m1: m1 / total,
            cer: cer / total,
            crit: crit / total,
            m2: m2 / total,
            m3: m3 / total,
            m4: m4 / total,
            m5: m5 / total,
            m6: m6 / total,
            core_90: core / total,
            comp_100: comp / total,
            cost_usd,
            cold_ms_avg,
            warm_ms_avg,
            tokens,
            assertions_pass: asserts,
            has_epub_score: has_epub,
        });
    }
    aggs.sort_by(|a, b| {
        b.core_90
            .total_cmp(&a.core_90)
            .then_with(|| a.key.sort_key().cmp(&b.key.sort_key()))
    });
    aggs
}

/// Generate transparent End-to-End EPUB3 (M1–M6) and Core Extraction (M1–M5) Markdown tables,
/// per-language breakdown, and an honest loss/failure report.
pub fn generate_markdown_report(ledgers: &[RunLedger]) -> String {
    if ledgers.is_empty() {
        return "# Benchmark Report\n\nNo benchmark runs recorded.\n".into();
    }
    let aggs = aggregate_tools(ledgers);
    let mut out = String::new();
    out.push_str("# Benchmark Report (Deterministic Evaluation)\n\n");
    out.push_str(
        "> Failed, crashed, or timed-out documents stay in the denominator as `0.0` (no silent exclusions).  \n",
    );
    out.push_str(
        "> Markdown-only parsers are scored fairly in the **Core Extraction (M1–M5 / 90)** table and are never penalized for lacking native EPUB3 packaging.\n\n",
    );

    // Table 1: End-to-End EPUB3 (M1–M6 / 100)
    let epub_aggs: Vec<_> = aggs.iter().filter(|a| a.has_epub_score).collect();
    if !epub_aggs.is_empty() {
        out.push_str("## 1. End-to-End PDF → EPUB3 (M1–M6 / 100)\n\n");
        out.push_str(
            "| Tool | Version | Model / Provider | Docs | M1 Text | CER | CritTok | M2 Order | M3 Struct | M4 Table | M5 Fig | M6 EPUB | Core/90 | **Comp/100** | API $ | Cold/Warm ms | Tokens | Assert |\n",
        );
        out.push_str(
            "|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|\n",
        );
        for a in epub_aggs {
            out.push_str(&format!(
                "| {} | `{}` | `{}` / `{}` | {}/{} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {:.2} | **{:.2}** | ${:.4} | {:.0}/{:.0} | {} | {}/{} |\n",
                a.key.tool,
                a.key.version,
                a.key.model,
                a.key.provider,
                a.ok_docs,
                a.total_docs,
                a.m1,
                a.cer,
                a.crit,
                a.m2,
                a.m3,
                a.m4,
                a.m5,
                a.m6,
                a.core_90,
                a.comp_100,
                a.cost_usd,
                a.cold_ms_avg,
                a.warm_ms_avg,
                a.tokens,
                a.assertions_pass,
                a.total_docs
            ));
        }
        out.push('\n');
    }

    // Table 2: Core Extraction (M1–M5 / 90) — all tools
    out.push_str("## 2. Core Extraction Comparison (M1–M5 / 90, EPUB-agnostic)\n\n");
    out.push_str(
        "| Tool | Version | Model / Provider | Docs | M1 Text | CER | CritTok | M2 Order | M3 Struct | M4 Table | M5 Fig | **Core/90** | API $ | Cold/Warm ms | Tokens |\n",
    );
    out.push_str("|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|\n");
    for a in &aggs {
        out.push_str(&format!(
            "| {} | `{}` | `{}` / `{}` | {}/{} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | **{:.2}** | ${:.4} | {:.0}/{:.0} | {} |\n",
            a.key.tool,
            a.key.version,
            a.key.model,
            a.key.provider,
            a.ok_docs,
            a.total_docs,
            a.m1,
            a.cer,
            a.crit,
            a.m2,
            a.m3,
            a.m4,
            a.m5,
            a.core_90,
            a.cost_usd,
            a.cold_ms_avg,
            a.warm_ms_avg,
            a.tokens
        ));
    }
    out.push('\n');

    // Table 3: Per-Language Breakdown (Core/90)
    let mut by_lang: BTreeMap<(String, String), Vec<f64>> = BTreeMap::new();
    for l in ledgers {
        let lang_str = l
            .score
            .as_ref()
            .map(|s| s.lang.as_bcp47().to_string())
            .unwrap_or_else(|| "unknown".into());
        let val = if l.exit_code == 0 {
            l.score.as_ref().map(|s| s.core_score_90).unwrap_or(0.0)
        } else {
            0.0
        };
        by_lang
            .entry((ToolKey::from_ledger(l).display_label(), lang_str))
            .or_default()
            .push(val);
    }
    if !by_lang.is_empty() {
        out.push_str("## 3. Per-Language Core/90 Breakdown\n\n");
        out.push_str("| Tool | Lang | Docs | Mean Core/90 |\n|---|---|---:|---:|\n");
        for ((tool, lang), vals) in by_lang {
            let mean = vals.iter().sum::<f64>() / vals.len().max(1) as f64;
            out.push_str(&format!(
                "| {tool} | `{lang}` | {} | {:.2} |\n",
                vals.len(),
                mean
            ));
        }
        out.push('\n');
    }

    // Section 4: Honest Failures, Assertion Misses & Losses
    out.push_str("## 4. Failures, Assertion Misses & Losses\n\n");
    let mut flagged = 0usize;
    for l in ledgers {
        if l.exit_code != 0 || l.score.is_none() {
            flagged += 1;
            out.push_str(&format!(
                "- **FAIL** `{}` on `{}` (`{}`): exit_code={}, score=none\n",
                l.tool, l.doc_id, l.split, l.exit_code
            ));
        } else if let Some(sc) = &l.score
            && !sc.binary_assertions.all_pass()
        {
            flagged += 1;
            let ba = &sc.binary_assertions;
            let mut failed_names = Vec::new();
            if !ba.zero_nfd_jamo {
                failed_names.push("zero_nfd_jamo");
            }
            if !ba.zero_pua_fffd {
                failed_names.push("zero_pua_fffd");
            }
            if !ba.zero_kangxi {
                failed_names.push("zero_kangxi");
            }
            if !ba.noteref_bijection {
                failed_names.push("noteref_bijection");
            }
            if !ba.zero_dot_leaders {
                failed_names.push("zero_dot_leaders");
            }
            if !ba.zero_raw_figure_placeholders {
                failed_names.push("zero_raw_figure_placeholders");
            }
            out.push_str(&format!(
                "- **ASSERTION** `{}` on `{}` (`{}`): failed `{}` (Core/90={:.2})\n",
                l.tool,
                l.doc_id,
                l.split,
                failed_names.join(", "),
                sc.core_score_90
            ));
        }
    }

    // Per-doc head-to-head loss report against the highest-scoring aggregate tool.
    if aggs.len() >= 2 {
        let leader = &aggs[0].key.tool;
        let mut leader_scores: BTreeMap<&str, f64> = BTreeMap::new();
        for l in ledgers {
            if l.tool == *leader {
                let val = if l.exit_code == 0 {
                    l.score.as_ref().map(|s| s.core_score_90).unwrap_or(0.0)
                } else {
                    0.0
                };
                leader_scores.insert(l.doc_id.as_str(), val);
            }
        }
        for l in ledgers {
            if l.tool == *leader {
                continue;
            }
            let rival = if l.exit_code == 0 {
                l.score.as_ref().map(|s| s.core_score_90).unwrap_or(0.0)
            } else {
                0.0
            };
            if let Some(&ls) = leader_scores.get(l.doc_id.as_str())
                && rival > ls + 0.01
            {
                flagged += 1;
                out.push_str(&format!(
                    "- **LOSS** leader `{leader}` ({:.2}) trailed `{}` ({:.2}) on `{}` (Δ={:+.2})\n",
                    ls,
                    l.tool,
                    rival,
                    l.doc_id,
                    ls - rival
                ));
            }
        }
    }

    if flagged == 0 {
        out.push_str("- None recorded.\n");
    }
    out
}

fn pareto_indices(points: &[(f64, f64)]) -> Vec<usize> {
    // Minimize x (cost or latency), maximize y (score).
    let mut keep = Vec::new();
    for (i, &(xi, yi)) in points.iter().enumerate() {
        let dominated = points
            .iter()
            .enumerate()
            .any(|(j, &(xj, yj))| j != i && xj <= xi && yj >= yi && (xj < xi || yj > yi));
        if !dominated {
            keep.push(i);
        }
    }
    keep.sort_by(|&a, &b| points[a].0.total_cmp(&points[b].0));
    keep
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// Generate a crisp, self-contained publication-grade dual-panel Pareto SVG:
/// left = Core/90 vs API Cost ($), right = Core/90 vs Warm Latency (s/doc).
pub fn generate_pareto_svg(ledgers: &[RunLedger]) -> String {
    const W: f64 = 880.0;
    const H: f64 = 400.0;
    const PALETTE: &[&str] = &[
        "#1f6feb", "#d9480f", "#2b8a3e", "#6741d9", "#0b7285", "#c2255c", "#5c7cfa", "#e67700",
    ];
    let aggs = aggregate_tools(ledgers);

    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {W} {H}\" width=\"{W}\" height=\"{H}\" font-family=\"ui-sans-serif, -apple-system, BlinkMacSystemFont, sans-serif\">\n"
    );
    svg.push_str(&format!(
        "<rect width=\"{W}\" height=\"{H}\" fill=\"#ffffff\" rx=\"10\" stroke=\"#e5e7eb\"/>\n"
    ));
    svg.push_str(
        "<text x=\"28\" y=\"34\" font-size=\"16\" font-weight=\"700\" fill=\"#111827\">unspine Benchmark — Quality vs Cost &amp; Latency Pareto Frontier</text>\n",
    );
    svg.push_str(
        "<text x=\"28\" y=\"52\" font-size=\"11\" fill=\"#6b7280\">Core Extraction Score (M1–M5 / 90, higher is better) · Failed docs scored 0.0</text>\n",
    );

    if aggs.is_empty() {
        svg.push_str(
            "<text x=\"440\" y=\"215\" text-anchor=\"middle\" font-size=\"13\" fill=\"#6b7280\">No run ledger entries available</text>\n</svg>\n",
        );
        return svg;
    }

    let cost_pts: Vec<(f64, f64)> = aggs.iter().map(|a| (a.cost_usd, a.core_90)).collect();
    let lat_pts: Vec<(f64, f64)> = aggs
        .iter()
        .map(|a| (a.warm_ms_avg / 1000.0, a.core_90))
        .collect();

    render_panel(
        &mut svg,
        58.0,
        82.0,
        355.0,
        245.0,
        "API Cost ($ / run)",
        &aggs,
        &cost_pts,
        PALETTE,
        "$",
    );
    render_panel(
        &mut svg,
        488.0,
        82.0,
        355.0,
        245.0,
        "Warm Latency (s / doc)",
        &aggs,
        &lat_pts,
        PALETTE,
        "s",
    );

    // Bottom legend
    let mut lx = 28.0;
    let ly = 376.0;
    for (idx, a) in aggs.iter().enumerate() {
        let color = PALETTE[idx % PALETTE.len()];
        let label = escape_xml(&a.key.display_label());
        svg.push_str(&format!(
            "<circle cx=\"{lx:.1}\" cy=\"{:.1}\" r=\"5\" fill=\"{color}\"/>\n",
            ly - 4.0
        ));
        svg.push_str(&format!(
            "<text x=\"{:.1}\" y=\"{ly:.1}\" font-size=\"11\" fill=\"#374151\">{label}</text>\n",
            lx + 10.0
        ));
        lx += (label.len() as f64 * 6.5 + 32.0).max(95.0);
        if lx > W - 120.0 {
            break;
        }
    }

    svg.push_str("</svg>\n");
    svg
}

#[allow(clippy::too_many_arguments)]
fn render_panel(
    svg: &mut String,
    px: f64,
    py: f64,
    pw: f64,
    ph: f64,
    x_label: &str,
    aggs: &[ToolAgg],
    points: &[(f64, f64)],
    palette: &[&str],
    unit: &str,
) {
    let max_x = points
        .iter()
        .map(|p| p.0)
        .fold(0.0_f64, f64::max)
        .max(if unit == "$" { 0.05 } else { 1.0 })
        * 1.15;

    svg.push_str(&format!(
        "<rect x=\"{px}\" y=\"{py}\" width=\"{pw}\" height=\"{ph}\" fill=\"#f9fafb\" stroke=\"#d1d5db\"/>\n"
    ));

    // Horizontal Y grid (0, 30, 60, 90)
    for yv in [0.0, 30.0, 60.0, 90.0] {
        let yy = py + ph - (yv / 90.0) * ph;
        svg.push_str(&format!(
            "<line x1=\"{px}\" y1=\"{yy:.1}\" x2=\"{:.1}\" y2=\"{yy:.1}\" stroke=\"#e5e7eb\" stroke-dasharray=\"3,3\"/>\n",
            px + pw
        ));
        svg.push_str(&format!(
            "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"end\" font-size=\"10\" fill=\"#6b7280\">{yv:.0}</text>\n",
            px - 8.0,
            yy + 3.0
        ));
    }

    // X ticks (0, 50%, 100%)
    for frac in [0.0, 0.5, 1.0] {
        let xx = px + frac * pw;
        let val = frac * max_x;
        let lbl = if unit == "$" {
            format!("${val:.2}")
        } else {
            format!("{val:.1}s")
        };
        svg.push_str(&format!(
            "<text x=\"{xx:.1}\" y=\"{:.1}\" text-anchor=\"middle\" font-size=\"10\" fill=\"#6b7280\">{lbl}</text>\n",
            py + ph + 16.0
        ));
    }
    svg.push_str(&format!(
        "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" font-size=\"11\" font-weight=\"600\" fill=\"#374151\">{x_label}</text>\n",
        px + pw / 2.0,
        py + ph + 34.0
    ));

    let map_xy = |(x, y): (f64, f64)| -> (f64, f64) {
        let sx = px + (x.clamp(0.0, max_x) / max_x) * pw;
        let sy = py + ph - (y.clamp(0.0, 90.0) / 90.0) * ph;
        (sx, sy)
    };

    // Pareto frontier dashed line
    let frontier = pareto_indices(points);
    if frontier.len() >= 2 {
        let poly = frontier
            .iter()
            .map(|&i| {
                let (sx, sy) = map_xy(points[i]);
                format!("{sx:.1},{sy:.1}")
            })
            .collect::<Vec<_>>()
            .join(" ");
        svg.push_str(&format!(
            "<polyline points=\"{poly}\" fill=\"none\" stroke=\"#111827\" stroke-width=\"1.6\" stroke-dasharray=\"5,4\" opacity=\"0.75\"/>\n"
        ));
    }

    // Data points
    for (idx, a) in aggs.iter().enumerate() {
        let (sx, sy) = map_xy(points[idx]);
        let color = palette[idx % palette.len()];
        let is_pareto = frontier.contains(&idx);
        let stroke = if is_pareto { "#111827" } else { "#ffffff" };
        let short = escape_xml(&a.key.tool);
        svg.push_str(&format!(
            "<circle cx=\"{sx:.1}\" cy=\"{sy:.1}\" r=\"6.5\" fill=\"{color}\" stroke=\"{stroke}\" stroke-width=\"1.8\"/>\n"
        ));
        let anchor = if sx > px + pw - 70.0 { "end" } else { "start" };
        let dx = if anchor == "end" { -9.0 } else { 9.0 };
        svg.push_str(&format!(
            "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"{anchor}\" font-size=\"10\" fill=\"#111827\">{short} ({:.1})</text>\n",
            sx + dx,
            sy - 5.0,
            a.core_90
        ));
    }
}
