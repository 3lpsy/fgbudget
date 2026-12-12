use sea_orm::entity::prelude::*;

/// A schedule's next occurrence, as the client last computed it.
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "schedules_next_date")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: String,
    pub schedule_id: Option<String>,
    pub local_next_date: Option<i64>,
    pub local_next_date_ts: Option<i64>,
    pub base_next_date: Option<i64>,
    pub base_next_date_ts: Option<i64>,
    pub tombstone: Option<i64>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
