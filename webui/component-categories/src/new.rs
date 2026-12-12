use dioxus::prelude::*;
use fgbudget_webui_component_kit::{
    Button, Field, FormProblem, Segmented, Select, Sheet, TextInput, options,
};
use fgbudget_webui_model::{CategoryGroup, CategoryInput, GroupInput};
use fgbudget_webui_provider_backend::{use_api, use_write};

use crate::words::reserved_problem;

const EXPENSE: &str = "expense";
const INCOME: &str = "income";

/// The first group of a kind that is not hidden, else the first of that kind.
fn first_of(groups: &[CategoryGroup], is_income: bool) -> String {
    let kin = || groups.iter().filter(|group| group.is_income == is_income);
    let found = kin().find(|group| !group.hidden).or_else(|| kin().next());
    found.map(|group| group.id.clone()).unwrap_or_default()
}

/// A new category: its name, whether it is spending or income, and its group. `group_id`
/// is the group it starts on.
#[component]
pub fn NewCategorySheet(
    groups: Vec<CategoryGroup>,
    group_id: Option<String>,
    onclose: EventHandler<()>,
) -> Element {
    let api = use_api();
    let write = use_write();
    let start = group_id.unwrap_or_else(|| first_of(&groups, false));
    let starts_income = groups
        .iter()
        .any(|group| group.id == start && group.is_income);
    let mut is_income = use_signal(|| starts_income);
    let mut chosen = use_signal(|| start);
    let mut name = use_signal(String::new);
    let kin = groups.iter().filter(|group| group.is_income == is_income());
    let kin = options(kin.map(|group| (group.id.clone(), group.name.clone())));
    let has_group = !kin.is_empty();
    let reserved = reserved_problem(&name(), None);
    let all = groups.clone();
    let create = use_callback(move |()| {
        let typed = name.peek().trim().to_owned();
        if typed.is_empty() || reserved_problem(&typed, None).is_some() {
            return;
        }
        let (backend, group_id) = (api.backend(), chosen.peek().clone());
        let said = format!("Added {typed}");
        let input = CategoryInput {
            group_id,
            name: typed,
        };
        write.submit(
            async move { backend.create_category(input).await },
            move |_| said,
            onclose,
        );
    });
    rsx! {
        Sheet { title: "New category", onclose,
            Field { label: "Name", for_id: "new-cat-name",
                TextInput {
                    id: "new-cat-name",
                    value: name(),
                    placeholder: "Such as Groceries",
                    is_focused: true,
                    oninput: move |typed| {
                        write.clear();
                        name.set(typed);
                    },
                    onenter: move |()| create.call(()),
                }
            }
            if let Some(why) = reserved {
                p { class: "hint warn", "{why}" }
            }
            Segmented {
                label: "Kind",
                options: options([(EXPENSE, "Expense"), (INCOME, "Income")]),
                value: if is_income() { INCOME } else { EXPENSE },
                onchange: move |kind: String| {
                    let wanted = kind == INCOME;
                    if wanted != is_income() {
                        is_income.set(wanted);
                        chosen.set(first_of(&all, wanted));
                    }
                },
            }
            if has_group {
                Field { label: "Group", for_id: "new-cat-group",
                    Select {
                        id: "new-cat-group",
                        label: "Group",
                        options: kin,
                        value: chosen(),
                        onchange: move |id| chosen.set(id),
                    }
                }
            } else {
                p { class: "hint warn", "Add a group first: a category lives in one." }
            }
            FormProblem { text: write.problem() }
            div { class: "foot",
                Button {
                    is_disabled: name().trim().is_empty() || reserved.is_some() || !has_group,
                    is_busy: write.is_busy(),
                    onclick: move |_| create.call(()),
                    "Add category"
                }
            }
        }
    }
}

/// A new group of expense categories.
#[component]
pub fn NewGroupSheet(onclose: EventHandler<()>) -> Element {
    let api = use_api();
    let write = use_write();
    let mut name = use_signal(String::new);
    let create = use_callback(move |()| {
        let typed = name.peek().trim().to_owned();
        if typed.is_empty() || reserved_problem(&typed, None).is_some() {
            return;
        }
        let backend = api.backend();
        let said = format!("Added {typed}");
        let input = GroupInput { name: typed };
        write.submit(
            async move { backend.create_category_group(input).await },
            move |_| said,
            onclose,
        );
    });
    let reserved = reserved_problem(&name(), None);
    rsx! {
        Sheet { title: "New group", onclose,
            Field { label: "Name", for_id: "new-group-name",
                TextInput {
                    id: "new-group-name",
                    value: name(),
                    placeholder: "Such as Home or Travel",
                    is_focused: true,
                    oninput: move |typed| {
                        write.clear();
                        name.set(typed);
                    },
                    onenter: move |()| create.call(()),
                }
            }
            if let Some(why) = reserved {
                p { class: "hint warn", "{why}" }
            }
            FormProblem { text: write.problem() }
            div { class: "foot",
                Button { is_disabled: name().trim().is_empty() || reserved.is_some(), is_busy: write.is_busy(), onclick: move |_| create.call(()), "Add group" }
            }
        }
    }
}
