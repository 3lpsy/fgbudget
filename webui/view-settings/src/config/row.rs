use dioxus::prelude::*;
use fgbudget_webui_component_kit::Tag;
use fgbudget_webui_model::ServerSettingData;

use super::field::SettingField;
use super::words::{Changes, pending_words, problem, source_mark};

/// One setting: its name on the left, its value on the right. While its section is edited
/// the value is a field, unless the environment or a flag decides it or it has no setting.
#[component]
pub(crate) fn SettingRow(
    label: String,
    value: String,
    entry: Option<ServerSettingData>,
    #[props(default)] is_editing: bool,
    /// What the server said when it refused this row's value.
    refusal: Option<String>,
    changes: Signal<Changes>,
) -> Element {
    let field = entry
        .clone()
        .filter(|entry| is_editing && !entry.is_locked());
    let trouble = field.as_ref().and_then(|entry| {
        let changes = changes.read();
        let typed = changes.get(&entry.key).and_then(Option::as_deref);
        typed.and_then(|typed| problem(entry, typed)).or(refusal)
    });
    let pending = entry.as_ref().and_then(pending_words);
    rsx! {
        div { class: "rw one setting-value", "data-setting": entry.as_ref().map(|entry| entry.key.clone()),
            label { class: "p", r#for: field.as_ref().map(|entry| format!("setting-{}", entry.key)),
                "{label}"
                if let Some(mark) = entry.as_ref().and_then(source_mark) {
                    Tag { "{mark}" }
                }
            }
            span { class: "r",
                if let Some(entry) = field.clone() {
                    SettingField { entry, label: label.clone(), is_invalid: trouble.is_some(), changes }
                } else {
                    "{value}"
                }
            }
            if let Some(trouble) = trouble {
                span { class: "c bad", role: "alert", "{trouble}" }
            } else if let Some(pending) = pending {
                span { class: "c pend", "{pending}" }
            }
        }
    }
}
