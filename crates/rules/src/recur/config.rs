use chrono::{NaiveDate, Weekday};
use serde_json::Value;

use super::schedule::{Frequency, Recurrence, Schedule};
use crate::error::{RuleError, RuleErrorKind};

fn bad(detail: &str) -> RuleError {
    RuleError::new(RuleErrorKind::ParseRecurDate, detail)
}

pub(crate) fn parse_day(text: &str) -> Option<NaiveDate> {
    // Upstream compares dates as fixed-width strings, so only the canonical form is a date.
    if text.len() != 10 {
        return None;
    }
    NaiveDate::parse_from_str(text, "%Y-%m-%d").ok()
}

fn weekday(name: &str) -> Option<Weekday> {
    // Upstream keys on the first two letters of the pattern type.
    let prefix: String = name.chars().take(2).collect::<String>().to_uppercase();
    Some(match prefix.as_str() {
        "SU" => Weekday::Sun,
        "MO" => Weekday::Mon,
        "TU" => Weekday::Tue,
        "WE" => Weekday::Wed,
        "TH" => Weekday::Thu,
        "FR" => Weekday::Fri,
        "SA" => Weekday::Sat,
        _ => return None,
    })
}

fn integer(value: Option<&Value>, what: &str) -> Result<Option<i64>, RuleError> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value.as_i64().map(Some).ok_or_else(|| bad(what)),
    }
}

impl Schedule {
    /// Reads upstream's `RecurConfig`, the object a date condition holds for a recurring date.
    pub fn parse(config: &Value) -> Result<Self, RuleError> {
        let start = config
            .get("start")
            .and_then(Value::as_str)
            .and_then(parse_day)
            .ok_or_else(|| bad("Invalid start date"))?;
        let frequency = match config.get("frequency").and_then(Value::as_str) {
            Some("daily") => Frequency::Daily,
            Some("weekly") => Frequency::Weekly,
            Some("monthly") => Frequency::Monthly,
            Some("yearly") => Frequency::Yearly,
            _ => return Err(bad("Invalid recurring date config")),
        };
        // A zero interval is falsy upstream and means the default of one.
        let interval = match integer(config.get("interval"), "Invalid interval")? {
            None | Some(0) => 1,
            Some(n) => u32::try_from(n).map_err(|_| bad("Invalid interval"))?,
        };
        let mut base = Recurrence {
            start,
            frequency,
            interval,
            count: None,
            end: None,
            days_of_month: Vec::new(),
            weekdays: Vec::new(),
        };
        match config.get("endMode").and_then(Value::as_str) {
            Some("after_n_occurrences") => {
                base.count = integer(config.get("endOccurrences"), "Invalid occurrence count")?
                    .map(|n| u32::try_from(n).map_err(|_| bad("Invalid occurrence count")))
                    .transpose()?;
            }
            Some("on_date") => {
                let end = config
                    .get("endDate")
                    .and_then(Value::as_str)
                    .and_then(parse_day);
                base.end = Some(end.ok_or_else(|| bad("Invalid end date"))?);
            }
            _ => {}
        }

        let patterns = config.get("patterns").and_then(Value::as_array);
        let patterns = patterns.filter(|list| frequency == Frequency::Monthly && !list.is_empty());
        let Some(patterns) = patterns else {
            return Ok(Self { rules: vec![base] });
        };
        let (mut days, mut weekdays) = (Vec::new(), Vec::new());
        for pattern in patterns {
            let kind = pattern
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let value = integer(pattern.get("value"), "Invalid pattern value")?
                .and_then(|n| i32::try_from(n).ok())
                .filter(|n| *n != 0 && n.abs() <= 31)
                .ok_or_else(|| bad("Invalid pattern value"))?;
            if kind == "day" {
                days.push(value);
            } else {
                weekdays.push((weekday(kind).ok_or_else(|| bad("Invalid weekday"))?, value));
            }
        }
        // Days of the month and named weekdays are two rules whose occurrences are merged.
        let mut rules = Vec::new();
        if !days.is_empty() {
            rules.push(Recurrence {
                days_of_month: days,
                ..base.clone()
            });
        }
        if !weekdays.is_empty() {
            rules.push(Recurrence { weekdays, ..base });
        }
        Ok(Self { rules })
    }
}
