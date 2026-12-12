use dioxus::prelude::*;
use fgbudget_webui_component_categories::{GroupEditSheet, NewCategorySheet};
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{EmptyState, ErrorState, Section, Skeleton, Stale, picks};
use fgbudget_webui_component_plots::PlanPlot;
use fgbudget_webui_hook_resource::{BackendResource, ResourceState, use_backend_resource};
use fgbudget_webui_model::{CategoryGroup, GroupMove, category_choices};
use fgbudget_webui_provider_backend::use_api;
use fgbudget_webui_sitemap::path;

use crate::activity::Activity;
use crate::figures::{rows, totals};
use crate::head::Head;
use crate::order::{is_step_possible, step};
use crate::table::Categories;

/// The sheet open over the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Open {
    Edit,
    NewCategory,
}

/// What a resource has, once it has it.
fn ready<T: Clone>(resource: BackendResource<T>) -> Option<T> {
    match resource.state() {
        ResourceState::Ready(value) => Some(value),
        _ => None,
    }
}

/// The expense groups a step is counted among: every one in the server's order, and the
/// ones a list shows, which leaves hidden groups out but never this one.
fn siblings(groups: &[CategoryGroup], id: &str) -> (Vec<String>, Vec<String>) {
    let expense = || groups.iter().filter(|group| !group.is_income);
    let all = expense().map(|group| group.id.clone());
    let shown = expense().filter(|group| !group.hidden || group.id == id);
    (all.collect(), shown.map(|group| group.id.clone()).collect())
}

/// `/categories/groups/:id`. The month shown is the budget's, so the switcher here and the
/// one on the budget move together.
#[component]
pub fn CategoryGroupPage(id: String) -> Element {
    let api = use_api();
    let nav = use_navigator();
    let month = api.month();
    let mut groups = use_backend_resource(|backend| async move { backend.category_groups().await });
    // The month is read inside each fetch, so the switcher loads the figures again.
    let figures = use_backend_resource(move |backend| {
        let shown = api.month();
        async move { backend.budget_month(shown).await }
    });
    let usage = use_backend_resource(move |backend| {
        let shown = api.month();
        async move { backend.category_usage(shown).await }
    });
    let history_id = id.clone();
    let history = use_backend_resource(move |backend| {
        let (id, to) = (history_id.clone(), api.month());
        async move { backend.category_group_history(&id, to.plus(-11), to).await }
    });
    let mut open = use_signal(|| None::<Open>);
    let close = use_callback(move |()| open.set(None));
    let leave = use_callback(move |()| {
        open.set(None);
        let _ = nav.replace(path::CATEGORIES);
    });
    let place = use_callback(move |(id, to): (String, GroupMove)| {
        let backend = api.backend();
        api.act("Moved", async move {
            backend.move_category_group(&id, to).await
        });
    });
    let stale = groups.reload_error();
    let loaded = match groups.state() {
        ResourceState::Loading => {
            return rsx! {
                div { class: "page",
                    Skeleton { rows: 8 }
                }
            };
        }
        ResourceState::Failed(error) => {
            return rsx! {
                div { class: "page",
                    ErrorState { message: error.to_string(), onretry: move |()| groups.restart() }
                }
            };
        }
        ResourceState::Ready(loaded) => loaded,
    };
    let Some(group) = loaded.iter().find(|group| group.id == id).cloned() else {
        return rsx! {
            div { class: "page",
                EmptyState { icon: Icon::Search, title: "No such group", text: "It may have been deleted.",
                    Link { class: "btn", to: path::CATEGORIES, "All categories" }
                }
            }
        };
    };
    let (month_figures, usage) = (ready(figures), ready(usage));
    let has_cents = month_figures
        .as_ref()
        .is_some_and(|month| month.is_with_cents());
    let lines = rows(&group, month_figures.as_ref());
    let sums = totals(&lines);
    let is_declared = usage
        .as_ref()
        .is_some_and(|usage| usage.is_declared_group(&id));
    let is_edited = usage
        .as_ref()
        .is_some_and(|usage| usage.is_diverged_group(&id));
    let (all, shown) = siblings(&loaded, &id);
    let (can_up, can_down) = (
        is_step_possible(&shown, &id, true),
        is_step_possible(&shown, &id, false),
    );
    let step_id = id.clone();
    let onstep = move |is_up: bool| {
        if let Some(before_id) = step(&all, &shown, &step_id, is_up) {
            place.call((step_id.clone(), GroupMove { before_id }));
        }
    };
    let plan = ready(history).unwrap_or_default();
    let chart = if group.is_income {
        "Received by month"
    } else {
        "Plan against spent"
    };
    let choices = picks(category_choices(&loaded, None));
    rsx! {
        div { class: "page catp",
            p { class: "catk",
                Link { class: "link", to: path::CATEGORIES, "All categories" }
            }
            if let Some(error) = stale {
                Stale { message: error.to_string() }
            }
            Head {
                group: group.clone(),
                month,
                totals: sums,
                has_cents,
                is_declared,
                is_edited,
                can_up,
                can_down,
                onedit: move |()| open.set(Some(Open::Edit)),
                onadd: move |()| open.set(Some(Open::NewCategory)),
                onstep,
            }
            Categories { rows: lines, is_income: group.is_income, has_cents }
            Section { title: chart,
                if plan.is_empty() {
                    p { class: "body dim", "Nothing to chart yet." }
                } else {
                    div { class: "body",
                        PlanPlot { plan }
                    }
                }
            }
            for id in [id.clone()] {
                Activity { key: "{id}-{month}", group_id: id.clone(), month, categories: choices.clone() }
            }
            match open() {
                Some(Open::Edit) => rsx! {
                    GroupEditSheet { group, groups: loaded, usage, onclose: close, ondeleted: move |()| leave.call(()) }
                },
                Some(Open::NewCategory) => rsx! {
                    NewCategorySheet { groups: loaded, group_id: Some(group.id.clone()), onclose: close }
                },
                None => rsx! {},
            }
        }
    }
}
