pub mod commands;

use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "mempalace-rs", about = "AI memory palace — store, search, remember")]
pub struct Cli {
    #[arg(long, env = "MEMPALACE_PALACE_PATH", global = true)]
    pub palace: Option<PathBuf>,
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Guided onboarding and AAAK bootstrap
    Init {
        dir: PathBuf,
    },
    /// Mine project files or conversations into the palace
    Mine {
        dir: PathBuf,
        #[arg(long, default_value = "projects")]
        mode: String,
        #[arg(long)]
        wing: Option<String>,
    },
    /// Semantic search across the palace
    Search {
        query: String,
        #[arg(long)]
        wing: Option<String>,
        #[arg(long)]
        room: Option<String>,
        #[arg(short = 'n', long, default_value = "5")]
        results: usize,
    },
    /// Load L0 + L1 wake-up context
    WakeUp {
        #[arg(long)]
        wing: Option<String>,
    },
    /// Palace overview
    Status,
    /// Start HTTP MCP server
    Serve {
        #[arg(long, env = "MEMPALACE_HTTP_PORT", default_value = "8080")]
        port: u16,
        #[arg(long, env = "MEMPALACE_HTTP_HOST", default_value = "127.0.0.1")]
        host: String,
    },
    /// Health check (used by Docker HEALTHCHECK)
    Health,
    /// Migrate a Python MemPalace ChromaDB palace to SurrealDB
    Migrate {
        #[arg(long)]
        from_chromadb: PathBuf,
        #[arg(long)]
        to: PathBuf,
    },
    /// Split concatenated transcripts into per-session files
    Split {
        dir: PathBuf,
        #[arg(long)]
        dry_run: bool,
        #[arg(long, default_value = "1")]
        min_sessions: usize,
    },
}

pub async fn run(cli: Cli) -> anyhow::Result<()> {
    match cli.command {
        Commands::Init { dir } => commands::init::run(dir).await,
        Commands::Mine { dir, mode, wing } => commands::mine::run(dir, mode, wing).await,
        Commands::Search {
            query,
            wing,
            room,
            results,
        } => commands::search::run(query, wing, room, results).await,
        Commands::WakeUp { wing } => commands::wake_up::run(wing).await,
        Commands::Status => commands::status::run().await,
        Commands::Serve { port, host } => commands::serve::run(host, port).await,
        Commands::Health => {
            println!("ok");
            Ok(())
        }
        Commands::Migrate { from_chromadb, to } => {
            commands::migrate::run(from_chromadb, to).await
        }
        Commands::Split {
            dir,
            dry_run,
            min_sessions,
        } => commands::split::run(dir, dry_run, min_sessions).await,
    }
}
