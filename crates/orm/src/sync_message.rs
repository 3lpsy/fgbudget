use sea_orm::entity::prelude::*;

/// One message of a sync group's log, exactly as a client sent it.
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "sync_messages")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub group_id: String,
    /// The hybrid logical clock string as sent. Ordered and deduplicated as text.
    #[sea_orm(primary_key, auto_increment = false)]
    pub timestamp: String,
    pub is_encrypted: bool,
    /// The envelope's bytes: a serialized `Message`, which the server stores without decoding.
    pub content: Vec<u8>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
