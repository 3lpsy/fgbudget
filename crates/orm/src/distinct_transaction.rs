use sea_orm::entity::prelude::*;

pub const REASON_SPLIT_APART: &str = "split_apart";
pub const REASON_NOT_DUPLICATE: &str = "not_duplicate";

/// Two budget transactions a person said are not the same purchase. `low_id` sorts before
/// `high_id`, so a pair has one row whichever way round it is asked.
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "distinct_transactions")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    pub file_id: String,
    pub low_id: String,
    pub high_id: String,
    pub reason: String,
    pub created_at: DateTimeUtc,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    #[sea_orm(
        belongs_to = "super::file::Entity",
        from = "Column::FileId",
        to = "super::file::Column::Id"
    )]
    File,
}

impl Related<super::file::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::File.def()
    }
}

impl ActiveModelBehavior for ActiveModel {}
