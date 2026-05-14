use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum NodeType { Compute, Storage, Hybrid }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeCapabilities { pub cpu_cores: u32, pub ram_gb: u32, pub gpu_model: Option<String>, pub gpu_vram_gb: Option<u32>, pub storage_capacity_gb: u64 }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum NodeStatus { Online, Offline, Busy, Maintenance }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeRegistration { pub node_id: String, pub node_type: NodeType, pub capabilities: NodeCapabilities, pub endpoint: String, pub public_key: String, pub registered_at: u64 }
