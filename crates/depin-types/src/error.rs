use thiserror::Error;
#[derive(Error, Debug)]
pub enum DepinError {
    #[error("Compute error: {0}")] Compute(String),
    #[error("Storage error: {0}")] Storage(String),
    #[error("Network error: {0}")] Network(String),
    #[error("Config error: {0}")] Config(String),
    #[error("Task error: {0}")] Task(String),
    #[error("{0}")] Other(String),
}
