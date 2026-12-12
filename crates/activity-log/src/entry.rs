use fgbudget_queries::MAX_ACTIVITY_DETAIL_BYTES;
use fgbudget_utils::is_denied_field;
use serde_json::{Map, Value, json};

/// Who acted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Actor {
    Person,
    ApiKey,
    Assistant,
    Mcp,
    Mail,
    Reference,
    /// The server itself: a schedule, a retention job.
    Server,
}

impl Actor {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::ApiKey => "api_key",
            Self::Assistant => "assistant",
            Self::Mcp => "mcp",
            Self::Mail => "mail",
            Self::Reference => "reference",
            Self::Server => "server",
        }
    }
}

/// One thing done to a budget.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub(crate) file_id: String,
    pub(crate) actor: Actor,
    pub(crate) user_id: Option<String>,
    pub(crate) action: &'static str,
    pub(crate) subject: String,
    pub(crate) detail: Option<Value>,
}

// A detail is for ids and counts: a key that names a credential never belongs in one.
fn cleaned(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            let kept = map.into_iter().filter(|(key, _)| !is_denied_field(key));
            Value::Object(kept.map(|(key, value)| (key, cleaned(value))).collect())
        }
        Value::Array(items) => Value::Array(items.into_iter().map(cleaned).collect()),
        other => other,
    }
}

impl Entry {
    /// `action` is one of `codes`; `subject` is the id of what was acted on.
    pub fn new(file_id: &str, actor: Actor, action: &'static str, subject: &str) -> Self {
        Self {
            file_id: file_id.to_owned(),
            actor,
            user_id: None,
            action,
            subject: subject.to_owned(),
            detail: None,
        }
    }

    /// The user behind the actor.
    #[must_use]
    pub fn by(mut self, user_id: Option<&str>) -> Self {
        self.user_id = user_id.map(str::to_owned);
        self
    }

    /// Ids, kinds and counts. Anything but an object is dropped.
    #[must_use]
    pub fn with_detail(mut self, detail: Value) -> Self {
        self.detail = matches!(detail, Value::Object(_)).then(|| cleaned(detail));
        self
    }

    /// The detail as stored: bounded, so one entry cannot grow the log without limit.
    pub(crate) fn stored_detail(&self) -> Option<String> {
        let text = self.detail.as_ref()?.to_string();
        if text.len() <= MAX_ACTIVITY_DETAIL_BYTES {
            return Some(text);
        }
        let mut cut = Map::new();
        cut.insert("truncated".to_owned(), json!(true));
        Some(Value::Object(cut).to_string())
    }
}
