use chrono::{DateTime, Utc};
use fgbudget_orm::{DbConnection, begin_write, mail_attachment, mail_content, mail_message};
use fgbudget_queries::{is_id, new_uuid};
use sea_orm::ActiveValue::Set;
use sea_orm::{ActiveModelTrait, ColumnTrait, Condition, EntityTrait, QueryFilter};

use crate::{IgnoredBy, MailError, State};

const MAX_ADDRESS_CHARS: usize = 254;
const MAX_NAME_CHARS: usize = 120;
const MAX_SUBJECT_CHARS: usize = 300;
const MAX_TEXT_CHARS: usize = 100_000;
const MAX_KEY_CHARS: usize = 1024;
const MAX_ATTACHMENTS: usize = 64;

/// A file that came with a message. `bytes` only for a PDF or an image within the limit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewAttachment {
    pub name: String,
    pub content_type: String,
    pub size: u64,
    pub bytes: Option<Vec<u8>>,
}

/// A message to keep, its fields already cleaned by the parser. A refused one keeps no text,
/// no attachments and no subject.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewMessage {
    pub file_id: String,
    pub object_key: Option<String>,
    pub message_id: Option<String>,
    pub received_at: DateTime<Utc>,
    pub sender: Option<String>,
    pub sender_name: Option<String>,
    pub forwarder: Option<String>,
    pub recipient: Option<String>,
    pub subject: String,
    pub text: String,
    pub attachments: Vec<NewAttachment>,
    pub is_refused: bool,
}

/// What inserting did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Inserted {
    New(String),
    /// The same object, or the same Message-ID for this budget, is stored under this id.
    Known(String),
}

fn capped(value: Option<String>, max: usize) -> Option<String> {
    value
        .map(|value| value.chars().take(max).collect::<String>())
        .filter(|value| !value.trim().is_empty())
}

async fn known(db: &DbConnection, new: &NewMessage) -> Result<Option<String>, MailError> {
    let mut same = Condition::any();
    if let Some(key) = &new.object_key {
        same = same.add(mail_message::Column::ObjectKey.eq(key.as_str()));
    }
    if let Some(id) = &new.message_id {
        let of_file = Condition::all()
            .add(mail_message::Column::FileId.eq(new.file_id.as_str()))
            .add(mail_message::Column::MessageId.eq(id.as_str()));
        same = same.add(of_file);
    }
    if new.object_key.is_none() && new.message_id.is_none() {
        return Ok(None);
    }
    let found = mail_message::Entity::find().filter(same).one(db).await?;
    Ok(found.map(|row| row.id))
}

/// Keeps a message, its text and its attachments in one write. A message already kept is not
/// kept twice.
pub async fn insert_message(
    db: &DbConnection,
    new: NewMessage,
    now: DateTime<Utc>,
) -> Result<Inserted, MailError> {
    if !is_id(&new.file_id) {
        return Err(MailError::Invalid("file id is malformed"));
    }
    if new
        .object_key
        .as_ref()
        .is_some_and(|key| key.is_empty() || key.len() > MAX_KEY_CHARS)
    {
        return Err(MailError::Invalid("an object key is 1 to 1024 bytes"));
    }
    if let Some(id) = known(db, &new).await? {
        return Ok(Inserted::Known(id));
    }
    let id = new_uuid()?;
    let (state, ignored_by) = if new.is_refused {
        (State::Ignored, Some(IgnoredBy::Refused.as_str().to_owned()))
    } else {
        (State::Pending, None)
    };
    let attachments: Vec<NewAttachment> = if new.is_refused {
        Vec::new()
    } else {
        new.attachments.into_iter().take(MAX_ATTACHMENTS).collect()
    };
    let subject = if new.is_refused {
        String::new()
    } else {
        new.subject
    };
    let row = mail_message::ActiveModel {
        id: Set(id.clone()),
        file_id: Set(new.file_id),
        object_key: Set(new.object_key),
        message_id: Set(capped(new.message_id, 998)),
        received_at: Set(new.received_at),
        sender: Set(capped(new.sender, MAX_ADDRESS_CHARS)),
        sender_name: Set(capped(new.sender_name, MAX_NAME_CHARS)),
        forwarder: Set(capped(new.forwarder, MAX_ADDRESS_CHARS)),
        recipient: Set(capped(new.recipient, MAX_ADDRESS_CHARS)),
        subject: Set(subject.chars().take(MAX_SUBJECT_CHARS).collect()),
        state: Set(state.as_str().to_owned()),
        reason: Set(None),
        ignored_by: Set(ignored_by),
        merchant: Set(None),
        amount: Set(None),
        date: Set(None),
        order_number: Set(None),
        merchant_by: Set(None),
        amount_by: Set(None),
        date_by: Set(None),
        lines: Set(None),
        extra: Set(None),
        payee_id: Set(None),
        category_id: Set(None),
        account_id: Set(None),
        chosen_by: Set(None),
        rule_id: Set(None),
        transaction_id: Set(None),
        proposal_id: Set(None),
        pending_proposal: Set(false),
        pending_receipt: Set(false),
        candidates: Set(None),
        attempts: Set(0),
        attachment_count: Set(i32::try_from(attachments.len()).unwrap_or_default()),
        created_at: Set(now),
        updated_at: Set(now),
    };
    let write = begin_write(db).await?;
    row.insert(&write).await?;
    if !new.is_refused {
        let content = mail_content::ActiveModel {
            mail_id: Set(id.clone()),
            text: Set(new.text.chars().take(MAX_TEXT_CHARS).collect()),
            created_at: Set(now),
        };
        content.insert(&write).await?;
    }
    for (index, attachment) in attachments.into_iter().enumerate() {
        let row = mail_attachment::ActiveModel {
            mail_id: Set(id.clone()),
            idx: Set(i32::try_from(index).unwrap_or_default()),
            name: Set(attachment.name.chars().take(255).collect()),
            content_type: Set(attachment.content_type.chars().take(127).collect()),
            size: Set(i64::try_from(attachment.size).unwrap_or(i64::MAX)),
            bytes: Set(attachment.bytes),
        };
        row.insert(&write).await?;
    }
    write.commit().await?;
    Ok(Inserted::New(id))
}
