use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Button, ButtonKind, ConfirmRow, Stale};
use fgbudget_webui_hook_resource::use_backend_resource;
use fgbudget_webui_model::Date;
use fgbudget_webui_provider_backend::use_api;

use crate::config::{ConfigSection, Group, Row};
use crate::setting::{loaded, on_off};

#[cfg(target_arch = "wasm32")]
fn endpoint(path: &str) -> String {
    web_sys::window()
        .and_then(|window| window.location().origin().ok())
        .map_or_else(|| path.to_owned(), |origin| format!("{origin}{path}"))
}

#[cfg(not(target_arch = "wasm32"))]
fn endpoint(path: &str) -> String {
    path.to_owned()
}

#[component]
pub(crate) fn Mcp() -> Element {
    let resource = use_backend_resource(|backend| async move { backend.mcp_policy().await });
    let policy = match loaded(resource, "MCP") {
        Ok(value) => value,
        Err(ui) => return ui,
    };
    let auth = match (policy.api_keys, policy.oauth) {
        (true, true) => "API key or OAuth",
        (true, false) => "API key",
        (false, true) => "OAuth",
        (false, false) => "Off",
    };
    let mut rows = vec![
        Row::fact("Endpoint", endpoint(&policy.endpoint_path)),
        Row::fact("Authentication", auth),
        Row::setting(
            "FGBUDGET_MCP_ALLOW_WRITES",
            "Direct writes",
            if policy.allow_writes {
                "Write grants only"
            } else {
                "Off"
            },
        ),
        Row::setting(
            "FGBUDGET_MCP_ALLOW_PROPOSALS",
            "Proposals",
            if policy.allow_proposals {
                "Allowed for writers"
            } else {
                "Off"
            },
        ),
    ];
    if policy.oauth {
        rows.insert(2, Row::fact("Client consent", on_off(policy.consent)));
    }
    rsx! {
        ConfigSection { title: "MCP", total: on_off(policy.enabled), group: Group::Mcp, rows,
            if let Some(error) = resource.reload_error() { Stale { message: error.to_string() } }
            if policy.can_manage_grants { Grants {} }
        }
    }
}

fn grant_day(timestamp: i64) -> String {
    Date::from_days(timestamp.div_euclid(86_400)).with_year()
}

#[component]
fn Grants() -> Element {
    let api = use_api();
    let resource = use_backend_resource(|backend| async move { backend.mcp_grants().await });
    let mut revoking = use_signal(|| None::<String>);
    let grants = match loaded(resource, "Your OAuth grants") {
        Ok(value) => value,
        Err(ui) => return ui,
    };
    rsx! {
        h3 { class: "grant-heading", "Your OAuth grants" }
        if let Some(error) = resource.reload_error() { Stale { message: error.to_string() } }
        if grants.is_empty() {
            p { class: "body dim", "No active grants." }
        }
        for grant in grants {
            if revoking().as_deref() == Some(grant.id.as_str()) {
                ConfirmRow { key: "{grant.id}", question: "Revoke access for {grant.client_id}?",
                    consequence: "This client will need your consent to connect again.",
                    confirm_label: "Revoke",
                    onconfirm: move |()| {
                        let id = grant.id.clone();
                        let backend = api.backend();
                        api.act("Grant revoked", async move { backend.revoke_mcp_grant(&id).await });
                        revoking.set(None);
                    },
                    oncancel: move |()| revoking.set(None),
                }
            } else {
                div { key: "{grant.id}", class: "rw grant-row",
                    span { class: "p", "Client " span { class: "code", "{grant.client_id}" } }
                    span { class: "r",
                        Button { kind: ButtonKind::Quiet, label: "Revoke access for {grant.client_id}", onclick: move |_| revoking.set(Some(grant.id.clone())), "Revoke" }
                    }
                    span { class: "c",
                        if grant.budget_writes { "Read and write" } else if grant.may_write { "Transaction edits only" } else { "Read only" }
                        span { class: "grant-dates", title: "Dates in UTC", "Granted {grant_day(grant.created_at)} · Expires {grant_day(grant.expires_at)}" }
                    }
                }
            }
        }
    }
}
