use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Button, Field, FormProblem, Select, Sheet};
use fgbudget_webui_model::Id;
use fgbudget_webui_provider_backend::{use_api, use_write};

use crate::choices::use_choices;

/// Where a transaction made from mail goes when neither a rule nor a person names an
/// account. Without one, such a message waits for a person.
#[component]
pub(crate) fn AccountSheet(current: Option<Id>, onclose: EventHandler<()>) -> Element {
    let (api, write) = (use_api(), use_write());
    let choices = use_choices();
    let mut chosen = use_signal(|| current.clone().unwrap_or_default());
    let save = use_callback(move |()| {
        let picked = chosen.peek().clone();
        let account_id = Some(picked).filter(|id| !id.is_empty());
        let backend = api.backend();
        write.submit(
            async move { backend.set_mail_account(account_id).await },
            |_| "Mail account saved".to_owned(),
            onclose,
        );
    });
    rsx! {
        Sheet { title: "Mail account", onclose,
            Field { label: "Account", for_id: "mail-account",
                Select {
                    id: "mail-account",
                    label: "Account",
                    options: choices.account_options("None"),
                    value: chosen(),
                    onchange: move |id: String| {
                        write.clear();
                        chosen.set(id);
                    },
                }
            }
            FormProblem { text: write.problem() }
            div { class: "foot",
                Button { is_busy: write.is_busy(), onclick: move |_| save.call(()), "Save" }
            }
        }
    }
}
