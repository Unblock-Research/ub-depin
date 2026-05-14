use tracing::{info, warn};

pub struct IpfsClient {
    api_url: String,
    client: reqwest::Client,
}

impl IpfsClient {
    pub fn new(api_url: &str) -> Self {
        Self {
            api_url: api_url.to_string(),
            client: reqwest::Client::new(),
        }
    }

    /// Pin content by CID
    pub async fn pin(&self, cid: &str) -> anyhow::Result<()> {
        info!(cid, "Pinning content");
        let url = format!("{}/api/v0/pin/add?arg={}", self.api_url, cid);
        match self.client.post(&url).send().await {
            Ok(_) => Ok(()),
            Err(e) => {
                warn!("IPFS pin failed (daemon may not be running): {}", e);
                Ok(())
            }
        }
    }

    /// Unpin content
    pub async fn unpin(&self, cid: &str) -> anyhow::Result<()> {
        info!(cid, "Unpinning content");
        let url = format!("{}/api/v0/pin/rm?arg={}", self.api_url, cid);
        let _ = self.client.post(&url).send().await;
        Ok(())
    }

    /// Add data to IPFS, returns CID
    pub async fn add(&self, data: &[u8]) -> anyhow::Result<String> {
        let url = format!("{}/api/v0/add", self.api_url);
        let part = reqwest::multipart::Part::bytes(data.to_vec())
            .file_name("data");
        let form = reqwest::multipart::Form::new().part("file", part);

        match self.client.post(&url).multipart(form).send().await {
            Ok(resp) => {
                let body: serde_json::Value = resp.json().await?;
                let cid = body["Hash"]
                    .as_str()
                    .unwrap_or("")
                    .to_string();
                info!(cid = %cid, size = data.len(), "Content added to IPFS");
                Ok(cid)
            }
            Err(e) => {
                warn!("IPFS add failed: {} — generating content-addressed hash", e);
                // Fallback: content-addressed hash when IPFS is unavailable
                Ok(format!("Qm{}", &blake3::hash(data).to_hex()[..32]))
            }
        }
    }

    /// Get data from IPFS by CID
    pub async fn get(&self, cid: &str) -> anyhow::Result<Vec<u8>> {
        let url = format!("{}/api/v0/cat?arg={}", self.api_url, cid);
        let resp = self.client.post(&url).send().await?;
        Ok(resp.bytes().await?.to_vec())
    }

    /// Check if content is pinned
    pub async fn is_pinned(&self, cid: &str) -> anyhow::Result<bool> {
        let url = format!("{}/api/v0/pin/ls?arg={}", self.api_url, cid);
        match self.client.post(&url).send().await {
            Ok(resp) => Ok(resp.status().is_success()),
            Err(_) => Ok(false),
        }
    }

    /// Get IPFS node stats
    pub async fn stats(&self) -> anyhow::Result<serde_json::Value> {
        let url = format!("{}/api/v0/stats/repo", self.api_url);
        match self.client.post(&url).send().await {
            Ok(resp) => Ok(resp.json().await?),
            Err(_) => Ok(serde_json::json!({ "available": false })),
        }
    }
}
