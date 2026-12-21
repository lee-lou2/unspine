//! Command-line interface for `unspine`.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, bail};
use clap::{Parser, Subcommand, ValueEnum};
use unspine_ai::book_editor::normalize_book_editor_mode;
use unspine_ai::vlm::{OpenAiVlmClient, VlmProvider};
use unspine_core::{AppConfig, EpubCheckStatus, HitlMode, Preset, ReaderProfile};
use unspine_epub::validate::{IssueSeverity, run_epubcheck_cli, validate_epub_bytes};
use unspine_eval::{
    BookRunLedger, RunLedger, generate_book_markdown_report, generate_markdown_report,
    generate_pareto_svg, load_book_truth, load_ground_truth, parse_epub_to_eval_doc,
    parse_markdown_to_eval_doc, score_book_epub, score_document, verify_frozen_manifest,
    verify_frozen_sha256,
};
use unspine_pdf::inspect::inspect_pdf;
use unspine_pdf::render::check_poppler_available;

use crate::pipeline::{
    PipelineEngine, PipelineOptions, convert_inputs_to_epub_with_options, load_inputs_as_pdf_bytes,
};

#[derive(Debug, Parser)]
#[command(
    name = "unspine",
    version,
    about = "Cut the rigid print spine off PDFs into clean, validated EPUB 3 books"
)]
pub struct Cli {
    /// Optional path to an `unspine.toml` configuration file.
    #[arg(long, global = true)]
    pub config: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Convert a PDF, image(s), or a directory of images into a validated EPUB 3.3 book.
    Convert {
        /// Input PDF file, one or more image files (PNG/JPG/WebP/GIF/BMP/TIFF), or an image directory.
        #[arg(required = true)]
        input: Vec<PathBuf>,
        /// Output EPUB file path.
        #[arg(short, long)]
        output: PathBuf,
        /// Quality/cost preset.
        #[arg(long, value_enum)]
        preset: Option<PresetArg>,
        /// Vision LLM model ID (OpenAI-compatible schema).
        #[arg(long)]
        model: Option<String>,
        /// Vision LLM OpenAI-compatible base URL.
        #[arg(long)]
        base_url: Option<String>,
        /// Target EPUB reader profile.
        #[arg(long, value_enum)]
        profile: Option<ProfileArg>,
        /// Convert vertical-rl CJK text to horizontal LTR layout.
        #[arg(long)]
        horizontalize: bool,
        /// Surgical alignment fusing trusted born-digital PDF text spans onto VLM output (default: true; use `--no-digital-fusion` or `--digital-fusion=false` to disable).
        #[arg(long, num_args = 0..=1, require_equals = true, default_missing_value = "true")]
        digital_fusion: Option<bool>,
        /// Disable born-digital PDF text-layer fusion.
        #[arg(long, conflicts_with = "digital_fusion")]
        no_digital_fusion: bool,
        /// Override local disk cache directory (env: UNSPINE_CACHE_DIR).
        #[arg(long)]
        cache_dir: Option<PathBuf>,
        /// Write the JSON verification report to this path.
        #[arg(long)]
        report: Option<PathBuf>,
        /// Run in offline replay mode (zero external API calls).
        #[arg(long)]
        replay: bool,
        /// Use VLM-First chunk-parallel rolling-state pipeline (enabled by default).
        #[arg(long)]
        vlm_first: bool,
        /// Book-Level Editor DSL mode: same (default), off, spark, wonder, or explicit model ID.
        #[arg(long)]
        book_editor: Option<String>,
        /// Aged-scan 300 DPI retry & targeted model cascade (default: aged-scan-300; off | aged-scan-300 | archival | auto; env: UNSPINE_CASCADE_MODE).
        #[arg(long, value_enum)]
        cascade: Option<CascadeArg>,
        /// Max percentage of book pages allowed for Tier-2 model escalation (default: 15; 0..=100).
        #[arg(long, value_parser = clap::value_parser!(u8).range(0..=100))]
        escalation_budget_pct: Option<u8>,
        /// Human-in-the-loop review mode (default: review-later; auto, ask-on-uncertain, always-review-complex, review-later).
        #[arg(long, value_enum)]
        hitl: Option<HitlArg>,
        /// Non-blocking review mode: complete & build EPUB immediately while keeping review cards inspectable (default).
        #[arg(long, default_value_t = false)]
        review_later: bool,
        /// EPUB 3.3 `titlepage` landmark separation (default: true; use `--no-titlepage-landmark` or `--titlepage-landmark=false` to disable).
        #[arg(long, num_args = 0..=1, require_equals = true, default_missing_value = "true")]
        titlepage_landmark: Option<bool>,
        /// Disable EPUB 3.3 `titlepage` landmark separation (keep page-1 titlepage in TOC).
        #[arg(long, conflicts_with = "titlepage_landmark")]
        no_titlepage_landmark: bool,
        /// Optional JSON or TOML file containing a `RuleSet` of conversion rules.
        #[arg(long)]
        rules: Option<PathBuf>,
        /// Optional inline natural-language conversion rule (repeatable).
        #[arg(long = "rule")]
        inline_rules: Vec<String>,
    },

    /// Start the local Axum visual Web Studio server.
    Serve {
        /// Bind host address (default: 127.0.0.1).
        #[arg(long, default_value = "127.0.0.1")]
        host: String,
        /// Bind port (default: 8787).
        #[arg(long, default_value_t = 8787)]
        port: u16,
    },

    /// Inspect a PDF or image(s) locally with zero API calls (page health, CMap verdict, lang, layout).
    Inspect {
        /// Input PDF file, image file, or image directory.
        input: PathBuf,
        /// Emit structured JSON output.
        #[arg(long)]
        json: bool,
    },

    /// Validate an EPUB 3.3 file using the 7-layer Rust validator and optional EPUBCheck CLI.
    Validate {
        /// Input EPUB file path.
        epub: PathBuf,
        /// Reader profile to validate against.
        #[arg(long, value_enum, default_value_t = ProfileArg::Universal)]
        profile: ProfileArg,
        /// Also invoke external W3C EPUBCheck CLI when installed.
        #[arg(long)]
        epubcheck: bool,
    },

