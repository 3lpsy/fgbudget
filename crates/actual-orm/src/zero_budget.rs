use sea_orm::entity::prelude::*;

/// One category in one month of an envelope budget. `id` is `YYYY-MM-<category>`, `month` is
/// `YYYYMM`.
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "zero_budgets")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: String,
    pub month: Option<i64>,
    pub category: Option<String>,
    pub amount: Option<i64>,
    pub carryover: Option<i64>,
    pub goal: Option<i64>,
    pub long_goal: Option<i64>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
