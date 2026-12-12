//! Received mail's pipeline: messages taken from the inbound store, sorted by the mail
//! rules, read, then matched to a transaction, made into one, or left for a person.

mod analysis;
mod bulk;
mod correct;
mod decide;
mod error;
mod observe;
mod person;
mod pipeline;
mod read;
mod rematch;
mod run;
mod service;
mod settings;
mod take;

pub use bulk::{BulkAction, BulkDone, BulkSkip};
pub use error::MailIntakeError;
pub use fgbudget_mail::{ProposalWish, ReceiptWish, Wish};
pub use run::{MailSummary, prune_mail};
pub use service::{Inbound, Mail};
pub use settings::{AnalysisSettings, MailSettings};

#[cfg(test)]
mod tests;