    /// Check local dependencies (Poppler, Java/EPUBCheck) and probe configured AI providers.
    Doctor,

    /// Score EPUB or Markdown outputs against a multilingual ground-truth corpus.
    Eval {
        /// Corpus root directory (e.g. `corpus/v1`).
        #[arg(long)]
        corpus: PathBuf,
        /// Results directory containing `<tool>/<doc_id>.(epub|md)` (or flat `<doc_id>.(epub|md)`).
        #[arg(long)]
        results: PathBuf,
        /// Corpus split to evaluate (e.g. `dev`, `test`, `test-real`).
        #[arg(long, default_value = "dev")]
        split: String,
        /// Optional path to write the Markdown comparison report.
        #[arg(long)]
        out_md: Option<PathBuf>,
        /// Optional path to write the Pareto frontier SVG chart.
        #[arg(long)]
        out_svg: Option<PathBuf>,
    },

    /// Score book-scale EPUB outputs against a frozen book evaluation split.
    EvalBook {
        /// Corpus root directory (e.g. `corpus/v1`).
        #[arg(long)]
        corpus: PathBuf,
        /// Results directory containing `runs.jsonl` or `<tool>/<doc_id>.epub`.
        #[arg(long)]
        results: PathBuf,
        /// Book corpus split to evaluate (default: `test-book`).
        #[arg(long, default_value = "test-book")]
        split: String,
        /// Optional path to write the Markdown comparison report.
        #[arg(long)]
        out_md: Option<PathBuf>,
    },

