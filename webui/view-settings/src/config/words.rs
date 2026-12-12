use std::collections::BTreeMap;

use fgbudget_webui_model::{ServerSettingData, SettingKind, SettingSource, SettingUnit};

use super::Group;

/// Words a label keeps as written instead of in lower case.
const AS_WRITTEN: [(&str, &str); 14] = [
    ("AI", "AI"),
    ("API", "API"),
    ("CA", "CA"),
    ("HTTP", "HTTP"),
    ("ID", "ID"),
    ("JSON", "JSON"),
    ("MCP", "MCP"),
    ("MIB", "MiB"),
    ("OPENID", "OpenID"),
    ("RUM", "RUM"),
    ("S3", "S3"),
    ("SIMPLEFIN", "SimpleFIN"),
    ("UI", "UI"),
    ("URL", "URL"),
];

/// A setting's name as a row says it: `FGBUDGET_RECURRING_HISTORY_DAYS` is "History days".
pub(crate) fn label(key: &str) -> String {
    let words = Group::of(key)
        .1
        .split('_')
        .map(|word| {
            let written = AS_WRITTEN.iter().find(|(name, _)| *name == word);
            written.map_or_else(|| word.to_lowercase(), |(_, written)| (*written).to_owned())
        })
        .collect::<Vec<_>>()
        .join(" ");
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// What follows a number in a row and in its field.
pub(crate) fn unit_words(unit: SettingUnit) -> &'static str {
    match unit {
        SettingUnit::Seconds => "s",
        SettingUnit::Milliseconds => "ms",
        SettingUnit::Days => "days",
        SettingUnit::Months => "months",
        SettingUnit::Percent => "%",
        SettingUnit::Bytes => "bytes",
        SettingUnit::Mebibytes => "MiB",
        SettingUnit::Characters => "chars",
    }
}

/// A value the server reports in place of one: unset, not read, or retired.
fn is_absent(value: &str) -> bool {
    value.is_empty() || value.starts_with('(') || value == "Not active"
}

fn value_words(entry: &ServerSettingData, value: Option<&str>, is_set: Option<bool>) -> String {
    if entry.secret {
        return if is_set == Some(true) {
            "Set"
        } else {
            "Not set"
        }
        .to_owned();
    }
    match (value.unwrap_or_default(), entry.kind, entry.unit) {
        (value, _, _) if is_absent(value) => "Not set".to_owned(),
        ("true", SettingKind::Switch, _) => "On".to_owned(),
        ("false", SettingKind::Switch, _) => "Off".to_owned(),
        (value, _, Some(SettingUnit::Percent)) => format!("{value}%"),
        (value, _, Some(unit)) => format!("{value} {}", unit_words(unit)),
        (value, _, None) => value.to_owned(),
    }
}

/// The value in effect, as a row shows it. A secret only says whether it is set.
pub(crate) fn active_words(entry: &ServerSettingData) -> String {
    value_words(entry, entry.active.as_deref(), entry.active_set)
}

/// What a saved change that waits for a restart will be.
pub(crate) fn pending_words(entry: &ServerSettingData) -> Option<String> {
    entry.pending.then(|| {
        if entry.secret {
            "Changes after restart".to_owned()
        } else {
            let next = value_words(entry, entry.next.as_deref(), entry.next_set);
            format!("{next} after restart")
        }
    })
}

/// The mark on a row whose value the environment or a flag decides.
pub(crate) fn source_mark(entry: &ServerSettingData) -> Option<&'static str> {
    match entry.source {
        SettingSource::Env => Some("Env"),
        SettingSource::Flag => Some("Flag"),
        _ => None,
    }
}

/// What a field starts with: the saved value, else the one in effect. A secret starts empty.
pub(crate) fn field_start(entry: &ServerSettingData) -> String {
    let value = entry.saved.as_deref().or(entry.next.as_deref());
    match value {
        Some(value) if !entry.secret && !is_absent(value) => value.to_owned(),
        _ => String::new(),
    }
}

fn range_words(entry: &ServerSettingData) -> Option<String> {
    Some(format!(
        "Enter {} to {}",
        entry.min.as_deref()?,
        entry.max.as_deref()?
    ))
}

/// Why a typed value cannot be saved, where the page can tell before the server does.
pub(crate) fn problem(entry: &ServerSettingData, value: &str) -> Option<String> {
    let value = value.trim();
    let number = match entry.kind {
        SettingKind::Integer => match value.parse::<i64>() {
            #[allow(clippy::cast_precision_loss)]
            Ok(number) => number as f64,
            Err(_) => return Some("Enter a whole number".to_owned()),
        },
        SettingKind::Decimal => match value.parse::<f64>() {
            Ok(number) if number.is_finite() => number,
            _ => return Some("Enter a number".to_owned()),
        },
        SettingKind::Switch | SettingKind::Text => return None,
    };
    let bound = |text: &Option<String>| text.as_deref().and_then(|text| text.parse::<f64>().ok());
    match bound(&entry.min).zip(bound(&entry.max)) {
        Some((low, high)) if !(low..=high).contains(&number) => range_words(entry),
        _ => None,
    }
}

/// What a row says when the server refused its value: the range if it has one.
pub(crate) fn refusal_words(entry: &ServerSettingData) -> String {
    range_words(entry).unwrap_or_else(|| "The server refused this value".to_owned())
}

/// The changes a section has not saved yet: a value by setting, or `None` to drop the saved one.
pub(crate) type Changes = BTreeMap<String, Option<String>>;

/// What a setting's field holds: what was typed, else what it started with.
pub(crate) fn field_value(changes: &Changes, entry: &ServerSettingData) -> String {
    match changes.get(&entry.key) {
        Some(typed) => typed.clone().unwrap_or_default(),
        None => field_start(entry),
    }
}

/// Keeps what was typed for a setting. Typing its start again is no change, and an emptied
/// field returns the setting to its default; an empty secret field leaves the secret alone.
pub(crate) fn stage(changes: &mut Changes, entry: &ServerSettingData, value: String) {
    if value == field_start(entry) {
        changes.remove(&entry.key);
    } else if value.trim().is_empty() {
        changes.insert(entry.key.clone(), None);
    } else {
        changes.insert(entry.key.clone(), Some(value));
    }
}

/// Whether the page can already tell the server would refuse one of the changes.
pub(crate) fn is_problem_seen(changes: &Changes, entries: &[ServerSettingData]) -> bool {
    entries.iter().any(|entry| {
        let typed = changes.get(&entry.key).and_then(Option::as_deref);
        typed.is_some_and(|value| problem(entry, value).is_some())
    })
}

/// What the toast says after a save: once, however many settings wait for a restart.
pub(crate) fn saved_words(entries: &[ServerSettingData]) -> &'static str {
    if entries.iter().any(|entry| entry.pending) {
        "Saved. Restart the server to apply."
    } else {
        "Saved."
    }
}
