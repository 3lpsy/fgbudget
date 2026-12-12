use serde_json::Value;

/// How much a notice matters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Info,
    Warning,
    Error,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Error => "error",
        }
    }
}

/// The part of the server a notice comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Worker,
    BankSync,
    Declared,
    Sync,
    Recurring,
}

impl Source {
    pub const ALL: [Self; 5] = [
        Self::Worker,
        Self::BankSync,
        Self::Declared,
        Self::Sync,
        Self::Recurring,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Worker => "worker",
            Self::BankSync => "bank-sync",
            Self::Declared => "declared",
            Self::Sync => "sync",
            Self::Recurring => "recurring",
        }
    }
}

/// One thing to tell people. `code` is one of `codes`; `message` is a short sentence.
#[derive(Debug, Clone, PartialEq)]
pub struct Notice {
    pub severity: Severity,
    pub source: Source,
    pub code: &'static str,
    pub message: String,
    /// The budget it is about. Without one only admins see it.
    pub file_id: Option<String>,
    pub detail: Option<Value>,
}

impl Notice {
    pub fn new(
        severity: Severity,
        source: Source,
        code: &'static str,
        message: impl Into<String>,
    ) -> Self {
        Self {
            severity,
            source,
            code,
            message: message.into(),
            file_id: None,
            detail: None,
        }
    }

    pub fn error(source: Source, code: &'static str, message: impl Into<String>) -> Self {
        Self::new(Severity::Error, source, code, message)
    }

    pub fn warning(source: Source, code: &'static str, message: impl Into<String>) -> Self {
        Self::new(Severity::Warning, source, code, message)
    }

    pub fn info(source: Source, code: &'static str, message: impl Into<String>) -> Self {
        Self::new(Severity::Info, source, code, message)
    }

    /// Says which budget it is about, so its people see it.
    pub fn for_budget(mut self, file_id: impl Into<String>) -> Self {
        self.file_id = Some(file_id.into());
        self
    }

    /// Adds what else is known, as a JSON object. Keys that name a credential are dropped.
    pub fn with_detail(mut self, detail: Value) -> Self {
        self.detail = Some(detail);
        self
    }
}
