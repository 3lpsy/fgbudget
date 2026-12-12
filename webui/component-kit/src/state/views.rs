use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};

use crate::button::{Button, ButtonKind};

/// What a page shows in place of content that does not exist yet: an icon, a title, one
/// line and, as children, the way forward.
#[component]
pub fn EmptyState(
    icon: Icon,
    #[props(into)] title: String,
    #[props(default)] text: String,
    children: Element,
) -> Element {
    rsx! {
        div { class: "empty",
            Glyph { icon, size: IconSize::Huge }
            h2 { "{title}" }
            if !text.is_empty() {
                p { "{text}" }
            }
            div { class: "acts", {children} }
        }
    }
}

/// A list that could not load at all, and the way to try again.
#[component]
pub fn ErrorState(#[props(into)] message: String, onretry: EventHandler<()>) -> Element {
    rsx! {
        div { class: "empty err", role: "alert",
            Glyph { icon: Icon::Alert, size: IconSize::Huge }
            h2 { "Could not load" }
            p { "{message}" }
            div { class: "acts",
                Button { kind: ButtonKind::Quiet, icon: Icon::Sync, onclick: move |_| onretry.call(()), "Try again" }
            }
        }
    }
}

/// A feature the server has switched off: what it is and where it is switched on. Quiet,
/// because nothing is broken.
#[component]
pub fn OffNote(
    #[props(into)] id: String,
    #[props(into)] title: String,
    #[props(into)] text: String,
) -> Element {
    rsx! {
        p { class: "body off", id: "{id}",
            b { "{title}" }
            " {text} "
            span { class: "faint", "The server's configuration turns it on." }
        }
    }
}

/// Why a form's last attempt did not go through, said under the form. Nothing while all is well.
#[component]
pub fn FormProblem(#[props(into)] text: String) -> Element {
    rsx! {
        if !text.is_empty() {
            p { class: "hint warn", role: "alert", "{text}" }
        }
    }
}

/// Rows standing in for a list that is loading, at the list's own row height.
#[component]
pub fn Skeleton(#[props(default = 6)] rows: usize) -> Element {
    rsx! {
        div { class: "skel", role: "status", "aria-label": "Loading",
            for index in 0..rows {
                i { key: "{index}" }
            }
        }
    }
}

/// A line over content that is still shown although its newest reload failed.
#[component]
pub fn Stale(#[props(into)] message: String) -> Element {
    rsx! {
        p { class: "stale", role: "status",
            Glyph { icon: Icon::Alert, size: IconSize::Small }
            "Showing what loaded last. {message}"
        }
    }
}

/// One toast: a confirmation, or a failure that stays until read. `action` names the one
/// thing it offers besides, such as Undo.
#[component]
pub fn ToastView(
    #[props(into)] text: String,
    is_error: bool,
    action: Option<String>,
    #[props(default)] onaction: EventHandler<()>,
    ondismiss: EventHandler<()>,
) -> Element {
    rsx! {
        div { class: if is_error { "toast bad" } else { "toast" }, role: if is_error { "alert" } else { "status" },
            Glyph { icon: if is_error { Icon::Alert } else { Icon::Check }, size: IconSize::Small }
            span { "{text}" }
            if let Some(action) = action {
                button { class: "act", r#type: "button", onclick: move |_| onaction.call(()), "{action}" }
            }
            button { r#type: "button", "aria-label": "Dismiss", onclick: move |_| ondismiss.call(()),
                Glyph { icon: Icon::Close, size: IconSize::Small }
            }
        }
    }
}
