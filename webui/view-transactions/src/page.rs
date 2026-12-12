use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{
    Button, ButtonKind, EmptyState, ErrorState, ListEnd, Skeleton, Stale, options, picks,
};
use fgbudget_webui_component_transactions::{SelectBar, TransactionList, count_line, use_editor};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource, use_paged_list};
use fgbudget_webui_model::{
    Account, Month, SortDirection, TransactionQuery, TransactionSort, category_choices,
};
use fgbudget_webui_money::amount;
use fgbudget_webui_provider_backend::use_api;

use crate::filters::{FilterRow, Filters};

/// The account a per-account page is about: its balance and what has not cleared.
#[component]
fn AccountHead(account: Account) -> Element {
    rsx! {
        section { class: "band acct", "aria-label": "{account.name}",
            div {
                div { class: "lbl", "{account.kind.label()}, " if account.on_budget { "on budget" } else { "off budget" } }
                div { class: if account.balance < 0 { "fig neg" } else { "fig" }, "{amount(account.balance)}" }
            }
            div { class: "trio",
                div {
                    span { "Cleared" }
                    "{amount(account.cleared_balance)}"
                }
                div {
                    span { "Uncleared" }
                    "{account.uncleared_count}"
                }
                div {
                    span { "Pending" }
                    "{account.pending_count}"
                }
            }
        }
    }
}

/// Every transaction, newest first, or one account's when `account_id` is set. `category_id`,
/// `needs_category` and `period` are what the filter row starts on.
#[component]
pub fn TransactionsPage(
    account_id: Option<String>,
    category_id: Option<String>,
    #[props(default)] needs_category: bool,
    #[props(default)] period: Option<(Month, Month)>,
) -> Element {
    let can_write = use_api().is_writer();
    let editor = use_editor();
    let mut ignored = use_signal(|| false);
    let mut filters = use_signal(move || Filters {
        category_id: category_id.clone().unwrap_or_default(),
        uncategorized: needs_category,
        period,
        ..Filters::default()
    });
    let mut typed = use_signal(String::new);
    let sort = use_signal(TransactionSort::default);
    let direction = use_signal(SortDirection::default);
    let pinned = account_id.clone();
    // The rows answer the query they carry, for "All matching": the controls can be ahead of them.
    let mut list = use_paged_list(
        move || TransactionQuery {
            sort: sort(),
            direction: direction(),
            ..filters().query(pinned.as_deref())
        },
        |backend, query, page| async move { backend.transactions_page(query, page).await },
    );
    let accounts = fgbudget_webui_hook_resource::use_account_directory().resource;
    let groups = use_backend_resource(|backend| async move { backend.category_groups().await });
    let accounts = match accounts.state() {
        ResourceState::Ready(accounts) => accounts,
        _ => Vec::new(),
    };
    let categories = match groups.state() {
        ResourceState::Ready(groups) => picks(category_choices(&groups, None)),
        _ => Vec::new(),
    };
    if account_id.is_none() && ignored() {
        return rsx! {
            div { class: "page",
                div { class: "tools",
                    Button { kind: ButtonKind::Quiet, onclick: move |_| ignored.set(false), "Back to transactions" }
                }
                crate::ignored::IgnoredList {}
            }
        };
    }
    let account = account_id
        .as_ref()
        .and_then(|id| accounts.iter().find(|account| account.id == *id).cloned());
    let credit = account
        .as_ref()
        .filter(|account| {
            !account.closed && account.kind == fgbudget_webui_model::AccountKind::Credit
        })
        .map(|account| account.id.clone());
    let stale = list.reload_error();
    let add_to = account_id.clone();
    rsx! {
        div { class: "page",
            if let Some(account) = account {
                AccountHead { account }
            }
            if let Some(credit_id) = credit.filter(|_| can_write) {
                div { class: "tools",
                    Button { kind: ButtonKind::Quiet, icon: Icon::Swap, onclick: move |_| editor.payment(credit_id.clone()), "Record payment" }
                }
            }
            FilterRow {
                filters,
                typed,
                accounts: options(accounts.iter().map(|account| (account.id.clone(), account.name.clone()))),
                categories: categories.clone(),
                is_pinned: account_id.is_some(),
            }
            crate::sort::SortControls { sort, direction }
            if account_id.is_none() {
                div { class: "tools",
                    Button { kind: ButtonKind::Quiet, onclick: move |_| ignored.set(true), "Ignored transactions" }
                }
            }
            if let Some(error) = stale {
                Stale { message: error.to_string() }
            }
            match list.state() {
                ResourceState::Loading => rsx! {
                    Skeleton { rows: 8 }
                },
                ResourceState::Failed(error) => rsx! {
                    ErrorState { message: error.to_string(), onretry: move |()| list.restart() }
                },
                ResourceState::Ready((_, page)) if page.items.is_empty() => rsx! {
                    if filters().is_active() {
                        EmptyState { icon: Icon::Search, title: "Nothing matches", text: "Try fewer filters.",
                            Button { kind: ButtonKind::Quiet, onclick: move |_| { typed.set(String::new()); filters.set(Filters::default()); }, "Clear filters" }
                        }
                    } else {
                        EmptyState { icon: Icon::List, title: "No transactions yet", text: "Add one, or link a bank on Accounts.",
                            if can_write {
                                Button { icon: Icon::Plus, onclick: move |_| editor.add(add_to.clone()), "Add transaction" }
                            }
                        }
                    }
                },
                ResourceState::Ready((shown, page)) => rsx! {
                    SelectBar {
                        transactions: page.items.clone(),
                        query: shown.clone(),
                        has_more: page.has_more,
                        categories: categories.clone(),
                    }
                    div { class: "txs",
                        // A wide screen lays each row out in columns; these name them.
                        div { class: "txh", "aria-hidden": "true",
                            span { "Payee" }
                            span { "Category" }
                            span { "Account" }
                            span { class: "n", "Amount" }
                        }
                        TransactionList { transactions: page.items.clone(), sort: shown.sort }
                    }
                    div { class: "count",
                        span { id: "tx-count", role: "status",
                            if page.has_more && (shown.sort != TransactionSort::Date || shown.direction != SortDirection::Desc) {
                                "{page.items.len()} transactions shown"
                            } else {
                                "{count_line(page.items.len(), page.has_more)}"
                            }
                        }
                        if page.has_more {
                            ListEnd { count: "tx-count", shown: page.items.len(), is_busy: list.is_reading(), onmore: move |()| list.more() }
                        }
                    }
                },
            }
        }
    }
}
