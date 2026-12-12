use dioxus::prelude::*;
use fgbudget_webui_component_kit::{ErrorState, Skeleton, Stale};

use crate::resource::BackendResource;
use crate::state::ResourceState;

/// One resource drawn the shared way: `rows` of skeleton until it first loads, the error with
/// a retry if that fails, else `ready` with the value, under a line when a reload failed.
#[component]
pub fn Loaded<T: Clone + PartialEq + 'static>(
    resource: BackendResource<T>,
    #[props(default = 6)] rows: usize,
    ready: Callback<T, Element>,
) -> Element {
    let mut resource = resource;
    let stale = resource.reload_error();
    match resource.state() {
        ResourceState::Loading => rsx! {
            Skeleton { rows }
        },
        ResourceState::Failed(error) => rsx! {
            ErrorState { message: error.to_string(), onretry: move |()| resource.restart() }
        },
        ResourceState::Ready(value) => rsx! {
            if let Some(error) = stale {
                Stale { message: error.to_string() }
            }
            {ready.call(value)}
        },
    }
}
