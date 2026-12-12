//! The paths of fgbudget's own API wired to handlers, one file per resource.

mod accounts;
mod api_keys;
mod bank_connections;
mod categories;
mod ignored_transactions;
mod inbox;
mod logs;
mod mail;
mod mail_rules;
mod mcp_grants;
mod months;
mod notices;
mod payees;
mod proposals;
mod recurring;
mod reference;
mod reply;
mod reports;
mod routes;
mod rules;
mod session;
mod settings;
mod transactions;

pub use routes::routes;
