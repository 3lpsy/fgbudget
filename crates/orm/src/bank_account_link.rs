use sea_orm::entity::prelude::*;

/// One account at the bank feeding one account of the budget.
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "bank_account_links")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: String,
    pub connection_id: String,
    /// The provider's id of the account, unique within its connection.
    pub external_id: String,
    pub external_name: String,
    /// The budget account the transactions go to.
    pub account_id: String,
    /// `YYYY-MM-DD`: nothing dated before it is imported.
    pub sync_start: String,
    /// The bank's balance at the last sync, in minor units.
    pub last_balance: Option<i64>,
    pub last_balance_at: Option<DateTimeUtc>,
    /// When the budget account was brought to the bank's balance: once per link and account.
    pub starting_balance_at: Option<DateTimeUtc>,
    /// The institution the account belongs to, as the provider last named it. One connection
    /// may reach several, so this is the link's and not the connection's.
    pub institution_name: Option<String>,
    pub institution_domain: Option<String>,
    /// The bridge's `balance-date` at the last sync: how fresh its copy of the bank's data was.
    pub balance_date: Option<DateTimeUtc>,
    /// When a sync last added or changed a transaction of the account.
    pub last_change_at: Option<DateTimeUtc>,
    pub created_at: DateTimeUtc,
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
