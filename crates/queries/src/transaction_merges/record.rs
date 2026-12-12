use chrono::{DateTime, Utc};
use fgbudget_orm::distinct_transaction::REASON_SPLIT_APART;
use fgbudget_orm::transaction_merge::{self, Kind, STATE_MERGED, STATE_SPLIT, Source};
use sea_orm::{ActiveModelTrait, ActiveValue::Set, ConnectionTrait, IntoActiveModel};

use crate::distinct_transactions::{forget_distinct, remember_distinct};
use crate::mail_links::move_mail_links;
use crate::validate::{ensure, is_id, is_label};
use crate::{QueryError, new_uuid};

const MAX_SNAPSHOT_BYTES: usize = 1024 * 1024;
const MAX_REF_CHARS: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewMerge {
    pub file_id: String,
    pub kept_id: String,
    pub absorbed_id: String,
    pub kind: Kind,
    pub source: Source,
    pub actor_id: Option<String>,
    pub snapshot: String,
}

pub(super) fn ensure_ref(id: &str) -> Result<(), QueryError> {
    ensure(
        is_label(id, MAX_REF_CHARS),
        "a transaction id must be 1..128 characters without control characters",
    )
}

/// A merge's rows, saved in the same commit as the budget change they describe: a record
/// without its change would later delete a transaction nobody merged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergeRecord {
    /// A merge or link being made, under the id it is recorded with.
    Made {
        id: String,
        new: NewMerge,
        at: DateTime<Utc>,
    },
    /// A standing merge split apart by a user, or by the server when `by` is `None`.
    Split {
        merge: transaction_merge::Model,
        by: Option<String>,
        at: DateTime<Utc>,
    },
}

impl MergeRecord {
    /// A merge about to be made, checked before its change is built.
    pub fn made(new: NewMerge, at: DateTime<Utc>) -> Result<Self, QueryError> {
        ensure(is_id(&new.file_id), "file id is malformed")?;
        ensure_ref(&new.kept_id)?;
        ensure_ref(&new.absorbed_id)?;
        ensure(new.kept_id != new.absorbed_id, "a merge needs two rows")?;
        ensure(
            new.actor_id.as_deref().is_none_or(is_id),
            "user id is malformed",
        )?;
        ensure(
            !new.snapshot.is_empty() && new.snapshot.len() <= MAX_SNAPSHOT_BYTES,
            "a merge snapshot must be 1..1048576 bytes",
        )?;
        let id = new_uuid()?;
        Ok(Self::Made { id, new, at })
    }

    /// A standing merge about to be split apart.
    pub fn split(
        merge: transaction_merge::Model,
        by: Option<String>,
        at: DateTime<Utc>,
    ) -> Result<Self, QueryError> {
        ensure(by.as_deref().is_none_or(is_id), "user id is malformed")?;
        Ok(Self::Split { merge, by, at })
    }

    pub fn merge_id(&self) -> &str {
        match self {
            Self::Made { id, .. } => id,
            Self::Split { merge, .. } => &merge.id,
        }
    }

    /// Saves the record. A merge forgets that its pair was called different and ties the
    /// mail of the row that went to the row that stayed; a split-apart remembers the pair, so
    /// nothing offers it again.
    pub async fn save<C: ConnectionTrait>(self, db: &C) -> Result<(), QueryError> {
        match self {
            Self::Made { id, new, at } => {
                forget_distinct(db, &new.file_id, &new.kept_id, &new.absorbed_id).await?;
                if new.kind == Kind::Merge {
                    let pair = (new.absorbed_id.as_str(), new.kept_id.as_str());
                    move_mail_links(db, &new.file_id, pair, at).await?;
                }
                insert_merge(db, id, new, at).await
            }
            Self::Split { merge, by, at } => {
                let (file, kept, absorbed) = (&merge.file_id, &merge.kept_id, &merge.absorbed_id);
                remember_distinct(db, file, kept, absorbed, REASON_SPLIT_APART, at).await?;
                mark_merge_split(db, merge, by, at).await.map(|_| ())
            }
        }
    }
}

async fn insert_merge<C: ConnectionTrait>(
    db: &C,
    id: String,
    new: NewMerge,
    now: DateTime<Utc>,
) -> Result<(), QueryError> {
    let row = transaction_merge::ActiveModel {
        id: Set(id),
        file_id: Set(new.file_id),
        kept_id: Set(new.kept_id),
        absorbed_id: Set(new.absorbed_id),
        source: Set(new.source.as_str().to_owned()),
        actor_id: Set(new.actor_id),
        snapshot: Set(new.snapshot),
        state: Set(STATE_MERGED.to_owned()),
        created_at: Set(now),
        split_at: Set(None),
        split_by: Set(None),
        kind: Set(new.kind.as_str().to_owned()),
    };
    row.insert(db).await?;
    Ok(())
}

/// Marks a standing merge split apart and says whether it was standing.
async fn mark_merge_split<C: ConnectionTrait>(
    db: &C,
    merge: transaction_merge::Model,
    by: Option<String>,
    now: DateTime<Utc>,
) -> Result<bool, QueryError> {
    ensure(by.as_deref().is_none_or(is_id), "user id is malformed")?;
    if merge.state != STATE_MERGED {
        return Ok(false);
    }
    let mut row = merge.into_active_model();
    row.state = Set(STATE_SPLIT.to_owned());
    row.split_at = Set(Some(now));
    row.split_by = Set(by);
    row.update(db).await?;
    Ok(true)
}
