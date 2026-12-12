use dioxus::prelude::*;
use fgbudget_webui_component_kit::Section;
use fgbudget_webui_model::{Rule, TopPayee};
use fgbudget_webui_money::amount;
use fgbudget_webui_sitemap::path;

/// Who most of the category's money went to in the period. A press narrows the list to one.
#[component]
pub(crate) fn TopPayees(
    payees: Vec<TopPayee>,
    chosen: String,
    onpick: EventHandler<String>,
) -> Element {
    let rows: Vec<(String, String, u32, i64, bool)> = payees
        .into_iter()
        .map(|payee| {
            let id = payee.payee_id.unwrap_or_default();
            let is_on = !id.is_empty() && id == chosen;
            (id, payee.payee_name, payee.count, payee.amount, is_on)
        })
        .collect();
    rsx! {
        Section { title: "Top payees",
            if rows.is_empty() {
                p { class: "body dim", "Nothing in this period." }
            }
            div { role: "list",
                for (index, (id, name, count, total, is_on)) in rows.into_iter().enumerate() {
                    button {
                        key: "{index}",
                        class: "rw one",
                        role: "listitem",
                        r#type: "button",
                        disabled: id.is_empty(),
                        "aria-pressed": "{is_on}",
                        onclick: move |_| onpick.call(id.clone()),
                        span { class: "p trunc",
                            if name.is_empty() { "No payee" } else { "{name}" }
                        }
                        span { class: "r",
                            span { class: "dim", "{count}" }
                            span { class: "n", "{amount(total)}" }
                        }
                    }
                }
            }
        }
    }
}

/// The rules that file into the category.
#[component]
pub(crate) fn FilingRules(rules: Vec<Rule>) -> Element {
    rsx! {
        Section {
            title: "Rules",
            action: rsx! {
                Link { class: "link", to: path::RULES, "All rules" }
            },
            if rules.is_empty() {
                p { class: "body dim", "No rule files into this category." }
            }
            div { role: "list",
                for rule in rules {
                    div { key: "{rule.id}", class: "rw", role: "listitem",
                        span { class: "p", "{rule.summary}" }
                        span { class: "c", "{rule.outcome}" }
                    }
                }
            }
        }
    }
}
