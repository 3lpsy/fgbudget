use dioxus::prelude::*;
use fgbudget_webui_model::{Date, LogEntry};

use crate::offset::offset_at;
use crate::words::{day_before, field_pairs, level_word, time_of_day};

/// The names of the columns a wide screen lines the records up in.
#[component]
pub(crate) fn LogHead() -> Element {
    rsx! {
        div { class: "lhead", "aria-hidden": "true",
            span { "Time" }
            span { "Level" }
            span { "Message" }
            span { "From" }
            span { "Request" }
        }
    }
}

/// One record: when, how bad and what; where it came from; its fields, each pair in one
/// piece; and its request as a chip that narrows the log to it.
#[component]
pub(crate) fn LogRow(entry: LogEntry, today: Date, onrequest: EventHandler<String>) -> Element {
    let fields = field_pairs(&entry);
    // Its own offset: a record from before a daylight-saving change keeps the time it had.
    let offset_seconds = offset_at(entry.at_ms);
    let day = day_before(entry.at_ms, offset_seconds, today);
    rsx! {
        li { class: "lrow", "data-level": "{entry.level.as_str()}",
            span { class: "ltime",
                if let Some(day) = day {
                    span { class: "lday", "{day} " }
                }
                "{time_of_day(entry.at_ms, offset_seconds)}"
            }
            span { class: "llvl", "{level_word(entry.level)}" }
            span { class: "lmsg", "{entry.message}" }
            span { class: "lsrc", "{entry.target}" }
            if !fields.is_empty() {
                span { class: "lfields",
                    for (name , value) in fields {
                        span { key: "{name}", class: "lf",
                            b { "{name}" }
                            "{value}"
                        }
                    }
                }
            }
            if let Some(id) = entry.request_id.clone() {
                button {
                    class: "lreq",
                    r#type: "button",
                    "aria-label": "Show only request {id}",
                    title: "Show only this request",
                    onclick: {
                        let id = id.clone();
                        move |_| onrequest.call(id.clone())
                    },
                    span { class: "code", "{id}" }
                }
            }
        }
    }
}
