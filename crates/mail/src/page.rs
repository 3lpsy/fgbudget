use chrono::{DateTime, Utc};
use fgbudget_orm::mail_message::{Column, Entity};
use fgbudget_queries::is_id;
use sea_orm::sea_query::LikeExpr;
use sea_orm::{
    ColumnTrait, Condition, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder, QuerySelect,
};

use crate::{MailError, Message, State};

// The API's ceiling on any page.
const MAX_LIMIT: u32 = 5_000;
const MAX_SEARCH_CHARS: usize = 200;

/// One page of a budget's messages, newest first and then by id.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MessagePage {
    pub state: Option<State>,
    /// Looked for, without regard to case, in the subject, the sender and the merchant.
    pub search: Option<String>,
    /// The last message of the page before: when it arrived and its id.
    pub after: Option<(DateTime<Utc>, String)>,
    pub limit: u32,
}

// `%` and `_` in a search are text, not wildcards. SQLite's LIKE ignores the case of ASCII.
fn like(search: &str) -> String {
    let escaped = search
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{escaped}%")
}

/// Read one past `limit`, so the caller knows whether more follow.
pub async fn page_messages<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    page: &MessagePage,
) -> Result<Vec<Message>, MailError> {
    if !is_id(file_id) || !(1..=MAX_LIMIT).contains(&page.limit) {
        return Err(MailError::Invalid("file id or page size is malformed"));
    }
    let mut wanted = Condition::all().add(Column::FileId.eq(file_id));
    if let Some(state) = page.state {
        wanted = wanted.add(Column::State.eq(state.as_str()));
    }
    if let Some(search) = page
        .search
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
    {
        if search.chars().count() > MAX_SEARCH_CHARS {
            return Err(MailError::Invalid("a search is at most 200 characters"));
        }
        let pattern = like(search);
        let mut any = Condition::any();
        for column in [
            Column::Subject,
            Column::Sender,
            Column::SenderName,
            Column::Merchant,
        ] {
            any = any.add(column.like(LikeExpr::new(pattern.as_str()).escape('\\')));
        }
        wanted = wanted.add(any);
    }
    if let Some((received, id)) = &page.after {
        let same_moment = Condition::all()
            .add(Column::ReceivedAt.eq(*received))
            .add(Column::Id.gt(id.as_str()));
        wanted = wanted.add(
            Condition::any()
                .add(Column::ReceivedAt.lt(*received))
                .add(same_moment),
        );
    }
    let rows = Entity::find()
        .filter(wanted)
        .order_by_desc(Column::ReceivedAt)
        .order_by_asc(Column::Id)
        .limit(u64::from(page.limit) + 1)
        .all(db)
        .await?;
    rows.into_iter().map(Message::from_row).collect()
}
