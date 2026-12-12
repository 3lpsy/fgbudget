use dioxus::prelude::*;
use fgbudget_webui_component_kit::{
    Button, ButtonKind, Field, FormProblem, Select, Sheet, TextInput, options, picks,
};
use fgbudget_webui_model::{
    Category, CategoryGroup, CategoryMove, CategoryPatch, CategoryUse, category_choices,
};
use fgbudget_webui_provider_backend::{use_api, use_write};

use crate::remove::{Doomed, RemoveSection};
use crate::words::{DECLARED_GROUP, DECLARED_HIDDEN, DECLARED_NAME, reserved_problem};

/// One category: rename it, move it to another group of its kind, hide it, or delete it and
/// hand its transactions to another. `used` says how many it has and whether it is declared.
#[component]
pub fn CategoryEditSheet(
    category: Category,
    groups: Vec<CategoryGroup>,
    used: Option<CategoryUse>,
    onclose: EventHandler<()>,
    /// After a delete: the page that showed the category has nothing left to show.
    ondeleted: EventHandler<()>,
) -> Element {
    let api = use_api();
    let write = use_write();
    let mut name = use_signal(|| category.name.clone());
    let mut group_id = use_signal(|| category.group_id.clone());
    let own = groups.iter().find(|group| group.id == category.group_id);
    let is_income = own.is_some_and(|group| group.is_income);
    let kin = groups.iter().filter(|group| group.is_income == is_income);
    let kin = options(kin.map(|group| (group.id.clone(), group.name.clone())));
    let others = category_choices(&groups, Some(is_income));
    let others = others.into_iter().filter(|(_, id, _)| *id != category.id);
    let targets = picks(others);
    let is_declared = used.as_ref().is_some_and(|used| used.declared);
    let count = used.as_ref().map(|used| used.total_count);
    let (id, original, home) = (
        category.id.clone(),
        category.name.clone(),
        category.group_id.clone(),
    );
    let (hide_id, is_hidden) = (category.id.clone(), category.hidden);
    let save = use_callback(move |()| {
        let typed = name.peek().trim().to_owned();
        if typed.is_empty() {
            return write.refuse("Give the category a name");
        }
        if reserved_problem(&typed, Some(&original)).is_some() {
            return;
        }
        let chosen = group_id.peek().clone();
        let patch = (typed != original).then_some(CategoryPatch {
            name: Some(typed),
            hidden: None,
        });
        let to = (chosen != home).then_some(CategoryMove {
            group_id: chosen,
            before_id: None,
        });
        if patch.is_none() && to.is_none() {
            return onclose.call(());
        }
        let (backend, id) = (api.backend(), id.clone());
        write.submit(
            async move {
                if let Some(patch) = patch {
                    backend.update_category(&id, patch).await?;
                    // The rename stays even if the move is refused: the page shows it.
                    api.changed();
                }
                match to {
                    Some(to) => backend.move_category(&id, to).await,
                    None => Ok(()),
                }
            },
            |_| "Saved".to_owned(),
            onclose,
        );
    });
    let is_renamed = name().trim() != category.name;
    let is_moved = group_id() != category.group_id;
    let reserved = reserved_problem(&name(), Some(&category.name));
    rsx! {
        Sheet { title: category.name.clone(), onclose,
            Field { label: "Name", for_id: "cat-name",
                TextInput {
                    id: "cat-name",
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
            if is_declared && is_renamed {
                p { class: "hint warn", "{DECLARED_NAME}" }
            }
            if kin.len() > 1 {
                Field { label: "Group", for_id: "cat-group",
                    Select {
                        id: "cat-group",
                        label: "Group",
                        options: kin,
                        value: group_id(),
                        onchange: move |chosen| {
                            write.clear();
                            group_id.set(chosen);
                        },
                    }
                }
            }
            if is_declared && is_moved {
                p { class: "hint warn", "{DECLARED_GROUP}" }
            }
            if is_declared {
                p { class: "hint", "{DECLARED_HIDDEN}" }
            }
            FormProblem { text: write.problem() }
            div { class: "foot",
                Button {
                    kind: ButtonKind::Quiet,
                    onclick: move |_| {
                        let (backend, id) = (api.backend(), hide_id.clone());
                        let patch = CategoryPatch { name: None, hidden: Some(!is_hidden) };
                        write.submit(
                            async move { backend.update_category(&id, patch).await },
                            move |_| if is_hidden { "Shown again".to_owned() } else { "Hidden".to_owned() },
                            onclose,
                        );
                    },
                    if is_hidden { "Show category" } else { "Hide category" }
                }
                Button { is_disabled: reserved.is_some(), is_busy: write.is_busy(), onclick: move |_| save.call(()), "Save" }
            }
            RemoveSection {
                doomed: Doomed::Category(category.id.clone()),
                name: category.name.clone(),
                count,
                targets,
                is_declared,
                ondeleted,
            }
        }
    }
}
