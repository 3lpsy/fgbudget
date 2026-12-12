use chrono::{DateTime, Utc};
use fgbudget_orm::inbox_item::{self, Column, Entity, Kind, RESOLUTION_REJECT_RECEIPT, STATE_OPEN};
use sea_orm::{
    ColumnTrait, Condition, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder, QuerySelect,
};

use crate::QueryError;
use crate::validate::{ensure, ensure_page_limit, is_id};

/// The most transactions one `inbox_findings` read names.
pub const MAX_FINDING_IDS: usize = 500;

/// Which open items a page holds and where it starts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InboxPage {
    /// Only items of this kind.
    pub kind: Option<Kind>,
    /// The last item of the page before: when it was opened and its id.
    pub after: Option<(DateTime<Utc>, String)>,
    pub limit: u32,
}

/// One page of a file's open items, newest first and then by id, read one past `limit` so
/// the caller knows whether more follow.
pub async fn page_open_inbox_items<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    page: &InboxPage,
) -> Result<Vec<inbox_item::Model>, QueryError> {
    ensure(is_id(file_id), "file id is malformed")?;
    ensure_page_limit(page.limit)?;
    let mut open = Condition::all()
        .add(Column::FileId.eq(file_id))
        .add(Column::State.eq(STATE_OPEN));
    if let Some(kind) = page.kind {
        open = open.add(Column::Kind.eq(kind.as_str()));
    }
    if let Some((opened, id)) = &page.after {
        ensure(is_id(id), "the cursor's id is malformed")?;
        let same_moment = Condition::all()
            .add(Column::CreatedAt.eq(*opened))
            .add(Column::Id.gt(id.as_str()));
        open = open.add(
            Condition::any()
                .add(Column::CreatedAt.lt(*opened))
                .add(same_moment),
        );
    }
    Ok(Entity::find()
        .filter(open)
        .order_by_desc(Column::CreatedAt)
        .order_by_asc(Column::Id)
        .limit(u64::from(page.limit) + 1)
        .all(db)
        .await?)
}

/// The transactions a person said this message is not about, from its receipt items they
/// answered "not a match".
pub async fn rejected_receipt_transactions<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    mail_id: &str,
) -> Result<Vec<String>, QueryError> {
    ensure(is_id(file_id), "file id is malformed")?;
    ensure(is_id(mail_id), "message id is malformed")?;
    Ok(Entity::find()
        .select_only()
        .column(Column::TransactionId)
        .filter(Column::FileId.eq(file_id))
        .filter(Column::Kind.eq(Kind::Receipt.as_str()))
        .filter(Column::OtherId.eq(mail_id))
        .filter(Column::Resolution.eq(RESOLUTION_REJECT_RECEIPT))
        .into_tuple()
        .all(db)
        .await?)
}

/// The items of one kind about any of these transactions, open or answered: what a scan of
/// many transactions asks once, not once per transaction.
pub async fn inbox_findings<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    kind: Kind,
    transaction_ids: &[String],
) -> Result<Vec<inbox_item::Model>, QueryError> {
    ensure(is_id(file_id), "file id is malformed")?;
    ensure(
        transaction_ids.len() <= MAX_FINDING_IDS,
        "too many transactions for one read",
    )?;
    if transaction_ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(Entity::find()
        .filter(Column::FileId.eq(file_id))
        .filter(Column::Kind.eq(kind.as_str()))
        .filter(Column::TransactionId.is_in(transaction_ids))
        .all(db)
        .await?)
}
