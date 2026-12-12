//! The rules that sort a budget's received mail: conditions over a message's facts, and what
//! the first rule that holds does with it.

mod actions;
mod condition;
mod error;
mod facts;
mod rule;

#[cfg(test)]
mod tests;

pub use actions::{Actions, Reader};
pub use condition::{Condition, ConditionKind, StoredCondition};
pub use error::RuleError;
pub use facts::Facts;
pub use rule::{MAX_CONDITIONS, Rule, pick, test};
