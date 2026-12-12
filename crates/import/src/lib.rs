//! Actual Budget's import reconciliation: normalize incoming transactions, pair them with the
//! ones an account already has, and plan the inserts and updates. Pure: rows in, a plan out.

mod error;
mod matching;
mod normalize;
mod options;
mod plan;
mod rows;

pub use error::ImportError;
pub use matching::MatchKind;
pub use normalize::{normalize_bank, normalize_file};
pub use options::{BankOptions, HeldMatch, ManualMatch, Options, PayeeNames};
pub use plan::{ChildUpdate, Decision, Entry, Plan, Update, reconcile};
pub use rows::{BankRow, Batch, Existing, Incoming, NewPayee, Prepared};
