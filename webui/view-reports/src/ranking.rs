use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Section, Sheet};
use fgbudget_webui_model::{CategorySeries, Month};

use crate::overview::money;

/// The categories by what they spent, largest first. The Uncategorized pseudo category is
/// not ranked: it closes the list, marked, whatever it adds up to. `files` is where its rows
/// are listed.
#[component]
pub(crate) fn Ranking(
    categories: Vec<CategorySeries>,
    months: Vec<Month>,
    files: Option<String>,
) -> Element {
    let mut all = use_signal(|| false);
    let mut selected = use_signal(|| None::<String>);
    let stored = categories.iter().filter(|row| !row.pseudo);
    let mut ranked: Vec<_> = stored.map(|row| (row, row.total())).collect();
    ranked.sort_by_key(|(_, amount)| std::cmp::Reverse(*amount));
    let pseudo = categories.iter().find(|row| row.pseudo);
    let peak = ranked
        .iter()
        .map(|(_, amount)| amount.unsigned_abs())
        .chain(pseudo.map(|row| row.total().unsigned_abs()))
        .max()
        .unwrap_or(0)
        .max(1);
    let limit = if all() { ranked.len() } else { 5 };
    rsx! {
        Section { title: "Spending by category",
            if ranked.is_empty() && pseudo.is_none() {
                p { class: "body dim", "No categorized spending in this period." }
            }
            div { class: "report-ranks", "aria-label": "Spending by category",
                for (row, total) in ranked.iter().take(limit).copied() {
                    {
                        let id = row.category_id.clone();
                        let width = u128::from(total.unsigned_abs()) * 10000 / u128::from(peak);
                        rsx! {
                            button { key: "{row.category_id}", class: "rank-row tr", r#type: "button",
                                "data-minor": "{total}", "aria-haspopup": "dialog",
                                onclick: move |_| selected.set(Some(id.clone())),
                                span { class: "nm", "{row.category_name}" }
                                span { class: "n", "{money(total)}" }
                                span { class: "rank-group", "{row.group_name}" }
                                svg { class: "rank-bar", view_box: "0 0 10000 2", "preserveAspectRatio": "none", "aria-hidden": "true",
                                    rect { class: if total < 0 { "refund" } else { "" }, width: "{width}", height: "2" }
                                }
                            }
                        }
                    }
                }
                if let Some(row) = pseudo {
                    {
                        let (id, total) = (row.category_id.clone(), row.total());
                        let width = u128::from(total.unsigned_abs()) * 10000 / u128::from(peak);
                        rsx! {
                            button { class: "rank-row tr pseudo", id: "rank-unfiled", r#type: "button",
                                "data-minor": "{total}", "aria-haspopup": "dialog",
                                onclick: move |_| selected.set(Some(id.clone())),
                                span { class: "nm", "{row.category_name}" }
                                span { class: "n", "{money(total)}" }
                                span { class: "rank-group", "No category" }
                                svg { class: "rank-bar", view_box: "0 0 10000 2", "preserveAspectRatio": "none", "aria-hidden": "true",
                                    rect { width: "{width}", height: "2" }
                                }
                            }
                        }
                    }
                }
            }
            if ranked.len() > 5 {
                button { class: "link report-expand", r#type: "button", "aria-expanded": "{all()}", onclick: move |_| all.toggle(),
                    if all() { "Top five" } else { "All categories ({ranked.len()})" }
                }
            }
        }
        if let Some(row) = categories.iter().find(|row| Some(&row.category_id) == selected.read().as_ref()) {
            Sheet { title: row.category_name.clone(), close_label: "Close", onclose: move |()| selected.set(None),
                div { class: "body report-detail",
                    if row.pseudo {
                        p { class: "dim", "No category · Counted in net spending" }
                    } else {
                        p { class: "dim", "{row.group_name} · Net spending" }
                    }
                    strong { "{money(row.total())}" }
                    if let Some(files) = files.clone().filter(|_| row.pseudo) {
                        Link { class: "link", to: files, "File these transactions" }
                    }
                    dl {
                        for (month, amount) in months.iter().zip(&row.spent).rev() {
                            div { key: "{month}", dt { "{month.title()}" } dd { "{money(*amount)}" } }
                        }
                    }
                }
            }
        }
    }
}
