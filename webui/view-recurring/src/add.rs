use dioxus::prelude::*;
use fgbudget_webui_component_kit::{
    Button, Field, FormProblem, PickOption, Picker, Select, Sheet, picks, picks_after,
};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_model::{RecurringDetail, RecurringSuggestion, category_choices};
use fgbudget_webui_provider_backend::{use_api, use_write};

use crate::draft::Draft;
use crate::fields::DraftFields;

/// A new item, typed in or prefilled from a suggestion so it can be adjusted before it is
/// confirmed. A refusal is said under the form, which stays open with what was typed.
#[component]
pub(crate) fn AddSheet(from: Option<RecurringSuggestion>, onclose: EventHandler<()>) -> Element {
    let (api, write) = (use_api(), use_write());
    let today = api.clock().today;
    let suggestion_id = from.as_ref().map(|found| found.id.clone());
    let mut draft = use_signal(|| {
        from.as_ref()
            .map_or_else(|| Draft::blank(today), Draft::of_suggestion)
    });
    let payees = use_backend_resource(|backend| async move { backend.payees().await });
    let accounts = use_backend_resource(|backend| async move { backend.accounts().await });
    let groups = use_backend_resource(|backend| async move { backend.category_groups().await });
    let onedit = use_callback(move |()| write.clear());
    let save = use_callback(move |()| {
        let input = match draft.peek().input(suggestion_id.clone()) {
            Ok(input) => input,
            Err(why) => return write.refuse(why),
        };
        let backend = api.backend();
        write.submit(
            async move { backend.add_recurring(input).await },
            |made: &RecurringDetail| format!("Added {}", made.item.name),
            onclose,
        );
    });
    let payees: Vec<PickOption> = match payees.state() {
        ResourceState::Ready(payees) => payees
            .into_iter()
            .map(|payee| PickOption::new(payee.id, payee.name, ""))
            .collect(),
        _ => Vec::new(),
    };
    let accounts: Vec<(String, String)> = match accounts.state() {
        ResourceState::Ready(accounts) => accounts
            .into_iter()
            .filter(|account| !account.closed)
            .map(|account| (account.id, account.name))
            .collect(),
        _ => Vec::new(),
    };
    let categories = match groups.state() {
        ResourceState::Ready(groups) => picks(category_choices(&groups, None)),
        _ => Vec::new(),
    };
    let current = draft();
    let title = if from.is_some() {
        "Confirm as recurring"
    } else {
        "New recurring item"
    };
    rsx! {
        Sheet { title, onclose,
            DraftFields {
                draft,
                categories: picks_after("", "No category", &categories),
                date_label: "Starts",
                onedit,
                onenter: save,
                div { class: "rf2",
                    Field { label: "Payee", for_id: "rf-payee",
                        Picker {
                            id: "rf-payee",
                            label: "Payee",
                            options: picks_after("", "No payee", &payees),
                            value: current.payee_id.clone(),
                            recent_name: "payee",
                            onchange: move |id: String| {
                                onedit.call(());
                                draft.write().payee_id = id;
                            },
                        }
                    }
                    Field { label: "Account", for_id: "rf-account",
                        Select {
                            id: "rf-account",
                            label: "Account",
                            options: std::iter::once((String::new(), "No account".to_owned())).chain(accounts).collect::<Vec<_>>(),
                            value: current.account_id.clone(),
                            onchange: move |id: String| {
                                onedit.call(());
                                draft.write().account_id = id;
                            },
                        }
                    }
                }
            }
            FormProblem { text: write.problem() }
            div { class: "foot",
                Button { is_busy: write.is_busy(), onclick: move |_| save.call(()), if from.is_some() { "Confirm" } else { "Add" } }
            }
        }
    }
}
