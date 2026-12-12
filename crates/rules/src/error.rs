/// Why upstream's `Rule` constructor would refuse a rule. A refused rule is kept and never runs.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{kind:?}: {detail}")]
pub struct RuleError {
    pub kind: RuleErrorKind,
    pub detail: String,
}

/// Upstream's `RuleError` types, plus the cases only fgbudget refuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleErrorKind {
    /// `internal`: bad JSON, an unknown field, an operator the field does not take.
    Internal,
    NoNull,
    NoEmptyArray,
    NoEmptyString,
    NotString,
    NotNumber,
    NumberFormat,
    NotBoolean,
    DateFormat,
    ParseRecurDate,
    /// A value upstream would accept and fgbudget cannot represent. See the crate README.
    Unsupported,
}

impl RuleError {
    pub(crate) fn new(kind: RuleErrorKind, detail: impl Into<String>) -> Self {
        Self {
            kind,
            detail: detail.into(),
        }
    }
}

/// A rule that upstream would crash on while applying it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ApplyError {
    /// Split indexes must be reached in order, one new split at a time.
    #[error("rule {rule_id}: split index {split_index} skips a split that no earlier action made")]
    SplitIndexGap { rule_id: String, split_index: u32 },
}