    /// Internal isolated PDF preflight worker executed under `RLIMIT_AS`.
    #[command(name = "__preflight-pdf", hide = true)]
    PreflightPdf {
        /// Path to the PDF file, or `-` to read from stdin.
        path: PathBuf,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum PresetArg {
    Fast,
    Balanced,
    #[value(name = "max_accuracy")]
    MaxAccuracy,
}

impl From<PresetArg> for Preset {
    fn from(v: PresetArg) -> Self {
        match v {
            PresetArg::Fast => Self::Fast,
            PresetArg::Balanced => Self::Balanced,
            PresetArg::MaxAccuracy => Self::MaxAccuracy,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum ProfileArg {
    Universal,
    #[value(name = "kindle_friendly")]
    KindleFriendly,
    #[value(name = "strict_epub3")]
    StrictEpub3,
}

impl From<ProfileArg> for ReaderProfile {
    fn from(v: ProfileArg) -> Self {
        match v {
            ProfileArg::Universal => Self::Universal,
            ProfileArg::KindleFriendly => Self::KindleFriendly,
            ProfileArg::StrictEpub3 => Self::StrictEpub3,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum, PartialEq, Eq)]
pub enum CascadeArg {
    Off,
    Auto,
    Archival,
    #[value(name = "aged-scan-300", alias = "aged_scan_300")]
    AgedScan300,
    #[value(name = "aged-scan-wonder", alias = "aged_scan_wonder")]
    AgedScanWonder,
}

impl CascadeArg {
    pub fn as_option_string(self) -> Option<String> {
        match self {
            Self::Off => None,
            Self::Auto => Some("auto".into()),
            Self::Archival => Some("archival".into()),
            Self::AgedScan300 => Some("aged-scan-300".into()),
            Self::AgedScanWonder => Some("aged-scan-wonder".into()),
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum, PartialEq, Eq)]
pub enum HitlArg {
    Auto,
    #[value(name = "ask-on-uncertain", alias = "ask_on_uncertain")]
    AskOnUncertain,
    #[value(name = "always-review-complex", alias = "always_review_complex")]
    AlwaysReviewComplex,
    #[value(name = "review-later", alias = "review_later")]
    ReviewLater,
}

impl From<HitlArg> for HitlMode {
    fn from(v: HitlArg) -> Self {
        match v {
            HitlArg::Auto => Self::Auto,
            HitlArg::AskOnUncertain => Self::AskOnUncertain,
            HitlArg::AlwaysReviewComplex => Self::AlwaysReviewComplex,
            HitlArg::ReviewLater => Self::ReviewLater,
        }
    }
}

pub async fn run() -> anyhow::Result<()> {
    let cli = Cli::parse();
    if let Commands::PreflightPdf { path } = cli.command {
        match unspine_pdf::run_preflight_worker_stdin_or_path(&path) {
            Ok(pages) => {
                println!("{pages}");
                return Ok(());
            }
            Err(err) => {
                eprintln!("{err}");
                std::process::exit(1);
            }
        }
    }
    let default_toml = Path::new("unspine.toml");
    let toml_path = cli
        .config
        .as_deref()
        .or_else(|| default_toml.exists().then_some(default_toml));
    let mut config = AppConfig::load(toml_path)?;

    match cli.command {
        Commands::Convert {
            input,
            output,
            preset,
            model,
            base_url,
            profile,
            horizontalize,
            digital_fusion,
            no_digital_fusion,
            cache_dir,
            report,
            replay,
            vlm_first,
            book_editor,
            cascade,
            escalation_budget_pct,
            hitl,
            review_later,
            titlepage_landmark,
            no_titlepage_landmark,
            rules,
            inline_rules,
        } => {
            if let Some(p) = preset {
                config.preset = p.into();
            }
            if let Some(m) = model {
                let prev_model = config.vision.model.clone();
                config.vision.model = m;
                config.vision.sync_default_rates_for_model(&prev_model);
            }
            if let Some(u) = base_url {
                config.vision.base_url = u;
            }
            if let Some(pr) = profile {
                config.epub.reader_profile = pr.into();
            }
            if horizontalize {
                config.epub.horizontalize_vertical = true;
            }
            if let Some(cd) = cache_dir {
                config.cache_dir = cd.to_string_lossy().into_owned();
            }
            let effective_digital_fusion = if no_digital_fusion {
                Some(false)
            } else {
                digital_fusion
            };
            let effective_titlepage_landmark = if no_titlepage_landmark {
                Some(false)
            } else {
                titlepage_landmark
            };
            let options = build_convert_pipeline_options(
                &mut config,
                vlm_first,
                book_editor.as_deref(),
                effective_digital_fusion,
                cascade,
                escalation_budget_pct,
                hitl,
                review_later,
                effective_titlepage_landmark,
            );
            if let Some(rules_path) = rules {
                let raw = std::fs::read(&rules_path)?;
                let loaded = if rules_path
                    .extension()
                    .and_then(|s| s.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("toml"))
                {
                    let txt = std::str::from_utf8(&raw).map_err(|_| {
                        unspine_core::AppError::Config("--rules TOML must be UTF-8".into())
                    })?;
                    let parsed = toml::from_str::<unspine_core::RuleSet>(txt).map_err(|e| {
                        unspine_core::AppError::Config(format!("invalid --rules TOML: {e}"))
                    })?;
                    unspine_core::validate_rules(
                        &parsed.rules,
                        config.server.max_active_rules.max(1),
                        config.server.max_rule_chars.max(1),
                    )
                    .map_err(|e| {
                        unspine_core::AppError::Config(format!("invalid --rules TOML: {e}"))
                    })?;
                    parsed
                } else {
                    crate::rules_store::parse_rules_json_strict(
                        &raw,
                        config.server.max_active_rules.max(1),
                        config.server.max_rule_chars.max(1),
                    )?
                };
                config.pipeline.rules =
                    unspine_core::RuleSet::merge_precedence(&config.pipeline.rules, &loaded);
            }
            for rule_text in inline_rules {
                let r = crate::rules_store::build_rule_from_cli_text(
                    &rule_text,
                    config.server.max_rule_chars.max(1),
                )?;
                config.pipeline.rules.rules.push(r);
            }
            let mut options = options;
            if !config.pipeline.rules.is_empty() {
                options.rules = config.pipeline.rules.clone();
            }
            config.validate()?;
            let (verify_report, telemetry) =
                convert_inputs_to_epub_with_options(&input, &output, &config, replay, &options)
                    .await?;
            if let Some(report_path) = report {
                if let Some(parent) = report_path.parent()
                    && !parent.as_os_str().is_empty()
                {
                    std::fs::create_dir_all(parent)?;
                }
                let mut report_val = serde_json::to_value(&verify_report)?;
                if let Some(obj) = report_val.as_object_mut() {
                    obj.insert("telemetry".into(), serde_json::to_value(&telemetry)?);
                }
                let json = serde_json::to_vec_pretty(&report_val)?;
                std::fs::write(&report_path, json)?;
            }

            let input_label = if input.len() == 1 {
                input[0].display().to_string()
            } else {
                format!("{} (+{} more)", input[0].display(), input.len() - 1)
            };
            println!("Converted {} -> {}", input_label, output.display());
            println!(
                "Pages: {} | Structure proxy score: {:.1}/100 ({}) | Tier-A valid: {} | EPUBCheck: {:?} | Degraded: {} | Cost: ${:.4}",
                verify_report.pages.len(),
                verify_report.structure_proxy_score,
                verify_report.ground_truth_basis,
                verify_report.epub_tier_a_passed,
                verify_report.epubcheck_status,
                verify_report.degraded_pages.len(),
                verify_report.cost_by_tier_usd.total_usd,
            );
            println!(
                "NativeFast: {} | VLM: {} | Tokens: {}/{} | Cost: ${:.4} | Elapsed: {}ms",
                telemetry.native_fast_pages,
                telemetry.vlm_pages,
                telemetry.tokens_in,
                telemetry.tokens_out,
                telemetry.total_cost_usd,
                telemetry.elapsed_ms,
            );
            if let Some(be) = &telemetry.book_editor {
                println!(
                    "BookEditor: model={} | cache_hit={} | ops={}/{} (rej={}) | inv={:.4} | rollback={} | tok={}/{} | cost=${:.4}",
                    be.model,
                    be.cache_hit,
                    be.ops_applied,
                    be.ops_total,
                    be.ops_rejected,
                    be.invariance_score,
                    be.rolled_back,
                    be.input_tokens,
                    be.output_tokens,
                    be.estimated_usd,
                );
            }
            if config.pipeline.digital_fusion
                || telemetry.fusion_pages_applied > 0
                || telemetry.fusion_pages_rejected_untrusted > 0
            {
                println!(
                    "DigitalFusion: applied={} | rejected_untrusted={} | char_edits={}",
                    telemetry.fusion_pages_applied,
                    telemetry.fusion_pages_rejected_untrusted,
                    telemetry.fusion_char_edits,
                );
            }
            if config.pipeline.cascade_mode.is_some()
                || telemetry.cascade_dpi300_retries > 0
                || telemetry.cascade_spark_escalations > 0
                || telemetry.cascade_wonder_escalations > 0
            {
                println!(
                    "Cascade: mode={} | dpi300_retries={} | spark={} | wonder={} | accepted={}",
                    config.pipeline.cascade_mode.as_deref().unwrap_or("off"),
                    telemetry.cascade_dpi300_retries,
                    telemetry.cascade_spark_escalations,
                    telemetry.cascade_wonder_escalations,
                    telemetry.cascade_accepted,
                );
            }
            for caveat in &verify_report.caveats {
                println!("  note: {caveat}");
            }
            Ok(())
        }

        Commands::Serve { host, port } => {
            #[cfg(feature = "web")]
            {
                let engine = PipelineEngine::new(config)?;
                println!("unspine Web Studio -> http://{host}:{port}");
                crate::server::serve(engine, &host, port).await
            }
            #[cfg(not(feature = "web"))]
            {
                let _ = (host, port);
                bail!("this binary was built without the `web` feature")
            }
        }

        Commands::Inspect { input, json } => {
            let _temp_pdf;
            let inspect_path = if input.is_file()
                && std::fs::read(&input)
                    .map(|b| {
                        b.get(..b.len().min(1024))
                            .is_some_and(|h| h.windows(5).any(|w| w == b"%PDF-"))
                    })
                    .unwrap_or(false)
            {
                input.clone()
            } else {
                let (_, pdf_bytes) = load_inputs_as_pdf_bytes(std::slice::from_ref(&input)).await?;
                let tmp = tempfile::Builder::new()
                    .prefix("unspine_inspect_")
                    .suffix(".pdf")
                    .tempfile()?;
                std::fs::write(tmp.path(), &pdf_bytes)?;
                let p = tmp.path().to_path_buf();
                _temp_pdf = Some(tmp);
                p
            };
            let (meta, pages) = inspect_pdf(&inspect_path)?;
            if json {
                let clip_map = detect_cropbox_clips_mediabox(&inspect_path, meta.page_count);
                let payload = serde_json::json!({
                    "metadata": meta,
                    "pages": pages.iter().map(|p| {
                        serde_json::json!({
                            "page_num": p.page_num,
                            "lang": p.detected_lang,
                            "writing_direction": p.writing_direction,
                            "likely_two_column": p.likely_two_column,
                            "is_blank": p.is_blank,
                            "rotation_deg": p.transform.rotation_deg,
                            "cropbox_clips_mediabox": clip_map.get(&p.page_num).copied().unwrap_or(false),
                            "image_coverage_pct": p.image_coverage_pct,
                            "image_count": p.images.len(),
                            "vector_count": p.vectors.len(),
                            "text_health": p.text_health,
                        })
                    }).collect::<Vec<_>>(),
                });
                println!("{}", serde_json::to_string_pretty(&payload)?);
            } else {
                println!(
                    "File: {} | Pages: {} | Title: {} | Embedded fonts: {}",
                    input.display(),
                    meta.page_count,
                    meta.title.as_deref().unwrap_or("(untitled)"),
                    meta.has_embedded_fonts,
                );
                if !meta.outline.is_empty() {
                    println!("Outline entries: {}", meta.outline.len());
                }
                for p in &pages {
                    println!(
                        "  p.{:>3} | lang={:<6} | dir={:?} | 2col={:<5} | chars={:<5} | img={:>4.1}% | cmap={:?} | tr3={:.2}",
                        p.page_num,
                        p.detected_lang.as_bcp47(),
                        p.writing_direction,
                        p.likely_two_column,
                        p.text_health.char_count,
                        p.image_coverage_pct,
                        p.text_health.verdict,
                        p.text_health.tr3_invisible_ratio,
                    );
                }
            }
            Ok(())
        }

        Commands::Validate {
            epub,
            profile,
            epubcheck,
        } => {
            let bytes = std::fs::read(&epub)
                .with_context(|| format!("failed to read {}", epub.display()))?;
            let target_profile: ReaderProfile = profile.into();
            let mut report = validate_epub_bytes(&bytes, target_profile);
            if epubcheck {
                report.epubcheck = run_epubcheck_cli(&epub);
            }

            let errors = report
                .issues
                .iter()
                .filter(|i| i.severity == IssueSeverity::Error)
                .count();
            let warnings = report
                .issues
                .iter()
                .filter(|i| i.severity == IssueSeverity::Warning)
                .count();
            println!(
                "EPUB: {} | Profile: {:?} | Valid: {} | Chapters: {} | Assets: {} | Errors: {} | Warnings: {} | EPUBCheck: {:?}",
                epub.display(),
                target_profile,
                report.valid,
                report.chapter_count,
                report.asset_count,
                errors,
                warnings,
                report.epubcheck,
            );
            for issue in &report.issues {
                println!(
                    "  [{:?}] L{} {} @ {}: {}",
                    issue.severity, issue.layer, issue.code, issue.location, issue.message
                );
            }
            let epubcheck_failed = matches!(report.epubcheck, EpubCheckStatus::Failed { .. });
            if !report.valid || epubcheck_failed {
                bail!("EPUB validation failed");
            }
            Ok(())
        }

        Commands::Doctor => run_doctor(&config).await,

        Commands::Eval {
            corpus,
            results,
            split,
            out_md,
            out_svg,
        } => run_eval(
            &corpus,
            &results,
            &split,
            out_md.as_deref(),
            out_svg.as_deref(),
        ),

        Commands::EvalBook {
            corpus,
            results,
            split,
            out_md,
        } => run_eval_book(&corpus, &results, &split, out_md.as_deref()),

        Commands::PreflightPdf { .. } => unreachable!("handled before config loading"),
    }
}

async fn run_doctor(config: &AppConfig) -> anyhow::Result<()> {
    println!("unspine doctor");
    let poppler = check_poppler_available();
    println!(
        "  Poppler pdftoppm : {} ({})",
        if poppler.available { "OK" } else { "MISSING" },
        poppler
            .pdftoppm_version
            .as_deref()
            .unwrap_or("install poppler / poppler-utils"),
    );
    println!(
        "  Poppler pdftotext: {}",
        if poppler.pdftotext_available {
            "OK"
        } else {
            "MISSING"
        }
    );
    println!(
        "  Poppler pdfinfo  : {}",
        if poppler.pdfinfo_available {
            "OK"
        } else {
            "MISSING"
        }
    );

    let java_ok = Command::new("java").arg("-version").output().is_ok();
    let epubcheck_jar = find_epubcheck_jar();
    println!(
        "  Java runtime     : {}",
        if java_ok { "OK" } else { "MISSING (optional)" }
    );
    println!(
        "  EPUBCheck JAR    : {}",
        epubcheck_jar
            .as_deref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "not found (optional)".into())
    );

    let safe = config.safe_view();
    println!(
        "  Vision config    : model={} base={} key={}",
        safe.vision.model,
        safe.vision.base_url,
        if safe.vision.key_configured {
            safe.vision.key_hint.as_deref().unwrap_or("set")
        } else {
            "missing"
        }
    );
    if safe.vision.key_configured {
        match OpenAiVlmClient::new(config.vision.clone()) {
            Ok(client) => match client.probe().await {
                Ok(msg) => println!("  Vision probe     : OK ({msg})"),
                Err(e) => println!("  Vision probe     : FAIL ({e})"),
            },
            Err(e) => println!("  Vision probe     : FAIL ({e})"),
        }
    }
    Ok(())
}

fn detect_cropbox_clips_mediabox(
    pdf_path: &Path,
    page_count: u32,
) -> std::collections::HashMap<u32, bool> {
    let mut out = std::collections::HashMap::new();
    let max_pages = page_count.min(200);
    if max_pages == 0 {
        return out;
    }
    let mut cmd = Command::new("pdfinfo");
    cmd.arg("-box")
        .arg("-f")
        .arg("1")
        .arg("-l")
        .arg(max_pages.to_string())
        .arg(pdf_path);
    let Ok(output) =
        unspine_pdf::run_poppler_command(&mut cmd, std::time::Duration::from_secs(15), "pdfinfo")
    else {
        return out;
    };
    if !output.status.success() {
        return out;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut current_page: Option<u32> = None;
    let mut media_box: Option<[f32; 4]> = None;
    let mut crop_box: Option<[f32; 4]> = None;

    let flush = |page: Option<u32>,
                 mb: Option<[f32; 4]>,
                 cb: Option<[f32; 4]>,
                 map: &mut std::collections::HashMap<u32, bool>| {
        if let (Some(p), Some(m), Some(c)) = (page, mb, cb) {
            let clips =
                c[0] > m[0] + 0.5 || c[1] > m[1] + 0.5 || c[2] < m[2] - 0.5 || c[3] < m[3] - 0.5;
            map.insert(p, clips);
        }
    };

    for line in stdout.lines() {
        let Some((k, v)) = line.split_once(':') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        if let Some(rest) = key.strip_prefix("Page ")
            && let Some(num_str) = rest.split_whitespace().next()
            && let Ok(pnum) = num_str.parse::<u32>()
        {
            if current_page != Some(pnum) {
                flush(current_page, media_box, crop_box, &mut out);
                current_page = Some(pnum);
                media_box = None;
                crop_box = None;
            }
            if key.ends_with("MediaBox") {
                media_box = parse_pdfinfo_box_vals(val);
            } else if key.ends_with("CropBox") {
                crop_box = parse_pdfinfo_box_vals(val);
            }
        } else if key == "MediaBox" {
            current_page.get_or_insert(1);
            media_box = parse_pdfinfo_box_vals(val);
        } else if key == "CropBox" {
            current_page.get_or_insert(1);
            crop_box = parse_pdfinfo_box_vals(val);
        }
    }
    flush(current_page, media_box, crop_box, &mut out);
    out
}

fn parse_pdfinfo_box_vals(val: &str) -> Option<[f32; 4]> {
    let nums: Vec<f32> = val
        .split_whitespace()
        .filter_map(|t| t.parse::<f32>().ok())
        .collect();
    if nums.len() == 4 {
        Some([nums[0], nums[1], nums[2], nums[3]])
    } else {
        None
    }
}

fn find_epubcheck_jar() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("EPUBCHECK_JAR") {
        let pb = PathBuf::from(p);
        if pb.is_file() {
            return Some(pb);
        }
    }
    let manifest_tools = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../bench/.tools");
    for base in [
        PathBuf::from("bench/.tools"),
        PathBuf::from("../../bench/.tools"),
        manifest_tools,
    ] {
        let direct = base.join("epubcheck/epubcheck.jar");
        if direct.is_file() {
            return Some(direct);
        }
        if let Ok(entries) = std::fs::read_dir(&base) {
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
    }
    for candidate in [
        "/opt/epubcheck/epubcheck.jar",
        "/usr/share/java/epubcheck.jar",
    ] {
        let pb = PathBuf::from(candidate);
        if pb.is_file() {
            return Some(pb);
        }
    }
    None
}

#[derive(Debug, serde::Deserialize)]
struct RunnerJsonlRow {
    tool: String,
    #[serde(default)]
    tool_version: Option<String>,
    #[serde(default)]
    model_id: Option<String>,
    #[serde(default)]
    provider: Option<String>,
    split: String,
    doc_id: String,
    #[serde(default)]
    output_path: Option<String>,
    #[serde(default)]
    exit_code: i32,
    #[serde(default)]
    cold_ms: Option<u64>,
    #[serde(default)]
    warm_ms: Option<u64>,
    #[serde(default)]
    elapsed_ms: Option<u64>,
    #[serde(default)]
    tokens_in: u64,
    #[serde(default)]
    tokens_out: u64,
    #[serde(default)]
    api_usd: Option<f64>,
}

fn score_output_file(
    gt: &unspine_eval::GroundTruthDoc,
    path: &Path,
) -> anyhow::Result<Option<unspine_eval::DocScore>> {
    if !path.is_file() {
        return Ok(None);
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext == "epub" {
        let bytes = std::fs::read(path)?;
        if bytes.is_empty() {
            return Ok(None);
        }
        let mut val = validate_epub_bytes(&bytes, ReaderProfile::Universal);
        val.epubcheck = run_epubcheck_cli(path);
        let epub_score = epub_valid_score(&val);
        let pred = parse_epub_to_eval_doc(path, &gt.doc_id, gt.lang)?;
        Ok(Some(score_document(gt, &pred, epub_score)))
    } else if ext == "md" {
        let pred = parse_markdown_to_eval_doc(path, &gt.doc_id, gt.lang)?;
        Ok(Some(score_document(gt, &pred, 0.0)))
    } else {
        Ok(None)
    }
}

fn verify_split_integrity(corpus: &Path, split_str: &str) -> anyhow::Result<()> {
    match split_str {
        "test" => {
            verify_frozen_sha256(corpus)?;
            println!("Verified FROZEN.sha256 integrity for split '{split_str}'.");
        }
        "test-real" => {
            verify_frozen_manifest(corpus, "FROZEN_REAL.sha256")?;
            println!("Verified FROZEN_REAL.sha256 integrity for split '{split_str}'.");
        }
        "test-book" => {
            verify_frozen_manifest(corpus, "FROZEN_BOOK.sha256")?;
            println!("Verified FROZEN_BOOK.sha256 integrity for split '{split_str}'.");
        }
        _ => {}
    }
    Ok(())
}

fn run_eval_book(
    corpus: &Path,
    results: &Path,
    split_str: &str,
    out_md: Option<&Path>,
) -> anyhow::Result<()> {
    verify_split_integrity(corpus, split_str)?;

    let split_dir = corpus.join(split_str);
    if !split_dir.is_dir() {
        bail!("corpus split directory not found: {}", split_dir.display());
    }

    let mut truths = Vec::new();
    for entry in std::fs::read_dir(&split_dir)? {
        let entry = entry?;
        let path = entry.path();
        if path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.ends_with(".book_truth.json"))
        {
            truths.push(load_book_truth(&path)?);
        }
    }
    truths.sort_by(|a, b| a.book_id.cmp(&b.book_id));
    if truths.is_empty() {
        bail!(
            "no *.book_truth.json files found in {}",
            split_dir.display()
        );
    }

    let truth_map: std::collections::HashMap<String, &unspine_eval::BookTruthDoc> =
        truths.iter().map(|t| (t.book_id.clone(), t)).collect();

    let mut runs = Vec::new();
    let jsonl_path = results.join("runs.jsonl");
    if jsonl_path.is_file() {
        let raw = std::fs::read_to_string(&jsonl_path)?;
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let row: RunnerJsonlRow = serde_json::from_str(trimmed)
                .with_context(|| format!("failed to parse runs.jsonl row: {trimmed}"))?;
            if row.split != split_str {
                continue;
            }
            let Some(&truth) = truth_map.get(&row.doc_id) else {
                continue;
            };
            let out_path = row.output_path.as_deref().map(|rel| {
                let p = PathBuf::from(rel);
                if p.is_absolute() { p } else { results.join(p) }
            });
            // `eval-book` evaluates EPUB3 book outputs; skip companion raw `.md` rows when `_epub_wrap` exists.
            if out_path
                .as_deref()
                .and_then(|p| p.extension())
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("md"))
            {
                continue;
            }

            let mut api_usd = row.api_usd.unwrap_or(0.0);
            let mut native_fast_pages = None;
            if let Some(ref p) = out_path
                && let Some(parent) = p.parent()
            {
                let report_json = parent.join("report.json");
                if report_json.is_file()
                    && let Ok(txt) = std::fs::read_to_string(&report_json)
                    && let Ok(val) = serde_json::from_str::<serde_json::Value>(&txt)
                {
                    if api_usd == 0.0
                        && let Some(cost) = val
                            .pointer("/cost_by_tier_usd/total_usd")
                            .and_then(|v| v.as_f64())
                    {
                        api_usd = cost;
                    }
                    native_fast_pages = val
                        .pointer("/telemetry/native_fast_pages")
                        .and_then(|v| v.as_u64())
                        .map(|n| n as u32);
                }
            }

            let score = if row.exit_code == 0 {
                if let Some(ref p) = out_path
                    && p.is_file()
                {
                    let ec = run_epubcheck_cli(p);
                    Some(score_book_epub(truth, p, ec)?)
                } else {
                    None
                }
            } else {
                None
            };

            let elapsed = row.elapsed_ms.or(row.warm_ms).or(row.cold_ms).unwrap_or(0);
            runs.push(BookRunLedger {
                tool: row.tool,
                tool_version: row
                    .tool_version
                    .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string()),
                model_id: row.model_id,
                provider: row.provider,
                book_id: row.doc_id,
                pages: truth.pages,
                total_ms: elapsed,
                api_usd,
                native_fast_pages,
                tokens: row.tokens_in + row.tokens_out,
                exit_code: row.exit_code,
                score,
            });
        }
    } else {
        let mut tool_dirs: Vec<(String, PathBuf)> = Vec::new();
        for entry in std::fs::read_dir(results)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_dir() {
                let name = entry.file_name().to_string_lossy().into_owned();
                tool_dirs.push((name, path));
            }
        }
        tool_dirs.sort_by(|a, b| a.0.cmp(&b.0));
        if tool_dirs.is_empty() {
            let fallback_name = results
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("unspine")
                .to_string();
            tool_dirs.push((fallback_name, results.to_path_buf()));
        }

        for (tool_name, dir) in tool_dirs {
            for truth in &truths {
                let candidates = [
                    dir.join(format!("{}.epub", truth.book_id)),
                    dir.join(split_str).join(&truth.book_id).join("out.epub"),
                    dir.join(split_str)
                        .join(&truth.book_id)
                        .join(format!("{}.epub", truth.book_id)),
                ];
                let Some(epub_path) = candidates.iter().find(|p| p.is_file()) else {
                    continue;
                };
                let ec = run_epubcheck_cli(epub_path);
                let score = score_book_epub(truth, epub_path, ec)?;
                runs.push(BookRunLedger {
                    tool: tool_name.clone(),
                    tool_version: env!("CARGO_PKG_VERSION").to_string(),
                    model_id: None,
                    provider: Some("local".to_string()),
                    book_id: truth.book_id.clone(),
                    pages: truth.pages,
                    total_ms: 0,
                    api_usd: 0.0,
                    native_fast_pages: None,
                    tokens: 0,
                    exit_code: 0,
                    score: Some(score),
                });
            }
        }
    }

    if runs.is_empty() {
        bail!(
            "no matching <book_id>.epub results found in {} for split '{split_str}'",
            results.display()
        );
    }

    let md = generate_book_markdown_report(&runs);
    if let Some(md_out) = out_md {
        if let Some(parent) = md_out.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(md_out, &md)?;
        println!("Wrote book Markdown report -> {}", md_out.display());
    } else {
        println!("{md}");
    }

    Ok(())
}

fn run_eval(
    corpus: &Path,
    results: &Path,
    split_str: &str,
    out_md: Option<&Path>,
    out_svg: Option<&Path>,
) -> anyhow::Result<()> {
    verify_split_integrity(corpus, split_str)?;

    let split_dir = corpus.join(split_str);
    if !split_dir.is_dir() {
        bail!("corpus split directory not found: {}", split_dir.display());
    }

    let mut gt_docs = Vec::new();
    for entry in std::fs::read_dir(&split_dir)? {
        let entry = entry?;
        let path = entry.path();
        if path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.ends_with(".ground_truth.json"))
        {
            gt_docs.push(load_ground_truth(&path)?);
        }
    }
    gt_docs.sort_by(|a, b| a.doc_id.cmp(&b.doc_id));
    if gt_docs.is_empty() {
        bail!(
            "no *.ground_truth.json files found in {}",
            split_dir.display()
        );
    }

    let gt_map: std::collections::HashMap<String, &unspine_eval::GroundTruthDoc> =
        gt_docs.iter().map(|g| (g.doc_id.clone(), g)).collect();

    let mut ledgers = Vec::new();
    let jsonl_path = results.join("runs.jsonl");
    if jsonl_path.is_file() {
        let raw = std::fs::read_to_string(&jsonl_path)?;
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let row: RunnerJsonlRow = serde_json::from_str(trimmed)
                .with_context(|| format!("failed to parse runs.jsonl row: {trimmed}"))?;
            if row.split != split_str {
                continue;
            }
            let Some(&gt) = gt_map.get(&row.doc_id) else {
                continue;
            };
            let out_path = row.output_path.as_deref().map(|rel| {
                let p = PathBuf::from(rel);
                if p.is_absolute() { p } else { results.join(p) }
            });

            let mut api_usd = row.api_usd.unwrap_or(0.0);
            if api_usd == 0.0
                && let Some(ref p) = out_path
                && let Some(parent) = p.parent()
            {
                let report_json = parent.join("report.json");
                if report_json.is_file()
                    && let Ok(txt) = std::fs::read_to_string(&report_json)
                    && let Ok(val) = serde_json::from_str::<serde_json::Value>(&txt)
                    && let Some(cost) = val
                        .pointer("/cost_by_tier_usd/total_usd")
                        .and_then(|v| v.as_f64())
                {
                    api_usd = cost;
                }
            }

            let score = if row.exit_code == 0 {
                if let Some(ref p) = out_path {
                    score_output_file(gt, p).unwrap_or(None)
                } else {
                    None
                }
            } else {
                None
            };

            let elapsed = row.elapsed_ms.unwrap_or(0);
            ledgers.push(RunLedger {
                tool: row.tool,
                tool_version: row
                    .tool_version
                    .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string()),
                model_id: row.model_id,
                provider: row.provider,
                split: split_str.to_string(),
                doc_id: row.doc_id,
                cold_ms: row.cold_ms.unwrap_or(elapsed),
                warm_ms: row.warm_ms.unwrap_or(elapsed),
                api_usd,
                tokens: row.tokens_in + row.tokens_out,
                exit_code: row.exit_code,
                score,
            });
        }
    } else {
        let mut tool_dirs: Vec<(String, PathBuf)> = Vec::new();
        for entry in std::fs::read_dir(results)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_dir() {
                let name = entry.file_name().to_string_lossy().into_owned();
                tool_dirs.push((name, path));
            }
        }
        tool_dirs.sort_by(|a, b| a.0.cmp(&b.0));
        if tool_dirs.is_empty() {
            let fallback_name = results
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("unspine")
                .to_string();
            tool_dirs.push((fallback_name, results.to_path_buf()));
        }

