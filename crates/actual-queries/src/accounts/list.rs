use fgbudget_actual_orm::account::{Column, Entity, Model};
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder};

use crate::QueryError;

/// An account as a client lists it.
#[derive(Debug, Clone, PartialEq)]
pub struct Account {
    pub id: String,
    pub name: String,
    pub offbudget: bool,
    pub closed: bool,
    pub sort_order: f64,
    /// Wall time of the last reconciliation, milliseconds as text, as the app stores it.
    pub last_reconciled: Option<String>,
}

impl From<Model> for Account {
    fn from(row: Model) -> Self {
        Self {
            id: row.id,
            name: row.name.unwrap_or_default(),
            offbudget: row.offbudget == Some(1),
            closed: row.closed == Some(1),
            sort_order: row.sort_order.unwrap_or_default(),
            last_reconciled: row.last_reconciled,
        }
    }
}

/// Every account that is not deleted, closed ones included, in the client's order:
/// `sort_order`, then name.
pub async fn accounts<C: ConnectionTrait>(db: &C) -> Result<Vec<Account>, QueryError> {
    let rows = Entity::find()
        .filter(Column::Tombstone.eq(0))
        .order_by_asc(Column::SortOrder)
        .order_by_asc(Column::Name)
        .all(db)
        .await?;
    Ok(rows.into_iter().map(Account::from).collect())
}
