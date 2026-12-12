use sea_orm::entity::prelude::*;

/// An account. `account_id`, `bank`, `account_sync_source` and `bank_sync_status` belong to bank
/// sync.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "accounts")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: String,
    pub account_id: Option<String>,
    pub name: Option<String>,
    pub balance_current: Option<i64>,
    pub balance_available: Option<i64>,
    pub balance_limit: Option<i64>,
    pub mask: Option<String>,
    pub official_name: Option<String>,
    pub subtype: Option<String>,
    pub bank: Option<String>,
    pub offbudget: Option<i64>,
    pub closed: Option<i64>,
    pub tombstone: Option<i64>,
    pub sort_order: Option<f64>,
    pub r#type: Option<String>,
    pub account_sync_source: Option<String>,
    pub last_sync: Option<String>,
    pub last_reconciled: Option<String>,
    pub bank_sync_status: Option<String>,
    pub account_group_id: Option<String>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
