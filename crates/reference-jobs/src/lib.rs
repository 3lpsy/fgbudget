//! Reference jobs: a document's entries tied to a budget's transactions, rules and the model
//! deciding categories, and the decisions a caller files as proposals. Nothing is written.

mod budget;
mod entries;
mod error;
mod rules;
mod run;
mod service;
mod settings;
mod tie;

#[cfg(test)]
mod tests;

pub use entries::{Entry, MAX_ENTRIES, entries};
pub use error::JobError;
pub use rules::{MAX_RULE_CHARS, MAX_RULES, clean_rules, rule_category};
pub use run::{Decision, Outcome};
pub use service::ReferenceJobs;
pub use settings::ReferenceSettings;
pub use tie::{Candidate, Tied, tie};
