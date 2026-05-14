use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ComputationType { MLTraining, MLInference, DataAnalysis, Simulation, ZKProofGeneration }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TaskStatus { Pending, Assigned, Running, Completed, Failed, Cancelled }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComputeTask { pub task_id: String, pub requester: String, pub input_cid: String, pub computation_type: ComputationType, pub max_budget_ubr: u64, pub status: TaskStatus, pub assigned_node: Option<String>, pub created_at: u64, pub deadline: u64 }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskResult { pub task_id: String, pub node_id: String, pub result_cid: String, pub result_hash: [u8; 32], pub execution_time_ms: u64, pub completed_at: u64 }
