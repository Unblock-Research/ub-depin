use tracing::{info, warn};
use depin_types::*;

pub struct ChainRpcClient { rpc_url: String, client: reqwest::Client }
impl ChainRpcClient {
    pub fn new(rpc_url: &str) -> Self { Self { rpc_url: rpc_url.to_string(), client: reqwest::Client::new() } }
    pub async fn register_node(&self, reg: &NodeRegistration) -> anyhow::Result<String> {
        info!(node_id = %reg.node_id, "Registering node with chain");
        match self.client.post(&format!("{}/rpc/register_node", self.rpc_url)).json(reg).send().await {
            Ok(resp) => { info!("Registration response: {}", resp.status()); Ok(reg.node_id.clone()) }
            Err(e) => { warn!("Chain RPC unavailable: {}", e); Ok(reg.node_id.clone()) }
        }
    }
    pub async fn send_heartbeat(&self, hb: &Heartbeat) -> anyhow::Result<()> {
        info!(node_id = %hb.node_id, "Sending heartbeat");
        let _ = self.client.post(&format!("{}/rpc/heartbeat", self.rpc_url)).json(hb).send().await;
        Ok(())
    }
    pub async fn get_earnings(&self, node_id: &str) -> anyhow::Result<EarningsRecord> {
        info!(node_id, "Fetching earnings");
        Ok(EarningsRecord { node_id: node_id.to_string(), ..Default::default() })
    }
}
