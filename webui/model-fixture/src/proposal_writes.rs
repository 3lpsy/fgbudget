//! Proposals on the pretend server: stored, approved through the write each stands for,
//! rejected, and decided many at a time.
use crate::seed::clock;
use crate::state::{Outcome, State, StoredProposal};
use fgbudget_webui_model::{
    BackendError, Proposal, ProposalBulkAction, ProposalBulkDone, ProposalBulkInput,
    ProposalDecision, ProposalInput, ProposalOrigin, ProposalSkip, ProposalSkipReason,
    ProposalState, ProposalUndo,
};

const STALE: &str =
    "The budget changed since this was proposed. Look at what it would change now, then approve.";
const DECIDED: &str = "This proposal was already decided or has expired";
/// The server's default `proposals.max_pending`.
const MOST_PENDING: u32 = 200;
/// The longest note a proposal carries.
const MOST_NOTE: usize = 500;

/// How one approval ended.
enum Approval {
    Applied(Option<ProposalUndo>),
    Stale,
    Failed(String),
    NotPending,
    NotFound,
}

impl State {
    pub fn pending_proposals(&self) -> u32 {
        let waiting = self
            .proposals
            .iter()
            .filter(|row| row.proposal.is_pending());
        u32::try_from(waiting.count()).unwrap_or(u32::MAX)
    }

    fn decision(&self, id: &str) -> Outcome<ProposalDecision> {
        let found = self.proposals.iter().find(|row| row.proposal.id == id);
        Ok(ProposalDecision {
            proposal: found.ok_or(BackendError::NotFound)?.proposal.clone(),
            pending: self.pending_proposals(),
        })
    }

    pub fn propose(&mut self, input: ProposalInput, by: &str) -> Outcome<Proposal> {
        if input.note.chars().count() > MOST_NOTE {
            return Err(BackendError::invalid("A note is at most 500 characters"));
        }
        if self.pending_proposals() >= MOST_PENDING {
            return Err(BackendError::Conflict(format!(
                "This budget already has {MOST_PENDING} proposals waiting; decide some first"
            )));
        }
        let preview = self.preview_proposed(&input.action)?;
        let now = clock().now;
        let proposal = Proposal {
            id: self.new_id("prop"),
            kind: input.action.kind().to_owned(),
            origin: ProposalOrigin::Person,
            origin_ref: None,
            proposed_by: Some(by.to_owned()),
            note: input.note,
            action: input.action,
            preview,
            state: ProposalState::Pending,
            reason: None,
            created_at: now,
            revised_at: None,
            expires_at: now + 14 * 86_400,
            decided_at: None,
            decided_by: None,
            undo: None,
        };
        let stored = StoredProposal {
            proposal: proposal.clone(),
            fresh: None,
        };
        self.proposals.insert(0, stored);
        Ok(proposal)
    }

    fn approve(&mut self, id: &str, by: &str) -> Approval {
        let now = clock().now;
        let Some(at) = self.proposals.iter().position(|row| row.proposal.id == id) else {
            return Approval::NotFound;
        };
        if !self.proposals[at].proposal.is_pending() {
            return Approval::NotPending;
        }
        // The budget moved since the preview was stored: it is replaced and nothing is applied.
        if let Some(fresh) = self.proposals[at].fresh.take() {
            let proposal = &mut self.proposals[at].proposal;
            proposal.preview = fresh;
            proposal.revised_at = Some(now);
            return Approval::Stale;
        }
        let action = self.proposals[at].proposal.action.clone();
        let applied = self.apply_proposed(action);
        let proposal = &mut self.proposals[at].proposal;
        proposal.decided_at = Some(now);
        proposal.decided_by = Some(by.to_owned());
        match applied {
            Ok(undo) => {
                proposal.state = ProposalState::Applied;
                proposal.undo = undo.clone();
                Approval::Applied(undo)
            }
            Err(error) => {
                let reason = error.to_string();
                proposal.state = ProposalState::Failed;
                proposal.reason = Some(reason.clone());
                Approval::Failed(reason)
            }
        }
    }

    pub fn approve_proposal(&mut self, id: &str, by: &str) -> Outcome<ProposalDecision> {
        match self.approve(id, by) {
            Approval::Applied(_) => self.decision(id),
            Approval::Stale => Err(BackendError::Conflict(STALE.to_owned())),
            Approval::Failed(reason) => Err(BackendError::Conflict(reason)),
            Approval::NotPending => Err(BackendError::Conflict(DECIDED.to_owned())),
            Approval::NotFound => Err(BackendError::NotFound),
        }
    }

    /// Refused when the proposal no longer waits.
    fn reject(&mut self, at: usize, by: &str) -> Outcome {
        let proposal = &mut self.proposals[at].proposal;
        if !proposal.is_pending() {
            return Err(BackendError::Conflict(DECIDED.to_owned()));
        }
        proposal.state = ProposalState::Rejected;
        proposal.decided_at = Some(clock().now);
        proposal.decided_by = Some(by.to_owned());
        Ok(())
    }

    pub fn reject_proposal(&mut self, id: &str, by: &str) -> Outcome<ProposalDecision> {
        let at = self.proposals.iter().position(|row| row.proposal.id == id);
        self.reject(at.ok_or(BackendError::NotFound)?, by)?;
        self.decision(id)
    }

    pub fn decide_proposals(&mut self, input: ProposalBulkInput, by: &str) -> ProposalBulkDone {
        let (mut applied, mut skipped, mut undo) = (0_u32, Vec::new(), Vec::new());
        let mut seen: Vec<&String> = Vec::new();
        for id in &input.ids {
            // An id named twice is one proposal.
            if seen.contains(&id) {
                continue;
            }
            seen.push(id);
            let reason = if input.action == ProposalBulkAction::Approve {
                match self.approve(id, by) {
                    Approval::Applied(taken_back) => {
                        undo.extend(taken_back);
                        None
                    }
                    Approval::Stale => Some(ProposalSkipReason::Stale),
                    Approval::Failed(_) => Some(ProposalSkipReason::Failed),
                    Approval::NotPending => Some(ProposalSkipReason::NotPending),
                    Approval::NotFound => Some(ProposalSkipReason::NotFound),
                }
            } else {
                match self.proposals.iter().position(|row| row.proposal.id == *id) {
                    Some(at) => self
                        .reject(at, by)
                        .err()
                        .map(|_| ProposalSkipReason::NotPending),
                    None => Some(ProposalSkipReason::NotFound),
                }
            };
            match reason {
                None => applied += 1,
                Some(reason) => skipped.push(ProposalSkip {
                    id: id.clone(),
                    reason,
                }),
            }
        }
        ProposalBulkDone {
            applied,
            skipped,
            undo,
            pending: self.pending_proposals(),
        }
    }
}
