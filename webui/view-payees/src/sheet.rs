use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{Button, ButtonKind, Field, FormProblem, Sheet, TextInput};
use fgbudget_webui_model::{Payee, PayeeInput};
use fgbudget_webui_provider_backend::{use_api, use_write};

use crate::merge::{MergeSection, merge_targets};
use crate::sift::name_problem;

/// Add a payee, or rename, merge or delete one. Deleting keeps its transactions, without a
/// payee.
#[component]
pub(crate) fn PayeeSheet(
    payee: Option<Payee>,
    all: Vec<Payee>,
    onclose: EventHandler<()>,
) -> Element {
    let api = use_api();
    let id = payee.as_ref().map(|payee| payee.id.clone());
    let used = payee
        .as_ref()
        .map(|payee| payee.transaction_count)
        .unwrap_or_default();
    let mut name = use_signal(|| {
        payee
            .as_ref()
            .map(|payee| payee.name.clone())
            .unwrap_or_default()
    });
    let merging = payee
        .clone()
        .map(|payee| (merge_targets(&all, &payee.id), payee))
        .filter(|(targets, _)| !targets.is_empty());
    let mut problem = use_signal(String::new);
    let write = use_write();
    let mut is_confirming = use_signal(|| false);
    let (save_id, delete_id, is_edit) = (id.clone(), id.clone(), id.is_some());
    let save = use_callback(move |()| {
        if let Some(why) = name_problem(&all, save_id.as_deref(), &name.peek()) {
            return problem.set(why.to_owned());
        }
        let input = PayeeInput {
            name: name.peek().trim().to_owned(),
        };
        let (backend, id) = (api.backend(), save_id.clone());
        match id {
            Some(id) => write.submit(
                async move { backend.update_payee(&id, input).await },
                |()| "Payee saved".to_owned(),
                onclose,
            ),
            None => write.submit(
                async move { backend.create_payee(input).await },
                |made| format!("Added {}", made.name),
                onclose,
            ),
        }
    });
    let delete = move |_| {
        if let Some(id) = delete_id.clone() {
            let backend = api.backend();
            write.submit(
                async move { backend.delete_payee(&id).await },
                |()| "Payee deleted".to_owned(),
                onclose,
            );
        }
    };
    rsx! {
        Sheet { title: if is_edit { "Edit payee" } else { "New payee" }, onclose,
            Field { label: "Name", for_id: "payee-name", message: problem(),
                TextInput {
                    id: "payee-name",
                    value: name(),
                    is_invalid: !problem().is_empty(),
                    is_focused: true,
                    oninput: move |typed| {
                        problem.set(String::new());
                        write.clear();
                        name.set(typed);
                    },
                    onenter: move |()| save.call(()),
                }
            }
            if let (Some((targets, payee)), false) = (merging, is_confirming()) {
                MergeSection { payee, targets, onclose }
            }
            FormProblem { text: write.problem() }
            if is_edit && is_confirming() {
                p { class: "hint",
                    if used > 0 {
                        "Its {used} transactions stay, without a payee. "
                    }
                    "A deleted payee cannot be brought back."
                }
                div { class: "foot",
                    Button { kind: ButtonKind::Quiet, onclick: move |_| is_confirming.set(false), "Keep" }
                    Button { kind: ButtonKind::Danger, is_busy: write.is_busy(), onclick: delete, "Delete for good" }
                }
            } else {
                div { class: "foot",
                    Button { is_busy: write.is_busy(), onclick: move |_| save.call(()), if is_edit { "Save" } else { "Add payee" } }
                }
                if is_edit {
                    div { class: "apart",
                        Button { kind: ButtonKind::Remove, icon: Icon::Trash, onclick: move |_| is_confirming.set(true), "Delete payee" }
                    }
                }
            }
        }
    }
}
