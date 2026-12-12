use sea_orm::entity::prelude::*;

/// A file that came with a message. `bytes` is kept for a PDF or an image within the limit,
/// and cleared by retention; the listing stays.
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "mail_attachments")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub mail_id: String,
    #[sea_orm(primary_key, auto_increment = false)]
    pub idx: i32,
    pub name: String,
    pub content_type: String,
    pub size: i64,
    pub bytes: Option<Vec<u8>>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    #[sea_orm(
        belongs_to = "super::mail_message::Entity",
        from = "Column::MailId",
        to = "super::mail_message::Column::Id"
    )]
    Message,
}

impl Related<super::mail_message::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Message.def()
    }
}

impl ActiveModelBehavior for ActiveModel {}
