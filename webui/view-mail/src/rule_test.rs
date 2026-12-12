use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Button, ButtonKind, Field, FormProblem, Select, Tag, Tone};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_model::{
    MailCondition, MailMessage, MailQuery, MailRuleTest, MailRuleTestResult, PageRequest,
};
use fgbudget_webui_provider_backend::use_api;

/// How many of the newest messages a rule can be tried on.
const RECENT: u32 = 20;

/// What a test answered, beside the conditions it was asked about.
type Tried = Result<(Vec<MailCondition>, MailRuleTestResult), String>;

/// A recent message as the test's choice names it.
fn choice_words(message: &MailMessage) -> String {
    format!("{} · {}", message.subject, message.from_words())
}

/// One condition of the test and whether it held.
#[component]
fn Held(condition: MailCondition, holds: bool) -> Element {
    let (tone, said) = match holds {
        true => (Tone::Accent, "Holds"),
        false => (Tone::Plain, "Does not hold"),
    };
    rsx! {
        div { class: "rw one",
            span { class: "p trunc", "{condition.kind.label()} {condition.value}" }
            span { class: "r",
                Tag { tone, "{said}" }
            }
        }
    }
}

/// Tries the drafted conditions on one recent message and says which hold. Nothing is
/// saved and nothing is read again.
#[component]
pub(crate) fn RuleTest(conditions: Result<Vec<MailCondition>, &'static str>) -> Element {
    let api = use_api();
    let recent = use_backend_resource(|backend| async move {
        let first = PageRequest::first(RECENT);
        let page = backend.mail_page(MailQuery::default(), first).await?;
        Ok(page.items)
    });
    let mut chosen = use_signal(String::new);
    let mut answer = use_signal(|| None::<Tried>);
    let ResourceState::Ready(messages) = recent.state() else {
        return rsx! {};
    };
    let Some(newest) = messages.first() else {
        return rsx! {};
    };
    let message_id = Some(chosen()).filter(|id| !id.is_empty());
    let message_id = message_id.unwrap_or_else(|| newest.id.clone());
    let options: Vec<(String, String)> = messages
        .iter()
        .map(|message| (message.id.clone(), choice_words(message)))
        .collect();
    let asked = message_id.clone();
    let run = move |_| {
        let conditions = match conditions.clone() {
            Ok(conditions) => conditions,
            Err(why) => return answer.set(Some(Err(why.to_owned()))),
        };
        let backend = api.backend();
        let test = MailRuleTest {
            conditions: conditions.clone(),
            message_id: asked.clone(),
        };
        spawn(async move {
            let found = backend.test_mail_rule(test).await;
            let found = found.map_err(|error| error.to_string());
            answer.set(Some(found.map(|result| (conditions, result))));
        });
    };
    let (tried, problem) = match answer() {
        Some(Ok(tried)) => (Some(tried), String::new()),
        Some(Err(why)) => (None, why),
        None => (None, String::new()),
    };
    rsx! {
        div { class: "mtest",
            Field { label: "Try it on", for_id: "rule-test-message",
                Select {
                    id: "rule-test-message",
                    label: "Message to try",
                    options,
                    value: message_id,
                    onchange: move |id: String| {
                        answer.set(None);
                        chosen.set(id);
                    },
                }
            }
            Button { kind: ButtonKind::Quiet, onclick: run, "Test" }
            FormProblem { text: problem }
            if let Some((held, result)) = tried {
                div { id: "rule-test-result", role: "status",
                    p { class: "mverdict",
                        if result.is_match {
                            "It takes this message."
                        } else {
                            "It leaves this message."
                        }
                    }
                    for (index, (condition, holds)) in held.into_iter().zip(result.conditions).enumerate() {
                        Held { key: "{index}", condition, holds }
                    }
                }
            }
        }
    }
}
