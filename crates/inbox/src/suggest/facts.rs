use std::collections::HashMap;

use chrono::NaiveDate;
use fgbudget_actual_queries::{Transaction, accounts, payee_names};
use fgbudget_writes::naive_day;
use sea_orm::ConnectionTrait;

use crate::InboxError;

/// What a model is told about one transaction. No id of the budget leaves the server.
#[derive(Clone)]
pub(crate) struct Facts {
    pub payee: String,
    pub amount: i64,
    pub date: NaiveDate,
    pub account: String,
    pub notes: Option<String>,
    /// Passages of the budget's reference documents, when context is on.
    pub context: Vec<String>,
}

/// The budget's payee and account names by id: what turns a row into what a model is told.
pub(crate) struct Names {
    payees: HashMap<String, String>,
    accounts: HashMap<String, String>,
}

impl Names {
    pub(crate) async fn load<C: ConnectionTrait>(db: &C) -> Result<Self, InboxError> {
        let payees = payee_names(db).await?.into_iter();
        let accounts = accounts(db).await?.into_iter();
        Ok(Self {
            payees: payees.map(|payee| (payee.id, payee.name)).collect(),
            accounts: accounts.map(|account| (account.id, account.name)).collect(),
        })
    }

    /// What a model is told about a row: its payee's name, else the bank's own text. None
    /// when there is no payee text to go on, or the date is outside the calendar.
    pub(crate) fn facts(&self, found: &Transaction) -> Option<Facts> {
        let payee = found.payee.as_ref().and_then(|id| self.payees.get(id));
        let payee = payee
            .cloned()
            .or_else(|| found.imported_payee.clone())
            .unwrap_or_default();
        let account = found.account.as_ref().and_then(|id| self.accounts.get(id));
        naive_day(found.date)
            .filter(|_| !payee.trim().is_empty())
            .map(|date| Facts {
                payee,
                amount: found.amount,
                date,
                account: account.cloned().unwrap_or_default(),
                notes: found.notes.clone(),
                context: Vec::new(),
            })
    }
}
