use sea_orm::entity::prelude::*;

/// A transaction tag.
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "tags")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: String,
    pub tag: Option<String>,
    pub color: Option<String>,
    pub description: Option<String>,
    pub tombstone: Option<i64>,
    pub hidden: Option<bool>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
