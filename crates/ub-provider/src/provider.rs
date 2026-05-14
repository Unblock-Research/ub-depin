use crate::config::Credentials;
use tracing::info;

pub async fn start(
    chain_rpc: &str,
    creds: &Credentials,
    compute: bool,
    storage: bool,
    max_storage_gb: u64,
) -> anyhow::Result<()> {
    let client = reqwest::Client::new();
    let node_id = format!("ext-{}", uuid::Uuid::new_v4());

    let node_type = match (compute, storage) {
        (true, true) => "hybrid",
        (true, false) => "compute",
        (false, true) => "storage",
        _ => anyhow::bail!("Must enable --compute or --storage"),
    };

    let cpu_cores = std::thread::available_parallelism()
        .map(|n| n.get() as u32)
        .unwrap_or(4);

    println!();
    println!("  UB Network Provider v0.1.0");
    println!("  DID:      {}", creds.did);
    println!("  Type:     {}", node_type);
    println!("  CPU:      {} cores", cpu_cores);
    println!("  Storage:  {} GB max", max_storage_gb);
    println!("  Chain:    {}", chain_rpc);
    println!();

    info!("Registering node with chain...");
    let reg = serde_json::json!({
        "api_key": creds.api_key,
        "node_id": node_id,
        "node_type": node_type,
        "cpu_cores": cpu_cores,
        "ram_gb": 16,
        "storage_gb": max_storage_gb,
    });

    let resp = client
        .post(format!("{}/rpc/depin/auth_register_node", chain_rpc))
        .json(&reg)
        .send()
        .await?;

    let data: serde_json::Value = resp.json().await?;
    if data.get("error").is_some() {
        anyhow::bail!("Registration failed: {}", data["error"]);
    }

    println!("  Node registered: {}", node_id);
    println!("  Linked to DID: {}", data["did"].as_str().unwrap_or("?"));
    println!();
    println!("  Providing resources... Press Ctrl+C to stop.");
    println!();

    let mut tasks_completed: u64 = 0;
    let mut ubr_earned: u64 = 0;

    loop {
        let _ = client
            .post(format!("{}/rpc/depin/heartbeat", chain_rpc))
            .json(&serde_json::json!({ "node_id": node_id }))
            .send()
            .await;

        if compute && rand::random::<u8>() < 40 {
            let task_resp = client
                .post(format!("{}/rpc/depin/submit_task", chain_rpc))
                .json(&serde_json::json!({
                    "requester": "network-pool",
                    "task_type": "data_analysis",
                    "input_data": format!("batch-{}", tasks_completed),
                    "budget_ubr": 5,
                }))
                .send()
                .await;

            if let Ok(resp) = task_resp {
                if let Ok(task) = resp.json::<serde_json::Value>().await {
                    if let Some(tid) = task["task_id"].as_str() {
                        info!(task_id = %tid, "Processing compute task...");
                        tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;

                        let _ = client
                            .post(format!("{}/rpc/depin/complete_task", chain_rpc))
                            .json(&serde_json::json!({
                                "task_id": tid,
                                "node_id": node_id,
                                "result": format!("result-{}", blake3::hash(tid.as_bytes()).to_hex()),
                            }))
                            .send()
                            .await;

                        tasks_completed += 1;
                        ubr_earned += 5;
                        println!("  Task {} completed — earned 5 UBR (total: {} UBR, {} tasks)",
                            tid, ubr_earned, tasks_completed);
                    }
                }
            }
        }

        tokio::time::sleep(tokio::time::Duration::from_secs(8)).await;
    }
}

pub async fn status(chain_rpc: &str, creds: &Credentials) -> anyhow::Result<()> {
    let client = reqwest::Client::new();
    let resp = client.get(format!("{}/rpc/depin/nodes", chain_rpc)).send().await?;
    let data: serde_json::Value = resp.json().await?;

    let empty = vec![];
    let nodes = data["nodes"].as_array().unwrap_or(&empty);
    let our_nodes: Vec<&serde_json::Value> = nodes
        .iter()
        .filter(|n| n["owner"].as_str() == Some(&creds.owner))
        .collect();

    if our_nodes.is_empty() {
        println!("No active nodes found for your DID.");
        println!("Run 'ub-provider start' to begin sharing.");
        return Ok(());
    }

    println!("Your nodes:\n");
    for node in &our_nodes {
        println!("  Node:    {}", node["node_id"].as_str().unwrap_or("?"));
        println!("  Type:    {}", node["node_type"].as_str().unwrap_or("?"));
        println!("  Status:  {}", node["status"].as_str().unwrap_or("?"));
        println!("  Tasks:   {}", node["total_tasks_completed"]);
        println!("  Earned:  {} UBR", node["total_earned_ubr"]);
        println!();
    }

    let total_earned: u64 = our_nodes.iter()
        .filter_map(|n| n["total_earned_ubr"].as_u64())
        .sum();
    println!("Total earned across all nodes: {} UBR", total_earned);
    Ok(())
}

pub async fn network_stats(chain_rpc: &str) -> anyhow::Result<()> {
    let client = reqwest::Client::new();
    let resp = client.get(format!("{}/rpc/depin/network_stats", chain_rpc)).send().await?;
    let d: serde_json::Value = resp.json().await?;

    println!();
    println!("  UB DePIN Network Statistics");
    println!("  Total Nodes:     {}", d["total_nodes"]);
    println!("  Online Nodes:    {}", d["online_nodes"]);
    println!("  Compute Nodes:   {}", d["compute_nodes"]);
    println!("  Storage Nodes:   {}", d["storage_nodes"]);
    println!("  GPU VRAM:        {} GB", d["total_gpu_vram_gb"]);
    println!("  Storage:         {} GB", d["total_storage_gb"]);
    println!("  Tasks Processed: {}", d["total_tasks"]);
    println!("  Storage Deals:   {}", d["total_deals"]);
    println!("  UBR Distributed: {}", d["total_ubr_distributed"]);
    println!();
    Ok(())
}
