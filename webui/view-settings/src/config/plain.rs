use dioxus::prelude::*;
use fgbudget_webui_component_kit::{SectionError, SectionWaiting};
use fgbudget_webui_hook_resource::ResourceState;

use super::store::use_config;
use super::{ConfigSection, Group};

/// A section that is nothing but its group's settings, for the ones no feature section holds.
#[component]
pub(crate) fn PlainSection(title: &'static str, group: Group) -> Element {
    let mut resource = use_config().resource;
    match resource.state() {
        ResourceState::Ready(_) => rsx! { ConfigSection { title, group, is_listed: true } },
        ResourceState::Loading => rsx! { SectionWaiting { title } },
        ResourceState::Failed(error) => rsx! {
            SectionError { title, error: error.to_string(), onretry: move |()| resource.restart() }
        },
    }
}
