use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Button, FormProblem, Picks, Sheet};
use fgbudget_webui_model::{RecurringItem, RecurringPatch};
use fgbudget_webui_provider_backend::{use_api, use_write};

use crate::draft::Draft;
use crate::fields::DraftFields;

/// One item's name, category, cadence, amount or range, next date and set aside. Only what
/// changed is sent; nothing changed closes the sheet.
#[component]
pub(crate) fn EditSheet(
    item: RecurringItem,
    categories: Picks,
    onclose: EventHandler<()>,
) -> Element {
    let (api, write) = (use_api(), use_write());
    let draft = use_signal(|| Draft::of_item(&item));
    let onedit = use_callback(move |()| write.clear());
    let held = item.clone();
    let save = use_callback(move |()| {
        let patch = match draft.peek().patch(&held) {
            Ok(patch) => patch,
            Err(why) => return write.refuse(why),
        };
        if patch == RecurringPatch::default() {
            return onclose.call(());
        }
        let (backend, id) = (api.backend(), held.id.clone());
        write.submit(
            async move { backend.update_recurring(&id, patch).await },
            |_| "Saved".to_owned(),
            onclose,
        );
    });
    rsx! {
        Sheet { title: "Edit {item.name}", onclose,
            DraftFields { draft, categories, date_label: "Next due", onedit, onenter: save }
            FormProblem { text: write.problem() }
            div { class: "foot",
                Button { is_busy: write.is_busy(), onclick: move |_| save.call(()), "Save" }
            }
        }
    }
}
