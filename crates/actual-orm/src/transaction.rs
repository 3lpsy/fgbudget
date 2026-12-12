use sea_orm::entity::prelude::*;

/// A transaction or one half of a split. `description` is the payee id, `acct` the account id,
/// `date` is `YYYYMMDD`, `amount` is in minor units.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "transactions")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: String,
    #[sea_orm(column_name = "isParent")]
    pub is_parent: Option<i64>,
    #[sea_orm(column_name = "isChild")]
    pub is_child: Option<i64>,
    pub acct: Option<String>,
    pub category: Option<String>,
    pub amount: Option<i64>,
    pub description: Option<String>,
    pub notes: Option<String>,
    pub date: Option<i64>,
    pub financial_id: Option<String>,
    pub r#type: Option<String>,
    pub location: Option<String>,
    pub error: Option<String>,
    pub imported_description: Option<String>,
    pub starting_balance_flag: Option<i64>,
    pub transferred_id: Option<String>,
    pub sort_order: Option<f64>,
    pub tombstone: Option<i64>,
    pub cleared: Option<i64>,
    pub pending: Option<i64>,
    pub parent_id: Option<String>,
    pub schedule: Option<String>,
    pub reconciled: Option<i64>,
    pub raw_synced_data: Option<String>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
