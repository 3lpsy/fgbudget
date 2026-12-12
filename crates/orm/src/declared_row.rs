use sea_orm::entity::prelude::*;

/// What a declared key names inside a budget file. Stored as text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, EnumIter, DeriveActiveEnum)]
#[sea_orm(rs_type = "String", db_type = "String(StringLen::N(16))")]
pub enum Kind {
    #[sea_orm(string_value = "account")]
    Account,
    #[sea_orm(string_value = "group")]
    Group,
    #[sea_orm(string_value = "category")]
    Category,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Account => "account",
            Self::Group => "group",
            Self::Category => "category",
        }
    }
}

/// The budget row a declared key stands for and what the declaration last applied to it, so
/// a person's later edit is told from a changed declaration. fgbudget's own: a budget file
/// has no place for it.
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "declared_rows")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub file_id: String,
    #[sea_orm(primary_key, auto_increment = false)]
    pub kind: Kind,
    #[sea_orm(primary_key, auto_increment = false)]
    pub key: String,
    /// The id of the row in the budget file: an account, a category group or a category.
    pub row_id: String,
    /// A person deleted the row: it is not made again until the key is restored.
    pub removed: bool,
    /// The declared name last applied. `None`: recorded before applied values were kept.
    pub applied_name: Option<String>,
    /// A category's declared group, by key.
    pub applied_group: Option<String>,
    /// The key declared just before this one among its siblings; empty for the first.
    pub applied_after: Option<String>,
    /// A category's declared `hidden`; `None` when the declaration leaves it out.
    pub applied_hidden: Option<bool>,
    /// An account's declared type.
    pub applied_kind: Option<String>,
    pub applied_off_budget: Option<bool>,
}

impl Model {
    /// A key's row with nothing applied yet.
    pub fn new(file_id: &str, kind: Kind, key: &str, row_id: &str) -> Self {
        Self {
            file_id: file_id.to_owned(),
            kind,
            key: key.to_owned(),
            row_id: row_id.to_owned(),
            removed: false,
            applied_name: None,
            applied_group: None,
            applied_after: None,
            applied_hidden: None,
            applied_kind: None,
            applied_off_budget: None,
        }
    }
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
