use std::collections::{HashMap, HashSet};

use fgbudget_orm::{mail_attachment, mail_content, mail_message};
use fgbudget_queries::is_id;
use sea_orm::{
    ColumnTrait, ConnectionTrait, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder, QuerySelect,
};

use chrono::{DateTime, Utc};

use crate::{MailError, Message, Reason, State};

const MAX_IDS: usize = 5000;

/// A file of a message, without its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attachment {
    pub index: u32,
    pub name: String,
    pub content_type: String,
    pub size: u64,
    pub is_kept: bool,
}

/// How many of a budget's messages are in each state.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    pub pending: u32,
    pub matched: u32,
    pub created: u32,
    pub attention: u32,
    pub ignored: u32,
}

fn ensure_file(file_id: &str) -> Result<(), MailError> {
    if is_id(file_id) {
        Ok(())
    } else {
        Err(MailError::Invalid("file id is malformed"))
    }
}

pub async fn find_message<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    id: &str,
) -> Result<Option<Message>, MailError> {
    ensure_file(file_id)?;
    let row = mail_message::Entity::find_by_id(id.to_owned())
        .filter(mail_message::Column::FileId.eq(file_id))
        .one(db)
        .await?;
    row.map(Message::from_row).transpose()
}

/// The named messages of a budget that exist, in no particular order.
pub async fn find_messages<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    ids: &[String],
) -> Result<Vec<Message>, MailError> {
    ensure_file(file_id)?;
    if ids.len() > MAX_IDS {
        return Err(MailError::Invalid("at most 5000 messages at a time"));
    }
    let rows = mail_message::Entity::find()
        .filter(mail_message::Column::FileId.eq(file_id))
        .filter(mail_message::Column::Id.is_in(ids.iter().map(String::as_str)))
        .all(db)
        .await?;
    rows.into_iter().map(Message::from_row).collect()
}

/// The oldest messages of a budget in one state, at most `limit`.
pub async fn messages_in_state<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    state: State,
    limit: u32,
) -> Result<Vec<Message>, MailError> {
    ensure_file(file_id)?;
    let rows = mail_message::Entity::find()
        .filter(mail_message::Column::FileId.eq(file_id))
        .filter(mail_message::Column::State.eq(state.as_str()))
        .order_by_desc(mail_message::Column::ReceivedAt)
        .order_by_desc(mail_message::Column::Id)
        .limit(u64::from(limit))
        .all(db)
        .await?;
    rows.into_iter().map(Message::from_row).collect()
}

/// The newest messages of a budget that found no transaction and arrived since `since`, at
/// most `limit`: the ones a transaction that arrives late may still be for. Newest first,
/// since mail that never matches (cash, an unlinked card) would otherwise hold the places.
pub async fn unmatched_since<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    since: DateTime<Utc>,
    limit: u32,
) -> Result<Vec<Message>, MailError> {
    ensure_file(file_id)?;
    let rows = mail_message::Entity::find()
        .filter(mail_message::Column::FileId.eq(file_id))
        .filter(mail_message::Column::State.eq(State::Attention.as_str()))
        .filter(mail_message::Column::Reason.eq(Reason::NoMatch.as_str()))
        .filter(mail_message::Column::ReceivedAt.gte(since))
        .order_by_desc(mail_message::Column::ReceivedAt)
        .order_by_desc(mail_message::Column::Id)
        .limit(u64::from(limit))
        .all(db)
        .await?;
    rows.into_iter().map(Message::from_row).collect()
}

pub async fn message_text<C: ConnectionTrait>(
    db: &C,
    id: &str,
) -> Result<Option<String>, MailError> {
    let row = mail_content::Entity::find_by_id(id.to_owned())
        .one(db)
        .await?;
    Ok(row.map(|row| row.text))
}

/// A message's files in order, read without their bytes.
pub async fn attachments<C: ConnectionTrait>(
    db: &C,
    id: &str,
) -> Result<Vec<Attachment>, MailError> {
    use mail_attachment::Column;
    let rows: Vec<(i32, String, String, i64, bool)> = mail_attachment::Entity::find()
        .select_only()
        .column(Column::Idx)
        .column(Column::Name)
        .column(Column::ContentType)
        .column(Column::Size)
        .column_as(Column::Bytes.is_not_null(), "is_kept")
        .filter(Column::MailId.eq(id))
        .order_by_asc(Column::Idx)
        .into_tuple()
        .all(db)
        .await?;
    Ok(rows
        .into_iter()
        .map(|(index, name, content_type, size, is_kept)| Attachment {
            index: u32::try_from(index).unwrap_or_default(),
            name,
            content_type,
            size: u64::try_from(size).unwrap_or_default(),
            is_kept,
        })
        .collect())
}

/// One file and its bytes, while they are kept.
pub async fn attachment_bytes<C: ConnectionTrait>(
    db: &C,
    id: &str,
    index: u32,
) -> Result<Option<(Attachment, Vec<u8>)>, MailError> {
    let key = (id.to_owned(), i32::try_from(index).unwrap_or(i32::MAX));
    let row = mail_attachment::Entity::find_by_id(key).one(db).await?;
    Ok(row.and_then(|row| {
        let bytes = row.bytes?;
        let info = Attachment {
            index,
            name: row.name,
            content_type: row.content_type,
            size: u64::try_from(row.size).unwrap_or_default(),
            is_kept: true,
        };
        Some((info, bytes))
    }))
}

/// The transactions a budget's mail is already tied to.
pub async fn spoken_for<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
) -> Result<HashSet<String>, MailError> {
    ensure_file(file_id)?;
    let ids: Vec<Option<String>> = mail_message::Entity::find()
        .select_only()
        .column(mail_message::Column::TransactionId)
        .filter(mail_message::Column::FileId.eq(file_id))
        .filter(mail_message::Column::TransactionId.is_not_null())
        .into_tuple()
        .all(db)
        .await?;
    Ok(ids.into_iter().flatten().collect())
}

/// For each of these transactions tied to mail, the message's id.
pub async fn mail_by_transaction<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    transaction_ids: &[String],
) -> Result<HashMap<String, String>, MailError> {
    ensure_file(file_id)?;
    if transaction_ids.is_empty() {
        return Ok(HashMap::new());
    }
    if transaction_ids.len() > MAX_IDS {
        return Err(MailError::Invalid("at most 5000 transactions at a time"));
    }
    let pairs: Vec<(String, Option<String>)> = mail_message::Entity::find()
        .select_only()
        .column(mail_message::Column::Id)
        .column(mail_message::Column::TransactionId)
        .filter(mail_message::Column::FileId.eq(file_id))
        .filter(
            mail_message::Column::TransactionId.is_in(transaction_ids.iter().map(String::as_str)),
        )
        .into_tuple()
        .all(db)
        .await?;
    Ok(pairs
        .into_iter()
        .filter_map(|(id, transaction)| Some((transaction?, id)))
        .collect())
}

pub async fn count_messages<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
) -> Result<Counts, MailError> {
    ensure_file(file_id)?;
    let mut counts = Counts::default();
    for state in State::ALL {
        let found = mail_message::Entity::find()
            .filter(mail_message::Column::FileId.eq(file_id))
            .filter(mail_message::Column::State.eq(state.as_str()))
            .count(db)
            .await?;
        let found = u32::try_from(found).unwrap_or(u32::MAX);
        match state {
            State::Pending => counts.pending = found,
            State::Matched => counts.matched = found,
            State::Created => counts.created = found,
            State::Attention => counts.attention = found,
            State::Ignored => counts.ignored = found,
        }
    }
    Ok(counts)
}
