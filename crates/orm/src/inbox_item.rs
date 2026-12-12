use sea_orm::entity::prelude::*;

/// What an inbox item asks a person, as stored in `kind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Categorize,
    Receipt,
    Duplicate,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Categorize => "categorize",
            Self::Receipt => "receipt",
            Self::Duplicate => "duplicate",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "categorize" => Some(Self::Categorize),
            "receipt" => Some(Self::Receipt),
            "duplicate" => Some(Self::Duplicate),
            _ => None,
        }
    }
}

pub const STATE_OPEN: &str = "open";
pub const STATE_RESOLVED: &str = "resolved";
/// The resolution of an item a person closed without answering it. It is kept, so the
/// finding is not asked about again.
pub const RESOLUTION_DISMISSED: &str = "dismissed";
/// The resolution of a receipt item whose message a person said is not about its transaction.
pub const RESOLUTION_REJECT_RECEIPT: &str = "reject_receipt";

/// One finding that waits for a person. `(file_id, kind, transaction_id, other_id)` is unique,
/// answered items included, so the same finding is never opened twice.
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "inbox_items")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: String,
    pub file_id: String,
    pub kind: String,
    /// The budget transaction the item is about.
    pub transaction_id: String,
    /// The second transaction of a duplicate or the message of a receipt item; empty otherwise.
    pub other_id: String,
    /// What the item shows, JSON whose shape depends on `kind`.
    pub payload: String,
    pub state: String,
    /// How it was answered, once it was.
    pub resolution: Option<String>,
    pub created_at: DateTimeUtc,
    pub resolved_at: Option<DateTimeUtc>,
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
