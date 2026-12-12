use dioxus::prelude::*;

use super::focus::{Opener, wrap_tab};

/// A sheet over the page: from the bottom on a phone, centered on a desktop. It is a modal
/// dialog; Escape, Cancel and a press on the dimmed page all close it, Tab stays inside it and
/// the keyboard returns to what opened it. `head` replaces the title's place, for a sheet whose
/// first control says what it is.
#[component]
pub fn Sheet(
    #[props(into)] title: String,
    head: Option<Element>,
    #[props(default = "Cancel".to_owned(), into)] close_label: String,
    onclose: EventHandler<()>,
    children: Element,
) -> Element {
    let opener = use_hook(Opener::current);
    use_drop(move || opener.restore());
    rsx! {
        div { class: "scrim", onclick: move |_| onclose.call(()) }
        section {
            class: "sheet",
            role: "dialog",
            "aria-modal": "true",
            "aria-label": "{title}",
            tabindex: "-1",
            onkeydown: move |event| match event.key() {
                Key::Escape => onclose.call(()),
                Key::Tab if wrap_tab(event.modifiers().shift()) => event.prevent_default(),
                _ => {}
            },
            // Focus moves into the dialog, so the keyboard and a screen reader start there.
            onmounted: move |element| async move {
                let _ = element.set_focus(true).await;
            },
            div { class: "grab", "aria-hidden": "true" }
            div { class: "hd",
                if let Some(head) = head {
                    {head}
                } else {
                    h2 { "{title}" }
                }
                button { class: "x", r#type: "button", onclick: move |_| onclose.call(()), "{close_label}" }
            }
            {children}
        }
    }
}
