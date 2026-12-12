//! The MCP endpoint authenticates clients and exposes the budget tools allowed by their grant.

mod authenticate;
mod consent;
mod metadata;
pub use authenticate::authenticate;
mod dispatch;
mod endpoint;
mod instructions;
mod refused;
mod route;

pub use refused::refused;
pub use route::{MCP_PATH, routes};
