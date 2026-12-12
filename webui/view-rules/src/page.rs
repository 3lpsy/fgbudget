use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};
use fgbudget_webui_component_kit::{
    Button, ButtonKind, EmptyState, ErrorState, ListCount, PickOption, Section, Skeleton, Stale,
    Tag, TextInput, Toolbar, options, picks,
};
use fgbudget_webui_hook_resource::{
    ResourceState, use_backend_resource, use_paged_list, use_search,
};
use fgbudget_webui_model::{Rule, category_choices};
use fgbudget_webui_provider_backend::use_api;

use crate::editor::RuleSheet;
use crate::list::count_line;
use crate::parts::Choices;

/// `/rules`. The list grows a step at a time and the search is answered by the server.
#[component]
pub fn RulesPage() -> Element {
    let can_write = use_api().is_writer();
    let about = use_backend_resource(|backend| async move { backend.about().await });
    let recurring_on = matches!(about.state(),ResourceState::Ready(a) if a.features.recurring);
    let search = use_search();
    let mut rules = use_paged_list(
        move || search.search.cloned(),
        |backend, search, page| async move { backend.rules_page(&search, page).await },
    );
    let accounts = use_backend_resource(|backend| async move { backend.accounts().await });
    let groups = use_backend_resource(|backend| async move { backend.category_groups().await });
    let payees = use_backend_resource(|backend| async move { backend.payees().await });
    // `Some(None)` is a new rule, `Some(Some(rule))` an edit.
    let mut open = use_signal(|| None::<Option<Rule>>);
    let stale = rules.reload_error();
    let (answered, listing) = match rules.state() {
        ResourceState::Loading => {
            return rsx! {
                Skeleton { rows: 5 }
            };
        }
        ResourceState::Failed(error) => {
            return rsx! {
                ErrorState { message: error.to_string(), onretry: move |()| rules.restart() }
            };
        }
        ResourceState::Ready(ready) => ready,
    };
    let choices = Choices {
        schedules: Vec::new(),
        accounts: match accounts.state() {
            ResourceState::Ready(accounts) => options(
                accounts
                    .into_iter()
                    .map(|account| (account.id, account.name)),
            ),
            _ => Vec::new(),
        },
        transfer_accounts: match accounts.state() {
            ResourceState::Ready(accounts) => options(
                accounts
                    .into_iter()
                    .filter(|account| !account.closed)
                    .map(|account| (account.id, account.name)),
            ),
            _ => Vec::new(),
        },
        categories: match groups.state() {
            ResourceState::Ready(groups) => picks(category_choices(&groups, None)),
            _ => Vec::new(),
        },
        payees: match payees.state() {
            ResourceState::Ready(payees) => {
                let named = payees.into_iter();
                named
                    .map(|payee| PickOption::new(payee.id, payee.name, ""))
                    .collect()
            }
            _ => Vec::new(),
        },
    };
    let shown = listing.items.len();
    let line = count_line(shown, listing.has_more);
    rsx! {
        div { class: "rules",
            if let Some(error) = stale {
                Stale { message: error.to_string() }
            }
            Toolbar {
                label: "Rules",
                search: rsx! {
                    TextInput {
                        id: "rule-search",
                        kind: "search",
                        value: search.typed.cloned(),
                        placeholder: "Search rules",
                        icon: Icon::Search,
                        label: "Search rules",
                        oninput: search.oninput,
                    }
                },
                actions: rsx! {
                    if can_write {
                        Button { icon: Icon::Plus, onclick: move |_| open.set(Some(None)), "New rule" }
                    }
                },
            }
            if shown == 0 && answered.is_empty() {
                EmptyState {
                    icon: Icon::Bolt,
                    title: "No rules yet",
                    text: "A rule files transactions for you as they arrive. \"Always\" in the inbox makes one too.",
                }
            } else if shown == 0 {
                EmptyState { icon: Icon::Search, title: "Nothing matches", text: "No rule says that.",
                    Button {
                        kind: ButtonKind::Quiet,
                        onclick: move |_| {
                            search.clear();

                        },
                        "Clear search"
                    }
                }
            } else {
                Section { title: "Rules",
                    // A wide screen lays each rule out in columns; these name them.
                    div { class: "rwh", "aria-hidden": "true",
                        span { "When" }
                        span { "Then" }
                        span {}
                    }
                    for rule in listing.items {
                        RuleRow {key:"{rule.id}", rule, recurring_on, can_write, onedit:move |rule|open.set(Some(Some(rule)))}
                    }
                }
                ListCount { id: "rule-count", line, shown, has_more: listing.has_more, is_busy: rules.is_reading(), onmore: move |()| rules.more() }
            }
        }
        if let Some(rule) = open() {
            RuleSheet { rule, choices, recurring_on, onclose: move |()| open.set(None) }
        }
    }
}

#[component]
fn RuleRow(rule: Rule, recurring_on: bool, can_write: bool, onedit: EventHandler<Rule>) -> Element {
    let needs_recurring = rule.recurring_id.is_some()
        || rule
            .actions
            .iter()
            .any(|action| action.field == fgbudget_webui_model::ActionField::LinkRecurring);
    let recurring_off = needs_recurring && !recurring_on;
    let editable = rule.editable && can_write && !recurring_off;
    rsx! {
        button {
            class: "rw", r#type:"button", disabled: !editable,
            onclick:move |_|onedit.call(rule.clone()),
            span { class:"p trunc", "{rule.summary}" }
            span { class:"r",
                if recurring_off { Tag { "Recurring off" } }
                else if editable { Glyph {icon:Icon::Right,size:IconSize::Small} }
                else if !rule.editable { Tag { "Edit in Actual" } }
            }
            span { class:"c trunc", "{rule.outcome}" }
            for problem in rule.problems.clone() {
                span { key: "{problem}", class: "c warn", "{problem}" }
            }
        }
    }
}
