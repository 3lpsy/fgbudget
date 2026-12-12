use sea_orm::entity::prelude::*;

/// How a session was signed in. Upstream also knows `password`, which fgbudget does not have.
#[derive(Clone, Copy, Debug, PartialEq, Eq, EnumIter, DeriveActiveEnum)]
#[sea_orm(rs_type = "String", db_type = "String(StringLen::N(16))")]
pub enum AuthMethod {
    #[sea_orm(string_value = "openid")]
    Openid,
}

impl AuthMethod {
    /// The name clients read as `loginMethod`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Openid => "openid",
        }
    }
}

/// One sign-in. The token itself is never stored: `token_hash` is its SHA-256 in hex.
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "sessions")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub token_hash: String,
    pub user_id: String,
    /// `None`: the session never expires.
    pub expires_at: Option<DateTimeUtc>,
    pub auth_method: AuthMethod,
    pub created_at: DateTimeUtc,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    #[sea_orm(
        belongs_to = "super::user::Entity",
        from = "Column::UserId",
        to = "super::user::Column::Id"
    )]
    User,
}

impl Related<super::user::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::User.def()
    }
}

impl ActiveModelBehavior for ActiveModel {}
