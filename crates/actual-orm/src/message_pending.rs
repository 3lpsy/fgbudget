use sea_orm::entity::prelude::*;

/// The newest message per cell that named schema this file lacks, kept for replay.
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "messages_pending")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub dataset: String,
    #[sea_orm(primary_key, auto_increment = false)]
    pub row: String,
    #[sea_orm(primary_key, auto_increment = false, column_name = "column")]
    pub col: String,
    pub timestamp: String,
    pub value: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
