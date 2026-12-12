//! The inbox: findings that wait for a person (a category to choose, a receipt to apply, a
//! possible duplicate), how they are opened and how each answer changes the budget.

mod context;
mod error;
mod list;
mod maintain;
mod on_request;
mod open;
mod payload;
mod place;
mod resolve;
mod retention;
mod scan;
mod service;
mod settings;
mod stale;
mod suggest;
mod view;

pub use error::InboxError;
pub use fgbudget_merge::{Kind as MergeKind, Limits as MergeLimits};
pub use fgbudget_queries::InboxPage;
pub use maintain::Maintained;
pub use on_request::{
    AskError, Draft, Proposal, Question, ReferenceAnswer, ReferenceQuestion, RescanSkip, Rescanned,
    Unanswered,
};
pub use open::{DuplicatePair, ReceiptFacts, ReceiptLineFacts};
pub use resolve::{
    BulkAnswer, BulkAnswered, BulkSkip, MovedRule, Resolution, RuleChanges, SplitInput,
};
pub use service::Inbox;
pub use settings::InboxSettings;
pub use view::{
    Counts, InboxView, Item, ItemKind, ItemPage, ReceiptLineView, ReceiptView, SuggestionView,
};

#[cfg(test)]
mod tests;
