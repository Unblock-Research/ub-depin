use std::path::PathBuf;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct Credentials {
    pub did: String,
    pub api_key: String,
    pub owner: String,
    pub node_id: Option<String>,
}

pub fn config_dir() -> PathBuf {
    let dir = dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("ub-provider");
    std::fs::create_dir_all(&dir).ok();
    dir
}

pub fn show(config_dir: &PathBuf) -> anyhow::Result<()> {
    println!("Config directory: {}", config_dir.display());

    let creds_path = config_dir.join("credentials.json");
    if creds_path.exists() {
        let creds: Credentials = serde_json::from_str(&std::fs::read_to_string(&creds_path)?)?;
        println!("DID:     {}", creds.did);
        println!("API Key: {}...{}", &creds.api_key[..8], &creds.api_key[creds.api_key.len()-4..]);
        println!("Owner:   {}", creds.owner);
        println!("Node ID: {}", creds.node_id.as_deref().unwrap_or("not registered"));
    } else {
        println!("Not authenticated. Run: ub-provider auth login --did <did> --api-key <key>");
    }
    Ok(())
}
