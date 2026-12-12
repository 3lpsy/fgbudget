use sea_orm::entity::prelude::*;

/// Where a proposal stands, as stored in `state`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum State {
    Pending,
    /// Claimed by an approval that is applying it.
    Approved,
    Applied,
    Rejected,
    Expired,
    Failed,
}

impl State {
    pub const ALL: [Self; 6] = [
        Self::Pending,
        Self::Approved,
        Self::Applied,
        Self::Rejected,
        Self::Expired,
        Self::Failed,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Approved => "approved",
            Self::Applied => "applied",
            Self::Rejected => "rejected",
            Self::Expired => "expired",
            Self::Failed => "failed",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|state| state.as_str() == value)
    }
}

/// Who or what asked for a change, as stored in `origin`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Origin {
    Person,
    ApiKey,
    Assistant,
    Mcp,
    Mail,
    Reference,
}

impl Origin {
    pub const ALL: [Self; 6] = [
        Self::Person,
        Self::ApiKey,
        Self::Assistant,
        Self::Mcp,
        Self::Mail,
        Self::Reference,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::ApiKey => "api_key",
            Self::Assistant => "assistant",
            Self::Mcp => "mcp",
            Self::Mail => "mail",
            Self::Reference => "reference",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|origin| origin.as_str() == value)
    }
}

/// One suggested change that a person approves or rejects. The budget is not touched until
/// it is approved.
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "proposals")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: String,
    pub file_id: String,
    pub origin: String,
    /// The conversation, client, message or job it came from.
    pub origin_ref: Option<String>,
    /// The user it was made by or for. Not a foreign key: a deleted user's proposals stay.
    pub user_id: Option<String>,
    /// The action's type, for filters and the log.
    pub kind: String,
    /// The action as JSON: the body of the write an approval makes.
    pub action: String,
    /// What approving would change, as JSON, as the budget stood at `revised_at` or creation.
    pub preview: String,
    /// A digest of everything the preview rests on. An approval that computes another is refused.
    pub basis: String,
    /// The proposer's reason. Untrusted text, shown as text.
    pub note: String,
    pub state: String,
    /// Why it failed.
    pub reason: Option<String>,
    /// What takes an applied proposal back, as JSON.
    pub undo: Option<String>,
    pub created_at: DateTimeUtc,
    pub revised_at: Option<DateTimeUtc>,
    pub expires_at: DateTimeUtc,
    pub decided_at: Option<DateTimeUtc>,
    pub decided_by: Option<String>,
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
