use std::collections::VecDeque;
use depin_types::ComputeTask;
pub struct TaskScheduler { queue: VecDeque<ComputeTask>, max: usize }
impl TaskScheduler {
    pub fn new(max: usize) -> Self { Self { queue: VecDeque::new(), max } }
    pub fn submit(&mut self, task: ComputeTask) -> bool {
        if self.queue.len() >= self.max { return false; }
        self.queue.push_back(task); true
    }
    pub fn next(&mut self) -> Option<ComputeTask> { self.queue.pop_front() }
    pub fn pending_count(&self) -> usize { self.queue.len() }
}
