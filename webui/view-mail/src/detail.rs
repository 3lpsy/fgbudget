use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{EmptyState, Stale};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_sitemap::path;

use crate::bar::DeleteSheet;
use crate::body::Body;
use crate::candidates::Candidates;
use crate::choices::use_choices;
use crate::edit::EditSheet;
use crate::head::Head;
use crate::page::waiting;
use crate::read::WhatWasRead;
use crate::rule_draft::RuleDraft;
use crate::rule_sheet::RuleSheet;

/// The sheet open over the message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Open {
    Edit,
    Rule,
    Delete,
}

/// `/mail/:id`: one message, what was read of it and what became of it, and what a person
/// can do about it.
#[component]
pub fn MailMessagePage(id: String) -> Element {
    let nav = use_navigator();
    let asked = id.clone();
    let mut detail = use_backend_resource(move |backend| {
        let id = asked.clone();
        async move { backend.mail_message(&id).await }
    });
    let choices = use_choices();
    let mut open = use_signal(|| None::<Open>);
    let close = use_callback(move |()| open.set(None));
    let leave = use_callback(move |()| {
        open.set(None);
        let _ = nav.replace(path::MAIL);
    });
    let retry = use_callback(move |()| detail.restart());
    let stale = detail.reload_error();
    let state = detail.state();
    if let ResourceState::Failed(error) = &state
        && error.is_not_found()
    {
        return rsx! {
            div { class: "page mailp",
                EmptyState { icon: Icon::Search, title: "No such message", text: "It may have been deleted.",
                    Link { class: "btn", to: path::MAIL, "All mail" }
                }
            }
        };
    }
    if let Some(shown) = waiting(&state, retry) {
        return rsx! {
            div { class: "page mailp", {shown} }
        };
    }
    let ResourceState::Ready(found) = state else {
        return rsx! {};
    };
    let message = found.message.clone();
    rsx! {
        div { class: "page mailp",
            p { class: "catk",
                Link { class: "link", to: path::MAIL, "All mail" }
            }
            if let Some(error) = stale {
                Stale { message: error.to_string() }
            }
            Head { detail: found.clone(), onopen: move |sheet: Open| open.set(Some(sheet)) }
            if !found.candidates.is_empty() {
                Candidates { id: message.id.clone(), candidates: found.candidates.clone() }
            }
            WhatWasRead { detail: found.clone(), choices: choices.clone() }
            Body { detail: found.clone() }
            match open() {
                Some(Open::Edit) => rsx! {
                    EditSheet { message: message.clone(), choices: choices.clone(), onclose: close }
                },
                Some(Open::Rule) => rsx! {
                    RuleSheet { rule: None, draft: RuleDraft::of_message(&message), choices, onclose: close }
                },
                Some(Open::Delete) => rsx! {
                    DeleteSheet { ids: vec![message.id.clone()], onclose: close, ondeleted: leave }
                },
                None => rsx! {},
            }
        }
    }
}
