use sea_orm::entity::prelude::*;

/// One setup token the server tried to claim from its configuration.
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "bank_setup_attempts")]
pub struct Model {
    /// SHA-256 of the token in lowercase hex. The token itself is never stored.
    #[sea_orm(primary_key, auto_increment = false)]
    pub token_hash: String,
    /// The budget file the connection was meant for.
    pub file_id: String,
    /// False: the bridge refused the token.
    pub claimed: bool,
    pub created_at: DateTimeUtc,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
