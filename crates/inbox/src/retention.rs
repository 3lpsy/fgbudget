use chrono::{DateTime, Utc};
use fgbudget_file_store::FileId;
use fgbudget_merge::prune_merges;
use fgbudget_queries::list_synced_files;

use crate::{Inbox, InboxError};

impl Inbox {
    /// Retention for what the duplicate question left behind: in every budget, deletes the
    /// merge records made before `older_than` whose two transactions are both gone, and what
    /// was remembered about them. Returns how many records went.
    pub async fn prune_merges(
        &self,
        older_than: DateTime<Utc>,
        at: DateTime<Utc>,
    ) -> Result<u64, InboxError> {
        let now = self.now(at)?;
        let mut pruned = 0;
        for file in list_synced_files(&self.db).await? {
            let Ok(id) = FileId::parse(&file.id) else {
                continue;
            };
            let mut lease = self.budgets.lock(&id).await;
            pruned += prune_merges(&self.db, &mut lease, &file, now, older_than).await?;
        }
        Ok(pruned)
    }
}
