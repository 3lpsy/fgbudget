use dioxus::prelude::*;
use fgbudget_webui_component_kit::Section;
use fgbudget_webui_hook_resource::use_backend_resource;

use crate::setting::{Setting, loaded, on_off};

/// How money and dates read in the open budget. The budget file holds these, not the server.
#[component]
pub(crate) fn Formatting() -> Element {
    let found = use_backend_resource(|backend| async move { backend.locale().await });
    let locale = match loaded(found, "Budget formatting") {
        Ok(value) => value,
        Err(ui) => return ui,
    };
    let day = [
        "Sunday",
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
    ]
    .get(usize::from(locale.first_day_of_week))
    .copied()
    .unwrap_or("Unknown");
    let number = match locale.number_format.as_str() {
        "comma-dot" => "1,234,567.89",
        "dot-comma" => "1.234.567,89",
        "space-comma" => "1 234 567,89",
        "apostrophe-dot" => "1'234'567.89",
        "comma-dot-in" => "12,34,567.89",
        other => other,
    };
    rsx! {
        Section { title: "Budget formatting",
            Setting { label: "Currency", value: format!("{} ({})", locale.currency, locale.currency_symbol) }
            Setting { label: "Number format", value: number }
            Setting { label: "Decimal places", value: locale.decimal_places.to_string() }
            Setting { label: "Hide fractions", value: on_off(locale.hide_fraction) }
            Setting { label: "Date format", value: locale.date_format }
            Setting { label: "Week starts", value: day }
        }
    }
}