        for (tool_name, dir) in tool_dirs {
            for gt in &gt_docs {
                let candidates = [
                    dir.join(format!("{}.epub", gt.doc_id)),
                    dir.join(format!("{}.md", gt.doc_id)),
                    dir.join(split_str).join(&gt.doc_id).join("out.epub"),
                    dir.join(split_str).join(&gt.doc_id).join("out.md"),
                    dir.join(split_str)
                        .join(&gt.doc_id)
                        .join(format!("{}.md", gt.doc_id)),
                ];
                let mut found = None;
                for cand in &candidates {
                    if let Some(sc) = score_output_file(gt, cand)? {
                        found = Some(sc);
                        break;
                    }
                }
                let Some(sc) = found else {
                    continue;
                };
                ledgers.push(RunLedger {
                    tool: tool_name.clone(),
                    tool_version: env!("CARGO_PKG_VERSION").to_string(),
                    model_id: None,
                    provider: Some("local".to_string()),
                    split: split_str.to_string(),
                    doc_id: gt.doc_id.clone(),
                    cold_ms: 0,
                    warm_ms: 0,
                    api_usd: 0.0,
                    tokens: 0,
                    exit_code: 0,
                    score: Some(sc),
                });
            }
        }
    }

    if ledgers.is_empty() {
        bail!(
            "no matching <doc_id>.epub or <doc_id>.md results found in {} for split '{split_str}'",
            results.display()
        );
    }

    let md = generate_markdown_report(&ledgers);
    if let Some(md_out) = out_md {
        if let Some(parent) = md_out.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(md_out, &md)?;
        println!("Wrote Markdown report -> {}", md_out.display());
    } else {
        println!("{md}");
    }

    if let Some(svg_out) = out_svg {
        if let Some(parent) = svg_out.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        let svg = generate_pareto_svg(&ledgers);
        std::fs::write(svg_out, svg)?;
        println!("Wrote Pareto SVG -> {}", svg_out.display());
    }

    Ok(())
}

