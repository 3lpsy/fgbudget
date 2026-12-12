use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Button, ButtonKind};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_model::{Month, MonthCategoryPatch, RecurringCommitment};
use fgbudget_webui_money::amount;
use fgbudget_webui_provider_backend::use_api;
use fgbudget_webui_sitemap::path;

/// What a category should be given in a month for its recurring payments: the committed
/// amount as a positive budget, none for income.
pub fn wanted(commitment: &RecurringCommitment) -> i64 {
    commitment.committed.saturating_neg().max(0)
}

/// Whether "Budget it" has something to do: less is budgeted than the bills need.
pub fn is_short(commitment: &RecurringCommitment, budgeted: i64) -> bool {
    wanted(commitment) > budgeted
}

/// One category's recurring payments in a month: what they commit, the bills still due and,
/// for a writer, "Budget it" when less is budgeted. Nothing while the feature is off or the
/// category has none.
#[component]
pub fn RecurringCommitmentBlock(
    #[props(into)] category_id: String,
    month: Month,
    budgeted: i64,
) -> Element {
    let api = use_api();
    let found =
        use_backend_resource(
            move |backend| async move { backend.recurring_commitments(month).await },
        );
    let ResourceState::Ready(found) = found.state() else {
        return rsx! {};
    };
    let Some(commitment) = found.of(&category_id).cloned() else {
        return rsx! {};
    };
    let need = wanted(&commitment);
    let can_budget = api.is_writer() && is_short(&commitment, budgeted);
    let id = category_id.clone();
    rsx! {
        div { class: "rcm", role: "group", "aria-label": "Recurring payments",
            div { class: "rcm-h",
                span { class: "lab", "Recurring" }
                span { class: "n", "{amount(commitment.committed)}" }
                if can_budget {
                    Button {
                        kind: ButtonKind::Quiet,
                        onclick: move |_| {
                            let (backend, id) = (api.backend(), id.clone());
                            let patch = MonthCategoryPatch { budgeted: Some(need), carryover: None };
                            api.act(
                                format!("Budgeted {}", amount(need)),
                                async move { backend.update_month_category(month, &id, patch).await },
                            );
                        },
                        "Budget it"
                    }
                }
            }
            for due in commitment.due {
                Link { key: "{due.item_id}-{due.date.days()}", class: "rw one", to: path::recurring(&due.item_id),
                    span { class: "p trunc", "{due.name}" }
                    span { class: "r",
                        span { class: "dim", "{due.date.short()}" }
                        span { class: "n", "{amount(due.amount)}" }
                    }
                }
            }
        }
    }
}
