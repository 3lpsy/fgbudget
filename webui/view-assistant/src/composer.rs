use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Button, FormProblem};

use crate::words::{checked, room_line};

/// Where the person writes. Enter sends, Shift and Enter starts a new line; while a turn is
/// out the draft stays editable and nothing more is sent.
#[component]
pub(crate) fn Composer(
    draft: Signal<String>,
    problem: Signal<String>,
    most: u32,
    is_busy: bool,
    can_propose: bool,
    onsend: EventHandler<String>,
    onstop: EventHandler<()>,
) -> Element {
    let mut draft = draft;
    let mut problem = problem;
    let send = use_callback(move |()| {
        if is_busy {
            return;
        }
        let wanted = checked(&draft.peek(), most);
        match wanted {
            Ok(text) => {
                draft.set(String::new());
                onsend.call(text);
            }
            Err(why) => problem.set(why),
        }
    });
    let selection = fgbudget_webui_component_transactions::use_selection();
    let ids = selection.picked();
    let current = draft();
    let room = room_line(&current, most);
    let hint = if can_propose {
        "Review suggested changes here or in Proposals."
    } else {
        "It reads the budget and changes nothing."
    };
    rsx! {
        form {
            class: "chat-compose",
            onsubmit: move |event| {
                event.prevent_default();
                send.call(());
            },
            div { class: "inp area",
                textarea {
                    id: "chat-message",
                    rows: "2",
                    placeholder: "Ask about this budget",
                    "aria-label": "Message",
                    value: "{current}",
                    oninput: move |event| {
                        if !problem.peek().is_empty() {
                            problem.set(String::new());
                        }
                        draft.set(event.value());
                    },
                    onkeydown: move |event| {
                        let is_plain = !event.modifiers().shift() && !event.is_composing();
                        if event.key() == Key::Enter && is_plain {
                            event.prevent_default();
                            send.call(());
                        }
                    },
                }
            }
            FormProblem { text: problem() }
            div { class: "chat-foot",
                span { class: "faint", "{hint}" }
                if let Some(room) = room {
                    span { class: "n faint", "{room}" }
                }
                if !ids.is_empty() && !selection.is_everything() {
                    Button {onclick:move |_| {
                        let context=format!("Selected transactions: {}",ids.join(", "));
                        let text=draft.peek().clone();
                        let next=if text.is_empty(){context}else{format!("{text}\n{context}")};
                        if next.chars().count()<=most as usize {draft.set(next);}else{problem.set("Select fewer transactions to fit this message".into());}
                    }, "Attach selection" }
                }
                if is_busy {Button {onclick:move |_|onstop.call(()),"Stop"}} else { Button { is_submit: true, "Send" } }
            }
        }
    }
}
