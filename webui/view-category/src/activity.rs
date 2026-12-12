use dioxus::prelude::*;
use fgbudget_webui_component_kit::{
    ListEnd, Options, Picker, Picks, Section, Segmented, Select, Skeleton, Toolbar, options,
    picks_after,
};
use fgbudget_webui_component_transactions::{
    Period, SelectBar, SelectToggle, count_line, total_line, use_selection,
};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource, use_paged_list};
use fgbudget_webui_model::Month;
use fgbudget_webui_sitemap::path;

use crate::ledger::Ledger;
use crate::period::query;
use crate::side::TopPayees;

/// The category's transactions for a period, narrowed by payee and account, with their
/// total, and the payees most of it went to. The rows are the Transactions page's own.
#[component]
pub(crate) fn Activity(
    category_id: String,
    month: Month,
    payees: Picks,
    accounts: Options,
    categories: Picks,
    history: Element,
    children: Element,
) -> Element {
    let can_write = fgbudget_webui_provider_backend::use_api().is_writer();
    let mut period = use_signal(Period::default);
    let mut payee_id = use_signal(String::new);
    let mut account_id = use_signal(String::new);
    let asked = {
        let id = category_id.clone();
        move || query(&id, period(), month, &payee_id(), &account_id())
    };
    let for_total = asked.clone();
    let mut list = use_paged_list(asked, |backend, query, page| async move {
        backend.transactions_page(query, page).await
    });
    let total = use_backend_resource(move |backend| {
        let query = for_total();
        async move { backend.transaction_summary(query).await }
    });
    let top_id = category_id.clone();
    let top = use_backend_resource(move |backend| {
        let (id, (from, to)) = (top_id.clone(), period().range(month));
        async move { backend.category_top_payees(&id, from, to).await }
    });
    let total = match total.state() {
        ResourceState::Ready(summary) => total_line(summary),
        _ => String::new(),
    };
    let top = match top.state() {
        ResourceState::Ready(top) => top,
        _ => Vec::new(),
    };
    let selection = use_selection();
    rsx! {
        div { class: "category-columns",
            div { class: "category-register",
                Section { title: "Transactions", total,
                    Toolbar {
                        label: "Period",
                        actions: rsx! {
                            if can_write { SelectToggle { selection } }
                        },
                        Segmented {
                            label: "Period",
                            options: options(Period::ALL.map(|period| (period.key(), period.label()))),
                            value: period().key(),
                            onchange: move |key: String| period.set(Period::from_key(&key)),
                        }
                        Picker {
                            id: "category-payee",
                            label: "Payee",
                            options: picks_after("", "Any payee", &payees),
                            value: payee_id(),
                            recent_name: "payee",
                            onchange: move |chosen| payee_id.set(chosen),
                        }
                        Select {
                            id: "category-account",
                            label: "Account",
                            options: std::iter::once((String::new(), "Any account".to_owned())).chain(accounts).collect::<Options>(),
                            value: account_id(),
                            onchange: move |chosen| account_id.set(chosen),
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
                            p { class: "body dim", id: "category-empty", "No transactions in this period." }
                        },
                        ResourceState::Ready((shown, page)) => rsx! {
                            if can_write { SelectBar {
                                transactions: page.items.clone(),
                                query: shown.clone(),
                                has_more: page.has_more,
                                categories: categories.clone(),
                            } }
                            Ledger { transactions: page.items.clone(), category_id: category_id.clone() }
                            // Once the list has paged its count stays, so the last step is said too.
                            if page.has_more || list.is_paged() {
                                div { class: "count",
                                    span { id: "category-count", role: "status", "{count_line(page.items.len(), page.has_more)}" }
                                    if page.has_more {
                                        ListEnd { count: "category-count", shown: page.items.len(), is_busy: list.is_reading(), onmore: move |()| list.more() }
                                    }
                                }
                            }
                        },
                    }
                    div { class: "count",
                        Link { class: "link", to: path::transactions_in(&category_id), "View all in Transactions" }
                    }
                }
            }
            aside { class: "category-support", "aria-label": "Category history and details",
                {history}
                TopPayees {
                    payees: top,
                    chosen: payee_id(),
                    onpick: move |id: String| payee_id.set(if payee_id() == id { String::new() } else { id }),
                }
                {children}
            }
        }
    }
}
