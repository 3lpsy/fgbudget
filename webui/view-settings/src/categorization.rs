use dioxus::prelude::*;
use fgbudget_webui_hook_resource::use_backend_resource;

use crate::config::{ConfigSection, Group, Row};
use crate::setting::{loaded, on_off};

#[component]
pub(crate) fn Categorization() -> Element {
    let found = use_backend_resource(|backend| async move { backend.categorizer().await });
    let categorizer = match loaded(found, "AI categorization") {
        Ok(value) => value,
        Err(ui) => return ui,
    };
    let rows = vec![
        Row::setting(
            "FGBUDGET_CATEGORIZER_MODEL",
            "Model",
            categorizer.model.unwrap_or_else(|| "None".to_owned()),
        ),
        Row::setting(
            "FGBUDGET_INBOX_SURE_CONFIDENCE",
            "Sure from",
            format!("{}%", categorizer.sure_confidence),
        ),
        Row::setting(
            "FGBUDGET_INBOX_AUTO_APPLY",
            "Auto-apply",
            on_off(categorizer.auto_apply),
        ),
        Row::setting(
            "FGBUDGET_INBOX_AUTO_CONFIDENCE",
            "Auto-apply threshold",
            format!("{}%", categorizer.auto_apply_confidence),
        ),
    ];
    rsx! {
        ConfigSection { title: "AI categorization", total: on_off(categorizer.enabled), group: Group::Categorization,
            rows: if categorizer.enabled { rows } else { Vec::new() },
        }
    }
}
