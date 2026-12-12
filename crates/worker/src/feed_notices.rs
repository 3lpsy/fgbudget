//! The standing notice of bank data that stopped refreshing: filed once when a linked account's
//! data falls behind, taken out of the feed when every account of the budget is fresh again.

use fgbudget_bank_sync::BankSync;
use fgbudget_notices::{Notice, Source, codes, is_standing, messages, report, resolve};
use serde_json::json;

use crate::Worker;

/// The most accounts one notice names.
const MAX_NAMED: usize = 5;

impl Worker {
    /// Looks at what the budget's links last recorded, after a pass that synced some of them.
    pub(crate) async fn settle_feeds(&self, bank: &BankSync, file_id: &str) {
        let Ok(views) = bank.connections(file_id).await else {
            return;
        };
        let behind: Vec<_> = views
            .iter()
            .flat_map(|view| &view.links)
            .filter(|link| link.is_feed_behind)
            .collect();
        let (code, file) = (codes::BANK_FEED_BEHIND, Some(file_id));
        if behind.is_empty() {
            resolve(&self.db, Source::BankSync, code, file).await;
            return;
        }
        if is_standing(&self.db, Source::BankSync, code, file).await {
            return;
        }
        let names: Vec<String> = behind
            .iter()
            .take(MAX_NAMED)
            .map(|link| link.external_name.clone())
            .collect();
        let ids: Vec<&str> = behind.iter().map(|link| link.account_id.as_str()).collect();
        let notice = Notice::info(Source::BankSync, code, messages::bank_feed_behind(&names))
            .with_detail(json!({ "account_ids": ids }));
        report(&self.db, notice.for_budget(file_id)).await;
    }
}
