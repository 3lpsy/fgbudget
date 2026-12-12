use sea_orm::entity::prelude::*;

/// One person's chat with the assistant about one budget. Nobody else reads it.
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "assistant_conversations")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: String,
    pub file_id: String,
    /// The one user who may read, continue or delete it.
    pub user_id: String,
    /// The first message, cleaned and cut.
    pub title: String,
    /// Turns taken so far: each is a message from the person and what came of it.
    pub turns: i32,
    pub created_at: DateTimeUtc,
    /// The last turn's time; retention counts from it.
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
    #[sea_orm(has_many = "super::assistant_message::Entity")]
    Message,
}

impl Related<super::file::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::File.def()
    }
}

impl Related<super::assistant_message::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Message.def()
    }
}

impl ActiveModelBehavior for ActiveModel {}
