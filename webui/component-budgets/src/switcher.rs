use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};
use fgbudget_webui_component_kit::{Button, Field, FormProblem, Sheet, TextInput};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_model::{BudgetInput, BudgetRef};
use fgbudget_webui_provider_backend::{SessionState, use_api, use_write};

/// The budget that is open, by name. Pressing it lists the others and offers a new one.
#[component]
pub fn BudgetSwitcher() -> Element {
    let api = use_api();
    let mut is_open = use_signal(|| false);
    let SessionState::SignedIn(session) = api.session() else {
        return rsx! {};
    };
    let Some(budget) = session.budget else {
        return rsx! {};
    };
    rsx! {
        button {
            class: "bsw",
            r#type: "button",
            "aria-haspopup": "dialog",
            "aria-label": "Budget: {budget.name}. Switch",
            onclick: move |_| is_open.set(true),
            span { class: "lbl", "Budget" }
            span { class: "trunc", id: "budget-name", "{budget.name}" }
            Glyph { icon: Icon::Down, size: IconSize::Small }
        }
        if is_open() {
            BudgetSheet { current: budget.id, onclose: move |()| is_open.set(false) }
        }
    }
}

/// Every budget the person may open, and a name for a new one.
#[component]
fn BudgetSheet(current: String, onclose: EventHandler<()>) -> Element {
    let api = use_api();
    let budgets = use_backend_resource(|backend| async move { backend.budgets().await });
    let mut name = use_signal(String::new);
    let write = use_write();
    let list: Vec<BudgetRef> = match budgets.state() {
        ResourceState::Ready(list) => list,
        _ => Vec::new(),
    };
    let create = use_callback(move |()| {
        let typed = name.peek().trim().to_owned();
        if typed.is_empty() {
            return;
        }
        let backend = api.backend();
        write.submit(
            async move { backend.create_budget(BudgetInput { name: typed }).await },
            move |made| {
                api.open_budget(&made.id);
                format!("Opened {}", made.name)
            },
            onclose,
        );
    });
    rsx! {
        Sheet { title: "Budgets", close_label: "Done", onclose,
            div { class: "pick", role: "list",
                for budget in list {
                    button {
                        key: "{budget.id}",
                        class: "rw one",
                        r#type: "button",
                        role: "listitem",
                        "aria-current": if budget.id == current { "true" } else { "false" },
                        onclick: {
                            let (id, name) = (budget.id.clone(), budget.name.clone());
                            let is_current = budget.id == current;
                            move |_| {
                                if !is_current {
                                    api.open_budget(&id);
                                    api.toast(format!("Opened {name}"));
                                }
                                onclose.call(());
                            }
                        },
                        span { class: "p trunc", "{budget.name}" }
                        span { class: "r",
                            if budget.id == current {
                                Glyph { icon: Icon::Check, size: IconSize::Small }
                            }
                        }
                    }
                }
            }
            if api.is_writer() {
                Field { label: "New budget", for_id: "new-budget",
                    TextInput {
                        id: "new-budget",
                        value: name(),
                        placeholder: "Such as Cabin",
                        oninput: move |typed| {
                            write.clear();
                            name.set(typed);
                        },
                        onenter: move |()| create.call(()),
                    }
                }
                FormProblem { text: write.problem() }
                div { class: "foot",
                    Button { is_disabled: name().trim().is_empty(), is_busy: write.is_busy(), onclick: move |_| create.call(()), "Create budget" }
                }
            }
        }
    }
}
