use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};
use fgbudget_webui_component_kit::{Button, ButtonKind, Sheet, Toggle};
use fgbudget_webui_model::{BudgetMonth, ExpenseCategory, MonthCategoryPatch};
use fgbudget_webui_provider_backend::use_api;
use fgbudget_webui_sitemap::path;

use fgbudget_webui_component_recurring::RecurringCommitmentBlock;

use crate::logic::{Open, cell};

/// One category in this month: move money in or out and carry an overspend into the next.
/// Its name, group, hiding and deletion are the shared category sheet's, one press away.
#[component]
pub(crate) fn CategorySheet(
    category: ExpenseCategory,
    month: BudgetMonth,
    open: Signal<Option<Open>>,
) -> Element {
    let api = use_api();
    let mut open = open;
    let can_write = api.is_writer();
    let has_cents = month.is_with_cents();
    let (id, shown_month) = (category.id.clone(), month.month);
    let (carry_id, edit_id, from_id, to_id) = (id.clone(), id.clone(), id.clone(), id.clone());
    let balance = category.balance;
    rsx! {
        Sheet { title: category.name.clone(), close_label: "Done", onclose: move |()| open.set(None),
            div { class: "trio",
                div {
                    span { "Budgeted" }
                    "{cell(category.budgeted, has_cents)}"
                }
                div {
                    span { "Spent" }
                    "{cell(-category.spent, has_cents)}"
                }
                div {
                    span { "Balance" }
                    "{cell(category.balance, has_cents)}"
                }
            }
            div {
                Link { class: "link", to: path::category(&id),
                    "View category"
                    Glyph { icon: Icon::Right, size: IconSize::Small }
                }
            }
            RecurringCommitmentBlock { category_id: id.clone(), month: shown_month, budgeted: category.budgeted }
            if can_write {
                div { class: "acts",
                    Button {
                        kind: ButtonKind::Quiet,
                        icon: Icon::Swap,
                        onclick: move |_| open.set(Some(Open::Move { from: None, to: Some(to_id.clone()), amount: (-balance).max(0) })),
                        "Move money in"
                    }
                    Button {
                        kind: ButtonKind::Quiet,
                        icon: Icon::Swap,
                        is_disabled: balance <= 0,
                        onclick: move |_| open.set(Some(Open::Move { from: Some(from_id.clone()), to: None, amount: balance.max(0) })),
                        "Move money out"
                    }
                }
                div { class: "fld",
                    span { class: "lab", "Overspent" }
                    span { class: "dim", if category.carryover { "Next month starts in the red" } else { "Next month starts at zero" } }
                    Toggle {
                        label: "Carry overspending into next month",
                        is_on: category.carryover,
                        onchange: move |carryover| {
                            let (backend, id) = (api.backend(), carry_id.clone());
                            let patch = MonthCategoryPatch { budgeted: None, carryover: Some(carryover) };
                            api.act(
                                if carryover { "Overspending carries over" } else { "Overspending stops here" },
                                async move { backend.update_month_category(shown_month, &id, patch).await },
                            );
                        },
                    }
                }
                div { class: "foot",
                    Button {
                        kind: ButtonKind::Quiet,
                        onclick: move |_| open.set(Some(Open::EditCategory(edit_id.clone()))),
                        "Edit category"
                    }
                }
            }
        }
    }
}
