use dioxus::prelude::*;
use fgbudget_webui_component_kit::Toggle;
use fgbudget_webui_model::{ServerSettingData, SettingKind};

use super::words::{Changes, field_value, stage, unit_words};

/// The control a setting is edited with: a switch, or a field that names its unit.
#[component]
pub(crate) fn SettingField(
    entry: ServerSettingData,
    label: String,
    is_invalid: bool,
    mut changes: Signal<Changes>,
) -> Element {
    let value = field_value(&changes.read(), &entry);
    let is_number = matches!(entry.kind, SettingKind::Integer | SettingKind::Decimal);
    let placeholder = match (&entry.min, &entry.max) {
        _ if entry.secret => "New value".to_owned(),
        (Some(low), Some(high)) => format!("{low} to {high}"),
        _ => "Default".to_owned(),
    };
    if entry.kind == SettingKind::Switch && !entry.secret {
        return rsx! {
            Toggle { label, is_on: value == "true",
                onchange: move |is_on: bool| stage(&mut changes.write(), &entry, is_on.to_string()),
            }
        };
    }
    let frame = match (is_number, is_invalid) {
        (true, true) => "inp setting-field bad",
        (true, false) => "inp setting-field",
        (false, true) => "inp setting-field wide bad",
        (false, false) => "inp setting-field wide",
    };
    rsx! {
        div { class: frame,
            input {
                id: "setting-{entry.key}",
                r#type: if entry.secret { "password" } else { "text" },
                inputmode: match entry.kind {
                    SettingKind::Integer => "numeric",
                    SettingKind::Decimal => "decimal",
                    _ => "text",
                },
                value: "{value}",
                placeholder: "{placeholder}",
                autocomplete: "off",
                spellcheck: "false",
                "aria-invalid": "{is_invalid}",
                oninput: {
                    let entry = entry.clone();
                    move |event: FormEvent| stage(&mut changes.write(), &entry, event.value())
                },
            }
            if let Some(unit) = entry.unit {
                span { class: "u", "{unit_words(unit)}" }
            }
        }
    }
}
