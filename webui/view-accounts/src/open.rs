use fgbudget_webui_model::{Account, BankConnection};

use crate::range_words::RangeTool;

/// The one sheet the page has open.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Open {
    Add,
    Edit(Box<Account>),
    Reconcile(Box<Account>),
    /// Paste a setup token for a new bank.
    Connect,
    Reconnect {
        connection_id: String,
        name: String,
    },
    /// A bank's accounts and what each feeds.
    Links(Box<BankConnection>),
    /// A span of days to sync or export from a bank again.
    Range(RangeTool),
}
