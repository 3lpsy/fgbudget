use dioxus::prelude::*;

/// A label over a control, with one line under it for what is wrong.
#[component]
pub fn Field(
    #[props(into)] label: String,
    /// The id of the control the label names.
    #[props(into)]
    for_id: String,
    #[props(default)] message: String,
    children: Element,
) -> Element {
    rsx! {
        div { class: "field",
            label { r#for: "{for_id}", "{label}" }
            {children}
            if !message.is_empty() {
                p { class: "msg", id: "{for_id}-msg", role: "alert", "{message}" }
            }
        }
    }
}
