use dioxus::prelude::*;
use fgbudget_webui_component_kit::Section;
use fgbudget_webui_component_plots::TrendPlot;
use fgbudget_webui_model::SpendingReport;
use fgbudget_webui_money::{figure, is_fractional};
use fgbudget_webui_provider_backend::use_api;
use fgbudget_webui_sitemap::path;

use crate::ranking::Ranking;

pub(crate) fn money(value: i64) -> String {
    figure(value, is_fractional(value))
}

/// Where the rows without a category of the report's months are listed.
pub(crate) fn unfiled_path(report: &SpendingReport) -> Option<String> {
    let (first, last) = (report.months.first()?, report.months.last()?);
    Some(path::transactions_unfiled(
        &first.to_string(),
        &last.to_string(),
    ))
}

/// `short` on a narrow screen, so a cell keeps to one line; a screen reader always hears `full`.
#[component]
fn Narrow(#[props(into)] short: String, #[props(into)] full: String) -> Element {
    rsx! {
        span { class: "narrow-only", "aria-hidden": "true", "{short}" }
        span { class: "wide-only", "{full}" }
    }
}

#[component]
pub(crate) fn Report(report: SpendingReport) -> Element {
    let current = use_api().clock().today.month();
    let allocated: i64 = report.plan.iter().map(|point| point.budgeted).sum();
    let spent: i64 = report.plan.iter().map(|point| point.spent).sum();
    let left = allocated - spent;
    // Spending no category holds yet: part of every total here, and shown apart.
    let unfiled = report.uncategorized().map(|series| series.spent.clone());
    let unfiled_total: i64 = unfiled.iter().flatten().sum();
    let unfiled_in = |index: usize| unfiled.as_ref().and_then(|spent| spent.get(index).copied());
    let files = unfiled_path(&report);
    rsx! {
        if let (Some(first), Some(last)) = (report.months.first(), report.months.last()) {
            p { class: "report-period", "{first.title()} – {last.title()}"
                if *last == current { " · {current.name()} is in progress" }
            }
        }
        dl { class: if unfiled.is_some() { "report-totals four" } else { "report-totals" },
            for (label, value) in [("Net spending", spent), ("Allocated", allocated), (if left < 0 { "Over plan" } else { "Under plan" }, left.saturating_abs())] {
                div { key: "{label}", dt { "{label}" } dd { "{money(value)}" } }
            }
            if unfiled.is_some() {
                div { id: "report-unfiled",
                    dt { "Uncategorized" }
                    dd {
                        "{money(unfiled_total)} "
                        if let Some(files) = files.clone() {
                            Link { class: "link", to: files, "File them" }
                        }
                        span { class: "of", "part of net spending" }
                    }
                }
            }
        }
        div { class: "pair2 report-panels",
            Section { title: "Spending and allocation",
                div { class: "body", TrendPlot { plan: report.plan.clone(), unfiled: unfiled.clone().unwrap_or_default() } }
            }
            Ranking { categories: report.categories.clone(), months: report.months.clone(), files }
        }
        Section { title: "Monthly totals",
            div { class: if unfiled.is_some() { "report-months five" } else { "report-months" }, role: "table", "aria-label": "Plan against actual",
                div { role: "row", class: "report-month",
                    for label in ["Month", "Allocated", "Spent"] {
                        span { key: "{label}", role: "columnheader", "{label}" }
                    }
                    if unfiled.is_some() {
                        span { role: "columnheader", Narrow { short: "Unfiled", full: "Uncategorized" } }
                    }
                    span { role: "columnheader", "Left" }
                }
                for (index, point) in report.plan.iter().enumerate().rev() {
                    div { key: "{point.month}", role: "row", class: "report-month",
                        span { role: "rowheader", Narrow { short: point.month.short_title(), full: point.month.title() } }
                        span { role: "cell", "{money(point.budgeted)}" }
                        span { role: "cell", "{money(point.spent)}" }
                        if unfiled.is_some() {
                            span { role: "cell", class: "unfiled",
                                if let Some(amount) = unfiled_in(index).filter(|amount| *amount != 0) {
                                    "{money(amount)}"
                                }
                            }
                        }
                        span { role: "cell", class: if point.spent > point.budgeted { "negative" } else { "" }, "{money(point.budgeted - point.spent)}" }
                    }
                }
            }
            p { class: "report-note", "Net spending includes refunds and spending that has no category yet. Transfers between on-budget accounts are excluded. A categorized transfer across the budget boundary counts on its on-budget side." }
        }
    }
}
