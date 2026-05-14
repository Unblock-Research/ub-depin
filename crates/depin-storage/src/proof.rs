use serde::{Deserialize, Serialize};
use tracing::info;

/// Proof-of-Storage: Node must prove it still holds a specific shard
/// Challenge: "Give me the blake3 hash of bytes [offset..offset+length] of shard X"
/// If the node can't answer, it's slashed.

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageChallenge {
    pub challenge_id: String,
    pub shard_cid: String,
    pub byte_offset: u64,
    pub byte_length: u64,
    pub nonce: String,            // Random nonce to prevent replay
    pub deadline_epoch: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageChallengeResponse {
    pub challenge_id: String,
    pub proof_hash: String,       // blake3(nonce || shard_bytes[offset..offset+length])
    pub node_id: String,
}

/// Generate a proof response for a storage challenge
pub fn respond_to_challenge(
    challenge: &StorageChallenge,
    shard_data: &[u8],
) -> anyhow::Result<StorageChallengeResponse> {
    let offset = challenge.byte_offset as usize;
    let length = challenge.byte_length as usize;

    if offset + length > shard_data.len() {
        anyhow::bail!(
            "Challenge range {}-{} exceeds shard size {}",
            offset, offset + length, shard_data.len()
        );
    }

    let slice = &shard_data[offset..offset + length];

    // proof = blake3(nonce || slice)
    let mut hasher = blake3::Hasher::new();
    hasher.update(challenge.nonce.as_bytes());
    hasher.update(slice);
    let proof_hash = hasher.finalize().to_hex().to_string();

    info!(
        challenge_id = %challenge.challenge_id,
        shard_cid = %challenge.shard_cid,
        "Storage proof generated"
    );

    Ok(StorageChallengeResponse {
        challenge_id: challenge.challenge_id.clone(),
        proof_hash,
        node_id: String::new(), // Set by caller
    })
}

/// Verify a proof response (run by the chain/verifier)
pub fn verify_challenge(
    challenge: &StorageChallenge,
    response: &StorageChallengeResponse,
    expected_slice: &[u8],
) -> bool {
    let mut hasher = blake3::Hasher::new();
    hasher.update(challenge.nonce.as_bytes());
    hasher.update(expected_slice);
    let expected_hash = hasher.finalize().to_hex().to_string();

    expected_hash == response.proof_hash
}

/// Generate a random storage challenge for a shard
pub fn generate_challenge(shard_cid: &str, shard_size: usize) -> StorageChallenge {
    let nonce_bytes: [u8; 16] = rand::random();
    let max_offset = shard_size.saturating_sub(4096);
    let offset = if max_offset > 0 {
        (rand::random::<u64>() % max_offset as u64)
    } else {
        0
    };
    let length = 4096u64.min(shard_size as u64 - offset);

    StorageChallenge {
        challenge_id: format!("ch_{}", hex::encode(&nonce_bytes[..8])),
        shard_cid: shard_cid.to_string(),
        byte_offset: offset,
        byte_length: length,
        nonce: hex::encode(nonce_bytes),
        deadline_epoch: 0, // Set by chain
    }
}
