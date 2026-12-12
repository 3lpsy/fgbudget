use dioxus::prelude::*;
use fgbudget_webui_model::Transaction;

use crate::merge::{MergeSheet, use_merger_provider};
use crate::select::use_selection_provider;
use crate::sheet::TransactionSheet;

/// What the sheet is open on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Target {
    New { account_id: Option<String> },
    Edit(Box<Transaction>),
    Payment { credit_id: String },
}

impl Target {
    /// The transaction as the server holds it; none for one being added.
    pub(crate) fn saved(&self) -> Option<Transaction> {
        match self {
            Self::New { .. } | Self::Payment { .. } => None,
            Self::Edit(transaction) => Some((**transaction).clone()),
        }
    }
}

/// Opens and closes the transaction sheet from anywhere under `EditorProvider`.
#[derive(Clone, Copy, PartialEq)]
pub struct Editor {
    target: Signal<Option<Target>>,
    opened: Signal<u64>,
}

impl Editor {
    fn open(self, target: Target) {
        let (mut shown, mut opened) = (self.target, self.opened);
        // Counted so each opening starts a fresh form.
        let count = *opened.peek() + 1;
        opened.set(count);
        shown.set(Some(target));
    }

    /// A new transaction, in `account_id` when the page is about one account.
    pub fn add(self, account_id: Option<String>) {
        self.open(Target::New { account_id });
    }

    pub fn payment(self, credit_id: String) {
        self.open(Target::Payment { credit_id });
    }

    pub fn edit(self, transaction: Transaction) {
        self.open(Target::Edit(Box::new(transaction)));
    }

    pub fn close(self) {
        let mut shown = self.target;
        shown.set(None);
    }
}

pub fn use_editor() -> Editor {
    use_context::<Editor>()
}

/// Holds the one transaction sheet above the pages, so any of them can open it.
#[component]
pub fn EditorProvider(children: Element) -> Element {
    fgbudget_webui_hook_resource::use_account_directory_provider();
    let target = use_signal(|| None::<Target>);
    let opened = use_signal(|| 0_u64);
    let editor = use_context_provider(|| Editor { target, opened });
    // Under the same provider, so the sheet and every row share one merger.
    let merger = use_merger_provider();
    use_selection_provider();
    rsx! {
        {children}
        if let Some(target) = target() {
            for count in [opened()] {
                TransactionSheet { key: "{count}", target: target.clone(), onclose: move |()| editor.close() }
            }
        }
        if let Some(transaction) = merger.asked() {
            MergeSheet { transaction, onclose: move |()| merger.close() }
        }
    }
}
