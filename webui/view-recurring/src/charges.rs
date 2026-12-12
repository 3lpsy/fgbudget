use dioxus::prelude::*;
use fgbudget_webui_component_kit::{ListCount, Section, SectionError, SectionWaiting};
use fgbudget_webui_hook_resource::{ResourceState, use_paged_list};
use fgbudget_webui_model::{Date, RecurringCharge};
use fgbudget_webui_money::amount;

use crate::words::day_words;

const TITLE: &str = "Charges";

/// `12 charges` when all are shown, `The newest 50` when the list goes on.
pub(crate) fn charges_line(shown: usize, has_more: bool) -> String {
    match (shown, has_more) {
        (_, true) => format!("The newest {shown}"),
        (1, false) => "1 charge".to_owned(),
        _ => format!("{shown} charges"),
    }
}

#[component]
fn ChargeRow(charge: RecurringCharge, category: String, today: Date) -> Element {
    rsx! {
        div { class: "rw rch",
            span { class: "p", "{day_words(charge.date, today)}" }
            span { class: "r n", "{amount(charge.amount)}" }
            span { class: "c trunc", "{category}" }
        }
    }
}

/// The transactions linked to one item, newest first, a step at a time. `names` are the
/// budget's categories by id, as the page already loaded them.
#[component]
pub(crate) fn Charges(item_id: String, names: Vec<(String, String)>, today: Date) -> Element {
    let mut charges = use_paged_list(
        move || item_id.clone(),
        |backend, id, page| async move { backend.recurring_charges_page(&id, page).await },
    );
    let listing = match charges.state() {
        ResourceState::Loading => {
            return rsx! {
                SectionWaiting { title: TITLE, rows: 3 }
            };
        }
        ResourceState::Failed(error) => {
            return rsx! {
                SectionError { title: TITLE, error: error.to_string(), onretry: move |()| charges.restart() }
            };
        }
        ResourceState::Ready((_, listing)) => listing,
    };
    let named = |id: Option<&str>| {
        let found = id.and_then(|id| names.iter().find(|(known, _)| known == id));
        found.map_or_else(|| "No category".to_owned(), |(_, name)| name.clone())
    };
    let shown = listing.items.len();
    let line = charges_line(shown, listing.has_more);
    rsx! {
        Section { title: TITLE,
            if listing.items.is_empty() {
                p { class: "body dim", "No charges linked yet." }
            }
            for charge in listing.items.iter().cloned() {
                ChargeRow { key: "{charge.id}", category: named(charge.category_id.as_deref()), charge, today }
            }
            if shown > 0 {
                ListCount { id: "rec-charge-count", line, shown, has_more: listing.has_more, is_busy: charges.is_reading(), onmore: move |()| charges.more() }
            }
        }
    }
}
