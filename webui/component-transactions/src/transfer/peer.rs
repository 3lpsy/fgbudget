use crate::use_editor;
use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Button, ButtonKind, FormProblem};
use fgbudget_webui_provider_backend::use_api;

#[component]
pub(crate) fn OtherSide(peer_id: String) -> Element {
    let (api, editor, nav) = (use_api(), use_editor(), use_navigator());
    let mut loading = use_signal(|| false);
    let mut problem = use_signal(String::new);
    rsx! {
        Button { kind: ButtonKind::Quiet, is_busy: loading(), is_disabled: loading(), onclick: move |_| {
            let (backend, id) = (api.backend(), peer_id.clone());
            if *loading.peek() { return; }
            let context = super::budget_key(api);
            if context.is_none() { return; }
            loading.set(true);
            problem.set(String::new());
            spawn(async move {
                let result = backend.transaction(&id).await;
                if context != super::budget_key(api) { return; }
                match result {
                    Ok(peer) => {
                        nav.push(fgbudget_webui_sitemap::path::account(&peer.account_id));
                        editor.edit(peer);
                    }
                    Err(error) => {
                        loading.set(false);
                        problem.set(error.to_string());
                    }
                }
            });
        }, "View other side" }
        FormProblem { text: problem() }
    }
}
