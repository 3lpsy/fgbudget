use chrono::{DateTime, Utc};
use fgbudget_queries::{expire_proposals, fail_interrupted_proposals, prune_proposals};

use crate::{ProposalError, Proposals};

/// What a stopped server leaves on a proposal it was applying.
const INTERRUPTED: &str =
    "The server stopped while this was being applied. Check the budget before proposing it again.";

/// What one upkeep pass did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Upkeep {
    pub expired: u64,
    pub removed: u64,
}

impl Proposals {
    /// Expires the pending proposals past their time and deletes ended ones older than the
    /// retention.
    pub async fn upkeep(&self, now: DateTime<Utc>) -> Result<Upkeep, ProposalError> {
        let expired = expire_proposals(self.db(), now).await?;
        let removed = prune_proposals(self.db(), now - self.settings().retention).await?;
        Ok(Upkeep { expired, removed })
    }

    /// Fails every proposal claimed before `now` and never settled. Run once at start, when
    /// no approval can be under way: how far an interrupted one got is not known.
    pub async fn recover(&self, now: DateTime<Utc>) -> Result<u64, ProposalError> {
        Ok(fail_interrupted_proposals(self.db(), now, INTERRUPTED).await?)
    }
}
