use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};
use fgbudget_webui_component_kit::{
    Button, EmptyState, ErrorState, Skeleton, Stale, TextInput, Toolbar,
};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_model::Payee;
use fgbudget_webui_provider_backend::use_api;

use crate::sheet::PayeeSheet;
use crate::sift::{matching, usage};

/// `/payees`.
#[component]
pub fn PayeesPage() -> Element {
    let api = use_api();
    let can_write = api.is_writer();
    let mut payees = use_backend_resource(|backend| async move { backend.payees().await });
    let mut search = use_signal(String::new);
    // `Some(None)` is a new payee, `Some(Some(payee))` an edit.
    let mut open = use_signal(|| None::<Option<Payee>>);
    let stale = payees.reload_error();
    let all = match payees.state() {
        ResourceState::Loading => {
            return rsx! {
                Skeleton { rows: 8 }
            };
        }
        ResourceState::Failed(error) => {
            return rsx! {
                ErrorState { message: error.to_string(), onretry: move |()| payees.restart() }
            };
        }
        ResourceState::Ready(all) => all,
    };
    let shown = matching(&all, &search());
    rsx! {
        div { class: "page",
            if let Some(error) = stale {
                Stale { message: error.to_string() }
            }
            Toolbar {
                search: rsx! {
                    TextInput {
                        id: "payee-search",
                        kind: "search",
                        value: search(),
                        placeholder: "Search payees",
                        icon: Icon::Search,
                        label: "Search payees",
                        oninput: move |typed| search.set(typed),
                    }
                },
                actions: rsx! {
                    if can_write {
                        Button { icon: Icon::Plus, onclick: move |_| open.set(Some(None)), "New payee" }
                    }
                },
            }
            if all.is_empty() {
                EmptyState { icon: Icon::Users, title: "No payees yet", text: "They are added as transactions arrive." }
            } else if shown.is_empty() {
                EmptyState { icon: Icon::Search, title: "Nothing matches" }
            }
            div { class: "cols",
                for payee in shown {
                    button {
                        key: "{payee.id}",
                        class: "rw",
                        r#type: "button",
                        disabled: !can_write,
                        onclick: {
                            let payee = payee.clone();
                            move |_| open.set(Some(Some(payee.clone())))
                        },
                        span { class: "p trunc", "{payee.name}" }
                        span { class: "r",
                            Glyph { icon: Icon::Right, size: IconSize::Small }
                        }
                        span { class: "c trunc", "{usage(&payee)}" }
                    }
                }
            }
        }
        if let Some(payee) = open() {
            PayeeSheet { payee, all, onclose: move |()| open.set(None) }
        }
    }
}
