use std::path::PathBuf;
use crate::config::Credentials;
use tracing::info;

pub async fn login(chain_rpc: &str, did: &str, api_key: &str, config_dir: &PathBuf) -> anyhow::Result<()> {
    println!("Validating API key with UB Chain...");

    let client = reqwest::Client::new();
    let resp = client
        .post(format!("{}/rpc/depin/api_key/validate", chain_rpc))
        .json(&serde_json::json!({ "api_key": api_key }))
        .send()
        .await?;

    let data: serde_json::Value = resp.json().await?;

    if data["valid"].as_bool() != Some(true) {
        anyhow::bail!("Invalid API key. Generate one from the UB Personal dApp → Settings → API Keys");
    }

    let owner = data["owner"].as_str().unwrap_or("unknown").to_string();

    let creds = Credentials {
        did: did.to_string(),
        api_key: api_key.to_string(),
        owner,
        node_id: None,
    };

    let creds_path = config_dir.join("credentials.json");
    std::fs::write(&creds_path, serde_json::to_string_pretty(&creds)?)?;

    println!("✓ Authenticated successfully!");
    println!("  DID:   {}", did);
    println!("  Owner: {}", creds.owner);
    println!("\nRun 'ub-provider start' to begin sharing resources.");
    Ok(())
}

pub fn status(config_dir: &PathBuf) -> anyhow::Result<()> {
    match load_credentials(config_dir) {
        Ok(creds) => {
            println!("✓ Authenticated");
            println!("  DID:     {}", creds.did);
            println!("  API Key: {}...{}", &creds.api_key[..8], &creds.api_key[creds.api_key.len()-4..]);
            println!("  Owner:   {}", creds.owner);
            println!("  Node:    {}", creds.node_id.as_deref().unwrap_or("not registered"));
        }
        Err(_) => {
            println!("✗ Not authenticated");
            println!("  Run: ub-provider auth login --did <did> --api-key <key>");
        }
    }
    Ok(())
}

pub fn logout(config_dir: &PathBuf) -> anyhow::Result<()> {
    let creds_path = config_dir.join("credentials.json");
    if creds_path.exists() {
        std::fs::remove_file(&creds_path)?;
        println!("✓ Logged out. Credentials removed.");
    } else {
        println!("Not currently authenticated.");
    }
    Ok(())
}

pub fn load_credentials(config_dir: &PathBuf) -> anyhow::Result<Credentials> {
    let creds_path = config_dir.join("credentials.json");
    if !creds_path.exists() {
        anyhow::bail!("Not authenticated. Run: ub-provider auth login --did <did> --api-key <key>");
    }
    let creds: Credentials = serde_json::from_str(&std::fs::read_to_string(&creds_path)?)?;
    Ok(creds)
}
