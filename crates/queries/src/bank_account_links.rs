use chrono::{DateTime, NaiveDate, Utc};
use fgbudget_orm::bank_account_link::{self, Column, Entity};
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, ConnectionTrait, EntityTrait, IntoActiveModel,
    QueryFilter, QueryOrder,
};

use crate::validate::{ensure, is_id, is_label};
use crate::{QueryError, new_uuid};

const MAX_EXTERNAL_CHARS: usize = 256;
const MAX_INSTITUTION_CHARS: usize = 255;

/// The institution an account at the bank belongs to, as the provider names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankInstitution {
    pub name: String,
    pub domain: Option<String>,
}

impl BankInstitution {
    /// Provider text as it is stored: no control characters, trimmed, bounded. An institution
    /// without a name goes by its domain; one with neither is none.
    pub fn new(name: Option<&str>, domain: Option<&str>) -> Option<Self> {
        let clean = |text: &str| {
            let text: String = text.chars().filter(|c| !c.is_control()).collect();
            let text: String = text.trim().chars().take(MAX_INSTITUTION_CHARS).collect();
            let text = text.trim().to_owned();
            (!text.is_empty()).then_some(text)
        };
        let domain = domain.and_then(clean);
        let name = name.and_then(clean).or_else(|| domain.clone())?;
        Some(Self { name, domain })
    }

    fn cleaned(self) -> Option<Self> {
        Self::new(Some(self.name.as_str()), self.domain.as_deref())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewBankAccountLink {
    pub connection_id: String,
    pub external_id: String,
    pub external_name: String,
    /// The budget account. Its id is the budget's own, so only its length is checked here.
    pub account_id: String,
    /// `YYYY-MM-DD`.
    pub sync_start: String,
    /// Stored when known; a link keeps the one it has otherwise.
    pub institution: Option<BankInstitution>,
}

fn ensure_external(id: &str) -> Result<(), QueryError> {
    ensure(
        is_label(id, MAX_EXTERNAL_CHARS),
        "external account id must be 1..256 characters without control characters",
    )
}

/// Links an account at the bank to a budget account, or moves an existing link to another
/// budget account. `QueryError::Exists` when the budget account is already fed by this
/// connection's other account.
pub async fn upsert_bank_account_link<C: ConnectionTrait>(
    db: &C,
    new: NewBankAccountLink,
    now: DateTime<Utc>,
) -> Result<bank_account_link::Model, QueryError> {
    ensure(is_id(&new.connection_id), "connection id is malformed")?;
    ensure_external(&new.external_id)?;
    ensure(
        is_label(&new.account_id, 128),
        "account id must be 1..128 characters without control characters",
    )?;
    let is_date = NaiveDate::parse_from_str(&new.sync_start, "%Y-%m-%d").is_ok();
    ensure(
        is_date && new.sync_start.len() == 10,
        "sync start must be YYYY-MM-DD",
    )?;
    let name: String = new
        .external_name
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_EXTERNAL_CHARS)
        .collect();
    let institution = new.institution.and_then(BankInstitution::cleaned);
    let found = Entity::find()
        .filter(Column::ConnectionId.eq(new.connection_id.as_str()))
        .filter(Column::ExternalId.eq(new.external_id.as_str()))
        .one(db)
        .await?;
    if let Some(found) = found {
        // Another budget account, or an earlier start, has days the last sync never read:
        // the link is read from its start again instead of from the overlap before that sync.
        let is_moved = found.account_id != new.account_id;
        let is_read = !is_moved && found.sync_start <= new.sync_start;
        let mut row = found.into_active_model();
        row.external_name = Set(name);
        row.account_id = Set(new.account_id);
        row.sync_start = Set(new.sync_start);
        if let Some(institution) = institution {
            row.institution_name = Set(Some(institution.name));
            row.institution_domain = Set(institution.domain);
        }
        if !is_read {
            row.last_balance = Set(None);
            row.last_balance_at = Set(None);
            row.balance_date = Set(None);
        }
        // Another budget account has not been brought to the bank's balance yet.
        if is_moved {
            row.starting_balance_at = Set(None);
        }
        return Ok(row.update(db).await?);
    }
    let row = bank_account_link::ActiveModel {
        id: Set(new_uuid()?),
        connection_id: Set(new.connection_id),
        external_id: Set(new.external_id),
        external_name: Set(name),
        account_id: Set(new.account_id),
        sync_start: Set(new.sync_start),
        last_balance: Set(None),
        last_balance_at: Set(None),
        starting_balance_at: Set(None),
        institution_name: Set(institution.as_ref().map(|found| found.name.clone())),
        institution_domain: Set(institution.and_then(|found| found.domain)),
        balance_date: Set(None),
        last_change_at: Set(None),
        created_at: Set(now),
    };
    Ok(row.insert(db).await?)
}

/// The links of some connections, in a stable order.
pub async fn list_bank_account_links<C: ConnectionTrait>(
    db: &C,
    connection_ids: &[String],
) -> Result<Vec<bank_account_link::Model>, QueryError> {
    if connection_ids.is_empty() {
        return Ok(Vec::new());
    }
    ensure(
        connection_ids.iter().all(|id| is_id(id)),
        "connection id is malformed",
    )?;
    Ok(Entity::find()
        .filter(Column::ConnectionId.is_in(connection_ids.iter().map(String::as_str)))
        .order_by_asc(Column::CreatedAt)
        .order_by_asc(Column::Id)
        .all(db)
        .await?)
}

pub async fn delete_bank_account_link<C: ConnectionTrait>(
    db: &C,
    connection_id: &str,
    external_id: &str,
) -> Result<bool, QueryError> {
    ensure(is_id(connection_id), "connection id is malformed")?;
    ensure_external(external_id)?;
    let deleted = Entity::delete_many()
        .filter(Column::ConnectionId.eq(connection_id))
        .filter(Column::ExternalId.eq(external_id))
        .exec(db)
        .await?;
    Ok(deleted.rows_affected > 0)
}

/// What one sync learned of a linked account beside its rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkReading {
    /// The bank's own balance, in minor units.
    pub balance: i64,
    /// The bridge's date for that balance; none keeps the stored one.
    pub balance_date: Option<DateTime<Utc>>,
    /// Whether the sync added or changed a transaction of the account.
    pub is_changed: bool,
}

