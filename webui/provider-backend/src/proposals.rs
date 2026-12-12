use std::rc::Rc;

use dioxus::prelude::*;

use fgbudget_webui_model::{Backend, BackendError};

use crate::api::Api;

/// What the app knows of the proposals that wait, kept beside the inbox counts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Proposals {
    /// Whether the server has proposals switched on; `None` until it has said.
    is_on: Option<bool>,
    pending: u32,
    /// The revision `pending` is true for.
    known_at: Option<u64>,
}

impl Api {
    /// How many proposals wait, or nothing on a server without them. A component that reads
    /// it draws again when a decision or a look changes the count.
    pub fn proposals_waiting(self) -> Option<u32> {
        let known = *self.proposals.read();
        (known.is_on == Some(true)).then_some(known.pending)
    }

    /// Keeps the count a decision's answer carried, so the badge asks for none. Call it from
    /// `run`'s `then`: it holds until the next write.
    pub fn know_proposals(self, pending: u32) {
        let known = *self.proposals.peek();
        self.keep_proposals(Proposals {
            pending,
            known_at: Some(*self.revision.peek()),
            ..known
        });
    }

    fn keep_proposals(self, next: Proposals) {
        let mut proposals = self.proposals;
        if *proposals.peek() != next {
            proposals.set(next);
        }
    }

    /// Looks for the count unless the last write answered it. A server that has proposals
    /// switched off is asked once whether it has, and never for a count.
    pub async fn look_for_proposals(self, backend: Rc<dyn Backend>) -> Result<(), BackendError> {
        let known = *self.proposals.peek();
        let revision = *self.revision.peek();
        let is_on = match known.is_on {
            Some(is_on) => is_on,
            None => backend.about().await?.features.proposals,
        };
        if !is_on {
            self.keep_proposals(Proposals {
                is_on: Some(false),
                ..Proposals::default()
            });
            return Ok(());
        }
        if known.known_at == Some(revision) && known.is_on == Some(true) {
            return Ok(());
        }
        let pending = backend.proposal_counts().await?.pending;
        self.keep_proposals(Proposals {
            is_on: Some(true),
            pending,
            known_at: Some(revision),
        });
        Ok(())
    }
}
