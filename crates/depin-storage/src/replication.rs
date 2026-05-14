use std::collections::HashMap;
use depin_types::StorageDeal;
use crate::IpfsClient;
use tracing::info;
pub struct ReplicationManager { pub ipfs: IpfsClient, active_deals: HashMap<String, StorageDeal> }
impl ReplicationManager {
    pub fn new(ipfs: IpfsClient) -> Self { Self { ipfs, active_deals: HashMap::new() } }
    pub async fn manage_deal(&mut self, deal: StorageDeal) -> anyhow::Result<()> {
        info!(deal_id = %deal.deal_id, "Managing storage deal");
        self.ipfs.pin(&deal.data_cid).await?;
        self.active_deals.insert(deal.deal_id.clone(), deal);
        Ok(())
    }
    pub fn active_count(&self) -> usize { self.active_deals.len() }
}
