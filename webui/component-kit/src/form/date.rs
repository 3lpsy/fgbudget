use dioxus::prelude::*;
use fgbudget_webui_model::{Date, date_format};

use super::TextInput;

/// Complete dates travel as ISO. An incomplete value stays in the draft so the form's
/// normal validation can refuse it without discarding the person's typing.
#[component]
pub fn DateInput(
    #[props(into)] id: String,
    #[props(into)] value: String,
    #[props(default)] is_bare: bool,
    oninput: EventHandler<String>,
) -> Element {
    let shown = value.parse::<Date>().map(Date::for_input).unwrap_or(value);
    rsx! {
        TextInput {
            id,
            value: shown,
            placeholder: date_format().to_owned(),
            is_bare,
            oninput: move |text: String| {
                let value = Date::from_input(&text).map(|day| day.to_string()).unwrap_or(text);
                oninput.call(value);
            },
        }
    }
}
