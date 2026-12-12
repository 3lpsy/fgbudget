//! What the HTTP layer sees of bank sync: the types its answers are built from and the
//! `BankService` the server hands it, so that layer never builds against the sync itself.

mod accounts;
mod error;
mod range;
mod service;
mod usage;
mod view;

pub use accounts::{LinkInput, ProviderAccount};
pub use error::BankSyncError;
pub use range::{RangeAccount, RangeExport, RangeInput, RangeSynced, Returned};
pub use service::BankService;
pub use usage::RequestUsage;
pub use view::{ConnectionState, ConnectionView, Institution, InstitutionCount, LinkView};
