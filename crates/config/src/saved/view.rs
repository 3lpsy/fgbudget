use std::collections::BTreeMap;

use crate::known::VARIABLES;
use crate::secrets::is_secret_name;
use crate::{Bounds, Kind, Report, Source, Unit};

#[derive(Debug, Clone)]
pub struct SettingValue {
    pub key: String,
    pub active: String,
    pub next: String,
    pub saved: Option<String>,
    pub source: Source,
    pub secret: bool,
    pub pending: bool,
    pub kind: Kind,
    pub bounds: Option<Bounds>,
    pub unit: Option<Unit>,
    /// False for a setting only the start of the server can choose.
    pub editable: bool,
}

#[derive(Debug, Clone)]
pub struct SettingsSnapshot {
    pub revision: u64,
    pub entries: Vec<SettingValue>,
}

pub(super) fn is_editable(key: &str) -> bool {
    (VARIABLES.contains(&key) || key == "dev_mode")
        && key != "FGBUDGET_CONFIG"
        && !crate::retired::RETIRED.iter().any(|(_, name)| *name == key)
}

pub(super) fn snapshot(
    revision: u64,
    saved: &BTreeMap<String, String>,
    active: &Report,
    next: &Report,
) -> SettingsSnapshot {
    let (active_report, next_report) = (active, next);
    let active: BTreeMap<_, _> = active
        .settings_lines()
        .into_iter()
        .map(|line| (line.key.clone(), line))
        .collect();
    let next: BTreeMap<_, _> = next
        .settings_lines()
        .into_iter()
        .map(|line| (line.key.clone(), line))
        .collect();
    let entries = VARIABLES
        .iter()
        .chain(["dev_mode"].iter())
        .filter(|key| is_editable(key) || **key == "FGBUDGET_CONFIG")
        .map(|key| {
            let secret = is_secret_name(key);
            let shown = |value: &str| {
                if secret && value != "(unset)" {
                    "set".to_owned()
                } else {
                    value.to_owned()
                }
            };
            let active = active
                .get(*key)
                .map(|line| shown(&line.value))
                .unwrap_or_else(|| "Not active".into());
            let resolved = next.get(*key);
            let next = resolved
                .map(|line| shown(&line.value))
                .unwrap_or_else(|| "Not active".into());
            let source = resolved.map(|line| line.source).unwrap_or(Source::Default);
            let shape = next_report
                .shape(key)
                .or_else(|| active_report.shape(key))
                .cloned()
                .unwrap_or_default();
            SettingValue {
                unit: Unit::of(key, shape.kind),
                kind: shape.kind,
                bounds: shape.bounds,
                editable: is_editable(key),
                key: (*key).to_owned(),
                pending: active != next,
                active,
                next,
                saved: saved.get(*key).map(|value| shown(value)),
                source,
                secret,
            }
        })
        .collect();
    SettingsSnapshot { revision, entries }
}
