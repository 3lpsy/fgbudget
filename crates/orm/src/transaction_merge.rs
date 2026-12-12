use sea_orm::entity::prelude::*;

/// Who or what merged two transactions, as stored in `source`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    /// A person, through the API or the web UI.
    User,
    /// A bank import that matched a row to one entered by hand.
    Import,
    /// A person's answer to a possible duplicate in the inbox.
    Inbox,
    /// A rule. Nothing merges by rule yet; the word is reserved.
    Rule,
}

impl Source {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Import => "import",
            Self::Inbox => "inbox",
            Self::Rule => "rule",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "user" => Some(Self::User),
            "import" => Some(Self::Import),
            "inbox" => Some(Self::Inbox),
            "rule" => Some(Self::Rule),
            _ => None,
        }
    }
}

/// What a record joined, as stored in `kind`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Two rows that were one purchase became one row.
    #[default]
    Merge,
    /// Two rows in two accounts became the two halves of one transfer; both stay.
    Transfer,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Merge => "merge",
            Self::Transfer => "transfer",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "merge" => Some(Self::Merge),
            "transfer" => Some(Self::Transfer),
            _ => None,
        }
    }
}

pub const STATE_MERGED: &str = "merged";
pub const STATE_SPLIT: &str = "split";

/// One merge of budget transaction `absorbed_id` into `kept_id`, or with kind `transfer` the
/// link of the two as one transfer. `snapshot` holds both as they were before it, JSON owned
/// by `fgbudget-merge`. A split-apart keeps the row as `split`.
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "transaction_merges")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: String,
    pub file_id: String,
    pub kept_id: String,
    pub absorbed_id: String,
    pub source: String,
    /// The user who merged, when a person did.
    pub actor_id: Option<String>,
    pub snapshot: String,
    pub state: String,
    pub created_at: DateTimeUtc,
    pub split_at: Option<DateTimeUtc>,
    pub split_by: Option<String>,
    pub kind: String,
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
