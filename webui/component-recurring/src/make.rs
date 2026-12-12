use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Button, ButtonKind, Field, FormProblem, Select, options};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_model::{RecurringCadence, RecurringInput, Transaction};
use fgbudget_webui_provider_backend::{use_api, use_write};
use fgbudget_webui_sitemap::path;

/// The cadence a value of the select names; monthly for anything else.
pub fn cadence_named(value: &str) -> RecurringCadence {
    RecurringCadence::CHOICES
        .into_iter()
        .find(|cadence| cadence.as_str() == value)
        .unwrap_or(RecurringCadence::Monthly)
}

/// Whether a transaction can start a recurring item: the server needs its payee, and a
/// transfer is money moved, not a bill.
pub fn is_makeable(transaction: &Transaction) -> bool {
    transaction.payee_id.is_some()
        && transaction.transfer_account_id.is_none()
        && transaction.recurring_id.is_none()
}

/// A transaction's tie to recurring items, inside its sheet: the item it is linked to, or
/// "Make recurring" with the cadence chosen in place. Nothing while the feature is off.
#[component]
pub fn TransactionRecurring(transaction: Transaction, ondone: EventHandler<()>) -> Element {
    let api = use_api();
    let write = use_write();
    let about = use_backend_resource(|backend| async move { backend.about().await });
    let mut is_open = use_signal(|| false);
    let mut cadence = use_signal(|| RecurringCadence::Monthly);
    let id = transaction.id.clone();
    let add = use_callback(move |()| {
        let backend = api.backend();
        let input = RecurringInput {
            transaction_id: Some(id.clone()),
            cadence: Some(*cadence.peek()),
            ..RecurringInput::default()
        };
        write.submit(
            async move { backend.add_recurring(input).await },
            |made| format!("{} is recurring", made.item.name),
            ondone,
        );
    });
    let is_on = matches!(about.state(), ResourceState::Ready(about) if about.features.recurring);
    if !is_on {
        return rsx! {};
    }
    if let Some(item) = transaction.recurring_id.clone() {
        return rsx! {
            div { class: "apart",
                Link { class: "link", to: path::recurring(&item), "Recurring item" }
            }
        };
    }
    if !api.is_writer() || !is_makeable(&transaction) {
        return rsx! {};
    }
    if !is_open() {
        return rsx! {
            div { class: "apart",
                Button { kind: ButtonKind::Quiet, onclick: move |_| is_open.set(true), "Make recurring" }
            }
        };
    }
    let choices = RecurringCadence::CHOICES.map(|choice| (choice.as_str(), choice.label()));
    rsx! {
        div { class: "mkr", role: "group", "aria-label": "Make recurring",
            Field { label: "Repeats", for_id: "make-recurring-cadence",
                Select {
                    id: "make-recurring-cadence",
                    label: "Repeats",
                    options: options(choices),
                    value: cadence().as_str(),
                    onchange: move |value: String| {
                        write.clear();
                        cadence.set(cadence_named(&value));
                    },
                }
            }
            FormProblem { text: write.problem() }
            div { class: "foot",
                Button { kind: ButtonKind::Quiet, onclick: move |_| is_open.set(false), "Cancel" }
                Button { is_busy: write.is_busy(), onclick: move |_| add.call(()), "Add to Recurring" }
            }
        }
    }
}
