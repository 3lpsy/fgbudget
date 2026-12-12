use std::collections::HashSet;

use fgbudget_actual_queries::accounts;
use fgbudget_changes::{StoredTransaction, stored_parts, stored_transaction};
use fgbudget_merge_policy::Leg;
use sea_orm::ConnectionTrait;

use crate::MergeError;

const CLOSED: &str = "the account is closed; reopen it first";

/// A live whole transaction with the live parts of its split and the other half of its
/// transfer; not found for a deleted row.
pub(crate) async fn live_leg<C: ConnectionTrait>(db: &C, id: &str) -> Result<Leg, MergeError> {
    let row = stored_transaction(db, id).await?;
    let row = row
        .filter(|row| !row.tombstone)
        .ok_or(MergeError::NotFound("transaction"))?;
    let parts = if row.is_parent {
        let all = stored_parts(db, &row.id).await?;
        all.into_iter().filter(|part| !part.tombstone).collect()
    } else {
        Vec::new()
    };
    let other_half = match &row.transfer_id {
        Some(other) => stored_transaction(db, other).await?,
        None => None,
    };
    Ok(Leg {
        row,
        parts,
        other_half: other_half.filter(|half| !half.tombstone),
    })
}

/// The budget's accounts as a merge reads them.
pub(crate) struct Accounts {
    pub offbudget: HashSet<String>,
    open: HashSet<String>,
    /// What the budget calls its accounts, closed ones included.
    pub names: Vec<String>,
}

impl Accounts {
    pub(crate) async fn load<C: ConnectionTrait>(db: &C) -> Result<Self, MergeError> {
        let all = accounts(db).await?;
        let ids = |keep: fn(&fgbudget_actual_queries::Account) -> bool| {
            all.iter()
                .filter(|account| keep(account))
                .map(|account| account.id.clone())
                .collect::<HashSet<String>>()
        };
        Ok(Self {
            offbudget: ids(|account| account.offbudget),
            open: ids(|account| !account.closed),
            names: all.iter().map(|account| account.name.clone()).collect(),
        })
    }

    pub(crate) fn is_open(&self, account: Option<&str>) -> bool {
        account.is_some_and(|account| self.open.contains(account))
    }

    /// A merge and a split-apart change an account's balance: neither touches a closed or
    /// deleted account, whose balance was settled when it closed.
    pub(crate) fn ensure_open<'a>(
        &self,
        rows: impl Iterator<Item = &'a StoredTransaction>,
    ) -> Result<(), MergeError> {
        for row in rows {
            let account = row.account.as_deref().unwrap_or_default();
            if !self.open.contains(account) {
                return Err(MergeError::Conflict(CLOSED));
            }
        }
        Ok(())
    }
}
