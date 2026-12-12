use dioxus::prelude::*;
use fgbudget_webui_component_kit::{
    AmountInput, Button, ButtonKind, Field, FormProblem, Select, Sheet, options,
};
use fgbudget_webui_model::{BudgetMonth, SavingsGoalInput};
use fgbudget_webui_money::{parse, plain};
use fgbudget_webui_provider_backend::{use_api, use_write};

use crate::hold::HoldControl;
use crate::logic::cell;

/// The savings goal: which group counts as savings and how much it should hold.
#[component]
pub(crate) fn GoalSheet(month: BudgetMonth, onclose: EventHandler<()>) -> Element {
    let api = use_api();
    let goal = month.goal.clone();
    let has_goal = goal.is_some();
    let first = month
        .groups
        .first()
        .map(|group| group.id.clone())
        .unwrap_or_default();
    let mut group_id = use_signal(|| {
        goal.as_ref()
            .map(|goal| goal.group_id.clone())
            .unwrap_or(first)
    });
    let mut target = use_signal(|| {
        goal.as_ref()
            .map(|goal| plain(goal.target))
            .unwrap_or_default()
    });
    let mut problem = use_signal(String::new);
    let write = use_write();
    let groups = options(
        month
            .groups
            .iter()
            .filter(|group| !group.hidden)
            .map(|group| (group.id.clone(), group.name.clone())),
    );
    let save = use_callback(move |()| match parse(&target.peek()) {
        Ok(amount) if amount > 0 => {
            let backend = api.backend();
            let input = SavingsGoalInput {
                group_id: group_id.peek().clone(),
                target: amount,
            };
            write.submit(
                async move { backend.set_savings_goal(Some(input)).await },
                |()| "Goal saved".to_owned(),
                onclose,
            );
        }
        Ok(_) => problem.set("A goal is more than zero".to_owned()),
        Err(error) => problem.set(error.message().to_owned()),
    });
    rsx! {
        Sheet { title: "Savings goal", onclose,
            p { class: "hint", "What the group holds counts toward the goal." }
            Field { label: "Group", for_id: "goal-group",
                Select { id: "goal-group", label: "Group", options: groups, value: group_id(), onchange: move |id| group_id.set(id) }
            }
            Field { label: "Target", for_id: "goal-target", message: problem(),
                AmountInput {
                    id: "goal-target",
                    value: target(),
                    label: "Target",
                    is_invalid: !problem().is_empty(),
                    oninput: move |typed| {
                        problem.set(String::new());
                        target.set(typed);
                    },
                    oncommit: move |()| save.call(()),
                }
            }
            FormProblem { text: write.problem() }
            div { class: "foot",
                if has_goal {
                    Button {
                        kind: ButtonKind::Quiet,
                        onclick: move |_| {
                            let backend = api.backend();
                            write.submit(
                                async move { backend.set_savings_goal(None).await },
                                |()| "Goal removed".to_owned(),
                                onclose,
                            );
                        },
                        "Remove goal"
                    }
                }
                Button { is_busy: write.is_busy(), onclick: move |_| save.call(()), "Save" }
            }
        }
    }
}

/// How to budget comes about, line by line, so the big figure is never a mystery, and the
/// way to hold some of it for next month.
#[component]
pub(crate) fn BreakdownSheet(month: BudgetMonth, onclose: EventHandler<()>) -> Element {
    let can_write = use_api().is_writer();
    let has_cents = month.is_with_cents();
    let summary = month.summary;
    let lines = [
        ("Income this month", summary.total_income),
        ("Left from last month", summary.from_last_month),
        ("Overspent last month", summary.last_month_overspent),
        ("Budgeted", summary.total_budgeted),
        ("Held for next month", -summary.for_next_month),
    ];
    rsx! {
        Sheet { title: "To budget", close_label: "Done", onclose,
            div { class: "lines",
                for (label, value) in lines {
                    if value != 0 || label == "Budgeted" {
                        div { key: "{label}", class: "ln",
                            span { "{label}" }
                            span {}
                            span { class: "n", "{cell(value, has_cents)}" }
                        }
                    }
                }
                div { class: "ln sum",
                    span { "To budget" }
                    span {}
                    span { class: "n", id: "breakdown-total", "{cell(summary.to_budget, has_cents)}" }
                }
            }
            if can_write {
                HoldControl { month: month.clone(), onclose }
            }
        }
    }
}
