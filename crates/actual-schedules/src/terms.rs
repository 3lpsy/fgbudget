use chrono::NaiveDate;
use serde_json::{Value, json};

use crate::ScheduleError;

/// What a charge is expected to be, in signed minor units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Amount {
    Is(i64),
    /// Upstream's `isapprox`: within 7.5% of the figure.
    About(i64),
    /// Both ends included, lowest first.
    Between(i64, i64),
}

impl Amount {
    /// The one figure to show and to budget with: the middle of a range.
    pub fn typical(self) -> i64 {
        match self {
            Self::Is(amount) | Self::About(amount) => amount,
            Self::Between(low, high) => (low + high) / 2,
        }
    }

    pub fn range(self) -> (i64, i64) {
        match self {
            Self::Is(amount) | Self::About(amount) => (amount, amount),
            Self::Between(low, high) => (low.min(high), low.max(high)),
        }
    }

    /// Whether a charge of `amount` meets the condition as upstream's rules decide it:
    /// `isapprox` reaches `Math.round` of 7.5% of the figure.
    pub fn is_match(self, amount: i64) -> bool {
        match self {
            Self::Is(value) => amount == value,
            Self::About(value) => {
                let reach = (i128::from(value).abs() * 75 + 500) / 1000;
                (i128::from(amount) - i128::from(value)).abs() <= reach
            }
            Self::Between(low, high) => (low.min(high)..=low.max(high)).contains(&amount),
        }
    }
}

/// When a schedule is due: one day, or a recurrence in upstream's `RecurConfig`.
#[derive(Debug, Clone, PartialEq)]
pub enum When {
    Once(NaiveDate),
    Recurs(Value),
}

/// The four conditions a schedule's rule holds, and any other condition as found.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Terms {
    pub payee: Option<String>,
    pub account: Option<String>,
    pub amount: Option<Amount>,
    pub when: Option<When>,
    /// Conditions on other fields, written back untouched.
    pub others: Vec<Value>,
}

fn text<'a>(condition: &'a Value, key: &str) -> &'a str {
    condition
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
}

/// Which of the four a condition is, by upstream's `extractScheduleConds`: payee and account
/// only with `is`, the amount with `is`, `isapprox` or `isbetween`, the date with `is` or
/// `isapprox`. Anything else is another condition.
fn slot(condition: &Value) -> Option<&'static str> {
    let op = text(condition, "op");
    Some(match (text(condition, "field"), op) {
        ("description" | "payee", "is") => "payee",
        ("acct" | "account", "is") => "account",
        ("amount", "is" | "isapprox" | "isbetween") => "amount",
        ("date", "is" | "isapprox") => "date",
        _ => return None,
    })
}

fn whole(value: Option<&Value>) -> Result<i64, ScheduleError> {
    let number = value.and_then(Value::as_f64).filter(|n| n.fract() == 0.0);
    number.map(|n| n as i64).ok_or(ScheduleError::Amount)
}

fn amount(condition: &Value) -> Result<Amount, ScheduleError> {
    let value = condition.get("value");
    match text(condition, "op") {
        "isbetween" => {
            let side = |name: &str| whole(value.and_then(|value| value.get(name)));
            let (one, two) = (side("num1")?, side("num2")?);
            Ok(Amount::Between(one.min(two), one.max(two)))
        }
        "isapprox" => Ok(Amount::About(whole(value)?)),
        _ => Ok(Amount::Is(whole(value)?)),
    }
}

fn when(condition: &Value) -> Result<When, ScheduleError> {
    match condition.get("value") {
        Some(Value::String(day)) => NaiveDate::parse_from_str(day, "%Y-%m-%d")
            .map(When::Once)
            .map_err(|_| ScheduleError::Date),
        Some(config @ Value::Object(_)) => Ok(When::Recurs(config.clone())),
        _ => Err(ScheduleError::Date),
    }
}

fn id(condition: &Value) -> Option<String> {
    let value = condition.get("value").and_then(Value::as_str);
    value.filter(|id| !id.is_empty()).map(str::to_owned)
}

