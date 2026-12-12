use sea_orm::entity::prelude::*;

/// A schedule, driven by the rule it names.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "schedules")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: String,
    pub rule: Option<String>,
    pub active: Option<i64>,
    pub completed: Option<i64>,
    pub posts_transaction: Option<i64>,
    pub tombstone: Option<i64>,
    pub name: Option<String>,
    pub custom_upcoming_length: Option<String>,
    pub sort_order: Option<f64>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
