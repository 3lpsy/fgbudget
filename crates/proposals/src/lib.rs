//! Changes that wait for a person's approval: the stored proposal and its state machine.

mod basis;
mod error;
mod service;
mod settings;
mod upkeep;

#[cfg(test)]
mod tests;

pub use basis::Basis;
pub use error::ProposalError;
pub use fgbudget_orm::proposal::{Model as Proposal, Origin, State};
pub use fgbudget_queries::ProposalPage;
pub use service::{Draft, Proposals};
pub use settings::ProposalSettings;
pub use upkeep::Upkeep;
