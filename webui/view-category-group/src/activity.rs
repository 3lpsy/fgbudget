use dioxus::prelude::*;
use fgbudget_webui_component_kit::{
    ListEnd, Picks, Section, Segmented, Skeleton, Toolbar, options,
};
use fgbudget_webui_component_transactions::{
    Period, SelectBar, SelectToggle, TransactionList, count_line, total_line, use_selection,
};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource, use_paged_list};
use fgbudget_webui_model::Month;

use crate::period::query;

/// The group's transactions for a period with their total. The rows and the selection bar
/// are the Transactions page's own.
#[component]
pub(crate) fn Activity(group_id: String, month: Month, categories: Picks) -> Element {
    let mut period = use_signal(Period::default);
    let asked = {
        let id = group_id.clone();
        move || query(&id, period(), month)
    };
    let for_total = asked.clone();
    let mut list = use_paged_list(asked, |backend, query, page| async move {
        backend.transactions_page(query, page).await
    });
    let total = use_backend_resource(move |backend| {
        let query = for_total();
        async move { backend.transaction_summary(query).await }
    });
    let total = match total.state() {
        ResourceState::Ready(summary) => total_line(summary),
        _ => String::new(),
    };
    let selection = use_selection();
    rsx! {
        Section { title: "Transactions", total,
            Toolbar {
                label: "Period",
                actions: rsx! {
                    SelectToggle { selection }
                },
                Segmented {
                    label: "Period",
                    options: options(Period::ALL.map(|period| (period.key(), period.label()))),
                    value: period().key(),
                    onchange: move |key: String| period.set(Period::from_key(&key)),
                }
            }
            match list.state() {
                ResourceState::Loading => rsx! {
                    Skeleton { rows: 5 }
                },
                ResourceState::Failed(error) => rsx! {
                    p { class: "body dim", role: "alert",
                        "Could not load. {error} "
                        button { class: "link", r#type: "button", onclick: move |_| list.restart(), "Try again" }
                    }
                },
                ResourceState::Ready((_, page)) if page.items.is_empty() => rsx! {
                    p { class: "body dim", id: "cgroup-empty", "No transactions in this period." }
                },
                ResourceState::Ready((shown, page)) => rsx! {
                    SelectBar {
                        transactions: page.items.clone(),
                        query: shown.clone(),
                        has_more: page.has_more,
                        categories: categories.clone(),
                    }
                    div { class: "txs", id: "cgroup-transactions",
                        TransactionList { transactions: page.items.clone() }
                    }
                    // Once the list has paged its count stays, so the last step is said too.
                    if page.has_more || list.is_paged() {
                        div { class: "count",
                            span { id: "cgroup-count", role: "status", "{count_line(page.items.len(), page.has_more)}" }
                            if page.has_more {
                                ListEnd { count: "cgroup-count", shown: page.items.len(), is_busy: list.is_reading(), onmore: move |()| list.more() }
                            }
                        }
                    }
                },
            }
        }
    }
}
