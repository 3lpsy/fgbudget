use sea_orm::entity::prelude::*;
/// One receipt message taken from the inbound store. The message itself is not kept: only
/// where it came from, what was read out of it and what became of it.
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "receipts")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: String,
    pub file_id: String,
    /// The store's key of the raw message: one row per object.
    #[sea_orm(unique)]
    pub object_key: String,
    /// The Message-ID header, so one message delivered twice is one receipt.
    pub message_id: Option<String>,
    pub state: String,
    /// The extracted receipt as JSON; none for a rejected message.
    pub receipt: Option<String>,
    /// What the arithmetic and pattern checks said, as JSON.
    pub checks: Option<String>,
    /// Why it was rejected, naming the check and never the content.
    pub reason: Option<String>,
    /// The budget transaction it was matched to.
    pub transaction_id: Option<String>,
    pub received_at: DateTimeUtc,
    pub updated_at: DateTimeUtc,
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
