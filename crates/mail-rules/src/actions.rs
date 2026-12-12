use serde::{Deserialize, Serialize};

/// Which readers a message is read by.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reader {
    /// Patterns, then the model for what they missed, when it is on.
    #[default]
    Auto,
    Patterns,
    Model,
}

impl Reader {
    pub fn is_patterns(self) -> bool {
        self != Self::Model
    }

    pub fn is_model(self) -> bool {
        self != Self::Patterns
    }
}

/// What a rule does with a message it takes. With `ignore` the rest is unused.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Actions {
    #[serde(default)]
    pub ignore: bool,
    #[serde(default)]
    pub payee_id: Option<String>,
    #[serde(default)]
    pub category_id: Option<String>,
    #[serde(default)]
    pub account_id: Option<String>,
    #[serde(default)]
    pub reader: Reader,
}
