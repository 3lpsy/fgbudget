//! The state every handler shares, the error mappings, paging and lookups the area crates use,
//! the seam they file proposals through, and the smaller areas of fgbudget's own API, one
//! folder per resource and one file per verb.

pub mod accounts;
pub mod activity_log;
pub mod api_keys;
pub mod bank;
pub mod errors;
pub mod filing;
pub mod logs;
pub mod lookup;
mod mcp_gate;
pub mod mcp_grants;
pub mod months;
pub mod notices;
mod observe;
pub mod paging;
pub mod reports;
pub mod session;
pub mod settings;
mod state;

pub use fgbudget_merge::Limits as MergeLimits;
pub use fgbudget_proposals::{ProposalSettings, Proposals};
pub use fgbudget_recurring::RecurringSettings;
pub use fgbudget_wire_meta::PageLimits;
pub use mcp_gate::{MCP_PATH, McpGate};
pub use observe::Observe;
pub use state::{AppState, OpenIdSignIn, SignIn, SignInSettings};
