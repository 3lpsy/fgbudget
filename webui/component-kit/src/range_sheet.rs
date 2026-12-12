use dioxus::prelude::*;

use crate::{Field, Sheet, TextInput};

/// A span asked in a sheet: the usual spans one press away when `quick` gives any, then From
/// and To as fields of `kind` (`datetime-local` or `date`) with the ids `{id}-from` and
/// `{id}-to`. `message` says what is wrong with the span, under To. `children` sit between
/// the fields and the foot, for what else the span is asked with.
#[component]
pub fn RangeSheet(
    #[props(into)] title: String,
    #[props(into)] id: String,
    #[props(into)] kind: String,
    #[props(into)] from: String,
    #[props(into)] to: String,
    #[props(default)] message: String,
    quick: Option<Element>,
    onfrom: EventHandler<String>,
    onto: EventHandler<String>,
    onclose: EventHandler<()>,
    foot: Element,
    children: Element,
) -> Element {
    let is_invalid = !message.is_empty();
    rsx! {
        Sheet { title, onclose: move |()| onclose.call(()),
            if let Some(quick) = quick {
                div { class: "lquick", role: "group", "aria-label": "Usual ranges", {quick} }
            }
            Field { label: "From", for_id: "{id}-from",
                TextInput {
                    id: "{id}-from",
                    kind: kind.clone(),
                    value: from,
                    oninput: move |typed| onfrom.call(typed),
                }
            }
            Field { label: "To", for_id: "{id}-to", message,
                TextInput {
                    id: "{id}-to",
                    kind,
                    value: to,
                    is_invalid,
                    oninput: move |typed| onto.call(typed),
                }
            }
            {children}
            div { class: "foot", {foot} }
        }
    }
}
