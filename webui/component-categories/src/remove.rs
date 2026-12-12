use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{
    Button, ButtonKind, Field, FormProblem, Picker, Picks, picks_after,
};
use fgbudget_webui_provider_backend::{use_api, use_write};

use crate::words::{DECLARED_DELETE, DECLARED_GROUP_DELETE, delete_label, fate};

/// What a delete is of. A group goes with every category in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Doomed {
    Category(String),
    Group(String),
}

/// The end of a sheet: a quiet way in, then where the transactions go, how many there are
/// and the button that deletes. `count` is every transaction that would move, `None` while
/// unknown; a group that has any, or anything not yet counted, needs a category to take them.
#[component]
pub(crate) fn RemoveSection(
    doomed: Doomed,
    name: String,
    count: Option<u32>,
    targets: Picks,
    is_declared: bool,
    ondeleted: EventHandler<()>,
) -> Element {
    let api = use_api();
    let mut is_asking = use_signal(|| false);
    let write = use_write();
    let mut move_to = use_signal(String::new);
    let is_group = matches!(doomed, Doomed::Group(_));
    let way_in = if is_group {
        "Delete group"
    } else {
        "Delete or merge category"
    };
    let chosen = move_to();
    let found = targets.iter().find(|option| option.value == chosen);
    let target = found.map(|option| option.label.clone());
    let is_blocked = target.is_none() && count.is_none_or(|count| is_group && count > 0);
    let choices = picks_after("", "No category", &targets);
    let said = match &target {
        Some(target) if count != Some(0) => format!("Merged {name} into {target}"),
        _ => format!("Deleted {name}"),
    };
    let delete = move |_| {
        let (backend, doomed, said) = (api.backend(), doomed.clone(), said.clone());
        let target = Some(move_to.peek().clone()).filter(|id| !id.is_empty());
        write.submit(
            async move {
                match doomed {
                    Doomed::Category(id) => backend.delete_category(&id, target.as_deref()).await,
                    Doomed::Group(id) => {
                        backend.delete_category_group(&id, target.as_deref()).await
                    }
                }
            },
            move |_| said,
            ondeleted,
        );
    };
    rsx! {
        if is_asking() {
            Field { label: "Move its transactions to", for_id: "remove-move-to",
                Picker {
                    id: "remove-move-to",
                    label: "Move its transactions to",
                    options: choices,
                    value: chosen.clone(),
                    onchange: move |picked| move_to.set(picked),
                }
            }
            p { class: "hint", id: "remove-fate",
                "{fate(count, target.as_deref())} "
                if is_blocked {
                    "Choose the category that takes them."
                } else {
                    "Its budgeted money goes with them, or back to each month's to budget."
                }
            }
            if is_declared {
                p { class: "hint warn", id: "remove-declared",
                    if is_group { "{DECLARED_GROUP_DELETE}" } else { "{DECLARED_DELETE}" }
                }
            }
            FormProblem { text: write.problem() }
            div { class: "foot",
                Button { kind: ButtonKind::Quiet, onclick: move |_| is_asking.set(false), "Keep" }
                Button {
                    kind: ButtonKind::Danger,
                    icon: Icon::Trash,
                    is_busy: write.is_busy(),
                    is_disabled: is_blocked,
                    onclick: delete,
                    "{delete_label(&name, count, target.as_deref())}"
                }
            }
        } else {
            div { class: "apart",
                Button { kind: ButtonKind::Remove, icon: Icon::Trash, onclick: move |_| is_asking.set(true), "{way_in}" }
            }
        }
    }
}
