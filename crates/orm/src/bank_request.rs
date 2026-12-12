use sea_orm::entity::prelude::*;

/// One request sent to the bank bridge with a connection's access URL. Rows older than a day
/// are deleted, so a connection's rows are its rolling count and the newest its last request.
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "bank_requests")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    pub connection_id: String,
    pub sent_at: DateTimeUtc,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    #[sea_orm(
        belongs_to = "super::bank_connection::Entity",
        from = "Column::ConnectionId",
        to = "super::bank_connection::Column::Id"
    )]
    Connection,
}

impl Related<super::bank_connection::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Connection.def()
    }
}

impl ActiveModelBehavior for ActiveModel {}
