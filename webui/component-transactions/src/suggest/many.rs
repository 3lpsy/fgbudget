use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};
use fgbudget_webui_model::{BackendError, Id, Transaction};
use fgbudget_webui_provider_backend::use_api;

use super::rows::{ReviewRow, review_rows};

/// The most rows one press asks about: the server's default `categorizer.suggest_max_items`.
pub const SUGGEST_MOST: usize = 20;

/// The selection bar's Suggest: asks the model about the rows named by `ids` and hands what
/// it proposes to `review`, for `SuggestReview` to show. A refusal goes to `onrefuse` in the
/// server's words. Nothing is written.
#[component]
pub fn SuggestMany(
    /// The rows on screen, for each answer's payee and amount.
    transactions: Vec<Transaction>,
    ids: Vec<Id>,
    review: Signal<Option<Vec<ReviewRow>>>,
    onrefuse: EventHandler<String>,
) -> Element {
    let api = use_api();
    let mut review = review;
    let mut is_asking = use_signal(|| false);
    let ask = move |_| {
        if *is_asking.peek() {
            return;
        }
        let (backend, ids, shown) = (api.backend(), ids.clone(), transactions.clone());
        is_asking.set(true);
        spawn(async move {
            let answer = backend.suggest_many(ids).await;
            is_asking.set(false);
            match answer {
                Ok(found) => review.set(Some(review_rows(&shown, &found))),
                Err(BackendError::Unauthenticated) => {
                    api.handle_error(&BackendError::Unauthenticated);
                }
                Err(error) => onrefuse.call(error.to_string()),
            }
        });
    };
    let is_busy = is_asking();
    rsx! {
        button {
            class: if is_busy { "btn q busy" } else { "btn q" },
            id: "sel-suggest",
            r#type: "button",
            disabled: is_busy,
            onclick: ask,
            if is_busy {
                span { class: "spin", "aria-hidden": "true" }
            } else {
                Glyph { icon: Icon::Spark, size: IconSize::Small }
            }
            "Suggest"
        }
    }
}
