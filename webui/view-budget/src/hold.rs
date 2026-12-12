use dioxus::prelude::*;
use fgbudget_webui_component_kit::{AmountInput, Button, ButtonKind, Field, FormProblem};
use fgbudget_webui_model::{BudgetMonth, HoldInput};
use fgbudget_webui_money::{is_fractional, parse, plain};
use fgbudget_webui_provider_backend::{use_api, use_write};

use crate::logic::cell;

/// Keep some of this month's to budget for next month, or give a hold back. A new hold
/// replaces the old one, so the field starts at everything the month could hold.
#[component]
pub(crate) fn HoldControl(month: BudgetMonth, onclose: EventHandler<()>) -> Element {
    let api = use_api();
    let summary = month.summary;
    let (shown_month, held) = (month.month, summary.for_next_month);
    let most = (summary.to_budget + held).max(0);
    let mut text = use_signal(|| if most > 0 { plain(most) } else { String::new() });
    let mut is_invalid = use_signal(|| false);
    let write = use_write();
    let hold = use_callback(move |()| match parse(&text.peek()) {
        Ok(amount) if amount > 0 && amount <= most => {
            let backend = api.backend();
            write.submit(
                async move {
                    backend
                        .hold_for_next_month(shown_month, HoldInput { amount })
                        .await
                },
                move |()| {
                    format!(
                        "Holding {} for {}",
                        cell(amount, is_fractional(amount)),
                        shown_month.next().name()
                    )
                },
                onclose,
            );
        }
        _ => is_invalid.set(true),
    });
    rsx! {
        Field { label: "Hold", for_id: "hold-amount",
            AmountInput {
                id: "hold-amount",
                value: text(),
                label: "Amount to hold for next month",
                is_invalid: is_invalid(),
                oninput: move |typed| {
                    is_invalid.set(false);
                    text.set(typed);
                },
                oncommit: move |()| {},
            }
        }
        p { class: "hint",
            if is_invalid() {
                "Enter an amount up to {cell(most, is_fractional(most))}."
            } else {
                "Held money leaves this month's to budget and arrives in {shown_month.next().name()}."
            }
        }
        FormProblem { text: write.problem() }
        div { class: "foot",
            if held > 0 {
                Button {
                    kind: ButtonKind::Quiet,
                    onclick: move |_| {
                        let backend = api.backend();
                        write.submit(
                            async move { backend.reset_hold(shown_month).await },
                            |()| "Hold reset".to_owned(),
                            onclose,
                        );
                    },
                    "Reset hold"
                }
            }
            Button { is_disabled: most <= 0, is_busy: write.is_busy(), onclick: move |_| hold.call(()), "Hold for next month" }
        }
    }
}
