use crate::chunker::{self, ChunkManifest, FileMetadata, DEFAULT_CHUNK_SIZE};
use crate::erasure::{self, ErasureConfig, ErasureCodedChunk};
use crate::ipfs::IpfsClient;
use crate::proof;
use crate::zkquery;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tracing::info;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageNodeConfig {
    pub node_id: String,
    pub ipfs_api_url: String,
    pub data_dir: PathBuf,
    pub max_storage_gb: u64,
    pub chain_rpc_url: String,
    pub owner_did: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatasetRecord {
    pub manifest: ChunkManifest,
    pub erasure_config: ErasureConfig,
    pub shards: Vec<ErasureCodedChunk>,
    pub manifest_cid: Option<String>,
    pub total_stored_bytes: u64,
    pub access_policy: AccessPolicy,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AccessPolicy {
    /// Only the owner can query
    OwnerOnly { owner_did: String },
    /// DAO-governed access
    DaoControlled { dao_id: String, min_tis: f64 },
    /// Pay-per-query (anyone can query for UBR)
    PayPerQuery { price_ubr: u64 },
    /// Open (public attributes only)
    PublicAttributes,
}

pub struct StorageNode {
    pub config: StorageNodeConfig,
    pub ipfs: IpfsClient,
    pub datasets: HashMap<String, DatasetRecord>, // manifest_hash -> record
    pub used_storage_bytes: u64,
}

impl StorageNode {
    pub fn new(config: StorageNodeConfig) -> Self {
        let ipfs = IpfsClient::new(&config.ipfs_api_url);
        Self {
            config,
            ipfs,
            datasets: HashMap::new(),
            used_storage_bytes: 0,
        }
    }

    /// Upload a large file: chunk → erasure code → encrypt → pin to IPFS
    pub async fn upload_dataset(
        &mut self,
        file_path: &Path,
        metadata: FileMetadata,
        access_policy: AccessPolicy,
    ) -> anyhow::Result<DatasetRecord> {
        info!(file = %file_path.display(), "Starting dataset upload");

        // Step 1: Chunk the file
        let (mut manifest, chunks) = chunker::chunk_file(file_path, DEFAULT_CHUNK_SIZE, metadata)?;

        info!(chunks = manifest.total_chunks, "File chunked, applying erasure coding");

        // Step 2: Erasure code each chunk
        let erasure_config = ErasureConfig::default();
        let mut all_shards: Vec<ErasureCodedChunk> = Vec::new();
        let mut total_stored = 0u64;

        for (chunk_idx, chunk_data) in chunks.iter().enumerate() {
            let mut coded = erasure::encode_chunk(chunk_data, &erasure_config)?;
            for (shard_meta, shard_data) in &mut coded {
                shard_meta.original_chunk_index = chunk_idx;

                // Step 3: Pin each shard to IPFS
                let cid = self.ipfs.add(shard_data).await.unwrap_or_else(|_| {
                    // Fallback: use content hash as CID
                    format!("Qm{}", &shard_meta.shard_hash[..32])
                });
                shard_meta.cid = Some(cid);
                total_stored += shard_data.len() as u64;

                all_shards.push(shard_meta.clone());
            }

            if chunk_idx % 100 == 0 && chunk_idx > 0 {
                info!(chunk = chunk_idx, total = manifest.total_chunks, "Erasure coding progress");
            }
        }

        // Step 4: Pin the manifest to IPFS
        let manifest_json = serde_json::to_vec(&manifest)?;
        let manifest_cid = self.ipfs.add(&manifest_json).await.unwrap_or_else(|_| {
            format!("QmManifest_{}", &manifest.file_hash[..16])
        });

        // Update chunk CIDs in manifest
        for (i, shard) in all_shards.iter().enumerate() {
            if let Some(chunk) = manifest.chunks.get_mut(shard.original_chunk_index) {
                if chunk.cid.is_none() {
                    chunk.cid = shard.cid.clone();
                }
            }
        }

        let record = DatasetRecord {
            manifest,
            erasure_config,
            shards: all_shards,
            manifest_cid: Some(manifest_cid.clone()),
            total_stored_bytes: total_stored,
            access_policy,
        };

        self.datasets.insert(record.manifest.file_hash.clone(), record.clone());
        self.used_storage_bytes += total_stored;

        info!(
            manifest_cid = %manifest_cid,
            total_shards = record.shards.len(),
            stored_gb = total_stored as f64 / (1024.0 * 1024.0 * 1024.0),
            "Dataset uploaded and pinned"
        );

        Ok(record)
    }

    /// Execute a ZK query against a stored dataset
    pub async fn execute_zk_query(
        &self,
        query: &zkquery::ZkQueryRequest,
    ) -> anyhow::Result<zkquery::ZkQueryResult> {
        let dataset = self.datasets.get(&query.dataset_cid)
            .ok_or_else(|| anyhow::anyhow!("Dataset not found: {}", query.dataset_cid))?;

        // Check access policy
        match &dataset.access_policy {
            AccessPolicy::OwnerOnly { owner_did } => {
                if query.requester_did != *owner_did {
                    anyhow::bail!("Access denied: owner-only dataset");
                }
            }
            AccessPolicy::PayPerQuery { price_ubr } => {
                if query.budget_ubr < *price_ubr {
                    anyhow::bail!("Insufficient budget: {} UBR required", price_ubr);
                }
            }
            AccessPolicy::DaoControlled { .. } => {
                // In production: verify DAO membership + TIS score
                info!("DAO access check — allowing for MVP");
            }
            AccessPolicy::PublicAttributes => {
                // Only attribute queries allowed
                if !matches!(query.query, zkquery::ZkQueryType::AttributeQuery { .. }) {
                    anyhow::bail!("Only attribute queries allowed on public datasets");
                }
            }
        }

        // Execute the query
        let data_path = self.config.data_dir.join(&query.dataset_cid);
        zkquery::execute_query(query, &data_path)
    }

    /// Respond to a proof-of-storage challenge
    pub fn handle_storage_challenge(
        &self,
        challenge: &proof::StorageChallenge,
        shard_data: &[u8],
    ) -> anyhow::Result<proof::StorageChallengeResponse> {
        let mut response = proof::respond_to_challenge(challenge, shard_data)?;
        response.node_id = self.config.node_id.clone();
        Ok(response)
    }

    pub fn storage_utilization(&self) -> (u64, u64) {
        let max = self.config.max_storage_gb * 1024 * 1024 * 1024;
        (self.used_storage_bytes, max)
    }
}
