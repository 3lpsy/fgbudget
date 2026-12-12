use dioxus::prelude::*;
use fgbudget_webui_component_transactions::MergePair;
use fgbudget_webui_model::{MergeKind, Transaction};

/// Two transactions that look like one purchase, as the merge sheet shows a pair: who
/// entered the second one, then Merge or Not a duplicate. A pair offered as the two sides
/// of one transfer is linked instead, and both stay.
#[component]
pub(crate) fn DuplicateBody(
    id: String,
    transaction: Transaction,
    other: Transaction,
    entered_by: Option<String>,
    link: MergeKind,
) -> Element {
    if link == MergeKind::Transfer {
        return rsx! {
            p { class: "hint", "Money out of one account and into another, the same amount. Linking keeps both, as the two sides of one transfer." }
            MergePair { inbox_id: id, transaction, other, link }
        };
    }
    let entered = entered_by
        .map(|name| format!("The bank's, and one entered by {name}."))
        .unwrap_or_else(|| "The bank's, and one entered by hand.".to_owned());
    rsx! {
        p { class: "hint", "{entered} Merging keeps the bank's amount and date, and the category and notes that were entered." }
        MergePair { inbox_id: id, transaction, other, link }
    }
}
