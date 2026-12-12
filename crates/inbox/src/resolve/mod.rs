mod accept;
mod answer;
mod duplicate;
mod many;
mod rule;
mod run;

pub use answer::{Resolution, SplitInput};
pub use many::{BulkAnswer, BulkAnswered, BulkSkip};
pub use rule::{MovedRule, RuleChanges};
