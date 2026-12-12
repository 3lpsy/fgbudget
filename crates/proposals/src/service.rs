use chrono::{DateTime, Utc};
use fgbudget_orm::DbConnection;
use fgbudget_orm::proposal::{Model, Origin, State};
use fgbudget_queries::{
    NewProposal, ProposalPage, count_pending_proposals, decide_proposal, find_proposal,
    insert_proposal, page_proposals, revise_proposal, settle_proposal,
};

use crate::{ProposalError, ProposalSettings};

/// A proposal to store: who asks, and the action with the preview the caller computed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    pub file_id: String,
    pub origin: Origin,
    /// The conversation, client, message or job it comes from.
    pub origin_ref: Option<String>,
    pub user_id: Option<String>,
    pub kind: String,
    pub action: String,
    pub preview: String,
    pub basis: String,
    pub note: String,
}

/// The stored proposals of every budget. Cheap to clone.
#[derive(Clone)]
pub struct Proposals {
    db: DbConnection,
    settings: ProposalSettings,
}

// A note is shown to a person as text: no control characters, and no more than fits.
fn cleaned(note: &str) -> String {
    let kept = note.chars().filter(|letter| !letter.is_control());
    let kept: String = kept
        .take(fgbudget_queries::MAX_PROPOSAL_NOTE_CHARS)
        .collect();
    kept.trim().to_owned()
}

impl Proposals {
    pub fn new(db: DbConnection, settings: ProposalSettings) -> Self {
        Self { db, settings }
    }

    pub fn settings(&self) -> &ProposalSettings {
        &self.settings
    }

    pub(crate) fn db(&self) -> &DbConnection {
        &self.db
    }

    /// Stores a pending proposal, unless the budget already holds as many as it may. Exact
    /// under concurrent creates: the bound is checked by the insert itself.
    pub async fn create(&self, draft: Draft, now: DateTime<Utc>) -> Result<Model, ProposalError> {
        self.create_on(&self.db, draft, now).await
    }

    /// Stores the proposal in the same transaction as its source when they must remain linked.
    pub async fn create_on(
        &self,
        db: &impl sea_orm::ConnectionTrait,
        draft: Draft,
        now: DateTime<Utc>,
    ) -> Result<Model, ProposalError> {
        let most = self.settings.max_pending;
        let new = NewProposal {
            file_id: draft.file_id,
            origin: draft.origin,
            origin_ref: draft.origin_ref,
            user_id: draft.user_id,
            kind: draft.kind,
            action: draft.action,
            preview: draft.preview,
            basis: draft.basis,
            note: cleaned(&draft.note),
            expires_at: now + self.settings.expire_after,
        };
        let stored = insert_proposal(db, new, now, most).await?;
        stored.ok_or(ProposalError::TooMany(most))
    }

    pub async fn find(&self, file_id: &str, id: &str) -> Result<Option<Model>, ProposalError> {
        Ok(find_proposal(&self.db, file_id, id).await?)
    }

    /// One page, newest first, read one past its limit.
    pub async fn page(
        &self,
        file_id: &str,
        page: &ProposalPage,
    ) -> Result<Vec<Model>, ProposalError> {
        Ok(page_proposals(&self.db, file_id, page).await?)
    }

    /// How many wait for a person.
    pub async fn pending(&self, file_id: &str, now: DateTime<Utc>) -> Result<u32, ProposalError> {
        let waiting = count_pending_proposals(&self.db, file_id, now).await?;
        Ok(u32::try_from(waiting).unwrap_or(u32::MAX))
    }

    /// Claims a pending proposal for the approval that will apply it. None when it is not
    /// there, not pending or past its time: nothing was claimed and nothing may be applied.
    pub async fn claim(
        &self,
        file_id: &str,
        id: &str,
        user_id: &str,
        now: DateTime<Utc>,
    ) -> Result<Option<Model>, ProposalError> {
        let key = (file_id, id);
        if !decide_proposal(&self.db, key, State::Approved, Some(user_id), now).await? {
            return Ok(None);
        }
        self.find(file_id, id).await
    }

    /// Rejects a pending proposal. False when it was not pending.
    pub async fn reject(
        &self,
        file_id: &str,
        id: &str,
        user_id: &str,
        now: DateTime<Utc>,
    ) -> Result<bool, ProposalError> {
        let key = (file_id, id);
        Ok(decide_proposal(&self.db, key, State::Rejected, Some(user_id), now).await?)
    }

    /// Ends a claim: the action was made. `undo` is what takes it back, as JSON.
    pub async fn applied(
        &self,
        file_id: &str,
        id: &str,
        undo: Option<&str>,
    ) -> Result<(), ProposalError> {
        let key = (file_id, id);
        settle_proposal(&self.db, key, State::Applied, None, undo).await?;
        Ok(())
    }

    /// Ends a claim: the action could not be made, and `reason` says why in a sentence.
    pub async fn failed(&self, file_id: &str, id: &str, reason: &str) -> Result<(), ProposalError> {
        let key = (file_id, id);
        settle_proposal(&self.db, key, State::Failed, Some(reason), None).await?;
        Ok(())
    }

    /// Ends a claim without applying: the budget moved, so the proposal waits again with the
    /// preview of the budget as it now is.
    pub async fn revised(
        &self,
        file_id: &str,
        id: &str,
        (preview, basis): (&str, &str),
        now: DateTime<Utc>,
    ) -> Result<(), ProposalError> {
        revise_proposal(&self.db, (file_id, id), preview, basis, now).await?;
        Ok(())
    }
}
