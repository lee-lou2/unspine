mod chat_edit;
mod cli;
pub mod engine_api;
mod pipeline;
mod rules_store;
#[cfg(feature = "web")]
mod server;
mod showcase;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let _ = dotenvy::dotenv();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "unspine=info,tower_http=info".into()),
        )
        .init();
    cli::run().await
}
