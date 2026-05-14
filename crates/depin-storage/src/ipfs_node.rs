use serde::{Deserialize, Serialize};
use tracing::{info, warn, error};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Full IPFS node manager — handles daemon lifecycle, file operations, and pinning.
/// Follows the standard IPFS workflow:
///   1. Content is chunked into 256KB blocks
///   2. Each block gets a CID (Content Identifier) via SHA-256 → Base58 (Qm...)
///   3. A Merkle DAG links all blocks under a root CID
///   4. The root CID is the file's address on the network
///   5. Pinning tells your node to keep the data (prevents garbage collection)
///   6. Anyone with the CID can retrieve the file from any node that has it

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpfsNodeConfig {
    pub repo_path: PathBuf,       // ~/.ipfs or custom path
    pub api_port: u16,            // default 5001
    pub gateway_port: u16,        // default 8080
    pub swarm_port: u16,          // default 4001
    pub max_storage_gb: u64,
    pub enable_pubsub: bool,      // for real-time notifications
}

impl Default for IpfsNodeConfig {
    fn default() -> Self {
        Self {
            repo_path: dirs::home_dir().unwrap_or_default().join(".ipfs"),
            api_port: 5001,
            gateway_port: 8080,
            swarm_port: 4001,
            max_storage_gb: 100,
            enable_pubsub: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpfsFileResult {
    pub cid: String,              // Content Identifier (Qm... or bafy...)
    pub size: u64,
    pub name: String,
    pub blocks: u64,              // Number of IPFS blocks
    pub pinned: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpfsPeerInfo {
    pub peer_id: String,
    pub addresses: Vec<String>,
    pub agent_version: String,
    pub protocol_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpfsRepoStats {
    pub repo_size_bytes: u64,
    pub num_objects: u64,
    pub repo_path: String,
    pub storage_max_bytes: u64,
}

pub struct IpfsNodeManager {
    config: IpfsNodeConfig,
    api_url: String,
    client: reqwest::Client,
}

impl IpfsNodeManager {
    pub fn new(config: IpfsNodeConfig) -> Self {
        let api_url = format!("http://127.0.0.1:{}", config.api_port);
        Self {
            config,
            api_url,
            client: reqwest::Client::new(),
        }
    }

    /// Check if IPFS is installed on the system
    pub fn is_ipfs_installed() -> bool {
        Command::new("ipfs").arg("--version").output().is_ok()
    }

    /// Check if the IPFS daemon is running
    pub async fn is_daemon_running(&self) -> bool {
        match self.client.post(format!("{}/api/v0/id", self.api_url)).send().await {
            Ok(resp) => resp.status().is_success(),
            Err(_) => false,
        }
    }

    /// Get this node's peer info (peer ID, addresses)
    pub async fn get_peer_info(&self) -> anyhow::Result<IpfsPeerInfo> {
        let resp = self.client.post(format!("{}/api/v0/id", self.api_url))
            .send().await?;
        let data: serde_json::Value = resp.json().await?;
        Ok(IpfsPeerInfo {
            peer_id: data["ID"].as_str().unwrap_or("").to_string(),
            addresses: data["Addresses"].as_array()
                .map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect())
                .unwrap_or_default(),
            agent_version: data["AgentVersion"].as_str().unwrap_or("").to_string(),
            protocol_version: data["ProtocolVersion"].as_str().unwrap_or("").to_string(),
        })
    }

    /// Add a file to IPFS — returns the CID (content identifier)
    /// IPFS automatically:
    ///   1. Chunks the file into 256KB blocks
    ///   2. Computes SHA-256 hash for each block → CID
    ///   3. Builds a Merkle DAG linking blocks
    ///   4. Returns the root CID
    pub async fn add_file(&self, path: &Path) -> anyhow::Result<IpfsFileResult> {
        let file_name = path.file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "unnamed".to_string());
        let file_size = std::fs::metadata(path)?.len();

        info!(file = %path.display(), size_mb = file_size / (1024 * 1024), "Adding file to IPFS");

        let file_bytes = tokio::fs::read(path).await?;
        let part = reqwest::multipart::Part::bytes(file_bytes)
            .file_name(file_name.clone());
        let form = reqwest::multipart::Form::new().part("file", part);

        let resp = self.client
            .post(format!("{}/api/v0/add?pin=true&chunker=size-262144", self.api_url))
            .multipart(form)
            .send().await?;

        let data: serde_json::Value = resp.json().await?;
        let cid = data["Hash"].as_str().unwrap_or("").to_string();

        info!(cid = %cid, name = %file_name, "File added to IPFS and pinned");

        Ok(IpfsFileResult {
            cid,
            size: file_size,
            name: file_name,
            blocks: (file_size / 262144) + 1, // approx blocks at 256KB chunk size
            pinned: true,
        })
    }

    /// Add raw bytes to IPFS (for programmatic content like JSON manifests)
    pub async fn add_bytes(&self, data: &[u8], name: &str) -> anyhow::Result<String> {
        let part = reqwest::multipart::Part::bytes(data.to_vec())
            .file_name(name.to_string());
        let form = reqwest::multipart::Form::new().part("file", part);

        let resp = self.client
            .post(format!("{}/api/v0/add?pin=true", self.api_url))
            .multipart(form)
            .send().await?;

        let body: serde_json::Value = resp.json().await?;
        let cid = body["Hash"].as_str().unwrap_or("").to_string();
        info!(cid = %cid, name, size = data.len(), "Bytes added to IPFS");
        Ok(cid)
    }

    /// Add a directory recursively to IPFS
    pub async fn add_directory(&self, path: &Path) -> anyhow::Result<IpfsFileResult> {
        // For directories, we use the wrap-with-directory flag
        // This creates a single CID that references all files
        info!(dir = %path.display(), "Adding directory to IPFS");

        // Collect all files
        let mut total_size: u64 = 0;
        let mut file_count: u64 = 0;
        for entry in walkdir(path)? {
            total_size += std::fs::metadata(&entry)?.len();
            file_count += 1;
        }

        // For MVP: add as a tar archive
        let tar_data = create_tar(path)?;
        let cid = self.add_bytes(&tar_data, &format!("{}.tar", path.file_name().unwrap_or_default().to_string_lossy())).await?;

        Ok(IpfsFileResult {
            cid,
            size: total_size,
            name: path.file_name().unwrap_or_default().to_string_lossy().to_string(),
            blocks: file_count,
            pinned: true,
        })
    }

    /// Pin a CID — tells this node to keep the data permanently
    /// Without pinning, data may be garbage collected
    pub async fn pin(&self, cid: &str) -> anyhow::Result<()> {
        info!(cid, "Pinning content");
        self.client
            .post(format!("{}/api/v0/pin/add?arg={}", self.api_url, cid))
            .send().await?;
        Ok(())
    }

    /// Unpin a CID — allows garbage collection to reclaim space
    pub async fn unpin(&self, cid: &str) -> anyhow::Result<()> {
        info!(cid, "Unpinning content");
        self.client
            .post(format!("{}/api/v0/pin/rm?arg={}", self.api_url, cid))
            .send().await?;
        Ok(())
    }

    /// Retrieve file content by CID from the IPFS network
    /// Any node in the world that has this CID can serve it
    pub async fn get(&self, cid: &str) -> anyhow::Result<Vec<u8>> {
        info!(cid, "Retrieving content from IPFS network");
        let resp = self.client
            .post(format!("{}/api/v0/cat?arg={}", self.api_url, cid))
            .send().await?;
        Ok(resp.bytes().await?.to_vec())
    }

    /// List all pinned CIDs on this node
    pub async fn list_pins(&self) -> anyhow::Result<Vec<String>> {
        let resp = self.client
            .post(format!("{}/api/v0/pin/ls?type=recursive", self.api_url))
            .send().await?;
        let data: serde_json::Value = resp.json().await?;
        let keys = data["Keys"].as_object()
            .map(|m| m.keys().cloned().collect::<Vec<_>>())
            .unwrap_or_default();
        Ok(keys)
    }

    /// Get repository stats (storage used, object count)
    pub async fn repo_stats(&self) -> anyhow::Result<IpfsRepoStats> {
        let resp = self.client
            .post(format!("{}/api/v0/repo/stat", self.api_url))
            .send().await?;
        let data: serde_json::Value = resp.json().await?;
        Ok(IpfsRepoStats {
            repo_size_bytes: data["RepoSize"].as_u64().unwrap_or(0),
            num_objects: data["NumObjects"].as_u64().unwrap_or(0),
            repo_path: data["RepoPath"].as_str().unwrap_or("").to_string(),
            storage_max_bytes: data["StorageMax"].as_u64().unwrap_or(0),
        })
    }

    /// Connect to a specific peer (bootstrap node or known storage provider)
    pub async fn connect_peer(&self, multiaddr: &str) -> anyhow::Result<()> {
        info!(peer = multiaddr, "Connecting to IPFS peer");
        self.client
            .post(format!("{}/api/v0/swarm/connect?arg={}", self.api_url, multiaddr))
            .send().await?;
        Ok(())
    }

    /// List connected peers
    pub async fn connected_peers(&self) -> anyhow::Result<Vec<String>> {
        let resp = self.client
            .post(format!("{}/api/v0/swarm/peers", self.api_url))
            .send().await?;
        let data: serde_json::Value = resp.json().await?;
        let peers = data["Peers"].as_array()
            .map(|a| a.iter().filter_map(|p| p["Peer"].as_str().map(String::from)).collect())
            .unwrap_or_default();
        Ok(peers)
    }

    /// Get the gateway URL for a CID (viewable in browser)
    pub fn gateway_url(&self, cid: &str) -> String {
        format!("http://127.0.0.1:{}/ipfs/{}", self.config.gateway_port, cid)
    }

    /// Get the public gateway URL
    pub fn public_gateway_url(cid: &str) -> String {
        format!("https://ipfs.io/ipfs/{}", cid)
    }
}

// Helper: walk directory
fn walkdir(path: &Path) -> anyhow::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    if path.is_file() {
        files.push(path.to_path_buf());
    } else if path.is_dir() {
        for entry in std::fs::read_dir(path)? {
            let entry = entry?;
            let p = entry.path();
            if p.is_file() {
                files.push(p);
            } else if p.is_dir() {
                files.extend(walkdir(&p)?);
            }
        }
    }
    Ok(files)
}

// Helper: create a simple tar archive from a directory
fn create_tar(path: &Path) -> anyhow::Result<Vec<u8>> {
    // Simplified: concatenate all file contents with headers
    let mut data = Vec::new();
    for file in walkdir(path)? {
        let content = std::fs::read(&file)?;
        let name = file.strip_prefix(path).unwrap_or(&file).to_string_lossy();
        // Simple header: name\0size\0content
        data.extend_from_slice(name.as_bytes());
        data.push(0);
        data.extend_from_slice(&(content.len() as u64).to_le_bytes());
        data.extend_from_slice(&content);
    }
    Ok(data)
}