/// The bank's own balance for a linked account and how fresh the bridge's data was, as of a
/// sync, which marks the link as synced.
pub async fn record_link_balance<C: ConnectionTrait>(
    db: &C,
    link: bank_account_link::Model,
    reading: LinkReading,
    now: DateTime<Utc>,
) -> Result<bank_account_link::Model, QueryError> {
    let mut row = link.into_active_model();
    row.last_balance = Set(Some(reading.balance));
    row.last_balance_at = Set(Some(now));
    if let Some(date) = reading.balance_date {
        row.balance_date = Set(Some(date));
    }
    if reading.is_changed {
        row.last_change_at = Set(Some(now));
    }
    Ok(row.update(db).await?)
}

/// Marks a link's budget account as brought to the bank's balance, so it happens once.
pub async fn record_link_starting_balance<C: ConnectionTrait>(
    db: &C,
    link: bank_account_link::Model,
    now: DateTime<Utc>,
) -> Result<bank_account_link::Model, QueryError> {
    let mut row = link.into_active_model();
    row.starting_balance_at = Set(Some(now));
    Ok(row.update(db).await?)
}

/// The institution the provider reports for a linked account. Written only when it changed,
/// since every sync reports it.
pub async fn record_link_institution<C: ConnectionTrait>(
    db: &C,
    link: bank_account_link::Model,
    institution: BankInstitution,
) -> Result<bank_account_link::Model, QueryError> {
    let Some(institution) = institution.cleaned() else {
        return Ok(link);
    };
    let is_same = link.institution_name.as_deref() == Some(institution.name.as_str())
        && link.institution_domain == institution.domain;
    if is_same {
        return Ok(link);
    }
    let mut row = link.into_active_model();
    row.institution_name = Set(Some(institution.name));
    row.institution_domain = Set(institution.domain);
    Ok(row.update(db).await?)
}
