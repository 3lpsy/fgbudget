use dioxus::core::spawn_forever;
use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Button, Field, Sheet, TextInput};
use fgbudget_webui_model::BankTokenInput;
use fgbudget_webui_provider_backend::use_api;

use crate::open::Open;
use crate::refusal::say_refusal;
use crate::write::put;

/// The bridge is named because its site is where the person goes; the rest says what it is.
const CONNECT_HINT: &str = "Banks are read through SimpleFIN Bridge, a separate service. Sign in to your bank on its site, then paste the setup token it gives you here. A token works once.";
const RENEW_HINT: &str = "Your bank ended this link, as banks do from time to time. Make a new setup token on the SimpleFIN Bridge site and paste it here. Nothing imported is lost.";

/// A setup token from the bank bridge: for a new bank, or with `renew` (a connection's id and
/// name) for a link that expired. It stays open until the bridge answers, so a refusal shows
/// beside the token; a new bank then leads to its accounts.
#[component]
pub(crate) fn TokenSheet(renew: Option<(String, String)>, open: Signal<Option<Open>>) -> Element {
    let api = use_api();
    let mut open = open;
    let mut token = use_signal(String::new);
    let mut is_busy = use_signal(|| false);
    let mut refusal = use_signal(|| None::<(String, bool)>);
    let renewed = renew.clone();
    let submit = use_callback(move |()| {
        let setup_token = token.peek().trim().to_owned();
        if setup_token.is_empty() || *is_busy.peek() {
            return;
        }
        let (backend, renewed) = (api.backend(), renewed.clone());
        let input = BankTokenInput { setup_token };
        is_busy.set(true);
        refusal.set(None);
        // The claim spends the token, so it runs to its end even if the sheet is closed.
        spawn_forever(async move {
            let answer = match &renewed {
                Some((id, _)) => backend.reconnect_bank(id, input).await.map(|()| None),
                None => backend.connect_bank(input).await.map(Some),
            };
            let is_here = put(is_busy, false);
            match answer {
                Ok(made) => {
                    api.changed();
                    match (&made, is_here) {
                        (None, _) => api.toast("Bank reconnected"),
                        (Some(_), false) => api.toast("Bank connected"),
                        (Some(_), true) => {}
                    }
                    // Only the sheet that asked moves on: another may be open by now.
                    if is_here {
                        put(
                            open,
                            made.map(|connection| Open::Links(Box::new(connection))),
                        );
                    }
                }
                Err(error) => say_refusal(api, refusal, &error),
            }
        });
    });
    let (title, hint, action) = match &renew {
        Some((_, name)) => (format!("Reconnect {name}"), RENEW_HINT, "Reconnect"),
        None => ("Connect a bank".to_owned(), CONNECT_HINT, "Connect"),
    };
    let (problem, note) = match refusal() {
        Some((message, true)) => (message, String::new()),
        Some((message, false)) => (String::new(), message),
        None => (String::new(), String::new()),
    };
    rsx! {
        Sheet { title, onclose: move |()| open.set(None),
            p { class: "hint", "{hint}" }
            Field { label: "Setup token", for_id: "setup-token", message: problem.clone(),
                TextInput {
                    id: "setup-token",
                    kind: "password",
                    value: token(),
                    is_invalid: !problem.is_empty(),
                    is_focused: true,
                    oninput: move |typed| {
                        refusal.set(None);
                        token.set(typed);
                    },
                    onenter: move |()| submit.call(()),
                }
            }
            if !note.is_empty() {
                p { class: "hint", id: "bank-note", role: "status", "{note}" }
            }
            div { class: "foot",
                Button { is_busy: is_busy(), is_disabled: token().trim().is_empty(), onclick: move |_| submit.call(()), "{action}" }
            }
        }
    }
}
