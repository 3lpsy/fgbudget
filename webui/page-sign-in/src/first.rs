use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Brand, Icon};
use fgbudget_webui_component_kit::{Button, ButtonKind, TextInput};
use fgbudget_webui_model::BudgetInput;
use fgbudget_webui_provider_backend::use_api;

/// Signed in, with no budget to open: name the first one. A sign-in that may only read can
/// only wait to be given one.
#[component]
pub fn FirstBudget(user_name: String) -> Element {
    let api = use_api();
    let mut name = use_signal(|| "Home".to_owned());
    let mut is_busy = use_signal(|| false);
    let mut problem = use_signal(String::new);
    let create = use_callback(move |()| {
        if *is_busy.peek() {
            return;
        }
        let typed = name.peek().trim().to_owned();
        if typed.is_empty() {
            return problem.set("Give the budget a name".to_owned());
        }
        let backend = api.backend();
        is_busy.set(true);
        spawn(async move {
            match backend.create_budget(BudgetInput { name: typed }).await {
                Ok(made) => api.open_budget(&made.id),
                Err(error) => {
                    is_busy.set(false);
                    problem.set(error.to_string());
                    // A session that ended meanwhile belongs to the gate.
                    if error == fgbudget_webui_model::BackendError::Unauthenticated {
                        api.handle_error(&error);
                    }
                }
            }
        });
    });
    rsx! {
        main { class: "gate",
            Brand {}
            h1 { "No budget yet" }
            if api.is_writer() {
                p { "Welcome, {user_name}. Name your first budget; accounts and categories come next." }
                TextInput {
                    id: "first-budget",
                    value: name(),
                    label: "Budget name",
                    is_invalid: !problem().is_empty(),
                    is_focused: true,
                    oninput: move |typed| {
                        problem.set(String::new());
                        name.set(typed);
                    },
                    onenter: move |()| create.call(()),
                }
                Button { is_busy: is_busy(), onclick: move |_| create.call(()), "Create budget" }
            } else {
                p { "Welcome, {user_name}. Nobody has shared a budget with this sign-in yet." }
            }
            if !problem().is_empty() {
                p { class: "warn", role: "alert", "{problem}" }
            }
            Button { kind: ButtonKind::Quiet, icon: Icon::SignOut, onclick: move |_| api.sign_out(), "Sign out" }
        }
    }
}
