use dioxus::prelude::*;
use fgbudget_webui_model::{MailState, MailSummary};

/// The page's top: what waits for a person, what became of the rest, and where mail goes.
#[component]
pub(crate) fn SummaryBand(summary: MailSummary) -> Element {
    let settled = [
        MailState::Matched,
        MailState::Created,
        MailState::Pending,
        MailState::Ignored,
    ];
    rsx! {
        section { class: "band msum", "aria-label": "Received mail summary",
            div {
                div { class: "lbl", "Needs attention" }
                div { class: "fig", id: "mail-attention", "{summary.attention}" }
            }
            div { class: "rfig",
                for state in settled {
                    div { key: "{state.as_str()}",
                        span { "{state.label()}" }
                        span { id: "mail-count-{state.as_str()}", "{summary.count(state)}" }
                    }
                }
                if let Some(address) = summary.address.clone() {
                    div { class: "maddr",
                        span { "Forward to" }
                        span { id: "mail-address", class: "trunc", "{address}" }
                    }
                }
            }
        }
    }
}
