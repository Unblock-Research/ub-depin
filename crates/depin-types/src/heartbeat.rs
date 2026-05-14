use serde::{Deserialize, Serialize};
use crate::NodeStatus;
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Heartbeat { pub node_id: String, pub timestamp: u64, pub status: NodeStatus, pub tasks_running: u32, pub storage_used_gb: u64, pub storage_available_gb: u64 }
