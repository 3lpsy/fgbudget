use fgbudget_orm::declared_row::Model;

use super::action::Action;
use super::held::Held;

/// What a plan comes to: the steps, each declared key's record as the run leaves it, and the
/// rows it does not apply.
#[derive(Debug, Default)]
pub(crate) struct Outcome {
    pub actions: Vec<Action>,
    pub records: Vec<Model>,
    pub held: Vec<Held>,
}

/// What the declaration says of one key: the values its record keeps once they are applied.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Declared {
    pub name: String,
    pub group: Option<String>,
    pub after: Option<String>,
    pub hidden: Option<bool>,
    pub kind: Option<String>,
    pub off_budget: Option<bool>,
}

/// Whether the record holds applied values. One written before they were kept does not: its
/// row is left as a person has it, and the declaration's values are recorded.
pub(super) fn is_recorded(record: &Model) -> bool {
    record.applied_name.is_some()
}

/// Whether the declaration's name is another than the one last applied.
pub(super) fn is_renamed(record: &Model, name: &str) -> bool {
    record
        .applied_name
        .as_deref()
        .is_some_and(|applied| applied != name)
}

/// Whether a category's declared group is another than the one last applied.
pub(super) fn is_regrouped(record: &Model, group: &str) -> bool {
    is_recorded(record) && record.applied_group.as_deref() != Some(group)
}

/// Whether the key declared before this one is another than the one last applied.
pub(super) fn is_replaced(record: &Model, after: &str) -> bool {
    is_recorded(record) && record.applied_after.as_deref() != Some(after)
}

/// The record once every declared value is applied.
pub(super) fn applied(record: &Model, declared: Declared) -> Model {
    Model {
        applied_name: Some(declared.name),
        applied_group: declared.group,
        applied_after: declared.after,
        applied_hidden: declared.hidden,
        applied_kind: declared.kind,
        applied_off_budget: declared.off_budget,
        ..record.clone()
    }
}
