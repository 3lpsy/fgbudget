use sea_orm::entity::prelude::*;

/// Where a bank connection stands, as stored in `status`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Working,
    /// The provider refuses the access URL until someone links the bank again.
    NeedsReconnect,
    Failed,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Working => "ok",
            Self::NeedsReconnect => "needs_reconnect",
            Self::Failed => "failed",
        }
    }

    /// A value this release does not know reads as failed: it needs a person either way.
    pub fn parse(value: &str) -> Self {
        match value {
            "ok" => Self::Working,
            "needs_reconnect" => Self::NeedsReconnect,
            _ => Self::Failed,
        }
    }
}

/// One link from a budget file to a bank sync provider. `access_url_sealed` is the provider's
/// access URL encrypted with the server's key; the URL itself is never stored or logged.
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "bank_connections")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: String,
    pub file_id: String,
    /// `simplefin`.
    pub provider: String,
    pub access_url_sealed: String,
    /// The names of the institutions its linked accounts belong to, as of the last sync.
    pub institution: Option<String>,
    pub status: String,
    /// Words for a person when the status is not `ok`.
    pub message: Option<String>,
    /// The provider's notices of the last sync, a JSON array.
    pub notices: String,
    /// The last sync that reached the provider and read its answer.
    pub last_sync_at: Option<DateTimeUtc>,
    pub last_attempt_at: Option<DateTimeUtc>,
    pub created_at: DateTimeUtc,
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
    #[sea_orm(has_many = "super::bank_account_link::Entity")]
    Link,
}

impl Related<super::file::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::File.def()
    }
}

impl Related<super::bank_account_link::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Link.def()
    }
}

impl ActiveModelBehavior for ActiveModel {}
