use crate::overview::Report;
use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{EmptyState, ErrorState, Segmented, Skeleton, Stale, options};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_provider_backend::{use_api, use_views};

use crate::spans::{span_words, spans};

/// `/reports`.
#[component]
pub fn ReportsPage() -> Element {
    let api = use_api();
    let spans = spans(use_views().report_max_months);
    let mut span = use_signal(|| {
        spans
            .iter()
            .copied()
            .filter(|span| *span <= 6)
            .max()
            .unwrap_or(1)
    });
    let mut report = use_backend_resource(move |backend| {
        let to = api.clock().today.month();
        let from = to.plus(1 - span());
        async move { backend.spending_report(from, to).await }
    });
    let stale = report.reload_error();
    rsx! {
        div { class: "page",
            div { class: "filters",
                Segmented {
                    label: "Months shown",
                    options: options(spans.iter().map(|months| (months.to_string(), span_words(*months)))),
                    value: span().to_string(),
                    onchange: move |key: String| span.set(key.parse().unwrap_or(span())),
                }
            }
            if let Some(error) = stale {
                Stale { message: error.to_string() }
            }
            match report.state() {
                ResourceState::Loading => rsx! {
                    Skeleton { rows: 8 }
                },
                ResourceState::Failed(error) => rsx! {
                    ErrorState { message: error.to_string(), onretry: move |()| report.restart() }
                },
                ResourceState::Ready(report) if report.categories.is_empty() && report.plan.iter().all(|p| p.budgeted == 0 && p.spent == 0) => rsx! {
                    EmptyState { icon: Icon::Chart, title: "No spending or allocations yet", text: "This period has no category spending or budget allocations." }
                },
                ResourceState::Ready(report) => rsx! {
                    Report { report }
                },
            }
        }
    }
}
