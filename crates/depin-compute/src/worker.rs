use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::info;
use depin_types::{ComputeTask, TaskResult};

pub struct ComputeWorker {
    max_concurrent: usize,
    running: Arc<Mutex<HashMap<String, ComputeTask>>>,
}

impl ComputeWorker {
    pub fn new(max_concurrent: usize) -> Self {
        Self { max_concurrent, running: Arc::new(Mutex::new(HashMap::new())) }
    }

    pub async fn execute_task(&self, task: ComputeTask) -> anyhow::Result<TaskResult> {
        info!(task_id = %task.task_id, "Executing compute task (simulated)");
        {
            let mut running = self.running.lock().await;
            if running.len() >= self.max_concurrent {
                anyhow::bail!("Max concurrent tasks reached");
            }
            running.insert(task.task_id.clone(), task.clone());
        }
        // Simulate execution
        tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;
        let result_hash = *blake3::hash(task.task_id.as_bytes()).as_bytes();
        let result = TaskResult {
            task_id: task.task_id.clone(), node_id: "local".into(),
            result_cid: format!("Qm{}", hex::encode(&result_hash[..16])),
            result_hash, execution_time_ms: 2000, completed_at: 0,
        };
        self.running.lock().await.remove(&task.task_id);
        info!(task_id = %task.task_id, "Task completed");
        Ok(result)
    }

    pub async fn running_count(&self) -> usize { self.running.lock().await.len() }
}
