use clap::{Parser, Subcommand};
use tracing::info;

#[derive(Parser)]
#[command(name = "depin-node", about = "UB DePIN Node - Compute & Storage")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    Run {
        #[arg(short, long, default_value = "http://localhost:9000")]
        chain_rpc: String,
    },
    Status,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt().with_env_filter("depin=info").init();
    let cli = Cli::parse();

    match cli.command {
        Commands::Run { chain_rpc } => {
            info!("Starting UB DePIN Node");
            info!(chain_rpc, "Chain RPC endpoint");

            let _worker = depin_compute::ComputeWorker::new(4);
            info!("Compute worker initialized (max 4 concurrent tasks)");

            let gpus = depin_compute::detect_gpus();
            info!(gpu_count = gpus.len(), "GPU detection complete");

            let rpc = depin_network::ChainRpcClient::new(&chain_rpc);

            let reg = depin_types::NodeRegistration {
                node_id: uuid::Uuid::new_v4().to_string(),
                node_type: depin_types::NodeType::Hybrid,
                capabilities: depin_types::NodeCapabilities {
                    cpu_cores: num_cpus(), ram_gb: 16, gpu_model: None,
                    gpu_vram_gb: None, storage_capacity_gb: 500,
                },
                endpoint: "http://localhost:8080".into(),
                public_key: "placeholder".into(),
                registered_at: 0,
            };

            let node_id = rpc.register_node(&reg).await?;
            info!(node_id, "Node registered");
            info!("DePIN node running. Press Ctrl+C to stop.");

            // Keep running
            tokio::signal::ctrl_c().await?;
            info!("Shutting down");
        }
        Commands::Status => {
            info!("DePIN Node Status: Offline (not connected)");
        }
    }
    Ok(())
}

fn num_cpus() -> u32 {
    std::thread::available_parallelism().map(|n| n.get() as u32).unwrap_or(4)
}
