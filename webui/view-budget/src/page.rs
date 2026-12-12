use dioxus::prelude::*;
use fgbudget_webui_component_categories::{
    CategoryEditSheet, GroupEditSheet, NewCategorySheet, NewGroupSheet,
};
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{Button, ButtonKind, Chip, EmptyState, Picks, Toolbar, picks};
use fgbudget_webui_hook_resource::{Loaded, ResourceState, use_backend_resource};
use fgbudget_webui_model::BudgetMonth;
use fgbudget_webui_provider_backend::use_api;
use fgbudget_webui_sitemap::path;

use crate::allocation::AllocationSheet;
use crate::band::Band;
use crate::category_sheet::CategorySheet;
use crate::goal::{BreakdownSheet, GoalSheet};
use crate::logic::{Open, cell, figure_width, hidden_count, is_untouched, shown_groups};
use crate::move_sheet::MoveSheet;
use crate::rail::Rail;
use crate::table::{Editing, GroupRows, Head};
use crate::uncategorized::{ReceivedUnfiled, UncategorizedRow};

/// `/`: the month the top line's switcher shows.
#[component]
pub fn BudgetPage() -> Element {
    let api = use_api();
    let month = use_backend_resource(move |backend| {
        let shown = api.month();
        async move { backend.budget_month(shown).await }
    });
    rsx! {
        Loaded { resource: month, rows: 10, ready: move |month: BudgetMonth| rsx! { Month { month } } }
    }
}

fn category_options(month: &BudgetMonth) -> Picks {
    let shown = month.groups.iter().filter(|group| !group.hidden);
    picks(shown.flat_map(|group| {
        let listed = group.categories.iter().filter(|category| !category.hidden);
        listed.map(|category| {
            (
                group.name.clone(),
                category.id.clone(),
                category.name.clone(),
            )
        })
    }))
}

