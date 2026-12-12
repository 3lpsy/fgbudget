use std::collections::HashMap;

use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{
    Button, ButtonKind, Chip, EmptyState, ErrorState, Skeleton, Stale, TextInput, Toolbar,
};
use fgbudget_webui_hook_resource::{BackendResource, ResourceState, use_backend_resource};
use fgbudget_webui_model::{CategoryMove, GroupMove};
use fgbudget_webui_provider_backend::use_api;

use crate::list::{GroupRow, Head, LineRow};
use crate::open::Open;
use crate::rows::{Block, blocks, hidden_count, shown};
use crate::sheets::Sheets;

/// What a resource has, once it has it.
fn ready<T: Clone>(resource: BackendResource<T>) -> Option<T> {
    match resource.state() {
        ResourceState::Ready(value) => Some(value),
        _ => None,
    }
}

/// The expense groups' ids, in order.
fn ids(blocks: &[Block]) -> Vec<String> {
    let expense = blocks.iter().filter(|block| !block.group.is_income);
    expense.map(|block| block.group.id.clone()).collect()
}

/// `/categories`.
#[component]
pub fn CategoriesPage() -> Element {
    let api = use_api();
    let can_write = api.is_writer();
    let month = api.clock().today.month();
    let mut groups = use_backend_resource(|backend| async move { backend.category_groups().await });
    let figures =
        use_backend_resource(move |backend| async move { backend.budget_month(month).await });
    let usage =
        use_backend_resource(move |backend| async move { backend.category_usage(month).await });
    let report = use_backend_resource(move |backend| async move {
        backend.spending_report(month.plus(-5), month).await
    });
    let rules = use_backend_resource(|backend| async move { backend.rules().await });
    let mut search = use_signal(String::new);
    let mut show_hidden = use_signal(|| false);
    let mut is_ordering = use_signal(|| false);
    let mut open = use_signal(|| None::<Open>);
    let place_category = use_callback(move |(id, to): (String, CategoryMove)| {
        let backend = api.backend();
        api.act("Moved", async move { backend.move_category(&id, to).await });
    });
    let place_group = use_callback(move |(id, to): (String, GroupMove)| {
        let backend = api.backend();
        api.act("Moved", async move {
            backend.move_category_group(&id, to).await
        });
    });
    let stale = groups.reload_error();
    let loaded = match groups.state() {
        ResourceState::Loading => {
            return rsx! {
                div { class: "page cats",
                    Skeleton { rows: 10 }
                }
            };
        }
        ResourceState::Failed(error) => {
            return rsx! {
                div { class: "page cats",
                    ErrorState { message: error.to_string(), onretry: move |()| groups.restart() }
                }
            };
        }
        ResourceState::Ready(loaded) => loaded,
    };
    let (month_figures, used) = (ready(figures), ready(usage));
    let has_cents = month_figures
        .as_ref()
        .is_some_and(|month| month.is_with_cents());
    let every = blocks(
        &loaded,
        month_figures.as_ref(),
        used.as_ref(),
        ready(report).as_ref(),
        &ready(rules).unwrap_or_default(),
    );
    let seen = shown(&every, &search(), show_hidden());
    let hidden = hidden_count(&every);
    let (group_all, group_seen) = (ids(&every), ids(&seen));
    let siblings: HashMap<String, Vec<String>> = every
        .iter()
        .map(|block| {
            let lines = block.lines.iter().map(|line| line.category.id.clone());
            (block.group.id.clone(), lines.collect())
        })
        .collect();
    rsx! {
        div { class: "page cats",
            Toolbar {
                is_stacked: true,
                search: rsx! {
                    TextInput {
                        id: "category-search",
                        value: search(),
                        placeholder: "Search categories and groups",
                        label: "Search categories and groups",
                        icon: Icon::Search,
                        oninput: move |typed| search.set(typed),
                    }
                },
                actions: rsx! {
                    if can_write {
                        Button { kind: ButtonKind::Quiet, icon: Icon::Plus, onclick: move |_| open.set(Some(Open::NewCategory(None))), "New category" }
                        Button { kind: ButtonKind::Quiet, icon: Icon::Plus, onclick: move |_| open.set(Some(Open::NewGroup)), "New group" }
                    }
                },
                if can_write {
                    Chip { is_on: is_ordering(), onclick: move |_| is_ordering.set(!is_ordering()), "Reorder" }
                }
                if hidden > 0 {
                    Chip { is_on: show_hidden(), onclick: move |_| show_hidden.set(!show_hidden()), "Show hidden ({hidden})" }
                }
            }
            if let Some(error) = stale {
                Stale { message: error.to_string() }
            }
            if seen.is_empty() {
                EmptyState { icon: Icon::Search, title: "Nothing matches", text: "No category or group has that in its name.",
                    Button { kind: ButtonKind::Quiet, onclick: move |_| search.set(String::new()), "Clear search" }
                }
            } else {
                Head {}
            }
            for block in seen.iter() {
                section { key: "{block.group.id}", class: "cgb", "aria-label": "{block.group.name}",
                    GroupRow {
                        block: block.clone(),
                        all: group_all.clone(),
                        seen: group_seen.clone(),
                        has_cents,
                        is_ordering: is_ordering(),
                        can_write,
                        onplace: place_group,
                        onopen: move |wanted| open.set(Some(wanted)),
                    }
                    for line in block.lines.iter() {
                        LineRow {
                            key: "{line.category.id}",
                            line: line.clone(),
                            all: siblings.get(&block.group.id).cloned().unwrap_or_default(),
                            seen: block.lines.iter().map(|one| one.category.id.clone()).collect::<Vec<_>>(),
                            is_income: block.group.is_income,
                            has_goal: block.has_goal,
                            has_cents,
                            is_ordering: is_ordering(),
                            can_write,
                            onplace: place_category,
                            onopen: move |wanted| open.set(Some(wanted)),
                        }
                    }
                    if block.lines.is_empty() {
                        p { class: "cge dim", "No categories here." }
                    }
                }
            }
            Sheets { open, groups: loaded.clone(), usage: used.clone() }
        }
    }
}
