use blake3::Hasher;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::Path;
use tracing::info;

/// Default chunk size: 64MB — optimized for genomic data (130GB / 64MB ≈ 2048 chunks)
pub const DEFAULT_CHUNK_SIZE: usize = 64 * 1024 * 1024;

/// Minimum chunk size for small files
pub const MIN_CHUNK_SIZE: usize = 1024 * 1024; // 1MB

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChunkManifest {
    pub file_hash: String,          // blake3 hash of original file
    pub file_size: u64,
    pub chunk_size: usize,
    pub total_chunks: usize,
    pub chunks: Vec<ChunkInfo>,
    pub metadata: FileMetadata,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChunkInfo {
    pub index: usize,
    pub hash: String,               // blake3 hash of this chunk
    pub size: usize,
    pub cid: Option<String>,        // IPFS CID once pinned
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileMetadata {
    pub filename: String,
    pub content_type: String,
    pub owner_did: String,
    pub encrypted: bool,
    pub erasure_coded: bool,
    /// Public metadata (queryable without ZK) — race, sex, disease flags, etc.
    pub public_attributes: std::collections::HashMap<String, String>,
    pub created_at: u64,
}

/// Split a file into fixed-size chunks with content-addressed hashes
pub fn chunk_file(
    path: &Path,
    chunk_size: usize,
    metadata: FileMetadata,
) -> anyhow::Result<(ChunkManifest, Vec<Vec<u8>>)> {
    let mut file = std::fs::File::open(path)?;
    let file_size = file.metadata()?.len();
    let effective_chunk = chunk_size.max(MIN_CHUNK_SIZE);

    info!(
        file = %path.display(),
        size_gb = file_size as f64 / (1024.0 * 1024.0 * 1024.0),
        chunk_size_mb = effective_chunk / (1024 * 1024),
        "Chunking file"
    );

    let mut file_hasher = Hasher::new();
    let mut chunks_data: Vec<Vec<u8>> = Vec::new();
    let mut chunk_infos: Vec<ChunkInfo> = Vec::new();
    let mut buf = vec![0u8; effective_chunk];
    let mut index = 0;

    loop {
        let bytes_read = read_full(&mut file, &mut buf)?;
        if bytes_read == 0 {
            break;
        }

        let chunk_data = &buf[..bytes_read];
        file_hasher.update(chunk_data);

        let chunk_hash = blake3::hash(chunk_data).to_hex().to_string();

        chunk_infos.push(ChunkInfo {
            index,
            hash: chunk_hash,
            size: bytes_read,
            cid: None,
        });

        chunks_data.push(chunk_data.to_vec());
        index += 1;
    }

    let file_hash = file_hasher.finalize().to_hex().to_string();

    info!(
        chunks = index,
        file_hash = %file_hash,
        "File chunked successfully"
    );

    let manifest = ChunkManifest {
        file_hash,
        file_size,
        chunk_size: effective_chunk,
        total_chunks: index,
        chunks: chunk_infos,
        metadata,
    };

    Ok((manifest, chunks_data))
}

/// Reassemble chunks back into the original file
pub fn reassemble_chunks(
    manifest: &ChunkManifest,
    chunks: &[Vec<u8>],
    output_path: &Path,
) -> anyhow::Result<()> {
    let mut file = std::fs::File::create(output_path)?;
    let mut hasher = Hasher::new();

    for (i, chunk) in chunks.iter().enumerate() {
        // Verify chunk hash
        let hash = blake3::hash(chunk).to_hex().to_string();
        if hash != manifest.chunks[i].hash {
            anyhow::bail!(
                "Chunk {} hash mismatch: expected {}, got {}",
                i, manifest.chunks[i].hash, hash
            );
        }
        hasher.update(chunk);
        file.write_all(chunk)?;
    }

    // Verify file hash
    let file_hash = hasher.finalize().to_hex().to_string();
    if file_hash != manifest.file_hash {
        anyhow::bail!("File hash mismatch after reassembly");
    }

    info!(path = %output_path.display(), "File reassembled and verified");
    Ok(())
}

fn read_full(reader: &mut impl Read, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut total = 0;
    while total < buf.len() {
        match reader.read(&mut buf[total..]) {
            Ok(0) => break,
            Ok(n) => total += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(total)
}