impl Terms {
    /// Reads a rule's stored conditions. The first condition on each field counts, as upstream
    /// finds them.
    pub fn read(conditions: &str) -> Result<Self, ScheduleError> {
        let parsed: Value = serde_json::from_str(conditions).unwrap_or(Value::Null);
        let Value::Array(list) = parsed else {
            return Err(ScheduleError::Conditions);
        };
        let mut terms = Self::default();
        for condition in list {
            match slot(&condition) {
                Some("payee") if terms.payee.is_none() && id(&condition).is_some() => {
                    terms.payee = id(&condition);
                }
                Some("account") if terms.account.is_none() && id(&condition).is_some() => {
                    terms.account = id(&condition);
                }
                Some("amount") if terms.amount.is_none() => {
                    terms.amount = Some(amount(&condition)?);
                }
                Some("date") if terms.when.is_none() => terms.when = Some(when(&condition)?),
                _ => terms.others.push(condition),
            }
        }
        Ok(terms)
    }

    /// Updates only the first effective condition of a changed field. Extra predicates, option
    /// keys and the order chosen by another Actual client survive an edit to the schedule.
    pub fn write_edits(&self, original: &str) -> Result<String, ScheduleError> {
        let before = Self::read(original)?;
        let mut rows: Vec<Value> =
            serde_json::from_str(original).map_err(|_| ScheduleError::Conditions)?;
        let known = Self {
            others: Vec::new(),
            ..self.clone()
        };
        let desired: Vec<Value> =
            serde_json::from_str(&known.write()).map_err(|_| ScheduleError::Conditions)?;
        for (key, changed) in [
            ("payee", self.payee != before.payee),
            ("account", self.account != before.account),
            ("amount", self.amount != before.amount),
            ("date", self.when != before.when),
        ] {
            if !changed {
                continue;
            }
            let effective = |row: &Value| {
                slot(row) == Some(key) && (!matches!(key, "account" | "payee") || id(row).is_some())
            };
            let at = rows.iter().position(effective);
            let replacement = desired.iter().find(|row| effective(row));
            match (at, replacement) {
                (Some(i), Some(new)) => {
                    rows[i]["op"] = new["op"].clone();
                    rows[i]["value"] = new["value"].clone();
                }
                (Some(i), None) => {
                    rows.remove(i);
                }
                (None, Some(new)) => rows.push(new.clone()),
                (None, None) => {}
            }
        }
        Ok(Value::Array(rows).to_string())
    }

    /// The stored conditions, in the order upstream's editor writes them.
    pub fn write(&self) -> String {
        let mut list = Vec::new();
        if let Some(payee) = &self.payee {
            list.push(json!({"op": "is", "field": "description", "value": payee, "type": "id"}));
        }
        if let Some(account) = &self.account {
            list.push(json!({"op": "is", "field": "acct", "value": account, "type": "id"}));
        }
        if let Some(amount) = self.amount {
            let (op, value) = match amount {
                Amount::Is(amount) => ("is", json!(amount)),
                Amount::About(amount) => ("isapprox", json!(amount)),
                Amount::Between(low, high) => ("isbetween", json!({"num1": low, "num2": high})),
            };
            list.push(json!({"op": op, "field": "amount", "value": value, "type": "number"}));
        }
        match &self.when {
            Some(When::Once(day)) => {
                let day = day.format("%Y-%m-%d").to_string();
                list.push(json!({"op": "is", "field": "date", "value": day, "type": "date"}));
            }
            Some(When::Recurs(config)) => list
                .push(json!({"op": "isapprox", "field": "date", "value": config, "type": "date"})),
            None => {}
        }
        list.extend(self.others.iter().cloned());
        Value::Array(list).to_string()
    }
}

/// The one action of a schedule's rule: a matching transaction is linked to the schedule.
pub fn link_actions(schedule_id: &str) -> String {
    json!([{"op": "link-schedule", "field": null, "value": schedule_id, "type": "id"}]).to_string()
}
