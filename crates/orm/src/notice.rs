use sea_orm::entity::prelude::*;

/// One notice: something that went wrong in the background, kept for people to read. A
/// failure that repeats updates this row instead of adding one.
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "notices")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    /// When it was first reported.
    pub created_at: DateTimeUtc,
    /// When it was last reported: what the feed sorts by and retention counts from.
    pub last_seen_at: DateTimeUtc,
    /// `info`, `warning` or `error`.
    pub severity: String,
    /// The part of the server that reported it, such as `bank-sync`.
    pub source: String,
    /// A stable name for the kind of failure, such as `bank-sync-failed`.
    pub code: String,
    pub message: String,
    /// The budget it is about. `None` is about the server itself, which only admins see.
    pub file_id: Option<String>,
    /// A JSON object of what else is known. Never a credential.
    pub detail: Option<String>,
    /// How many times it was reported.
    pub count: i64,
    pub read_at: Option<DateTimeUtc>,
    /// Set once: a dismissed notice leaves the feed, and its failure starts a new one.
    pub dismissed_at: Option<DateTimeUtc>,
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
