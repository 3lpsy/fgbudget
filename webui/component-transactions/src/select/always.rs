use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Button, ButtonKind};
use fgbudget_webui_provider_backend::use_api;

use super::apply::{Always, always_rule};

/// After a bulk category change filed one payee's rows: the rule that keeps doing it, one press.
#[component]
pub(super) fn AlwaysOffer(always: Signal<Option<Always>>) -> Element {
    let (api, mut always) = (use_api(), always);
    let Some((who, category_id, category)) = always() else {
        return rsx! {};
    };
    rsx! {
        div { class: "pb", id: "sel-always",
            span { "Always file {who.name} under {category}?" }
            Button {
                kind: ButtonKind::Quiet,
                onclick: move |_| {
                    let (backend, rule) = (api.backend(), always_rule(&who.id, &category_id));
                    let said = format!("From now on {} is filed under {category}", who.name);
                    always.set(None);
                    api.act(said, async move { backend.create_rule(rule).await.map(|_| ()) });
                },
                "Always do this"
            }
        }
    }
}
