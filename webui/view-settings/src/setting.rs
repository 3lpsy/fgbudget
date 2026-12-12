use dioxus::prelude::*;
use fgbudget_webui_component_kit::{SectionError, SectionWaiting};
use fgbudget_webui_hook_resource::{BackendResource, ResourceState};

pub(crate) fn loaded<T: Clone + 'static>(
    mut resource: BackendResource<T>,
    title: &'static str,
) -> Result<T, Element> {
    match resource.state() {
        ResourceState::Ready(value) => Ok(value),
        ResourceState::Loading => Err(rsx! { SectionWaiting { title } }),
        ResourceState::Failed(error) => Err(rsx! {
            SectionError { title, error: error.to_string(), onretry: move |()| resource.restart() }
        }),
    }
}

pub(crate) fn on_off(on: bool) -> &'static str {
    if on { "On" } else { "Off" }
}

#[component]
pub(crate) fn Setting(label: &'static str, #[props(into)] value: String) -> Element {
    rsx! {
        div { class: "rw one setting-value",
            span { class: "p", "{label}" }
            span { class: "r", "{value}" }
        }
    }
}
