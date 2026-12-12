use sea_orm::entity::prelude::*;

/// A payee. `transfer_acct` marks the payee that stands for an account.
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "payees")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: String,
    pub name: Option<String>,
    pub category: Option<String>,
    pub tombstone: Option<i64>,
    pub transfer_acct: Option<String>,
    pub favorite: Option<i64>,
    pub learn_categories: Option<bool>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
