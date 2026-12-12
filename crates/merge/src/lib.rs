//! Stateful merging of budget transactions: the one path that makes two rows one, records
//! it in `server.db`, splits it apart again and remembers what a person said is not the same.

mod candidates;
mod confirm;
mod distinct;
mod error;
mod guard;
mod link;
mod load;
mod merge;
mod prune;
mod split_apart;
mod summary;
mod twins;

pub use candidates::{Offer, candidates, transfer_candidates};
pub use confirm::{TransferChoice, confirm_transfer};
pub use distinct::{DistinctPairs, remember_not_duplicate};
pub use error::MergeError;
pub use fgbudget_merge_policy::{
    Leg, Limits, Refusal, Snapshot, is_transfer_payee, is_transfer_text, outside_payee,
};
pub use fgbudget_orm::transaction_merge::{Kind, Source};
pub use guard::bury_revived;
pub use link::{link_transfer, planned_link};
pub use merge::{Merged, MergedBy, merge_incoming, merge_transactions, planned_merge};
pub use prune::prune_merges;
pub use split_apart::{SplitApart, split_apart};
pub use summary::{MergeSummaries, summaries};
pub use twins::{Twin, import_twins};
