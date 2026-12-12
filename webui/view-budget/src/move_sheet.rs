use dioxus::prelude::*;
use fgbudget_webui_component_kit::{AmountInput, Button, Field, FormProblem, Picker, Sheet};
use fgbudget_webui_model::{BudgetMonth, MoveMoney};
use fgbudget_webui_money::{amount as money, parse, plain};
use fgbudget_webui_provider_backend::{use_api, use_write};

use crate::logic::{TO_BUDGET, places, side};

/// Moves budgeted money within the month: assign from to budget, cover an overspend from
/// another category, or shift between two categories.
#[component]
pub(crate) fn MoveSheet(
    month: BudgetMonth,
    from: Option<String>,
    to: Option<String>,
    amount: i64,
    onclose: EventHandler<()>,
) -> Element {
    let api = use_api();
    let title = match (&from, &to) {
        (_, Some(to))
            if month
                .category(to)
                .is_some_and(|category| category.is_overspent()) =>
        {
            format!(
                "Cover {}",
                month
                    .category(to)
                    .map(|category| category.name.as_str())
                    .unwrap_or_default()
            )
        }
        (None, _) => "Assign".to_owned(),
        _ => "Move money".to_owned(),
    };
    let mut from = use_signal(|| from.unwrap_or_default());
    let mut to = use_signal(|| to.unwrap_or_default());
    let mut text = use_signal(|| {
        if amount > 0 {
            plain(amount)
        } else {
            String::new()
        }
    });
    let mut problem = use_signal(String::new);
    let write = use_write();
    let places = places(&month);
    let shown_month = month.month;
    let submit = use_callback(move |()| {
        let parsed = match parse(&text.peek()) {
            Ok(parsed) if parsed > 0 => parsed,
            Ok(_) => return problem.set("Enter an amount to move".to_owned()),
            Err(error) => return problem.set(error.message().to_owned()),
        };
        if *from.peek() == *to.peek() {
            return problem.set("Choose two different places".to_owned());
        }
        let transfer = MoveMoney {
            from_category_id: side(&from.peek()),
            to_category_id: side(&to.peek()),
            amount: parsed,
        };
        let backend = api.backend();
        write.submit(
            async move { backend.move_money(shown_month, transfer).await },
            move |()| format!("Moved {}", money(parsed)),
            onclose,
        );
    });
    rsx! {
        Sheet { title, onclose,
            Field { label: "From", for_id: "move-from",
                Picker { id: "move-from", label: "From", options: places.clone(), value: from(), onchange: move |value| from.set(value) }
            }
            Field { label: "To", for_id: "move-to",
                Picker {
                    id: "move-to",
                    label: "To",
                    options: places,
                    value: if to().is_empty() && from().is_empty() { TO_BUDGET.to_owned() } else { to() },
                    onchange: move |value| to.set(value),
                }
            }
            Field { label: "Amount", for_id: "move-amount", message: problem(),
                AmountInput {
                    id: "move-amount",
                    value: text(),
                    label: "Amount",
                    is_invalid: !problem().is_empty(),
                    is_focused: true,
                    oninput: move |typed| {
                        problem.set(String::new());
                        text.set(typed);
                    },
                    oncommit: move |()| submit.call(()),
                }
            }
            FormProblem { text: write.problem() }
            div { class: "foot",
                Button { is_busy: write.is_busy(), onclick: move |_| submit.call(()), "Move" }
            }
        }
    }
}
