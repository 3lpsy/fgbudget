use dioxus::prelude::*;
use fgbudget_webui_component_kit::{AmountInput, Button, ButtonKind, Field, FormProblem, Sheet};
use fgbudget_webui_model::{SavingsGoal, SavingsGoalInput};
use fgbudget_webui_money::{parse, plain};
use fgbudget_webui_provider_backend::{use_api, use_write};

/// The savings goal on one group: how much its categories should hold each month. A budget
/// has one goal, so saving it here takes it from whichever group had it.
#[component]
pub fn GroupGoalSheet(
    group_id: String,
    group_name: String,
    goal: Option<SavingsGoal>,
    onclose: EventHandler<()>,
) -> Element {
    let api = use_api();
    let write = use_write();
    let own = goal.as_ref().filter(|goal| goal.group_id == group_id);
    let has_goal = own.is_some();
    let is_elsewhere = goal.is_some() && !has_goal;
    let start = own.map(|goal| plain(goal.target)).unwrap_or_default();
    let mut target = use_signal(|| start);
    let mut problem = use_signal(String::new);
    let save = use_callback(move |()| match parse(&target.peek()) {
        Ok(amount) if amount > 0 => {
            let backend = api.backend();
            let input = SavingsGoalInput {
                group_id: group_id.clone(),
                target: amount,
            };
            write.submit(
                async move { backend.set_savings_goal(Some(input)).await },
                |_| "Goal saved".to_owned(),
                onclose,
            );
        }
        Ok(_) => problem.set("A goal is more than zero".to_owned()),
        Err(error) => problem.set(error.message().to_owned()),
    });
    rsx! {
        Sheet { title: "Savings goal", onclose,
            p { class: "hint", "What {group_name} is budgeted each month counts toward the goal." }
            if is_elsewhere {
                p { class: "hint warn", "The budget has one savings goal. Saving moves it to {group_name}." }
            }
            Field { label: "Target", for_id: "group-goal-target", message: problem(),
                AmountInput {
                    id: "group-goal-target",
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
                                |_| "Goal removed".to_owned(),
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
