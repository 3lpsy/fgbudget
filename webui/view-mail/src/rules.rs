use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{
    Button, ButtonKind, ConfirmRow, EmptyState, ErrorState, Skeleton, Stale, Toolbar,
};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_model::{Id, MAX_MAIL_RULES, MailRule, read_listing};
use fgbudget_webui_provider_backend::use_api;
use fgbudget_webui_sitemap::path;

use crate::choices::use_choices;
use crate::page::{Off, waiting};
use crate::rule_draft::RuleDraft;
use crate::rule_row::{Move, RuleRow};
use crate::rule_sheet::RuleSheet;

/// The sheet open over the rules: a new rule, or one being edited.
#[derive(Debug, Clone, PartialEq)]
enum Open {
    Add,
    Edit(Box<MailRule>),
}

/// `3 rules`, or `1 rule`.
pub(crate) fn rules_words(count: usize) -> String {
    match count {
        1 => "1 rule".to_owned(),
        _ => format!("{count} rules"),
    }
}

/// `/mail/rules`: the rules in the order they are tried. The first whose conditions all hold
/// takes a message; the rest never see it.
#[component]
pub fn MailRulesPage() -> Element {
    let api = use_api();
    let mut summary = use_backend_resource(|backend| async move { backend.mail_summary().await });
    let mut rules = use_backend_resource(|backend| async move {
        let most = u32::try_from(MAX_MAIL_RULES).unwrap_or(u32::MAX);
        let listing = read_listing(most, |request| {
            let backend = backend.clone();
            async move { backend.mail_rules_page(request).await }
        })
        .await?;
        Ok(listing.items)
    });
    let choices = use_choices();
    let mut open = use_signal(|| None::<Open>);
    let mut confirming = use_signal(|| None::<Id>);
    let close = use_callback(move |()| open.set(None));
    let onmove = use_callback(move |(id, position): Move| {
        let backend = api.backend();
        api.act(
            "",
            async move { backend.move_mail_rule(&id, position).await },
        );
    });
    let ondelete = use_callback(move |id: Id| confirming.set(Some(id)));
    let retry = use_callback(move |()| summary.restart());
    let state = summary.state();
    if let Some(shown) = waiting(&state, retry) {
        return rsx! {
            div { class: "page mailp", {shown} }
        };
    }
    if let ResourceState::Ready(found) = &state
        && !found.enabled
    {
        return rsx! {
            div { class: "page mailp",
                Off {}
            }
        };
    }
    let can_write = api.is_writer();
    let stale = rules.reload_error();
    let listed = match rules.state() {
        ResourceState::Loading => rsx! {
            Skeleton { rows: 4 }
        },
        ResourceState::Failed(error) => rsx! {
            ErrorState { message: error.to_string(), onretry: move |()| rules.restart() }
        },
        ResourceState::Ready(found) if found.is_empty() => rsx! {
            EmptyState { icon: Icon::Bolt, title: "No rules yet", text: "A rule sets aside or files the mail it takes." }
        },
        ResourceState::Ready(found) => {
            let count = found.len();
            rsx! {
                if let Some(error) = stale {
                    Stale { message: error.to_string() }
                }
                div { class: "mrules", role: "list", "aria-label": "Mail rules", id: "mail-rules",
                    for (index, rule) in found.into_iter().enumerate() {
                        if confirming() == Some(rule.id.clone()) {
                            RuleConfirm { key: "{rule.id}", rule, onclose: move |()| confirming.set(None) }
                        } else {
                            RuleRow {
                                key: "{rule.id}",
                                rule,
                                index,
                                count,
                                choices: choices.clone(),
                                can_write,
                                onedit: move |rule: MailRule| open.set(Some(Open::Edit(Box::new(rule)))),
                                onmove,
                                ondelete,
                            }
                        }
                    }
                }
            }
        }
    };
    let count = match rules.state() {
        ResourceState::Ready(found) => rules_words(found.len()),
        _ => String::new(),
    };
    let sheet = match open() {
        Some(Open::Add) => rsx! {
            RuleSheet { rule: None, draft: RuleDraft::blank(), choices, onclose: close }
        },
        Some(Open::Edit(rule)) => {
            let draft = RuleDraft::of_rule(&rule);
            rsx! {
                RuleSheet { rule: Some(*rule), draft, choices, onclose: close }
            }
        }
        None => rsx! {},
    };
    rsx! {
        div { class: "page mailp",
            p { class: "catk",
                Link { class: "link", to: path::MAIL, "All mail" }
            }
            Toolbar {
                label: "Mail rules",
                actions: rsx! {
                    if can_write {
                        Button { kind: ButtonKind::Quiet, icon: Icon::Plus, onclick: move |_| open.set(Some(Open::Add)), "Add rule" }
                    }
                },
                span { class: "fig", id: "rules-count", "{count}" }
            }
            {listed}
            {sheet}
        }
    }
}

/// The question that takes a rule's place in the list before it is deleted.
#[component]
fn RuleConfirm(rule: MailRule, onclose: EventHandler<()>) -> Element {
    let api = use_api();
    let id = rule.id.clone();
    let confirm = move |()| {
        let (backend, id) = (api.backend(), id.clone());
        api.act("Rule deleted", async move {
            backend.delete_mail_rule(&id).await
        });
        onclose.call(());
    };
    rsx! {
        ConfirmRow {
            question: "Delete {rule.name}?",
            consequence: "Mail it already took stays as it is.",
            confirm_label: "Delete",
            onconfirm: confirm,
            oncancel: move |()| onclose.call(()),
        }
    }
}
