use std::rc::Rc;

use dioxus::prelude::*;
use fgbudget_webui_component_inbox::proposal_undo_toast;
use fgbudget_webui_model::{
    Backend, BackendError, Id, Proposal, ProposalDecision, ProposalSkip, ProposalSkipReason,
    ProposalState,
};
use fgbudget_webui_provider_backend::Api;

/// What the list remembers about its cards between loads.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Marks {
    /// The proposals a decision is on its way for.
    pub busy: Vec<Id>,
    /// Those whose preview was replaced because the budget had moved.
    pub moved: Vec<Id>,
    /// Those that failed here: kept on screen to say why.
    pub failed: Vec<Proposal>,
}

/// How one approval ended.
enum Approved {
    Done(Box<ProposalDecision>),
    /// Refused: the proposal as it is now, and what the server said.
    Refused(Box<Proposal>, String),
}

async fn approve(
    backend: Rc<dyn Backend>,
    id: Id,
    shown: Option<i64>,
) -> Result<Approved, BackendError> {
    match backend.approve_proposal(&id, shown).await {
        Ok(decision) => Ok(Approved::Done(Box::new(decision))),
        // A conflict is the budget having moved, a failure, or a revision or decision made
        // elsewhere: the proposal read again says which.
        Err(BackendError::Conflict(said)) => match backend.proposal(&id).await {
            Ok(now) => Ok(Approved::Refused(Box::new(now), said)),
            Err(_) => Err(BackendError::Conflict(said)),
        },
        Err(error) => Err(error),
    }
}

/// The proposals a bulk approval skipped because they failed, read again for their reasons.
/// One that cannot be read is left to the toast's count.
pub(crate) async fn failed_of(backend: &dyn Backend, skipped: &[ProposalSkip]) -> Vec<Proposal> {
    let mut failed = Vec::new();
    for row in skipped {
        if row.reason != ProposalSkipReason::Failed {
            continue;
        }
        if let Ok(now) = backend.proposal(&row.id).await
            && now.state == ProposalState::Failed
        {
            failed.push(now);
        }
    }
    failed
}

/// The decisions a proposal's card makes, and what the list keeps of their answers.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Desk {
    pub api: Api,
    pub marks: Signal<Marks>,
}

impl Desk {
    // The list may be gone when an answer lands: then there is nothing to mark.
    fn mark(self, change: impl FnOnce(&mut Marks)) {
        let mut marks = self.marks;
        if let Ok(mut held) = marks.try_write() {
            change(&mut held);
        }
    }

    fn settle(self, id: &Id) {
        self.mark(|marks| marks.busy.retain(|held| held != id));
    }

    /// Says these proposals were found changed: their cards show the new preview and say so.
    pub fn moved(self, ids: Vec<Id>) {
        self.mark(|marks| {
            marks.moved.retain(|held| !ids.contains(held));
            marks.moved.extend(ids);
        });
    }

    /// Keeps these failed proposals on screen, each with why it failed, until dismissed.
    pub fn failed(self, proposals: Vec<Proposal>) {
        self.mark(|marks| {
            let is_new = |held: &Proposal| !proposals.iter().any(|kept| kept.id == held.id);
            marks.failed.retain(is_new);
            marks.failed.extend(proposals);
        });
    }

    pub fn dismiss(self, id: &Id) {
        self.mark(|marks| marks.failed.retain(|held| held.id != *id));
    }

    /// Approves one proposal as `shown`, the revision on its card. Applied, its toast offers the
    /// undo; refused because the budget moved or the preview was revised, the card shows what
    /// it would change now; failed, the card stays to say why.
    pub fn approve(self, id: Id, shown: Option<i64>) {
        let (api, backend) = (self.api, self.api.backend());
        self.mark(|marks| marks.busy.push(id.clone()));
        let asked = id.clone();
        // Always an answer, so the card is never left busy; a failure is handled below.
        api.run(
            async move { Ok(approve(backend, asked, shown).await) },
            move |answer| {
                self.settle(&id);
                match answer {
                    Ok(Approved::Done(decision)) => {
                        api.know_proposals(decision.pending);
                        self.mark(|marks| marks.moved.retain(|held| *held != id));
                        proposal_undo_toast(
                            api,
                            "Approved",
                            decision.proposal.undo.into_iter().collect(),
                        );
                    }
                    Ok(Approved::Refused(now, said)) => match now.state {
                        ProposalState::Pending => self.moved(vec![id]),
                        ProposalState::Failed => self.failed(vec![*now]),
                        _ => api.handle_error(&BackendError::Conflict(said)),
                    },
                    Err(error) => api.handle_error(&error),
                }
            },
        );
    }

    pub fn reject(self, id: Id) {
        let (api, backend) = (self.api, self.api.backend());
        self.mark(|marks| marks.busy.push(id.clone()));
        let asked = id.clone();
        api.run(
            async move { Ok(backend.reject_proposal(&asked).await) },
            move |answer| {
                self.settle(&id);
                match answer {
                    Ok(decision) => {
                        api.know_proposals(decision.pending);
                        api.toast("Rejected");
                    }
                    Err(error) => api.handle_error(&error),
                }
            },
        );
    }
}
