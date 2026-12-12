use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{Button, ButtonKind, IconButton};
use fgbudget_webui_model::{BackendError, ServerConfigInput, ServerSettingData};
use fgbudget_webui_provider_backend::use_api;

use super::Group;
use super::row::SettingRow;
use super::store::use_config;
use super::words::{Changes, active_words, is_problem_seen, label, refusal_words, saved_words};

/// A row a section always shows. With a `key` it is that server setting, so an admin can edit it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Row {
    key: Option<&'static str>,
    label: &'static str,
    value: String,
}

impl Row {
    /// A fact that is not a server setting, such as what the signed-in person may do.
    pub(crate) fn fact(label: &'static str, value: impl Into<String>) -> Self {
        Self {
            key: None,
            label,
            value: value.into(),
        }
    }

    pub(crate) fn setting(
        key: &'static str,
        label: &'static str,
        value: impl Into<String>,
    ) -> Self {
        Self {
            key: Some(key),
            label,
            value: value.into(),
        }
    }
}

/// A refused save: the setting at fault when the server named one, and what it said.
type Refusal = (Option<String>, String);

/// Ends a section's edit and forgets what was typed.
fn leave(
    mut changes: Signal<Changes>,
    mut refused: Signal<Option<Refusal>>,
    mut editing: Signal<Option<Group>>,
) {
    changes.write().clear();
    refused.set(None);
    editing.set(None);
}

/// A section over one group of server settings. Everyone sees `rows`. An admin can also list
/// the group's other settings and edit all of them at once from the pencil in the title.
#[component]
pub(crate) fn ConfigSection(
    title: &'static str,
    #[props(default)] total: String,
    group: Group,
    #[props(default)] rows: Vec<Row>,
    /// Lists every setting of the group at once, for a section with no rows of its own.
    #[props(default)]
    is_listed: bool,
    action: Option<Element>,
    children: Element,
) -> Element {
    let api = use_api();
    let mut store = use_config();
    let mut is_open = use_signal(|| false);
    let changes = use_signal(Changes::new);
    let mut refused = use_signal(|| None::<Refusal>);
    let mut is_busy = use_signal(|| false);
    // The revision the edit began from, so a save after another admin's is refused, not laid
    // over it. A refusal that reloads forgets it: what the reload shows is what is saved over.
    let mut began = use_signal(|| None::<u64>);
    let config = store.loaded();
    let revision = config.as_ref().map_or(0, |config| config.revision);
    let entries: Vec<ServerSettingData> = config
        .map(|config| config.entries)
        .unwrap_or_default()
        .into_iter()
        .filter(|entry| Group::of(&entry.key).0 == group)
        .collect();
    let find = |key: &str| entries.iter().find(|entry| entry.key == key).cloned();
    let is_editing = (store.editing)() == Some(group);
    let is_featured = |key: &str| rows.iter().any(|row| row.key == Some(key));
    // While editing, the feature's switch leads the rows: the title cannot be pressed.
    let switch = group
        .switch()
        .filter(|key| is_editing && !is_featured(key))
        .and_then(find);
    let is_leading = |key: &str| switch.as_ref().is_some_and(|entry| entry.key == key);
    let rest: Vec<_> = entries
        .iter()
        .filter(|entry| !is_featured(&entry.key) && !is_leading(&entry.key))
        .cloned()
        .collect();
    let row_refusal = |entry: &ServerSettingData| match refused() {
        Some((Some(key), _)) if key == entry.key => Some(refusal_words(entry)),
        _ => None,
    };
    let editing = store.editing;
    let save = move |_| {
        is_busy.set(true);
        refused.set(None);
        let input = ServerConfigInput {
            revision: began.peek().unwrap_or(revision),
            changes: changes.peek().clone(),
        };
        let backend = api.backend();
        spawn(async move {
            match backend.update_server_config(input).await {
                Ok(snapshot) => {
                    leave(changes, refused, editing);
                    api.toast(saved_words(&snapshot.entries));
                    api.changed();
                }
                Err(BackendError::InvalidField { field, message }) => {
                    is_open.set(true);
                    refused.set(Some((Some(field), message)));
                }
                Err(error) => {
                    if error == BackendError::Unauthenticated {
                        api.handle_error(&error);
                    }
                    refused.set(Some((None, error.to_string())));
                    // Someone else saved first, or the server moved on: fetch its settings again.
                    began.set(None);
                    api.changed();
                }
            }
            is_busy.set(false);
        });
    };
    let is_unsaveable = changes.read().is_empty() || is_problem_seen(&changes.read(), &entries);
    rsx! {
        section {
            div { class: "sec",
                h2 { "{title}" }
                span { class: "acts",
                    if is_editing {
                        Button { kind: ButtonKind::Quiet, onclick: move |_| leave(changes, refused, editing), "Cancel" }
                        Button { is_busy: is_busy(), is_disabled: is_unsaveable, onclick: save, "Save" }
                    } else {
                        if !total.is_empty() {
                            span { class: "n", "{total}" }
                        }
                        {action}
                        if entries.iter().any(|entry| !entry.is_locked()) {
                            IconButton { icon: Icon::Edit, label: "Edit {title}",
                                disabled: (store.editing)().is_some(),
                                onclick: move |_| {
                                    began.set(Some(revision));
                                    store.editing.set(Some(group));
                                },
                            }
                        }
                    }
                }
            }
            if let Some(entry) = switch {
                SettingRow { label: "Enabled", value: active_words(&entry), refusal: row_refusal(&entry), entry, is_editing, changes }
            }
            for row in rows.iter() {
                SettingRow { key: "{row.label}", label: row.label, value: row.value.clone(),
                    refusal: row.key.and_then(find).as_ref().and_then(row_refusal),
                    entry: row.key.and_then(find), is_editing, changes,
                }
            }
            if is_listed && entries.is_empty() {
                p { class: "body dim", "This server keeps no saved settings." }
            }
            if is_listed || is_open() {
                for entry in rest.iter().cloned() {
                    SettingRow { key: "{entry.key}", label: label(&entry.key), value: active_words(&entry),
                        refusal: row_refusal(&entry), entry, is_editing, changes,
                    }
                }
            }
            if !is_listed && !rest.is_empty() {
                button { class: "link", r#type: "button", "aria-expanded": "{is_open}",
                    onclick: move |_| is_open.set(!is_open()),
                    if is_open() { "Show fewer" } else { "Show all {entries.len()}" }
                }
            }
            if let Some((key, message)) = refused() {
                if !entries.iter().any(|entry| Some(&entry.key) == key.as_ref()) {
                    p { class: "hint warn", role: "alert", "{message}" }
                }
            }
            {children}
        }
    }
}
