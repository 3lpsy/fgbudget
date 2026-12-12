use chrono::{DateTime, Utc};
use fgbudget_orm::bank_connection::{self, Status};
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, ConnectionTrait, EntityTrait, IntoActiveModel,
    QueryFilter, QueryOrder,
};

use crate::QueryError;
use crate::validate::{ensure, is_id, is_label};

/// The only provider there is.
pub const PROVIDER_SIMPLEFIN: &str = "simplefin";
const MAX_SEALED_BYTES: usize = 8192;
const MAX_MESSAGE_CHARS: usize = 500;
const MAX_NOTICES_BYTES: usize = 64 * 1024;
const MAX_INSTITUTION_CHARS: usize = 255;

/// A connection to store. `id` is minted by the caller, because the sealed URL is bound to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewBankConnection {
    pub id: String,
    pub file_id: String,
    pub access_url_sealed: String,
}

/// What one sync attempt left on its connection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankSyncRecord {
    pub status: Status,
    pub message: Option<String>,
    /// A JSON array; kept from the last sync when none.
    pub notices: Option<String>,
    pub institution: Option<String>,
    /// The provider answered and its answer was read.
    pub is_reached: bool,
}

fn ensure_sealed(sealed: &str) -> Result<(), QueryError> {
    let is_sealed = !sealed.is_empty()
        && sealed.len() <= MAX_SEALED_BYTES
        && sealed.bytes().all(|b| b.is_ascii_graphic());
    ensure(is_sealed, "sealed access URL is malformed")
}

fn short(text: Option<String>, max: usize) -> Option<String> {
    let text: String = text?
        .chars()
        .filter(|c| !c.is_control())
        .take(max)
        .collect();
    let text = text.trim().to_owned();
    (!text.is_empty()).then_some(text)
}

pub async fn insert_bank_connection<C: ConnectionTrait>(
    db: &C,
    new: NewBankConnection,
    now: DateTime<Utc>,
) -> Result<bank_connection::Model, QueryError> {
    ensure(is_id(&new.id), "connection id is malformed")?;
    ensure(is_id(&new.file_id), "file id is malformed")?;
    ensure_sealed(&new.access_url_sealed)?;
    let row = bank_connection::ActiveModel {
        id: Set(new.id),
        file_id: Set(new.file_id),
        provider: Set(PROVIDER_SIMPLEFIN.to_owned()),
        access_url_sealed: Set(new.access_url_sealed),
        institution: Set(None),
        status: Set(Status::Working.as_str().to_owned()),
        message: Set(None),
        notices: Set("[]".to_owned()),
        last_sync_at: Set(None),
        last_attempt_at: Set(None),
        created_at: Set(now),
        updated_at: Set(now),
    };
    Ok(row.insert(db).await?)
}

pub async fn find_bank_connection<C: ConnectionTrait>(
    db: &C,
    id: &str,
) -> Result<Option<bank_connection::Model>, QueryError> {
    if !is_id(id) {
        return Ok(None);
    }
    Ok(bank_connection::Entity::find_by_id(id).one(db).await?)
}

/// A file's connections, oldest first.
pub async fn list_bank_connections<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
) -> Result<Vec<bank_connection::Model>, QueryError> {
    ensure(is_id(file_id), "file id is malformed")?;
    Ok(bank_connection::Entity::find()
        .filter(bank_connection::Column::FileId.eq(file_id))
        .order_by_asc(bank_connection::Column::CreatedAt)
        .order_by_asc(bank_connection::Column::Id)
        .all(db)
        .await?)
}

/// Every connection of every file, for the scheduler.
pub async fn list_all_bank_connections<C: ConnectionTrait>(
    db: &C,
) -> Result<Vec<bank_connection::Model>, QueryError> {
    Ok(bank_connection::Entity::find()
        .order_by_asc(bank_connection::Column::Id)
        .all(db)
        .await?)
}

/// A new access URL for a connection that was linked again: it starts over as working.
pub async fn replace_bank_access<C: ConnectionTrait>(
    db: &C,
    connection: bank_connection::Model,
    access_url_sealed: String,
    now: DateTime<Utc>,
) -> Result<bank_connection::Model, QueryError> {
    ensure_sealed(&access_url_sealed)?;
    let mut row = connection.into_active_model();
    row.access_url_sealed = Set(access_url_sealed);
    row.status = Set(Status::Working.as_str().to_owned());
    row.message = Set(None);
    row.updated_at = Set(now);
    Ok(row.update(db).await?)
}

pub async fn record_bank_sync<C: ConnectionTrait>(
    db: &C,
    connection: bank_connection::Model,
    record: BankSyncRecord,
    now: DateTime<Utc>,
) -> Result<bank_connection::Model, QueryError> {
    if let Some(notices) = &record.notices {
        ensure(notices.len() <= MAX_NOTICES_BYTES, "notices are too large")?;
    }
    let institution = short(record.institution, MAX_INSTITUTION_CHARS);
    let mut row = connection.into_active_model();
    row.status = Set(record.status.as_str().to_owned());
    row.message = Set(short(record.message, MAX_MESSAGE_CHARS));
    if let Some(notices) = record.notices {
        row.notices = Set(notices);
    }
    if institution
        .as_deref()
        .is_some_and(|name| is_label(name, MAX_INSTITUTION_CHARS))
    {
        row.institution = Set(institution);
    }
    if record.is_reached {
        row.last_sync_at = Set(Some(now));
    }
    row.last_attempt_at = Set(Some(now));
    row.updated_at = Set(now);
    Ok(row.update(db).await?)
}

/// Removes a connection and, by the foreign key, its account links.
pub async fn delete_bank_connection<C: ConnectionTrait>(
    db: &C,
    id: &str,
) -> Result<bool, QueryError> {
    ensure(is_id(id), "connection id is malformed")?;
    let deleted = bank_connection::Entity::delete_by_id(id).exec(db).await?;
    Ok(deleted.rows_affected == 1)
}
