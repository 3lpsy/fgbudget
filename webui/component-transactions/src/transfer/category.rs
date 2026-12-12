use dioxus::prelude::*;
use fgbudget_webui_component_kit::{ErrorState, Picker, picks};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_model::category_choices;

#[component]
pub(crate) fn BoundaryCategory(
    id: String,
    value: String,
    onchange: EventHandler<String>,
) -> Element {
    let mut groups = use_backend_resource(|backend| async move { backend.category_groups().await });
    match groups.state() {
        ResourceState::Ready(groups) => rsx! {
            div { class: "fld",
                label { r#for: "{id}", "On-budget category" }
                Picker { id: id.clone(), label: "On-budget category", placeholder: "Choose a category", options: picks(category_choices(&groups, None)), value, onchange }
            }
        },
        ResourceState::Loading => {
            rsx! { p { class: "hint", role: "status", "Loading categories…" } }
        }
        ResourceState::Failed(error) => {
            rsx! { ErrorState { message: error.to_string(), onretry: move |()| groups.restart() } }
        }
    }
}
