use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EarningsRecord { pub node_id: String, pub total_earned_ubr: u64, pub pending_ubr: u64, pub compute_earnings: u64, pub storage_earnings: u64, pub last_payout_epoch: u64 }
