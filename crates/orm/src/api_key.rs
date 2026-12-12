use sea_orm::entity::prelude::*;

/// One API key. The key itself is never stored: `key_hash` is its SHA-256 in hex.
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "api_keys")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    /// The user who minted the key, and who it acts as.
    pub user_id: String,
    pub name: String,
    #[sea_orm(unique)]
    pub key_hash: String,
    /// The start of the key, shown so a user can tell keys apart.
    pub prefix: String,
    pub read_only: bool,
    pub created_at: DateTimeUtc,
    pub last_used_at: Option<DateTimeUtc>,
    /// Set once: a revoked key is refused and its row kept as a record.
    pub revoked_at: Option<DateTimeUtc>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    #[sea_orm(
        belongs_to = "super::user::Entity",
        from = "Column::UserId",
        to = "super::user::Column::Id"
    )]
    User,
}

impl Related<super::user::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::User.def()
    }
}

impl ActiveModelBehavior for ActiveModel {}
