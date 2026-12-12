use dioxus::prelude::*;
use fgbudget_webui_model::{Date, Transaction};
use fgbudget_webui_provider_backend::use_api;

use crate::list::TransactionRow;

#[cfg(target_arch = "wasm32")]
fn day_of(stamp: &str) -> Option<Date> {
    let millis = js_sys::Date::parse(stamp);
    if !millis.is_finite() {
        return None;
    }
    let local = js_sys::Date::new(&millis.into());
    Date::new(
        local.get_full_year().try_into().ok()?,
        (local.get_month() + 1).try_into().ok()?,
        local.get_date().try_into().ok()?,
    )
    .ok()
}

#[cfg(not(target_arch = "wasm32"))]
fn day_of(stamp: &str) -> Option<Date> {
    stamp.get(..10)?.parse().ok()
}

#[component]
pub(crate) fn CategorizedDays(transactions: Vec<Transaction>) -> Element {
    let today = use_api().clock().today;
    let dated: Vec<_> = transactions
        .into_iter()
        .map(|row| (row.categorized_at.as_deref().and_then(day_of), row))
        .collect();
    rsx! {
        for group in dated.chunk_by(|a, b| a.0 == b.0) {
            {
                let date = group[0].0;
                let key = date.map(|day| day.to_string()).unwrap_or_default();
                let heading = date.map(|day| format!("Categorized {}", if day.month().year() == today.month().year() { day.short() } else { day.with_year() })).unwrap_or_else(|| "No category change recorded".to_owned());
                rsx! {
                    section { key: "{key}", aria_label: "{heading}",
                        h2 { class: "day", "{heading}" }
                        for (_, transaction) in group {
                            TransactionRow { key: "{transaction.id}", transaction: transaction.clone(), show_date: true }
                        }
                    }
                }
            }
        }
    }
}
