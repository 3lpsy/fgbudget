use sea_orm::entity::prelude::*;

/// Text a person supplied for a budget: cleaned, bounded, never logged. `keep_until` is a
/// `YYYY-MM-DD` day for the `until` lifespan; `context_terms` is a JSON list.
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "reference_documents")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: String,
    pub file_id: String,
    pub title: String,
    pub source: String,
    pub file_name: Option<String>,
    pub text: String,
    pub chars: i32,
    pub lines: i32,
    pub lifespan: String,
    pub keep_until: Option<String>,
    pub context_terms: String,
    pub created_by: Option<String>,
    pub created_at: DateTimeUtc,
    pub updated_at: DateTimeUtc,
    pub done_at: Option<DateTimeUtc>,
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
