use sea_orm::entity::prelude::*;

/// One run of a reference document over a budget's transactions. Scope, rules, counts,
/// proposal ids and results are JSON the server wrote.
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "reference_jobs")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: String,
    pub file_id: String,
    pub document_id: String,
    pub state: String,
    pub failure: Option<String>,
    pub scope: String,
    pub rules: String,
    pub counts: String,
    pub proposal_ids: String,
    pub results: String,
    pub created_by: Option<String>,
    pub started_at: DateTimeUtc,
    pub finished_at: Option<DateTimeUtc>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    #[sea_orm(
        belongs_to = "super::reference_document::Entity",
        from = "Column::DocumentId",
        to = "super::reference_document::Column::Id"
    )]
    Document,
}

impl Related<super::reference_document::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Document.def()
    }
}

impl ActiveModelBehavior for ActiveModel {}
