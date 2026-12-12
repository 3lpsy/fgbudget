use std::collections::HashMap;

use fgbudget_orm::account_kind;
use sea_orm::sea_query::OnConflict;
use sea_orm::{ActiveValue::Set, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter};

use crate::QueryError;
use crate::validate::{ensure, is_id};

/// The kinds an account can be, as fgbudget's API spells them.
pub const ACCOUNT_KINDS: [&str; 6] = [
    "checking",
    "savings",
    "credit",
    "investment",
    "loan",
    "cash",
];
const MAX_ACCOUNT_ID_CHARS: usize = 128;

/// The kind of every account of a file that has one recorded, by account id.
pub async fn account_kinds<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
) -> Result<HashMap<String, String>, QueryError> {
    if !is_id(file_id) {
        return Ok(HashMap::new());
    }
    let rows = account_kind::Entity::find()
        .filter(account_kind::Column::FileId.eq(file_id))
        .all(db)
        .await?;
    Ok(rows
        .into_iter()
        .map(|row| (row.account_id, row.kind))
        .collect())
}

/// Records what kind an account of a file is, replacing what was recorded.
pub async fn set_account_kind<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    account_id: &str,
    kind: &str,
) -> Result<(), QueryError> {
    ensure(is_id(file_id), "file id is malformed")?;
    let is_account = !account_id.is_empty()
        && account_id.chars().count() <= MAX_ACCOUNT_ID_CHARS
        && !account_id.chars().any(char::is_control);
    ensure(
        is_account,
        "account id must be 1 to 128 printable characters",
    )?;
    ensure(ACCOUNT_KINDS.contains(&kind), "unknown account kind")?;
    let row = account_kind::ActiveModel {
        file_id: Set(file_id.to_owned()),
        account_id: Set(account_id.to_owned()),
        kind: Set(kind.to_owned()),
    };
    let replace = OnConflict::columns([
        account_kind::Column::FileId,
        account_kind::Column::AccountId,
    ])
    .update_column(account_kind::Column::Kind)
    .to_owned();
    account_kind::Entity::insert(row)
        .on_conflict(replace)
        .exec_without_returning(db)
        .await?;
    Ok(())
}
