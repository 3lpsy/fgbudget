use std::rc::Rc;

use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};
use fgbudget_webui_component_kit::{Button, FormProblem, Sheet, Tag, Tone};
use fgbudget_webui_model::{Backend, BackendError, BulkAction, BulkDone, BulkInput, Id, Skipped};
use fgbudget_webui_money::amount;
use fgbudget_webui_provider_backend::{use_api, use_write};

use super::rows::{ReviewRow, by_category, preticked};
use crate::select::{done_toast, toggled};

/// Files each group under its category: one bulk write per category, since a bulk write sets
/// one. What all of them did comes back as one answer, so one toast undoes all of it. After
/// a first success a failure ends the run and counts what was not sent as skipped.
async fn apply_all(
    backend: Rc<dyn Backend>,
    groups: Vec<(Id, Vec<Id>)>,
) -> Result<BulkDone, BackendError> {
    let mut all = BulkDone {
        applied: 0,
        skipped: Vec::new(),
        previous: Vec::new(),
        common_payee: None,
    };
    let mut left = groups.into_iter();
    while let Some((category_id, ids)) = left.next() {
        let input = BulkInput {
            ids: ids.clone(),
            filter: None,
            action: BulkAction::SetCategory {
                category_id: Some(category_id),
            },
        };
        match backend.bulk_transactions(input).await {
            Ok(done) => {
                all.applied += done.applied;
                all.skipped.extend(done.skipped);
                all.previous.extend(done.previous);
            }
            Err(error) if all.applied == 0 && all.skipped.is_empty() => return Err(error),
            Err(_) => {
                let unsent = ids
                    .into_iter()
                    .chain(left.by_ref().flat_map(|(_, ids)| ids));
                all.skipped.extend(unsent.map(|id| Skipped {
                    id,
                    reason: "unsent".to_owned(),
                }));
            }
        }
    }
    Ok(all)
}

/// What the model proposes for several transactions, one line each: tick the ones to file
/// and apply them together. A row a category came back for starts ticked; one without says
/// why and cannot be ticked. `ondone` runs after the rows were filed, before the close.
#[component]
pub fn SuggestReview(
    rows: Vec<ReviewRow>,
    onclose: EventHandler<()>,
    #[props(default)] ondone: EventHandler<()>,
) -> Element {
    let (api, write) = (use_api(), use_write());
    let first = rows.clone();
    let mut ticked = use_signal(move || preticked(&first));
    let held = ticked();
    let groups = by_category(&rows, &held);
    let count: usize = groups.iter().map(|(_, ids)| ids.len()).sum();
    let finish = use_callback(move |()| {
        ondone.call(());
        onclose.call(());
    });
    let apply = move |_| {
        let (backend, groups) = (api.backend(), groups.clone());
        // Only whether a category is set chooses the toast's verb: "Categorized".
        let action = BulkAction::SetCategory {
            category_id: Some(String::new()),
        };
        write.submit(
            async move { apply_all(backend, groups).await },
            move |done: &BulkDone| {
                done_toast(api, &action, done);
                String::new()
            },
            finish,
        );
    };
    let listed: Vec<(ReviewRow, bool)> = rows
        .into_iter()
        .map(|row| {
            let is_on = held.contains(&row.id);
            (row, is_on)
        })
        .collect();
    rsx! {
        Sheet { title: "Suggested categories", onclose,
            div { class: "pick sugrev", role: "group", "aria-label": "Suggestions",
                for (row, is_on) in listed {
                    button {
                        key: "{row.id}",
                        class: "rw sugrow",
                        r#type: "button",
                        disabled: row.category.is_none() || write.is_busy(),
                        "aria-pressed": "{is_on}",
                        onclick: {
                            let id = row.id.clone();
                            move |_| {
                                let next = toggled(&ticked.peek(), &id);
                                ticked.set(next);
                            }
                        },
                        span { class: if is_on { "ck on" } else { "ck" }, "aria-hidden": "true",
                            if is_on {
                                Glyph { icon: Icon::Check, size: IconSize::Small }
                            }
                        }
                        span { class: "p trunc", "{row.payee}" }
                        span { class: "r",
                            span { class: "n", "{amount(row.amount)}" }
                        }
                        if let Some((_, name)) = &row.category {
                            span { class: "c",
                                "{name}"
                                Tag { tone: if row.is_sure { Tone::Accent } else { Tone::Plain },
                                    if row.is_sure { "sure" } else { "not sure" }
                                }
                            }
                        } else {
                            span { class: "c", "{row.reason}" }
                        }
                    }
                }
            }
            FormProblem { text: write.problem() }
            div { class: "foot", id: "sug-apply",
                Button { is_busy: write.is_busy(), is_disabled: count == 0, onclick: apply, "Apply {count}" }
            }
        }
    }
}
