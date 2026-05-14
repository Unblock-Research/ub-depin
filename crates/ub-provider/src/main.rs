use clap::{Parser, Subcommand};
use std::path::PathBuf;
use tracing::info;

mod config;
mod provider;
mod auth;

#[derive(Parser)]
#[command(
    name = "ub-provider",
    about = "UB Network Provider — Share your CPU, GPU, and storage to earn UBR tokens",
    version = "0.1.0",
    long_about = "Connect your machine to the Unblock Research decentralized network.\nContribute compute and storage resources, earn UBR tokens.\n\nGet started:\n  1. Generate an API key in the UB Personal dApp (Settings → API Keys)\n  2. Run: ub-provider auth login --did <your-did> --api-key <key>\n  3. Run: ub-provider start"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    /// Chain RPC endpoint
    #[arg(long, default_value = "http://localhost:9000", global = true)]
    chain_rpc: String,
}

#[derive(Subcommand)]
enum Commands {
    /// Authenticate with your DID and API key
    Auth {
        #[command(subcommand)]
        action: AuthAction,
    },

    /// Start providing resources to the network
    Start {
        /// Share CPU/GPU compute
        #[arg(long)]
        compute: bool,

        /// Share disk storage
        #[arg(long)]
        storage: bool,

        /// Max storage to share (GB)
        #[arg(long, default_value = "100")]
        max_storage_gb: u64,
    },

    /// Stop providing resources
    Stop,

    /// Show current status and earnings
    Status,

    /// Show network statistics
    Network,

    /// Show current configuration
    Config,
}

#[derive(Subcommand)]
enum AuthAction {
    /// Login with DID and API key
    Login {
        /// Your Decentralized Identifier
        #[arg(long)]
        did: String,

        /// API key from the UB Personal dApp
        #[arg(long)]
        api_key: String,
    },

    /// Show current auth status
    Status,

    /// Logout and remove credentials
    Logout,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter("ub_provider=info,depin=info")
        .init();

    let cli = Cli::parse();
    let config_dir = config::config_dir();

    match cli.command {
        Commands::Auth { action } => match action {
            AuthAction::Login { did, api_key } => {
                auth::login(&cli.chain_rpc, &did, &api_key, &config_dir).await?;
            }
            AuthAction::Status => {
                auth::status(&config_dir)?;
            }
            AuthAction::Logout => {
                auth::logout(&config_dir)?;
            }
        },

        Commands::Start { compute, storage, max_storage_gb } => {
            let creds = auth::load_credentials(&config_dir)?;
            info!(did = %creds.did, "Starting UB Provider");
            provider::start(&cli.chain_rpc, &creds, compute, storage, max_storage_gb).await?;
        }

        Commands::Stop => {
            println!("To stop the provider, press Ctrl+C in the running terminal.");
            println!("Or find and kill the process: pkill -f ub-provider");
        }

        Commands::Status => {
            let creds = auth::load_credentials(&config_dir)?;
            provider::status(&cli.chain_rpc, &creds).await?;
        }

        Commands::Network => {
            provider::network_stats(&cli.chain_rpc).await?;
        }

        Commands::Config => {
            config::show(&config_dir)?;
        }
    }

    Ok(())
}
