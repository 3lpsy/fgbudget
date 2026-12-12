use sea_orm::entity::prelude::*;

/// One budget file. `id` is the client's cloud file id.
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "files")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: String,
    /// The sync group. `None` after a reset, until the next upload starts a new one.
    pub group_id: Option<String>,
    /// The sync format the uploading client declared; clients send 2.
    pub sync_version: Option<i16>,
    /// The JSON a client sent with an encrypted upload. fgbudget refuses those, so it stays `None`.
    pub encrypt_meta: Option<String>,
    pub name: String,
    pub owner_id: String,
    pub deleted: bool,
    pub created_at: DateTimeUtc,
    pub updated_at: DateTimeUtc,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    #[sea_orm(
        belongs_to = "super::user::Entity",
        from = "Column::OwnerId",
        to = "super::user::Column::Id"
    )]
    Owner,
    #[sea_orm(has_many = "super::file_access::Entity")]
    FileAccess,
}

impl Related<super::user::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Owner.def()
    }
}

impl Related<super::file_access::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::FileAccess.def()
    }
}

impl ActiveModelBehavior for ActiveModel {}
