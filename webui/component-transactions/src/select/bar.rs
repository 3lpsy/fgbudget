use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Button, ButtonKind, Picker, Picks, TextInput, picks_after};
use fgbudget_webui_model::{BulkAction, BulkDone, BulkInput, Transaction, TransactionQuery};
use fgbudget_webui_provider_backend::{use_api, use_write};

use super::always::AlwaysOffer;
use super::apply::{Always, NO_CATEGORY, always_after, count_line, done_toast, is_transfer_pair};
use super::state::use_selection;
use crate::merge::{linked_toast, merged_toast};
use crate::suggest::{ReviewRow, SUGGEST_MOST, SuggestMany, SuggestReview, use_can_suggest};

/// What the bar asks before an action that needs more than a press.
#[derive(Clone, Copy, PartialEq)]
enum Ask {
    Nothing,
    Payee,
    Delete,
}

/// Over a list: Select turns a press on a row into a selection, as does a hold on a row or
/// a press with Ctrl, Cmd or Shift. One action then changes every selected row in one
/// write, exactly two rows can be merged, or linked when they are the two sides of one
/// transfer, and the model can be asked about up to twenty. A refusal is said in the bar.
#[component]
pub fn SelectBar(
    transactions: Vec<Transaction>,
    query: TransactionQuery,
    has_more: bool,
    categories: Picks,
) -> Element {
    let (api, selection, write) = (use_api(), use_selection(), use_write());
    let can_write = api.is_writer();
    use_hook(move || selection.set_listed(can_write));
    use_drop(move || selection.set_listed(false));
    let mut ask = use_signal(|| Ask::Nothing);
    let mut payee = use_signal(String::new);
    let mut always = use_signal(|| None::<Always>);
    // Leaving the selecting forgets what the last answer said.
    use_effect(move || {
        if !selection.is_picking() {
            write.clear();
            always.set(None);
        }
    });
    let mut refused = use_signal(|| "Not done.");
    let can_suggest = use_can_suggest();
    let mut review = use_signal(|| None::<Vec<ReviewRow>>);
    let rest = use_callback(move |()| {
        selection.pick_all(Vec::new());
        ask.set(Ask::Nothing);
    });
    let end = use_callback(move |()| selection.set_picking(false));
    // The filter "All matching" was pressed under: a new filter is another set, so the
    // selection falls back to the rows that were on screen then.
    let mut matched = use_signal(|| None::<TransactionQuery>);
    let names = categories.clone();
    let bar_query = query.clone();
    let send = use_callback(move |action: BulkAction| {
        let is_everything =
            selection.is_everything() && matched.peek().as_ref() == Some(&bar_query);
        let input = BulkInput {
            ids: if is_everything {
                Vec::new()
            } else {
                selection.picked()
            },
            filter: is_everything.then(|| bar_query.clone()),
            action: action.clone(),
        };
        let (backend, names) = (api.backend(), names.clone());
        refused.set("Not done.");
        write.submit(
            async move { backend.bulk_transactions(input).await },
            move |done: &BulkDone| {
                done_toast(api, &action, done);
                // The bar may be gone by now; then there is nowhere to offer the rule.
                if let Ok(mut offer) = always.try_write() {
                    *offer = always_after(&action, done, &names);
                }
                String::new()
            },
            rest,
        );
    });
    if !can_write {
        return rsx! {};
    }
    let picked = selection.picked();
    let is_everything = selection.is_everything() && matched().as_ref() == Some(&query);
    let count = picked.len();
    let is_picking = selection.is_picking();
    let is_idle = count == 0 && !is_everything;
    let shown: Vec<String> = transactions.iter().map(|row| row.id.clone()).collect();
    let all = shown.clone();
    selection.set_order(shown.clone());
    let is_link = is_transfer_pair(&picked, &transactions);
    let asked = picked.clone();
    let merge = move |_| {
        if let [kept, other] = picked.as_slice() {
            let (backend, kept, other) = (api.backend(), kept.clone(), other.clone());
            refused.set(if is_link {
                "Not linked."
            } else {
                "Not merged."
            });
            write.submit(
                async move {
                    if is_link {
                        backend.link_transfer(&kept, &other).await
                    } else {
                        backend.merge_transactions(&kept, &other).await
                    }
                },
                move |kept: &Transaction| {
                    if is_link {
                        linked_toast(api, kept.id.clone());
                    } else {
                        merged_toast(api, kept.id.clone());
                    }
                    String::new()
                },
                end,
            );
        }
    };
    let set_payee = move || {
        send.call(BulkAction::SetPayee {
            payee_name: payee().trim().to_owned(),
        })
    };
    let what = if is_everything {
        "everything that matches".to_owned()
    } else {
        format!("{count}")
    };
    rsx! {
        if let Some(rows) = review() {
            SuggestReview { rows, onclose: move |()| review.set(None), ondone: rest }
        }
        if is_picking {
            div { class: "pickbar", role: "region", "aria-label": "Selected transactions",
                if !write.problem().is_empty() {
                    p { class: "hint warn", role: "alert", id: "sel-refused", "{refused} {write.problem()}" }
                }
                AlwaysOffer { always }
                div { class: "pb",
                    span { id: "sel-count", role: "status", "{count_line(count, is_everything)}" }
                    Button { kind: ButtonKind::Quiet, onclick: move |_| selection.pick_all(all.clone()), "All shown" }
                    if has_more {
                        Button { kind: ButtonKind::Quiet,
                            onclick: move |_| {
                                matched.set(Some(query.clone()));
                                selection.pick_everything(shown.clone());
                            },
                            "All matching"
                        }
                    }
                    Button {
                        kind: ButtonKind::Quiet,
                        is_disabled: write.is_busy(),
                        onclick: move |_| {
                            write.clear();
                            always.set(None);
                            selection.set_picking(false);
                        },
                        "Done"
                    }
                }
                match ask() {
                    Ask::Payee => rsx! {
                        div { class: "pa",
                            TextInput {
                                id: "sel-payee",
                                value: payee(),
                                placeholder: "Payee for {what}",
                                label: "Payee",
                                is_focused: true,
                                oninput: move |text| payee.set(text),
                                onenter: move |()| set_payee(),
                            }
                            Button { is_busy: write.is_busy(), onclick: move |_| set_payee(), "Set payee" }
                            Button { kind: ButtonKind::Quiet, onclick: move |_| ask.set(Ask::Nothing), "Back" }
                        }
                    },
                    Ask::Delete => rsx! {
                        div { class: "pa",
                            span { id: "sel-delete-ask", "Delete {what}? A transfer goes with its other side." }
                            Button { kind: ButtonKind::Quiet, onclick: move |_| ask.set(Ask::Nothing), "Keep" }
                            Button { kind: ButtonKind::Danger, is_busy: write.is_busy(), onclick: move |_| send.call(BulkAction::Delete), "Delete {what}" }
                        }
                    },
                    Ask::Nothing if is_idle => rsx! {},
                    Ask::Nothing => rsx! {
                        div { class: "pa",
                            div { class: "chip",
                                Picker {
                                    id: "sel-category",
                                    label: "Set category",
                                    options: picks_after(NO_CATEGORY, "No category", &categories),
                                    value: "",
                                    placeholder: "Category",
                                    recent_name: "category",
                                    is_bare: true,
                                    onchange: move |value: String| {
                                        let category_id = (value != NO_CATEGORY).then_some(value);
                                        send.call(BulkAction::SetCategory { category_id });
                                    },
                                }
                            }
                            Button { kind: ButtonKind::Quiet, onclick: move |_| ask.set(Ask::Payee), "Payee" }
                            Button { kind: ButtonKind::Quiet, is_disabled: write.is_busy(), onclick: move |_| send.call(BulkAction::SetCleared { cleared: true }), "Cleared" }
                            Button { kind: ButtonKind::Quiet, is_disabled: write.is_busy(), onclick: move |_| send.call(BulkAction::SetCleared { cleared: false }), "Uncleared" }
                            if count == 2 && !is_everything {
                                Button { is_busy: write.is_busy(), onclick: merge,
                                    if is_link { "Link as transfer" } else { "Merge" }
                                }
                            }
                            if can_suggest && !is_everything && (1..=SUGGEST_MOST).contains(&count) {
                                SuggestMany {
                                    transactions: transactions.clone(),
                                    ids: asked.clone(),
                                    review,
                                    onrefuse: move |why: String| {
                                        refused.set("No suggestions.");
                                        write.refuse(why);
                                    },
                                }
                            }
                            Button { kind: ButtonKind::Remove, onclick: move |_| ask.set(Ask::Delete), "Delete" }
                        }
                    },
                }
            }
        }
    }
}
