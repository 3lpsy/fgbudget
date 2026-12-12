use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{
    Button, ButtonKind, Field, FormProblem, Sheet, TextInput, picks,
};
use fgbudget_webui_model::{CategoryGroup, CategoryUsage, GroupPatch, category_choices};
use fgbudget_webui_provider_backend::{use_api, use_write};

use crate::remove::{Doomed, RemoveSection};
use crate::words::{DECLARED_NAME, reserved_problem};

/// One group: rename it, hide it, or delete it with its categories. The income group is
/// only renamed: a budget always has it.
#[component]
pub fn GroupEditSheet(
    group: CategoryGroup,
    groups: Vec<CategoryGroup>,
    usage: Option<CategoryUsage>,
    onclose: EventHandler<()>,
    /// Shown as "Add category" where the page has no such button of its own.
    onadd: Option<EventHandler<()>>,
    /// After the group is deleted, for a page that cannot stay on it. `onclose` without one.
    ondeleted: Option<EventHandler<()>>,
) -> Element {
    let api = use_api();
    let write = use_write();
    let mut name = use_signal(|| group.name.clone());
    let (id, original, is_hidden) = (group.id.clone(), group.name.clone(), group.hidden);
    let hide_id = id.clone();
    // Unknown until the usage loads: zero would offer a delete that takes no target.
    let count: Option<u32> = usage.as_ref().map(|usage| {
        let used = |id: &str| usage.of(id).map_or(0, |used| used.total_count);
        group.categories.iter().map(|one| used(&one.id)).sum()
    });
    let is_declared = usage
        .as_ref()
        .is_some_and(|usage| usage.is_declared_group(&group.id));
    let others = category_choices(&groups, Some(false)).into_iter();
    let targets =
        picks(others.filter(|(_, id, _)| group.categories.iter().all(|one| one.id != *id)));
    let save = use_callback(move |()| {
        let typed = name.peek().trim().to_owned();
        if typed.is_empty() {
            return write.refuse("Give the group a name");
        }
        if reserved_problem(&typed, Some(&original)).is_some() {
            return;
        }
        if typed == original {
            return onclose.call(());
        }
        let (backend, id) = (api.backend(), id.clone());
        let patch = GroupPatch {
            name: Some(typed),
            hidden: None,
        };
        write.submit(
            async move { backend.update_category_group(&id, patch).await },
            |_| "Renamed".to_owned(),
            onclose,
        );
    });
    let reserved = reserved_problem(&name(), Some(&group.name));
    rsx! {
        Sheet { title: group.name.clone(), onclose,
            Field { label: "Name", for_id: "group-name",
                TextInput {
                    id: "group-name",
                    value: name(),
                    oninput: move |typed| {
                        write.clear();
                        name.set(typed);
                    },
                    onenter: move |()| save.call(()),
                }
            }
            if let Some(why) = reserved {
                p { class: "hint warn", "{why}" }
            }
            if is_declared && name().trim() != group.name {
                p { class: "hint warn", "{DECLARED_NAME}" }
            }
            if let Some(onadd) = onadd {
                div { class: "acts",
                    Button { kind: ButtonKind::Quiet, icon: Icon::Plus, onclick: move |_| onadd.call(()), "Add category" }
                }
            }
            FormProblem { text: write.problem() }
            div { class: "foot",
                if !group.is_income {
                    Button {
                        kind: ButtonKind::Quiet,
                        onclick: move |_| {
                            let (backend, id) = (api.backend(), hide_id.clone());
                            let patch = GroupPatch { name: None, hidden: Some(!is_hidden) };
                            write.submit(
                                async move { backend.update_category_group(&id, patch).await },
                                move |_| if is_hidden { "Shown again".to_owned() } else { "Hidden".to_owned() },
                                onclose,
                            );
                        },
                        if is_hidden { "Show group" } else { "Hide group" }
                    }
                }
                Button { is_disabled: reserved.is_some(), is_busy: write.is_busy(), onclick: move |_| save.call(()), "Save" }
            }
            if !group.is_income {
                RemoveSection {
                    doomed: Doomed::Group(group.id.clone()),
                    name: group.name.clone(),
                    count,
                    targets,
                    is_declared,
                    ondeleted: ondeleted.unwrap_or(onclose),
                }
            }
        }
    }
}
