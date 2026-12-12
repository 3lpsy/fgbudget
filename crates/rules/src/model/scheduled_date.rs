use serde_json::Value;

/// The policy accompanies an Actual date operand so its recurrence remains readable by other clients.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScheduledDate {
    Near,
    Any,
}

impl ScheduledDate {
    pub fn read(value: &str) -> Option<Self> {
        match value {
            "near" => Some(Self::Near),
            "any" => Some(Self::Any),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Near => "near",
            Self::Any => "any",
        }
    }

    pub fn of(item: &Value) -> Option<Self> {
        Self::read(item.get("fgbudgetScheduledDate")?.as_str()?)
    }

    pub fn mark(self, item: &mut Value) {
        item["fgbudgetScheduledDate"] = self.as_str().into();
    }
}
