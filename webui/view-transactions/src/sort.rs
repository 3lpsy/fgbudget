use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Select, options};
use fgbudget_webui_model::{SortDirection, TransactionSort};

#[component]
pub(crate) fn SortControls(
    mut sort: Signal<TransactionSort>,
    mut direction: Signal<SortDirection>,
) -> Element {
    let field = sort();
    let (descending, ascending) = if field == TransactionSort::Amount {
        ("Highest first", "Lowest first")
    } else {
        ("Newest first", "Oldest first")
    };
    rsx! {
        div { class: "register-sort", role: "group", aria_label: "Transaction order",
            label { r#for: "tx-sort", "Sort by" }
            Select { id: "tx-sort", label: "Sort by", value: field.as_str(),
                options: options([("date", "Date"), ("categorized_at", "Categorized at"), ("amount", "Amount")]),
                onchange: move |value: String| {
                    let field = match value.as_str() {
                        "date" => TransactionSort::Date,
                        "categorized_at" => TransactionSort::CategorizedAt,
                        "amount" => TransactionSort::Amount,
                        _ => return,
                    };
                    sort.set(field);
                }
            }
            Select { id: "tx-direction", label: "Sort direction", value: direction().as_str(),
                options: options([("desc", descending), ("asc", ascending)]),
                onchange: move |value: String| {
                    let order = match value.as_str() {
                        "asc" => SortDirection::Asc,
                        "desc" => SortDirection::Desc,
                        _ => return,
                    };
                    direction.set(order);
                }
            }
        }
    }
}
