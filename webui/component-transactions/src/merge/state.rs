use dioxus::prelude::*;
use fgbudget_webui_model::Transaction;

/// Merging from anywhere under `EditorProvider`: which transaction the candidates sheet
/// is asked about.
#[derive(Clone, Copy, PartialEq)]
pub struct Merger {
    ask: Signal<Option<Transaction>>,
}

pub fn use_merger() -> Merger {
    use_context::<Merger>()
}

/// Provides the merger at the caller's scope, so everything under it shares one.
pub(crate) fn use_merger_provider() -> Merger {
    let ask = use_signal(|| None);
    use_context_provider(|| Merger { ask })
}

impl Merger {
    pub(crate) fn asked(self) -> Option<Transaction> {
        self.ask.read().clone()
    }

    /// Opens the sheet on what may be the same purchase as `transaction`.
    pub fn offer(self, transaction: Transaction) {
        let mut ask = self.ask;
        ask.set(Some(transaction));
    }

    pub(crate) fn close(self) {
        let mut ask = self.ask;
        ask.set(None);
    }
}
