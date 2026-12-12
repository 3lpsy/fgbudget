use serde_json::{Map, Value};

/// How much a record matters, least first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}

impl Level {
    /// The name as a filter directive and a JSON line spell it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Trace => "trace",
            Self::Debug => "debug",
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Error => "error",
        }
    }

    /// The level a name spells, as `as_str` writes it.
    pub fn parse(name: &str) -> Option<Self> {
        [
            Self::Trace,
            Self::Debug,
            Self::Info,
            Self::Warn,
            Self::Error,
        ]
        .into_iter()
        .find(|level| level.as_str() == name)
    }
}

/// One event, ready to be written.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Record {
    pub at_ms: i64,
    pub level: Level,
    /// The module that logged it.
    pub target: String,
    pub message: String,
    /// The event's fields over those of the spans it happened in.
    pub fields: Map<String, Value>,
}
