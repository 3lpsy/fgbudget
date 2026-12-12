use sea_orm::entity::prelude::*;

/// One line of the activity log: who did what to a budget through a feature. It holds ids,
/// a code and counts, never what a budget's rows say.
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "activity_log")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    pub file_id: String,
    pub at: DateTimeUtc,
    /// `person`, `api_key`, `assistant`, `mcp`, `mail`, `reference` or `server`.
    pub actor: String,
    /// The user behind it. Not a foreign key: a deleted user's entries stay.
    pub user_id: Option<String>,
    /// A stable code, such as `proposal.applied`.
    pub action: String,
    /// The id of what it was done to.
    pub subject: String,
    /// A JSON object of ids, kinds and counts.
    pub detail: Option<String>,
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
