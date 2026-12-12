use sea_orm::entity::prelude::*;

/// A rule. `conditions` and `actions` are JSON text.
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "rules")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: String,
    pub stage: Option<String>,
    pub conditions: Option<String>,
    pub actions: Option<String>,
    pub tombstone: Option<i64>,
    pub conditions_op: Option<String>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
