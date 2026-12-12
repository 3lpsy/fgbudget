use dioxus::prelude::*;
use fgbudget_webui_component_kit::{
    ErrorState, NumberPad, PadAmount, Segmented, Sheet, Skeleton, options,
};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_model::Transaction;
use fgbudget_webui_money::amount;
use fgbudget_webui_provider_backend::{use_api, use_write};

use super::edit::EditActions;
use crate::draft::{Draft, Flow};
use crate::editor::Target;
use crate::fields::{Choices, FormRows};
use crate::merge::use_merger;
use crate::rebase::save_edit;
use crate::splits::SplitEditor;
use crate::suggest::use_suggesting_provider;

/// The sheet that adds or edits one transaction: the amount on the number pad, then who,
/// what for, which account and when. Split and delete live here too.
#[component]
pub(crate) fn TransactionSheet(target: Target, onclose: EventHandler<()>) -> Element {
    let api = use_api();
    let today = api.clock().today;
    let mut draft = use_signal(|| match &target {
        Target::New { account_id } => Draft::new(today, account_id.clone()),
        Target::Edit(transaction) => Draft::from_transaction(transaction),
        Target::Payment { credit_id } => Draft::payment(today, credit_id.clone()),
    });
    let (write, merger) = (use_write(), use_merger());
    let suggesting = use_suggesting_provider(target.saved());
    let mut marking = use_signal(|| false);
    let is_payment = matches!(target, Target::Payment { .. });
    let groups = use_backend_resource(|backend| async move { backend.category_groups().await });
    let accounts = fgbudget_webui_hook_resource::use_account_directory().resource;
    let payees = use_backend_resource(|backend| async move { backend.payees().await });
    let month =
        use_backend_resource(
            move |backend| async move { backend.budget_month(today.month()).await },
        );
    // The sheet opens at once; the form waits for what it chooses from, so nothing is saved
    // against an account that had not loaded yet.
    let title = if draft.peek().id.is_some() {
        "Edit transaction"
    } else if is_payment {
        "Credit payment"
    } else {
        "Add transaction"
    };
    let (groups, accounts) = match (groups.state(), accounts.state()) {
        (ResourceState::Ready(groups), ResourceState::Ready(accounts)) => (groups, accounts),
        (ResourceState::Failed(error), _) | (_, ResourceState::Failed(error)) => {
            let (mut groups, mut accounts) = (groups, accounts);
            return rsx! {
                Sheet { title, onclose,
                    ErrorState {
                        message: error.to_string(),
                        onretry: move |()| {
                            groups.restart();
                            accounts.restart();
                        },
                    }
                }
            };
        }
        _ => {
            return rsx! {
                Sheet { title, onclose, Skeleton { rows: 5 } }
            };
        }
    };
    let payees = match payees.state() {
        ResourceState::Ready(payees) => payees.into_iter().map(|payee| payee.name).collect(),
        _ => Vec::new(),
    };
    let month = match month.state() {
        ResourceState::Ready(month) => Some(month),
        _ => None,
    };
    let choices = Choices::of(&groups, &accounts, payees, month.as_ref());
    let default_account = accounts
        .iter()
        .find(|account| account.on_budget)
        .map(|account| account.id.clone())
        .unwrap_or_default();
    let current = draft();
    let is_edit = current.id.is_some();
    let budget_side = |id: &str| accounts.iter().find(|a| a.id == id).map(|a| a.on_budget);
    let cross_payment = is_payment
        && budget_side(&current.account_id)
            .zip(budget_side(&current.to_account_id))
            .is_some_and(|(a, b)| a != b);
    let fallback = Some(default_account.clone()).filter(|id| !id.is_empty());
    let payment_accounts = accounts.clone();
    let opened = target.saved();
    let save = move |()| {
        let form = draft.peek().clone();
        let input = if is_payment {
            form.payment_input(&payment_accounts)
        } else {
            form.to_input(fallback.as_deref())
        };
        match input {
            Err(why) => write.refuse(why),
            Ok(input) => {
                let backend = api.backend();
                let (opened, fallback) = (opened.clone(), fallback.clone());
                let verb = if opened.is_some() { "Saved" } else { "Added" };
                write.submit(
                    async move {
                        match opened {
                            Some(opened) => save_edit(backend, form, opened, fallback).await,
                            None => backend.create_transaction(input).await,
                        }
                    },
                    move |saved: &Transaction| format!("{verb} {}", amount(saved.amount)),
                    onclose,
                );
            }
        }
    };
    // Merge with on an edited form: what was typed is saved, then the candidates open on it.
    let kept = Some(default_account.clone()).filter(|id| !id.is_empty());
    let reopened = target.saved();
    let save_then_merge = move |()| {
        let form = draft.peek().clone();
        match (reopened.clone(), form.to_input(kept.as_deref())) {
            (Some(opened), Ok(_)) => {
                let backend = api.backend();
                write.submit(
                    save_edit(backend, form, opened, kept.clone()),
                    move |saved: &Transaction| {
                        merger.offer(saved.clone());
                        format!("Saved {}", amount(saved.amount))
                    },
                    onclose,
                );
            }
            (_, Err(why)) => write.refuse(why),
            (None, _) => {}
        }
    };
    if marking()
        && let Target::Edit(transaction) = &target
    {
        return rsx! {
            Sheet { title: "Mark as transfer", onclose,
                crate::transfer::TransferForm { transaction: (**transaction).clone(), is_credit: transaction.is_credit_payment_suggestion(&accounts),
                    ondone: onclose, cancel_label: "Back to transaction", oncancel: move |()| marking.set(false) }
            }
        };
    }
    rsx! {
        Sheet {
            title,
            onclose,
            head: rsx! {
                if is_payment {
                    h2 { "Credit payment" }
                } else {
                Segmented {
                    label: "Kind",
                    options: options([("expense", "Expense"), ("income", "Income"), ("transfer", "Transfer")]),
                    value: current.flow.key(),
                    onchange: move |key: String| {
                        let mut form = draft.write();
                        form.flow = Flow::from_key(&key);
                        // A category of the other kind would be counted on the wrong side.
                        form.category_id.clear();
                        form.splits.clear();
                    },
                }
                }
            },
            // Alt+S from anywhere in the form asks for a category, as the sparkle button does.
            div { class: "sugkeys", onkeydown: move |event| suggesting.on_key(&event, api, draft),
                PadAmount {
                    text: current.pad.text(),
                    is_negative: current.flow != Flow::Income && !current.is_receiving,
                    onkey: move |key| draft.write().pad.press(key),
                }
                FormRows { draft, choices: choices.clone(), default_account, is_payment }
                if cross_payment {
                    crate::transfer::BoundaryCategory { id: "payment-category".to_owned(), value: current.category_id.clone(),
                        onchange: move |id| draft.write().category_id = id }
                }
                if current.is_split() {
                    SplitEditor { draft, categories: choices.categories(current.flow) }
                }
                if !write.problem().is_empty() {
                    p { class: "hint warn", role: "alert", id: "tx-problem", "{write.problem()}" }
                }
                if is_payment {
                    NumberPad { onkey: move |key| draft.write().pad.press(key),
                        save_label: "Record payment", is_saving: write.is_busy(), onsave: save }
                } else {
                NumberPad {
                    onkey: move |key| draft.write().pad.press(key),
                    save_label: if is_edit { "Save" } else { "Add" },
                    is_saving: write.is_busy(),
                    onsave: save,
                    side_label: if current.is_split() { "One" } else { "Split" },
                    onside: move |()| {
                        let mut form = draft.write();
                        if form.is_split() { form.end_split() } else { form.start_split() }
                    },
                    onsign: move |()| {
                        let mut form = draft.write();
                        form.flow = if form.flow == Flow::Income { Flow::Expense } else { Flow::Income };
                        form.category_id.clear();
                        form.splits.clear();
                    },
                }
                }
            }
            if let Target::Edit(transaction) = &target {
                EditActions {
                    transaction: (**transaction).clone(),
                    accounts: accounts.clone(),
                    is_edited: current != Draft::from_transaction(transaction),
                    write,
                    onmark: move |()| marking.set(true),
                    onsavemerge: save_then_merge,
                    onclose,
                }
            }
        }
    }
}
