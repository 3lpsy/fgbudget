use chrono::{DateTime, Utc};
use fgbudget_orm::session::AuthMethod;
use fgbudget_orm::user::{self, Role};

/// How a request proved who it acts for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Via {
    Session {
        auth_method: AuthMethod,
        /// The stored hash of the token, so the session can end itself.
        token_hash: String,
        /// When the session ends, so a cookie that carries it ends with it. `None`: never.
        expires_at: Option<DateTime<Utc>>,
    },
    /// An API key: it acts as the user who minted it, read-only if it was minted so.
    ApiKey {
        id: i64,
        read_only: bool,
    },
    /// A user-approved MCP grant. Its public record id identifies the authorization in audits.
    /// `may_propose` alone files proposals and never writes: the grant stays read-only.
    McpGrant {
        grant_id: String,
        may_write: bool,
        budget_writes: bool,
        may_propose: bool,
    },
    OAuth {
        read_only: bool,
    },
}

/// The user a request acts for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Actor {
    pub user_id: String,
    pub user_name: String,
    pub display_name: Option<String>,
    pub role: Role,
    pub via: Via,
}

impl Actor {
    pub fn new(user: user::Model, via: Via) -> Self {
        Self {
            user_id: user.id,
            user_name: user.user_name,
            display_name: user.display_name,
            role: user.role,
            via,
        }
    }

    pub fn is_admin(&self) -> bool {
        self.role == Role::Admin
    }

    /// Whether the request came with a session, not an API key.
    pub fn is_session(&self) -> bool {
        matches!(self.via, Via::Session { .. })
    }

    /// Whether the request may only read: it came with a key minted read-only.
    pub fn is_read_only(&self) -> bool {
        matches!(
            self.via,
            Via::ApiKey {
                read_only: true,
                ..
            } | Via::OAuth { read_only: true }
                | Via::McpGrant {
                    may_write: false,
                    ..
                }
        )
    }

    /// Whether the request may file proposals: anything that may write, and a grant consented
    /// to proposals alone. The transport's own switch is the caller's to check.
    pub fn is_proposer(&self) -> bool {
        !self.is_read_only()
            || matches!(
                self.via,
                Via::McpGrant {
                    may_propose: true,
                    ..
                }
            )
    }

    /// Only an explicitly consented grant can mutate the budget directly over MCP.
    pub fn is_mcp_writer(&self) -> bool {
        matches!(
            self.via,
            Via::McpGrant {
                may_write: true,
                ..
            }
        )
    }

    pub fn is_mcp_budget_manager(&self) -> bool {
        matches!(
            self.via,
            Via::McpGrant {
                may_write: true,
                budget_writes: true,
                ..
            }
        )
    }

    /// What clients read as `loginMethod`. A key's user signed in with OpenID too.
    pub fn auth_method(&self) -> AuthMethod {
        match self.via {
            Via::Session { auth_method, .. } => auth_method,
            Via::ApiKey { .. } | Via::OAuth { .. } | Via::McpGrant { .. } => AuthMethod::Openid,
        }
    }
}
