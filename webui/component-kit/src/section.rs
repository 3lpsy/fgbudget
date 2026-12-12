use dioxus::prelude::*;

use crate::button::{Button, ButtonKind};
use crate::state::Skeleton;

/// A titled run of rows: the title on a rule, a total or an action at its end.
#[component]
pub fn Section(
    #[props(into)] title: String,
    #[props(default)] total: String,
    action: Option<Element>,
    children: Element,
) -> Element {
    rsx! {
        section {
            div { class: "sec",
                h2 { "{title}" }
                if !total.is_empty() {
                    span { class: "n", "{total}" }
                }
                {action}
            }
            {children}
        }
    }
}

/// The section keeps its title and space while the rows load.
#[component]
pub fn SectionWaiting(#[props(into)] title: String, #[props(default = 2)] rows: usize) -> Element {
    rsx! { Section { title, Skeleton { rows } } }
}

/// A failed section keeps its retry action through subsequent refreshes.
#[component]
pub fn SectionError(
    #[props(into)] title: String,
    error: String,
    onretry: EventHandler<()>,
) -> Element {
    rsx! {
        Section { title,
            p { class: "body dim", role: "alert",
                "Could not load. {error} "
                button { class: "link", r#type: "button", onclick: move |_| onretry.call(()), "Try again" }
            }
        }
    }
}

/// A row asking before something is destroyed. It takes the place of the row it is about:
/// no dialog, nothing over the page.
#[component]
pub fn ConfirmRow(
    /// What will happen, with the thing's own name: "Revoke Laptop?"
    #[props(into)]
    question: String,
    #[props(default)] consequence: String,
    #[props(into)] confirm_label: String,
    onconfirm: EventHandler<()>,
    oncancel: EventHandler<()>,
) -> Element {
    rsx! {
        div { class: "rw confirm", role: "group", "aria-label": "{question}",
            span { class: "p", "{question}" }
            span { class: "r",
                Button { kind: ButtonKind::Quiet, onclick: move |_| oncancel.call(()), "Cancel" }
                Button { kind: ButtonKind::Danger, onclick: move |_| onconfirm.call(()), "{confirm_label}" }
            }
            span { class: "c", "{consequence}" }
        }
    }
}
