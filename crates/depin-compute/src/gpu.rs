use tracing::info;
#[derive(Debug, Clone)]
pub struct GpuInfo { pub name: String, pub vram_mb: u64, pub compute_capability: String }
pub fn detect_gpus() -> Vec<GpuInfo> { info!("GPU detection not yet implemented"); vec![] }
