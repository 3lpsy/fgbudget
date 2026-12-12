use dioxus::prelude::*;
use fgbudget_webui_component_kit::{
    AmountInput, Button, DateInput, Field, FormProblem, Picker, Select, Sheet, TextInput, Toggle,
};
use fgbudget_webui_model::{MailMessage, MailState};
use fgbudget_webui_provider_backend::{use_api, use_write};

use crate::choices::Choices;
use crate::edit_draft::EditDraft;

// A correction that gives a waiting message what it lacked decides it again: say what came of it.
fn saved(before: MailState, after: MailState) -> String {
    let said = match after {
        _ if after == before => "Saved",
        MailState::Created => "Saved and made into a transaction",
        MailState::Matched => "Saved and matched",
        _ => "Saved",
    };
    said.to_owned()
}

/// A person's corrections to what was read, and the payee, category and account its
/// transaction gets. What a person sets is never read over again.
#[component]
pub(crate) fn EditSheet(
    message: MailMessage,
    choices: Choices,
    onclose: EventHandler<()>,
) -> Element {
    let (api, write) = (use_api(), use_write());
    let held = message.clone();
    let mut draft = use_signal(|| EditDraft::of_message(&held));
    let (id, before) = (message.id.clone(), message.state);
    let save = use_callback(move |()| {
        let patch = match draft.peek().patch(&message) {
            Ok(patch) => patch,
            Err(why) => return write.refuse(why),
        };
        let (backend, id) = (api.backend(), id.clone());
        write.submit(
            async move { backend.update_mail(&id, patch).await },
            move |detail| saved(before, detail.message.state),
            onclose,
        );
    });
    let current = draft();
    rsx! {
        Sheet { title: "Edit what was read", onclose,
            div { class: "rform",
                Field { label: "Merchant", for_id: "edit-merchant",
                    TextInput {
                        id: "edit-merchant",
                        value: current.merchant.clone(),
                        oninput: move |text: String| {
                            write.clear();
                            draft.write().merchant = text;
                        },
                    }
                }
                div { class: "rf2",
                    Field { label: "Amount", for_id: "edit-amount",
                        AmountInput {
                            id: "edit-amount",
                            label: "Amount",
                            value: current.amount.clone(),
                            oninput: move |text: String| {
                                write.clear();
                                draft.write().amount = text;
                            },
                        }
                    }
                    Field { label: "Date", for_id: "edit-date",
                        DateInput {
                            id: "edit-date",
                            value: current.date.clone(),
                            oninput: move |text: String| {
                                write.clear();
                                draft.write().date = text;
                            },
                        }
                    }
                }
                div { class: "field rfv",
                    span { class: "lab", "Money in" }
                    Toggle {
                        label: "Money in",
                        is_on: current.is_money_in,
                        onchange: move |is_on: bool| {
                            write.clear();
                            draft.write().is_money_in = is_on;
                        },
                    }
                }
                Field { label: "Order number", for_id: "edit-order",
                    TextInput {
                        id: "edit-order",
                        value: current.order_number.clone(),
                        oninput: move |text: String| {
                            write.clear();
                            draft.write().order_number = text;
                        },
                    }
                }
                Field { label: "Payee", for_id: "edit-payee",
                    Picker {
                        id: "edit-payee",
                        label: "Payee",
                        options: choices.payee_picks(),
                        value: current.payee_id.clone(),
                        onchange: move |id: String| {
                            write.clear();
                            draft.write().payee_id = id;
                        },
                    }
                }
                Field { label: "Category", for_id: "edit-category",
                    Picker {
                        id: "edit-category",
                        label: "Category",
                        options: choices.category_picks(),
                        value: current.category_id.clone(),
                        onchange: move |id: String| {
                            write.clear();
                            draft.write().category_id = id;
                        },
                    }
                }
                Field { label: "Account", for_id: "edit-account",
                    Select {
                        id: "edit-account",
                        label: "Account",
                        options: choices.account_options("The mail account"),
                        value: current.account_id.clone(),
                        onchange: move |id: String| {
                            write.clear();
                            draft.write().account_id = id;
                        },
                    }
                }
            }
            FormProblem { text: write.problem() }
            div { class: "foot",
                Button { is_busy: write.is_busy(), onclick: move |_| save.call(()), "Save" }
            }
        }
    }
}
