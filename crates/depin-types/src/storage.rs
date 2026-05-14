use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DealStatus { Active, Expired, Cancelled, Slashed }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageDeal { pub deal_id: String, pub requester: String, pub data_cid: String, pub size_bytes: u64, pub duration_epochs: u64, pub replication_factor: u8, pub budget_ubr: u64, pub status: DealStatus, pub assigned_nodes: Vec<String>, pub created_at: u64 }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageProof { pub deal_id: String, pub node_id: String, pub proof_data: Vec<u8>, pub timestamp: u64 }
