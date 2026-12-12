use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{
    Button, ButtonKind, Field, FormProblem, IconButton, Select, Sheet, TextInput, Toggle,
};
use fgbudget_webui_model::{ReferenceDocument, ReferenceJob};
use fgbudget_webui_provider_backend::{use_api, use_write};
use fgbudget_webui_sitemap::path;

use crate::choices::Choices;
use crate::job_draft::{JobDraft, RuleDraft};

/// One rule row: the words a line holds and the category it gives, and its removal.
#[component]
fn RuleRow(index: usize, draft: Signal<JobDraft>, choices: Choices) -> Element {
    let mut draft = draft;
    let rule = draft().rules.get(index).cloned().unwrap_or_default();
    rsx! {
        div { class: "rrule",
            TextInput {
                id: "reference-rule-{index}",
                value: rule.contains,
                placeholder: "Words in the line",
                label: "Words in the line",
                oninput: move |text: String| {
                    if let Some(rule) = draft.write().rules.get_mut(index) {
                        rule.contains = text;
                    }
                },
            }
            Select {
                id: "reference-rule-category-{index}",
                label: "Category",
                options: choices.category_options(),
                value: rule.category_id,
                onchange: move |id: String| {
                    if let Some(rule) = draft.write().rules.get_mut(index) {
                        rule.category_id = id;
                    }
                },
            }
            IconButton { icon: Icon::Trash, label: "Remove the rule", onclick: move |_| {
                let mut current = draft.write();
                if index < current.rules.len() {
                    current.rules.remove(index);
                }
            } }
        }
    }
}

/// A job over a used document: the days and account it looks at, whether the model helps,
/// and the rules that decide first. It runs on the server; the job's page follows it.
#[component]
pub(crate) fn JobSheet(
    document: ReferenceDocument,
    is_model_on: bool,
    choices: Choices,
    onclose: EventHandler<()>,
) -> Element {
    let (api, write) = (use_api(), use_write());
    let nav = use_navigator();
    let mut draft = use_signal(|| JobDraft::new(api.clock().today, is_model_on));
    let id = document.id.clone();
    let start = use_callback(move |()| {
        let input = match draft.peek().input() {
            Ok(input) => input,
            Err(why) => return write.refuse(why),
        };
        let (backend, id) = (api.backend(), id.clone());
        write.submit(
            async move { backend.start_reference_job(&id, input).await },
            move |job: &ReferenceJob| {
                let _ = nav.push(NavigationTarget::Internal(path::reference_job(&job.id)));
                "Job started".to_owned()
            },
            onclose,
        );
    });
    let current = draft();
    rsx! {
        Sheet { title: "Run a job over {document.title}", onclose,
            div { class: "rform",
                div { class: "rf2",
                    Field { label: "From", for_id: "reference-from",
                        TextInput { id: "reference-from", kind: "date", value: current.from.clone(), oninput: move |text: String| draft.write().from = text }
                    }
                    Field { label: "To", for_id: "reference-to",
                        TextInput { id: "reference-to", kind: "date", value: current.to.clone(), oninput: move |text: String| draft.write().to = text }
                    }
                }
                Field { label: "Account", for_id: "reference-account",
                    Select {
                        id: "reference-account",
                        label: "Account",
                        options: choices.account_options(),
                        value: current.account_id.clone(),
                        onchange: move |id: String| draft.write().account_id = id,
                    }
                }
                div { class: "field rfv",
                    span { class: "lab", "Include categorized transactions" }
                    Toggle { label: "Include categorized transactions", is_on: current.include_categorized, onchange: move |is_on: bool| draft.write().include_categorized = is_on }
                }
                if is_model_on {
                    div { class: "field rfv",
                        span { class: "lab", "Ask the model where no rule decides" }
                        Toggle { label: "Ask the model where no rule decides", is_on: current.use_model, onchange: move |is_on: bool| draft.write().use_model = is_on }
                    }
                }
                div { class: "field",
                    span { class: "lab", "Rules" }
                    p { class: "hint", "A line that holds the words gets the category, before the model is asked." }
                    for index in 0..current.rules.len() {
                        RuleRow { key: "{index}", index, draft, choices: choices.clone() }
                    }
                    if current.is_rule_addable() {
                        Button {
                            kind: ButtonKind::Quiet,
                            icon: Icon::Plus,
                            id: "reference-add-rule",
                            onclick: move |_| draft.write().rules.push(RuleDraft::default()),
                            "Add a rule"
                        }
                    }
                }
            }
            p { class: "hint", "Every change it finds waits as a proposal for you to approve." }
            FormProblem { text: write.problem() }
            div { class: "foot",
                Button { is_busy: write.is_busy(), id: "reference-start", onclick: move |_| start.call(()), "Run" }
            }
        }
    }
}
