use chrono::{Datelike, NaiveDate};
use serde_json::{Value, json};

/// How often, in upstream's words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Frequency {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

impl Frequency {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Daily => "daily",
            Self::Weekly => "weekly",
            Self::Monthly => "monthly",
            Self::Yearly => "yearly",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "daily" => Self::Daily,
            "weekly" => Self::Weekly,
            "monthly" => Self::Monthly,
            "yearly" => Self::Yearly,
            _ => return None,
        })
    }
}

/// What a written recurrence decides; an end is one, so the cadence written is the one read.
const DEFINED: [&str; 5] = ["start", "frequency", "interval", "patterns", "endMode"];

/// A recurrence fgbudget writes: every `interval` weeks, months or years from `start`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recurs {
    pub start: NaiveDate,
    pub frequency: Frequency,
    pub interval: u32,
}

impl Recurs {
    /// Upstream's `RecurConfig` for this recurrence, with the fields its editor always writes.
    pub fn config(&self) -> Value {
        let start = self.start.format("%Y-%m-%d").to_string();
        // A month may lack the start's day; the last-day pattern keeps such a bill monthly.
        let is_month_end = self.frequency == Frequency::Monthly && self.start.day() > 28;
        let patterns = if is_month_end {
            json!([{"type": "day", "value": -1}])
        } else {
            json!([])
        };
        json!({
            "frequency": self.frequency.as_str(),
            "interval": self.interval.max(1),
            "patterns": patterns,
            "skipWeekend": false,
            "weekendSolveMode": "after",
            "endMode": "never",
            "endOccurrences": 1,
            "endDate": start,
            "start": start,
        })
    }

    /// This recurrence written over a config a client may have made: the fields that say how
    /// often and from when replace theirs, and the weekend rule and unknown keys stay.
    pub fn config_over(&self, existing: &Value) -> Value {
        let mut written = self.config();
        if let (Some(fields), Some(kept)) = (written.as_object_mut(), existing.as_object()) {
            for (key, value) in kept {
                if !DEFINED.contains(&key.as_str()) {
                    fields.insert(key.clone(), value.clone());
                }
            }
        }
        written
    }

    /// The plain recurrence inside a config, when it is one this crate could have written:
    /// no end, and no pattern but the last day of the month.
    pub fn of(config: &Value) -> Option<Self> {
        let start = config.get("start")?.as_str()?;
        let start = NaiveDate::parse_from_str(start, "%Y-%m-%d").ok()?;
        let frequency = Frequency::parse(config.get("frequency")?.as_str()?)?;
        let interval = match config.get("interval") {
            None | Some(Value::Null) => 1,
            Some(value) => u32::try_from(value.as_u64()?).ok()?.max(1),
        };
        let ends = config.get("endMode").and_then(Value::as_str);
        if !matches!(ends, None | Some("never")) {
            return None;
        }
        let patterns = config.get("patterns").and_then(Value::as_array);
        let is_plain = patterns.is_none_or(|list| match list.as_slice() {
            [] => true,
            [one] => {
                frequency == Frequency::Monthly
                    && one.get("type").and_then(Value::as_str) == Some("day")
                    && one.get("value").and_then(Value::as_i64) == Some(-1)
            }
            _ => false,
        });
        is_plain.then_some(Self {
            start,
            frequency,
            interval,
        })
    }
}
