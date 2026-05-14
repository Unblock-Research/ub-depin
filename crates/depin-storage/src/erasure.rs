use reed_solomon_erasure::galois_8::ReedSolomon;
use serde::{Deserialize, Serialize};
use tracing::info;

/// Default: 10 data shards + 4 parity shards = 14 total
/// Can lose any 4 shards and still reconstruct
pub const DEFAULT_DATA_SHARDS: usize = 10;
pub const DEFAULT_PARITY_SHARDS: usize = 4;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErasureConfig {
    pub data_shards: usize,
    pub parity_shards: usize,
}

impl Default for ErasureConfig {
    fn default() -> Self {
        Self {
            data_shards: DEFAULT_DATA_SHARDS,
            parity_shards: DEFAULT_PARITY_SHARDS,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErasureCodedChunk {
    pub original_chunk_index: usize,
    pub shard_index: usize,
    pub shard_hash: String,
    pub shard_size: usize,
    pub is_parity: bool,
    pub cid: Option<String>,
    pub assigned_node: Option<String>,
}

/// Apply erasure coding to a single chunk.
/// Input: one chunk (e.g. 64MB)
/// Output: data_shards + parity_shards (e.g. 14 shards of ~6.4MB each)
///
/// For a 130GB genome with 64MB chunks = ~2048 chunks
/// Each chunk → 14 shards of ~6.4MB
/// Total storage: 130GB × 1.4 = ~182GB across the network
/// Can lose 4 of every 14 nodes and still reconstruct
pub fn encode_chunk(
    chunk: &[u8],
    config: &ErasureConfig,
) -> anyhow::Result<Vec<(ErasureCodedChunk, Vec<u8>)>> {
    let rs = ReedSolomon::new(config.data_shards, config.parity_shards)?;
    let total_shards = config.data_shards + config.parity_shards;

    // Pad chunk to be divisible by data_shards
    let shard_size = (chunk.len() + config.data_shards - 1) / config.data_shards;
    let padded_size = shard_size * config.data_shards;

    let mut padded = vec![0u8; padded_size];
    padded[..chunk.len()].copy_from_slice(chunk);

    // Split into data shards
    let mut shards: Vec<Vec<u8>> = Vec::with_capacity(total_shards);
    for i in 0..config.data_shards {
        let start = i * shard_size;
        let end = start + shard_size;
        shards.push(padded[start..end].to_vec());
    }

    // Add empty parity shards
    for _ in 0..config.parity_shards {
        shards.push(vec![0u8; shard_size]);
    }

    // Encode parity
    let mut shard_refs: Vec<&mut [u8]> = shards.iter_mut().map(|s| s.as_mut_slice()).collect();
    rs.encode(&mut shard_refs)?;

    // Build output
    let mut result = Vec::with_capacity(total_shards);
    for (i, shard) in shards.into_iter().enumerate() {
        let hash = blake3::hash(&shard).to_hex().to_string();
        result.push((
            ErasureCodedChunk {
                original_chunk_index: 0, // set by caller
                shard_index: i,
                shard_hash: hash,
                shard_size: shard.len(),
                is_parity: i >= config.data_shards,
                cid: None,
                assigned_node: None,
            },
            shard,
        ));
    }

    Ok(result)
}

/// Reconstruct a chunk from any data_shards number of available shards.
/// Shards at missing indices should be empty Vecs.
pub fn decode_chunk(
    shards: &mut Vec<Option<Vec<u8>>>,
    config: &ErasureConfig,
) -> anyhow::Result<Vec<u8>> {
    let rs = ReedSolomon::new(config.data_shards, config.parity_shards)?;

    let mut shard_opts: Vec<Option<Vec<u8>>> = shards.drain(..).collect();
    rs.reconstruct(&mut shard_opts)?;

    // Concatenate data shards only
    let mut result = Vec::new();
    for i in 0..config.data_shards {
        if let Some(ref shard) = shard_opts[i] {
            result.extend_from_slice(shard);
        } else {
            anyhow::bail!("Data shard {} still missing after reconstruction", i);
        }
    }

    Ok(result)
}

/// Calculate storage overhead for a file of given size
pub fn calculate_overhead(file_size: u64, config: &ErasureConfig) -> StorageOverhead {
    let ratio = (config.data_shards + config.parity_shards) as f64 / config.data_shards as f64;
    let total_stored = (file_size as f64 * ratio) as u64;
    StorageOverhead {
        original_size: file_size,
        total_stored,
        overhead_ratio: ratio,
        fault_tolerance: config.parity_shards,
        total_shards: config.data_shards + config.parity_shards,
        min_shards_for_recovery: config.data_shards,
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct StorageOverhead {
    pub original_size: u64,
    pub total_stored: u64,
    pub overhead_ratio: f64,
    pub fault_tolerance: usize,
    pub total_shards: usize,
    pub min_shards_for_recovery: usize,
}

