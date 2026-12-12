use sea_orm::entity::prelude::*;

/// What the server keeps about its live copy of one budget file. fgbudget's own: upstream has
/// no such state, so it stays out of `files`.
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "live_copies")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub file_id: String,
    /// The server's peer id in this budget: 16 hex digits, made once and never changed.
    pub node_id: String,
    /// Whether the stored blob holds everything the live copy does. False once a message the
    /// blob lacks was applied; a download is then packed from the live copy.
    pub is_blob_current: bool,
    /// The copy's trie root XOR the group log's, taken when the copy held the whole log. The
    /// copy holds the log for as long as the two roots differ by exactly this.
    pub log_gap: Option<i32>,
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
