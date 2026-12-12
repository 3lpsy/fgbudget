//! Bank sync: link a SimpleFIN setup token to a budget file, link the bank's accounts to
//! budget accounts, and import what the bank reports through the one write path.

mod accounts;
mod claim;
mod connect;
mod handle;
mod institution;
mod range;
mod requests;
mod seed;
mod service;
mod settings;
mod sync;
mod view;

pub use accounts::{LinkInput, ProviderAccount};
pub use fgbudget_bank_sync_api::{BankService, BankSyncError};
pub use fgbudget_sealed::{SealError, SealKey};
pub use handle::BankSyncHandle;
pub use institution::{Institution, InstitutionCount};
pub use range::{RangeExport, RangeInput, RangeSync};
pub use requests::RequestUsage;
pub use seed::{SeededConnection, SeededLinks};
pub use service::BankSync;
pub use settings::Settings;
pub use sync::{
    AccountResult, NearMiss, Returned, SkipReason, Skips, StartingBalance, SyncState, SyncSummary,
};
pub use view::{ConnectionState, ConnectionView, LinkView};

#[cfg(test)]
mod tests;
