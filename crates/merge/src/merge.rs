use chrono::{DateTime, Utc};
use fgbudget_actual_queries::payees;
use fgbudget_changes::{Now, StoredTransaction, new_id, put_transaction};
use fgbudget_merge_policy::{Leg, Pairing, SNAPSHOT_VERSION, Snapshot, combine, pairing};
use fgbudget_open_budgets::Lease;
use fgbudget_orm::transaction_merge::{Kind, Source};
use fgbudget_orm::{DbConnection, file};
use fgbudget_queries::{MergeRecord, NewMerge};
use fgbudget_writes::apply_changes;

use crate::MergeError;
use crate::load::{Accounts, live_leg};

/// Who or what asked for a merge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergedBy {
    /// A person, by user id.
    User(String),
    /// A bank import that matched its row to one the budget held.
    Import,
    /// A person's answer in the inbox.
    Inbox,
}

impl MergedBy {
    fn source(&self) -> Source {
        match self {
            Self::User(_) => Source::User,
            Self::Import => Source::Import,
            Self::Inbox => Source::Inbox,
        }
    }

    fn actor(&self) -> Option<String> {
        match self {
            Self::User(id) => Some(id.clone()),
            _ => None,
        }
    }
}

/// A merge, or a link of two rows as one transfer, that was made and recorded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merged {
    pub merge_id: String,
    /// The row that stayed. Across accounts this is the row in the account the merge was
    /// made in, which may be the other half of the transfer that was named. Of a link, the
    /// row that was named first.
    pub kept_id: String,
    /// The row that went. Of a link, the other half, which stays.
    pub absorbed_id: String,
}

/// Writes the merge in one change, its record in the same server commit: a change the
/// budget refuses records nothing, and a record never stands without its change.
pub(crate) async fn write(
    lease: &mut Lease<'_>,
    file: &file::Model,
    now: Now,
    at: DateTime<Utc>,
    snapshot: Snapshot,
    (kind, by): (Kind, &MergedBy),
) -> Result<Merged, MergeError> {
    let new = NewMerge {
        file_id: file.id.clone(),
        kept_id: snapshot.kept.row.id.clone(),
        absorbed_id: snapshot.absorbed.row.id.clone(),
        kind,
        source: by.source(),
        actor_id: by.actor(),
        snapshot: serde_json::to_string(&snapshot).map_err(|_| MergeError::Snapshot)?,
    };
    let (kept_id, absorbed_id) = (new.kept_id.clone(), new.absorbed_id.clone());
    let record = MergeRecord::made(new, at)?;
    let merged = Merged {
        merge_id: record.merge_id().to_owned(),
        kept_id,
        absorbed_id,
    };
    put_all(lease, file, now, &snapshot.after, Some(record)).await?;
    Ok(merged)
}

/// Stores every row as given, in one emit: clients see one batch of ordinary messages.
pub(crate) async fn put_all(
    lease: &mut Lease<'_>,
    file: &file::Model,
    now: Now,
    rows: &[StoredTransaction],
    record: Option<MergeRecord>,
) -> Result<(), MergeError> {
    let mut changes = Vec::new();
    {
        let budget = lease.budget(file, now.millis).await?;
        for row in rows {
            changes.extend(put_transaction(budget.db(), row).await?);
        }
    }
    match record {
        Some(record) => lease.emit_merge(file, &changes, now.millis, record).await?,
        None => {
            apply_changes(lease, file, &changes, now.millis).await?;
        }
    }
    Ok(())
}

async fn plan(
    lease: &mut Lease<'_>,
    file: &file::Model,
    now: Now,
    kept: Leg,
    absorbed: Leg,
    is_virtual: bool,
) -> Result<Snapshot, MergeError> {
    let budget = lease.budget(file, now.millis).await?;
    let accounts = Accounts::load(budget.db()).await?;
    accounts.ensure_open(kept.rows().chain(absorbed.rows()))?;
    let mut fresh = new_id;
    let after = combine(
        &kept,
        &absorbed,
        is_virtual,
        &accounts.offbudget,
        &mut fresh,
    )?;
    Ok(Snapshot {
        version: SNAPSHOT_VERSION,
        kept,
        absorbed,
        absorbed_is_virtual: is_virtual,
        after,
    })
}

/// Merges transaction `absorbed_id` into `kept_id` under the file's lease: the kept row keeps
/// its id and takes the fields the policy gives it, the absorbed one is deleted, and both are
/// recorded as they were. Rows in different accounts are merged only as the two sides of one
/// transfer, in the account where both lie.
pub async fn merge_transactions(
    lease: &mut Lease<'_>,
    file: &file::Model,
    now: Now,
    at: DateTime<Utc>,
    pair: (&str, &str),
    by: &MergedBy,
) -> Result<Merged, MergeError> {
    let snapshot = planned_merge(lease, file, now, pair).await?;
    write(lease, file, now, at, snapshot, (Kind::Merge, by)).await
}

/// What merging `absorbed_id` into `kept_id` would write, with nothing written: both rows as
/// they are and every row as the merge would leave it. Refused exactly as the merge is.
pub async fn planned_merge(
    lease: &mut Lease<'_>,
    file: &file::Model,
    now: Now,
    (kept_id, absorbed_id): (&str, &str),
) -> Result<Snapshot, MergeError> {
    let (kept, absorbed) = {
        let budget = lease.budget(file, now.millis).await?;
        let kept = live_leg(budget.db(), kept_id).await?;
        let absorbed = live_leg(budget.db(), absorbed_id).await?;
        match pairing(&kept, &absorbed)? {
            Pairing::AsGiven => (kept, absorbed),
            Pairing::HalfOfKept(half) => (live_leg(budget.db(), &half).await?, absorbed),
            Pairing::HalfOfAbsorbed(half) => (kept, live_leg(budget.db(), &half).await?),
        }
    };
    plan(lease, file, now, kept, absorbed, false).await
}

/// Merges a bank's incoming row into the transaction an import matched it to. The incoming
/// row never becomes a row of its own: it is kept in the record, under the id it was given,
/// and a split-apart inserts it.
pub async fn merge_incoming(
    db: &DbConnection,
    lease: &mut Lease<'_>,
    file: &file::Model,
    now: Now,
    at: DateTime<Utc>,
    kept_id: &str,
    incoming: StoredTransaction,
) -> Result<Merged, MergeError> {
    let (kept, is_transfer_payee) = {
        let budget = lease.budget(file, now.millis).await?;
        let all = payees(budget.db()).await?;
        let is_transfer_payee = all.iter().any(|payee| {
            payee.transfer_account.is_some() && Some(&payee.id) == incoming.payee.as_ref()
        });
        (live_leg(budget.db(), kept_id).await?, is_transfer_payee)
    };
    if let Some(completed) =
        crate::confirm::attach_payment(db, lease, file, now, &kept, &incoming).await?
    {
        return Ok(completed);
    }
    // A rule that names a transfer payee would start a transfer without its other half.
    let payee = incoming.payee.filter(|_| !is_transfer_payee);
    let absorbed = Leg {
        row: StoredTransaction { payee, ..incoming },
        ..Leg::default()
    };
    let snapshot = plan(lease, file, now, kept, absorbed, true).await?;
    write(
        lease,
        file,
        now,
        at,
        snapshot,
        (Kind::Merge, &MergedBy::Import),
    )
    .await
}
