use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ButtonKind {
    /// The one action a screen is for.
    #[default]
    Primary,
    Quiet,
    /// Destroys something.
    Danger,
    /// The quiet way in to a delete that is then confirmed. It never sits beside a primary.
    Remove,
}

impl ButtonKind {
    fn class(self) -> &'static str {
        match self {
            Self::Primary => "btn",
            Self::Quiet => "btn q",
            Self::Danger => "btn dan",
            Self::Remove => "btn rm",
        }
    }
}

/// A button. While `is_busy` it shows a spinner in place of its icon and takes no click, but
/// stays focusable: a disabled button would drop the keyboard's focus to the page.
#[component]
pub fn Button(
    #[props(default)] kind: ButtonKind,
    icon: Option<Icon>,
    #[props(default)] is_submit: bool,
    #[props(default)] is_wide: bool,
    #[props(default)] is_busy: bool,
    #[props(default)] is_disabled: bool,
    /// The name for a screen reader when the visible text is not enough.
    label: Option<String>,
    id: Option<String>,
    // A submit button can become a Stop button. Keep its callback owned across that transition.
    #[props(default)] onclick: EventHandler<MouseEvent>,
    children: Element,
) -> Element {
    let wide = if is_wide { " wide" } else { "" };
    let busy = if is_busy { " busy" } else { "" };
    rsx! {
        button {
            id,
            class: "{kind.class()}{wide}{busy}",
            r#type: if is_submit { "submit" } else { "button" },
            disabled: is_disabled,
            "aria-disabled": is_busy.then_some("true"),
            "aria-busy": is_busy.then_some("true"),
            "aria-label": label,
            onclick: move |event| {
                if is_busy {
                    // As if disabled: the click reaches no parent and a busy submit sends no form.
                    event.prevent_default();
                    event.stop_propagation();
                    return;
                }
                onclick.call(event);
            },
            if is_busy {
                span { class: "spin", "aria-hidden": "true" }
            } else if let Some(icon) = icon {
                Glyph { icon, size: IconSize::Small }
            }
            {children}
        }
    }
}

/// A button that is only an icon. `label` is its name.
#[component]
pub fn IconButton(
    icon: Icon,
    #[props(into)] label: String,
    #[props(default)] disabled: bool,
    onclick: EventHandler<MouseEvent>,
) -> Element {
    rsx! {
        button {
            class: "icbtn",
            r#type: "button",
            disabled,
            "aria-label": "{label}",
            title: "{label}",
            onclick: move |event| onclick.call(event),
            Glyph { icon }
        }
    }
}

/// A filter that is on or off.
#[component]
pub fn Chip(is_on: bool, onclick: EventHandler<MouseEvent>, children: Element) -> Element {
    rsx! {
        button {
            class: "chip",
            r#type: "button",
            "aria-pressed": "{is_on}",
            onmounted: move |element| {
                if is_on {
                    reveal(&element);
                }
            },
            onclick: move |event| onclick.call(event),
            {children}
        }
    }
}

/// Brings the chosen chip into view in a row that scrolls sideways, without moving the page.
#[cfg(target_arch = "wasm32")]
fn reveal(element: &MountedEvent) {
    if let Some(element) = element.data().downcast::<web_sys::Element>() {
        let options = web_sys::ScrollIntoViewOptions::new();
        options.set_block(web_sys::ScrollLogicalPosition::Nearest);
        options.set_inline(web_sys::ScrollLogicalPosition::Nearest);
        element.scroll_into_view_with_scroll_into_view_options(&options);
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn reveal(_element: &MountedEvent) {}
