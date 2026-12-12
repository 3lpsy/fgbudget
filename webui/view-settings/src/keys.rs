use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{
    Button, ButtonKind, ConfirmRow, Section, SectionError, SectionWaiting, Stale, Tag, Tone,
};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_provider_backend::{SessionState, use_api};

use crate::mint::MintSheet;
use crate::words::{key_line, live_keys};

/// The API keys: what each may do and when it was used, a way to make one and to revoke one.
#[component]
pub(crate) fn ApiKeys() -> Element {
    let api = use_api();
    let can_manage =
        matches!(api.session(), SessionState::SignedIn(session) if session.can_manage_api_keys);
    let now = api.clock().now;
    let mut keys = use_backend_resource(|backend| async move { backend.api_keys().await });
    let mut is_minting = use_signal(|| false);
    let mut revoking = use_signal(|| None::<i64>);
    let live = match keys.state() {
        ResourceState::Ready(keys) => live_keys(&keys),
        ResourceState::Loading => return rsx! { SectionWaiting { title: "API keys" } },
        ResourceState::Failed(error) => {
            return rsx! { SectionError { title: "API keys", error: error.to_string(), onretry: move |()| keys.restart() } };
        }
    };
    rsx! {
        Section {
            title: "API keys",
            action: rsx! {
                if can_manage {
                    Button { kind: ButtonKind::Quiet, icon: Icon::Plus, onclick: move |_| is_minting.set(true), "New key" }
                }
            },
            if let Some(error) = keys.reload_error() {
                Stale { message: error.to_string() }
            }
            if live.is_empty() {
                p { class: "body dim", "No active API keys." }
            }
            for key in live {
                if can_manage && revoking() == Some(key.id) {
                    ConfirmRow {
                        key: "{key.id}",
                        question: "Revoke {key.name}?",
                        consequence: "Whatever uses it stops working at once.",
                        confirm_label: "Revoke",
                        onconfirm: move |()| {
                            let backend = api.backend();
                            api.act("Key revoked", async move { backend.revoke_api_key(key.id).await });
                            revoking.set(None);
                        },
                        oncancel: move |()| revoking.set(None),
                    }
                } else {
                    div { key: "{key.id}", class: "rw",
                        span { class: "p trunc",
                            "{key.name} "
                            Tag { tone: if key.read_only { Tone::Plain } else { Tone::Accent },
                                if key.read_only { "Read only" } else { "Read and write" }
                            }
                        }
                        span { class: "r",
                            if can_manage {
                                Button { kind: ButtonKind::Quiet, label: "Revoke {key.name}", onclick: move |_| revoking.set(Some(key.id)), "Revoke" }
                            }
                        }
                        span { class: "c trunc",
                            span { class: "code", "{key.prefix}" }
                            " {key_line(&key, now)}"
                        }
                    }
                }
            }
        }
        if can_manage && is_minting() {
            MintSheet { onclose: move |()| is_minting.set(false) }
        }
    }
}
