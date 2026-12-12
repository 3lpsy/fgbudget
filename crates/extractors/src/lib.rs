//! How a route receives its input: who is asking, and validated bodies, queries and ids.

mod actor;
mod actual;
mod authenticator;
mod body;
mod budget_scope;
mod client_address;
mod credential;
mod identify;
mod identify_key;
mod path;
mod query;
mod refusal;
mod session_cookie;
mod text_error;

pub use actor::Actor;
pub use actual::{ActualError, ActualJson, ActualQuery};
pub use authenticator::Authenticator;
pub use body::Body;
pub use budget_scope::{BudgetScope, OpenBudget, ReadBudget, ScopeSettings, default_budget};
pub use client_address::ClientAddress;
pub use credential::{bearer_credential, header_credential};
pub use identify::{Access, Refused, identify};
pub use identify_key::identify_key;
pub use path::{
    ApiKeyId, AttachmentIndex, CategoryId, EntityId, ExternalAccountId, MonthSegment, NoticeId,
};
pub use query::Query;
pub use refusal::Refusal;
pub use session_cookie::{Carried, REQUEST_HEADER, SessionCookie};
pub use text_error::TextError;
