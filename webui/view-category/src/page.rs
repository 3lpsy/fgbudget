use dioxus::prelude::*;
use fgbudget_webui_component_categories::{CategoryEditSheet, GroupGoalSheet};
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{
    EmptyState, ErrorState, PickOption, Section, Skeleton, Stale, options,
};
use fgbudget_webui_component_plots::PlanPlot;
use fgbudget_webui_component_recurring::RecurringCommitmentBlock;
use fgbudget_webui_hook_resource::{BackendResource, ResourceState, use_backend_resource};
use fgbudget_webui_model::{ActionField, Rule};
use fgbudget_webui_provider_backend::use_api;
use fgbudget_webui_sitemap::path;

use crate::activity::Activity;
use crate::head::Head;
use crate::side::FilingRules;

/// The sheet open over the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Open {
    Edit,
    Goal,
}

/// What a resource has, once it has it.
fn ready<T: Clone>(resource: BackendResource<T>) -> Option<T> {
    match resource.state() {
        ResourceState::Ready(value) => Some(value),
        _ => None,
    }
}

/// The rules with an action that sets this category.
fn filing(rules: Vec<Rule>, category_id: &str) -> Vec<Rule> {
    let files = |rule: &Rule| {
        let mut actions = rule.actions.iter();
        actions.any(|action| action.field == ActionField::Category && action.value == category_id)
    };
    rules.into_iter().filter(files).collect()
}

/// `/categories/:id`. The month shown is the budget's, so the switcher here and the one on
/// the budget move together.
#[component]
pub fn CategoryPage(id: String) -> Element {
    let api = use_api();
    let month = api.month();
    let mut groups = use_backend_resource(|backend| async move { backend.category_groups().await });
    // Each fetch reads the month itself, so the switcher here fetches the month it shows.
    let figures = use_backend_resource(move |backend| {
        let month = api.month();
        async move { backend.budget_month(month).await }
    });
    let usage = use_backend_resource(move |backend| {
        let month = api.month();
        async move { backend.category_usage(month).await }
    });
    let history_id = id.clone();
    let history = use_backend_resource(move |backend| {
        let (id, month) = (history_id.clone(), api.month());
        async move { backend.category_history(&id, month.plus(-11), month).await }
    });
    let rules = use_backend_resource(|backend| async move { backend.rules().await });
    let payees = use_backend_resource(|backend| async move { backend.payees().await });
    let accounts = use_backend_resource(|backend| async move { backend.accounts().await });
    let mut open = use_signal(|| None::<Open>);
    let close = use_callback(move |()| open.set(None));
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
    let found = loaded.iter().find_map(|group| {
        let mut all = group.categories.iter();
        let category = all.find(|category| category.id == id)?;
        Some((group.clone(), category.clone()))
    });
    let Some((group, category)) = found else {
        return rsx! {
            div { class: "page",
                EmptyState { icon: Icon::Search, title: "No such category", text: "It may have been deleted or merged into another.",
                    Link { class: "btn", to: path::CATEGORIES, "All categories" }
                }
            }
        };
    };
    let (month_figures, usage) = (ready(figures), ready(usage));
    let used = usage.as_ref().and_then(|usage| usage.of(&id).cloned());
    let goal = month_figures.as_ref().and_then(|month| month.goal.clone());
    let budgeted = month_figures
        .as_ref()
        .and_then(|month| month.category(&id).map(|category| category.budgeted));
    let payees = ready(payees).unwrap_or_default();
    let payees: Vec<PickOption> = payees
        .into_iter()
        .map(|payee| PickOption::new(payee.id, payee.name, ""))
        .collect();
    let accounts = ready(accounts).unwrap_or_default();
    let accounts = options(
        accounts
            .into_iter()
            .map(|account| (account.id, account.name)),
    );
    let plan = ready(history).unwrap_or_default();
    let chart = if group.is_income {
        "Received by month"
    } else {
        "Plan against spent"
    };
    rsx! {
        div { class: "page catp",
            p { class: "catk",
                Link { class: "link", to: path::CATEGORIES, "All categories" }
            }
            if let Some(error) = stale {
                Stale { message: error.to_string() }
            }
            Head {
                category: category.clone(),
                group: group.clone(),
                month,
                figures: month_figures,
                used: used.clone(),
                onedit: move |()| open.set(Some(Open::Edit)),
                ongoal: move |()| open.set(Some(Open::Goal)),
            }
            Activity {
                key: "{id}-{month}",
                category_id: id.clone(), month,
                payees, accounts,
                categories: fgbudget_webui_component_kit::picks(fgbudget_webui_model::category_choices(&loaded, None)),
                history: rsx! {
                    Section { title: chart,
                        if plan.is_empty() {
                            p { class: "body dim", "Nothing to chart yet." }
                        } else {
                            div { class: "body", PlanPlot { plan } }
                        }
                    }
                },
                if let Some(budgeted) = budgeted.filter(|_| !group.is_income) {
                    RecurringCommitmentBlock { key: "{month}", category_id: id.clone(), month, budgeted }
                }
                FilingRules { rules: filing(ready(rules).unwrap_or_default(), &id) }
            }
            match open() {
                Some(Open::Edit) => rsx! {
                    CategoryEditSheet { category, groups: loaded, used, onclose: close, ondeleted: close }
                },
                Some(Open::Goal) => rsx! {
                    GroupGoalSheet { group_id: group.id.clone(), group_name: group.name.clone(), goal, onclose: close }
                },
                None => rsx! {},
            }
        }
    }
}
