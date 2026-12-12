use dioxus::prelude::*;
use fgbudget_webui_component_kit::{
    Button, Field, FormProblem, Picker, Select, Sheet, TextInput, Toggle, options,
};
use fgbudget_webui_model::{MailReader, MailRule, MailRulePatch};
use fgbudget_webui_provider_backend::{use_api, use_write};

use crate::choices::Choices;
use crate::rule_conditions::Conditions;
use crate::rule_draft::RuleDraft;
use crate::rule_test::RuleTest;

/// What a rule does with what it takes: set it aside, or name what its transaction gets and
/// which readers read it.
#[component]
fn Actions(draft: Signal<RuleDraft>, choices: Choices, onedit: EventHandler<()>) -> Element {
    let mut draft = draft;
    let current = draft();
    let readers = options(MailReader::ALL.map(|reader| (reader.as_str(), reader.label())));
    rsx! {
        div { class: "field rfv",
            span { class: "lab", "Ignore what it takes" }
            Toggle {
                label: "Ignore what it takes",
                is_on: current.ignore,
                onchange: move |is_on: bool| {
                    onedit.call(());
                    draft.write().ignore = is_on;
                },
            }
        }
        if !current.ignore {
            Field { label: "Payee", for_id: "rule-payee",
                Picker {
                    id: "rule-payee",
                    label: "Payee",
                    options: choices.payee_picks(),
                    value: current.payee_id.clone(),
                    onchange: move |id: String| {
                        onedit.call(());
                        draft.write().payee_id = id;
                    },
                }
            }
            Field { label: "Category", for_id: "rule-category",
                Picker {
                    id: "rule-category",
                    label: "Category",
                    options: choices.category_picks(),
                    value: current.category_id.clone(),
                    onchange: move |id: String| {
                        onedit.call(());
                        draft.write().category_id = id;
                    },
                }
            }
            div { class: "mf2",
                Field { label: "Account", for_id: "rule-account",
                    Select {
                        id: "rule-account",
                        label: "Account",
                        options: choices.account_options("The mail account"),
                        value: current.account_id.clone(),
                        onchange: move |id: String| {
                            onedit.call(());
                            draft.write().account_id = id;
                        },
                    }
                }
                Field { label: "Read by", for_id: "rule-reader",
                    Select {
                        id: "rule-reader",
                        label: "Read by",
                        options: readers,
                        value: current.reader.as_str(),
                        onchange: move |value: String| {
                            onedit.call(());
                            draft.write().reader = MailReader::named(&value);
                        },
                    }
                }
            }
        }
    }
}

/// Adds a rule, last, or edits `rule`. The test tries what is drafted, saved or not.
#[component]
pub(crate) fn RuleSheet(
    rule: Option<MailRule>,
    draft: RuleDraft,
    choices: Choices,
    onclose: EventHandler<()>,
) -> Element {
    let (api, write) = (use_api(), use_write());
    let mut held = use_signal(|| draft);
    let onedit = use_callback(move |()| write.clear());
    let editing = rule.clone();
    let save = use_callback(move |()| {
        let backend = api.backend();
        let current = held.peek().clone();
        match &editing {
            Some(rule) => {
                let patch = match current.patch(rule) {
                    Ok(patch) => patch,
                    Err(why) => return write.refuse(why),
                };
                if patch == MailRulePatch::default() {
                    return onclose.call(());
                }
                let id = rule.id.clone();
                write.submit(
                    async move { backend.update_mail_rule(&id, patch).await },
                    |_| "Rule saved".to_owned(),
                    onclose,
                );
            }
            None => {
                let input = match current.input() {
                    Ok(input) => input,
                    Err(why) => return write.refuse(why),
                };
                write.submit(
                    async move { backend.create_mail_rule(input).await },
                    |_| "Rule added".to_owned(),
                    onclose,
                );
            }
        }
    });
    let current = held();
    let title = match &rule {
        Some(rule) => format!("Edit {}", rule.name),
        None => "New rule".to_owned(),
    };
    let label = if rule.is_some() { "Save" } else { "Add rule" };
    rsx! {
        Sheet { title, onclose,
            div { class: "rform",
                Field { label: "Name", for_id: "rule-name",
                    TextInput {
                        id: "rule-name",
                        value: current.name.clone(),
                        oninput: move |text: String| {
                            write.clear();
                            held.write().name = text;
                        },
                    }
                }
                Conditions { draft: held, onedit }
                Actions { draft: held, choices, onedit }
                RuleTest { conditions: current.checked_conditions() }
            }
            FormProblem { text: write.problem() }
            div { class: "foot",
                Button { is_busy: write.is_busy(), onclick: move |_| save.call(()), "{label}" }
            }
        }
    }
}
