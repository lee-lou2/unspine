use clap::Parser;

#[derive(Debug, Parser)]
#[command(name = "unspine", version, about = "Cut the rigid print spine off PDFs into clean, validated EPUB 3 books")]
pub struct Cli {}

pub async fn run() -> anyhow::Result<()> {
    let _cli = Cli::parse();
    Ok(())
}