fn epub_valid_score(report: &unspine_epub::validate::ValidationReport) -> f64 {
    let errors = report
        .issues
        .iter()
        .filter(|i| i.severity == IssueSeverity::Error)
        .count();
    let warnings = report
        .issues
        .iter()
        .filter(|i| i.severity == IssueSeverity::Warning)
        .count();
    if errors == 0 && report.valid {
        (1.0 - 0.02 * (warnings.min(10) as f64)).max(0.80)
    } else if errors <= 5 {
        0.50
    } else {
        0.20
    }
}

#[allow(clippy::too_many_arguments)]
fn build_convert_pipeline_options(
    config: &mut AppConfig,
    vlm_first: bool,
    book_editor: Option<&str>,
    digital_fusion: Option<bool>,
    cascade: Option<CascadeArg>,
    escalation_budget_pct: Option<u8>,
    hitl: Option<HitlArg>,
    review_later: bool,
    titlepage_landmark: Option<bool>,
) -> PipelineOptions {
    if vlm_first {
        config.vlm_first = true;
        config.pipeline.vlm_first = true;
    }
    if let Some(df) = digital_fusion {
        config.pipeline.digital_fusion = df;
    }
    if let Some(raw_editor) = book_editor {
        config.pipeline.book_editor = normalize_book_editor_mode(raw_editor);
    }
    if let Some(c) = cascade {
        config.pipeline.cascade_mode = c.as_option_string();
    }
    if let Some(pct) = escalation_budget_pct {
        config.pipeline.escalation_budget_pct = pct.min(100);
    }
    if let Some(h) = hitl {
        config.hitl_mode = h.into();
    }
    if review_later {
        config.hitl_mode = HitlMode::ReviewLater;
    }
    if let Some(tp) = titlepage_landmark {
        config.pipeline.titlepage_landmark = tp;
    }
    PipelineOptions::from(&*config)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_convert_defaults_to_winning_m2_rc_pipeline_and_supports_opt_outs() {
        // 1. ZERO extra flags: winning M2 RC pipeline is ON by default.
        let default_cli = Cli::try_parse_from(["unspine", "convert", "in.pdf", "-o", "out.epub"])
            .expect("parse default convert");
        let Commands::Convert {
            vlm_first,
            book_editor,
            digital_fusion,
            no_digital_fusion,
            cascade,
            escalation_budget_pct,
            hitl,
            review_later,
            titlepage_landmark,
            no_titlepage_landmark,
            cache_dir,
            ..
        } = default_cli.command
        else {
            panic!("expected Convert");
        };
        assert!(cache_dir.is_none());
        let mut cfg_default = AppConfig::default();
        let opts_default = build_convert_pipeline_options(
            &mut cfg_default,
            vlm_first,
            book_editor.as_deref(),
            if no_digital_fusion {
                Some(false)
            } else {
                digital_fusion
            },
            cascade,
            escalation_budget_pct,
            hitl,
            review_later,
            if no_titlepage_landmark {
                Some(false)
            } else {
                titlepage_landmark
            },
        );
        assert_eq!(opts_default, PipelineOptions::default());
        assert!(cfg_default.vlm_first);
        assert_eq!(cfg_default.pipeline.book_editor.as_deref(), Some("same"));
        assert!(cfg_default.pipeline.digital_fusion);
        assert_eq!(
            cfg_default.pipeline.cascade_mode.as_deref(),
            Some("aged-scan-300")
        );
        assert_eq!(cfg_default.pipeline.escalation_budget_pct, 15);
        assert!(cfg_default.pipeline.titlepage_landmark);
        assert_eq!(cfg_default.hitl_mode, HitlMode::ReviewLater);

        // 2. Clean opt-outs via `--no-titlepage-landmark`, `--no-digital-fusion`, `--book-editor off`,
        //    `--cascade off`, and `--cache-dir`.
        let opt_out_cli = Cli::try_parse_from([
            "unspine",
            "convert",
            "in.pdf",
            "-o",
            "out.epub",
            "--no-titlepage-landmark",
            "--no-digital-fusion",
            "--book-editor",
            "off",
            "--cascade",
            "off",
            "--cache-dir",
            "/tmp/test-cache",
        ])
        .expect("parse opt-out flags");
        let Commands::Convert {
            vlm_first,
            book_editor,
            digital_fusion,
            no_digital_fusion,
            cascade,
            escalation_budget_pct,
            hitl,
            review_later,
            titlepage_landmark,
            no_titlepage_landmark,
            cache_dir,
            ..
        } = opt_out_cli.command
        else {
            panic!("expected Convert");
        };
        assert_eq!(cache_dir.as_deref(), Some(Path::new("/tmp/test-cache")));
        let mut cfg_opt_out = AppConfig::default();
        let opts_out = build_convert_pipeline_options(
            &mut cfg_opt_out,
            vlm_first,
            book_editor.as_deref(),
            if no_digital_fusion {
                Some(false)
            } else {
                digital_fusion
            },
            cascade,
            escalation_budget_pct,
            hitl,
            review_later,
            if no_titlepage_landmark {
                Some(false)
            } else {
                titlepage_landmark
            },
        );
        assert!(opts_out.vlm_first);
        assert!(opts_out.book_editor.is_none());
        assert!(!opts_out.digital_fusion);
        assert!(opts_out.cascade_mode.is_none());
        assert!(!opts_out.titlepage_landmark);

        // 3. Explicit `=false` form (`--titlepage-landmark=false --digital-fusion=false`).
        let eq_cli = Cli::try_parse_from([
            "unspine",
            "convert",
            "--titlepage-landmark=false",
            "--digital-fusion=false",
            "in.pdf",
            "-o",
            "out.epub",
        ])
        .expect("parse =false flags");
        let Commands::Convert {
            digital_fusion,
            titlepage_landmark,
            input,
            ..
        } = eq_cli.command
        else {
            panic!("expected Convert");
        };
        assert_eq!(input, vec![PathBuf::from("in.pdf")]);
        assert_eq!(digital_fusion, Some(false));
        assert_eq!(titlepage_landmark, Some(false));

        // 4. Explicit bare `--titlepage-landmark` before positional input never swallows input path!
        let bare_cli = Cli::try_parse_from([
            "unspine",
            "convert",
            "--titlepage-landmark",
            "--digital-fusion",
            "--book-editor",
            "spark",
            "--cascade",
            "archival",
            "--escalation-budget-pct",
            "20",
            "--hitl",
            "auto",
            "in.pdf",
            "-o",
            "out.epub",
        ])
        .expect("parse bare flags before input");
        let Commands::Convert {
            vlm_first,
            book_editor,
            digital_fusion,
            no_digital_fusion,
            cascade,
            escalation_budget_pct,
            hitl,
            review_later,
            titlepage_landmark,
            no_titlepage_landmark,
            input,
            ..
        } = bare_cli.command
        else {
            panic!("expected Convert");
        };
        assert_eq!(input, vec![PathBuf::from("in.pdf")]);
        let mut cfg_combined = AppConfig::default();
        let opts_combined = build_convert_pipeline_options(
            &mut cfg_combined,
            vlm_first,
            book_editor.as_deref(),
            if no_digital_fusion {
                Some(false)
            } else {
                digital_fusion
            },
            cascade,
            escalation_budget_pct,
            hitl,
            review_later,
            if no_titlepage_landmark {
                Some(false)
            } else {
                titlepage_landmark
            },
        );
        assert!(opts_combined.vlm_first);
        assert_eq!(opts_combined.book_editor.as_deref(), Some("spark"));
        assert!(opts_combined.digital_fusion);
        assert_eq!(opts_combined.cascade_mode.as_deref(), Some("archival"));
        assert_eq!(opts_combined.escalation_budget_pct, 20);
        assert!(opts_combined.titlepage_landmark);
        assert_eq!(cfg_combined.hitl_mode, HitlMode::Auto);
    }
}
