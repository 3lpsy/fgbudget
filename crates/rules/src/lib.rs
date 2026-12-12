//! Actual Budget's transaction rules: parse the stored JSON, decide whether a rule matches a
//! transaction, order a rule set and apply it. Pure: rows in, changed transactions out.

mod apply;
mod compile;
mod error;
mod eval;
mod model;
mod rank;
mod recur;
mod slot;
mod transaction;
mod world;

pub use apply::{Outcome, RuleSet, ScheduleLinks, SkipReason, Skipped, apply_actions};
pub use compile::{
    Action, ActionKind, Condition, ConditionOp, ConditionsOp, Dynamic, Mappings, PATTERN_MAX_BYTES,
    PATTERN_SIZE_LIMIT, Rule, SplitMethod, Stage, is_js_space,
};
pub use error::{ApplyError, RuleError, RuleErrorKind};
pub use model::{
    Field, FieldType, Item, PlainAction, PlainCondition, PlainOp, RuleRow, RuleSpec, ScheduledDate,
};
pub use rank::{rank, score};
pub use recur::Schedule;
pub use slot::Slot;
pub use transaction::{SplitError, Transaction};
pub use world::World;
