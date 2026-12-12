use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "ignored_transactions")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    pub file_id: String,
    pub group_id: String,
    pub root_id: String,
    /// The tombstone version written for each member in the same commit.
    pub members: String,
    pub date: String,
    pub account_name: String,
    pub payee_name: String,
    pub amount: i64,
    pub ignored_at: i64,
    pub member_count: i32,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}
impl ActiveModelBehavior for ActiveModel {}