#[component]
fn Month(month: BudgetMonth) -> Element {
    let can_write = use_api().is_writer();
    let mut open = use_signal(|| None::<Open>);
    let editing: Editing = use_signal(|| None);
    let mut collapsed = use_signal(Vec::<String>::new);
    let mut show_hidden = use_signal(|| false);
    // The shared category sheets work on the whole list and on what each category is used for.
    let listed = use_backend_resource(|backend| async move { backend.category_groups().await });
    let shown_month = month.month;
    let used =
        use_backend_resource(
            move |backend| async move { backend.category_usage(shown_month).await },
        );
    let all_groups = match listed.state() {
        ResourceState::Ready(groups) => groups,
        _ => Vec::new(),
    };
    let usage = match used.state() {
        ResourceState::Ready(usage) => Some(usage),
        _ => None,
    };
    let groups = shown_groups(&month, show_hidden());
    let hidden = hidden_count(&month);
    let has_cents = month.is_with_cents();
    let toggle = move |id: String| {
        let mut list = collapsed.write();
        match list.iter().position(|held| *held == id) {
            Some(index) => {
                list.remove(index);
            }
            None => list.push(id),
        }
    };
    rsx! {
        div { class: "withrail",
            div {
                Band { month: month.clone(), open }
                Toolbar {
                    label: "Budget table",
                    actions: rsx! {
                        if can_write && !groups.is_empty() {
                            Button { kind: ButtonKind::Quiet, icon: Icon::Target, onclick: move |_| open.set(Some(Open::Goal)), "Savings goal" }
                        }
                        Button { kind: ButtonKind::Quiet, icon: Icon::Chart, onclick: move |_| open.set(Some(Open::Allocation)), "Breakdown" }
                        if can_write && !groups.is_empty() {
                            Button { kind: ButtonKind::Quiet, icon: Icon::Plus, onclick: move |_| open.set(Some(Open::NewGroup)), "Add group" }
                        }
                    },
                    if hidden > 0 {
                        Chip { is_on: show_hidden(), onclick: move |_| show_hidden.set(!show_hidden()), "Show hidden ({hidden})" }
                    }
                }
                if groups.is_empty() {
                    EmptyState {
                        icon: Icon::Budget,
                        title: "Set up your budget",
                        text: "Add the accounts your money is in, then groups of categories, and give each category some of that money.",
                        if can_write {
                            Link { class: "btn", to: path::ACCOUNTS, "Add an account" }
                            Button { kind: ButtonKind::Quiet, icon: Icon::Plus, onclick: move |_| open.set(Some(Open::NewGroup)), "Add group" }
                        }
                    }
                } else {
                    if is_untouched(&month) {
                        p { class: "body dim", id: "budget-start",
                            "Nothing to budget yet. Money shows here once an account holds some or income is recorded. "
                            Link { class: "link", to: path::ACCOUNTS, "Go to Accounts" }
                        }
                    }
                    div { class: figure_width(&month), role: "table", "aria-label": "Budget for {month.month.title()}",
                        Head { previous: month.month.previous() }
                        div { class: "tg income", role: "row",
                            span { class: "nm", role: "rowheader",
                                "{month.income.name}"
                                ReceivedUnfiled { month: month.clone() }
                            }
                            span { class: "tf",
                                span { class: "n", role: "cell" }
                                span { class: "n", role: "cell" }
                                span { class: "n", role: "cell", "{cell(month.income.received, has_cents)}" }
                                span { class: "n hist", role: "cell" }
                                span { class: "n hist", role: "cell" }
                            }
                        }
                        for group in groups {
                            GroupRows {
                                key: "{group.id}",
                                is_collapsed: collapsed().contains(&group.id),
                                group,
                                month: month.clone(),
                                ontoggle: toggle,
                                open,
                                editing,
                            }
                        }
                        if month.uncategorized.is_shown() {
                            UncategorizedRow { month: month.clone() }
                        }
                    }
                }
            }
            Rail { categories: category_options(&month) }
        }
        match open() {
            Some(Open::Category(id)) => rsx! {
                if let Some(category) = month.category(&id) {
                    CategorySheet { key: "{id}", category: category.clone(), month: month.clone(), open }
                }
            },
            Some(Open::EditCategory(id)) => rsx! {
                if let Some(category) = all_groups.iter().flat_map(|group| &group.categories).find(|one| one.id == id) {
                    CategoryEditSheet {
                        category: category.clone(),
                        groups: all_groups.clone(),
                        used: usage.as_ref().and_then(|usage| usage.of(&id).cloned()),
                        onclose: move |()| open.set(None),
                        ondeleted: move |()| open.set(None),
                    }
                }
            },
            Some(Open::Group(id)) => rsx! {
                if let Some(group) = all_groups.iter().find(|group| group.id == id) {
                    GroupEditSheet {
                        key: "{id}",
                        group: group.clone(),
                        groups: all_groups.clone(),
                        usage: usage.clone(),
                        onclose: move |()| open.set(None),
                        onadd: move |()| open.set(Some(Open::NewCategory(id.clone()))),
                    }
                }
            },
            Some(Open::NewCategory(id)) => rsx! {
                NewCategorySheet { groups: all_groups.clone(), group_id: Some(id), onclose: move |()| open.set(None) }
            },
            Some(Open::Move { from, to, amount }) => rsx! {
                MoveSheet { month: month.clone(), from, to, amount, onclose: move |()| open.set(None) }
            },
            Some(Open::Goal) => rsx! {
                GoalSheet { month: month.clone(), onclose: move |()| open.set(None) }
            },
            Some(Open::NewGroup) => rsx! {
                NewGroupSheet { onclose: move |()| open.set(None) }
            },
            Some(Open::Allocation) => rsx! {
                AllocationSheet { month: month.clone(), onclose: move |()| open.set(None) }
            },
            Some(Open::Breakdown) => rsx! {
                BreakdownSheet { month: month.clone(), onclose: move |()| open.set(None) }
            },
            None => rsx! {},
        }
    }
}
