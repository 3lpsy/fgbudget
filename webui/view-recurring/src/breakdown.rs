use dioxus::prelude::*;
use fgbudget_webui_component_kit::{ErrorState, Segmented, Sheet, Skeleton, options};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_model::{Averages, RecurringBreakdownData, RecurringRateRow};
use fgbudget_webui_money::{figure, is_fractional};

#[derive(Clone, Copy, PartialEq)]
enum Period {
    Weekly,
    Monthly,
    Yearly,
}

impl Period {
    fn value(self, rates: Averages) -> i64 {
        match self {
            Self::Weekly => rates.weekly,
            Self::Monthly => rates.monthly,
            Self::Yearly => rates.yearly,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Weekly => "Weekly",
            Self::Monthly => "Monthly",
            Self::Yearly => "Yearly",
        }
    }
}
fn cash(amount: i64) -> String {
    figure(amount, is_fractional(amount))
}
fn group(row: &RecurringRateRow) -> &'static str {
    if row.is_transfer {
        "Transfers"
    } else if row.averages.is_none() {
        "Equivalent unavailable"
    } else if row.is_expense {
        "Expenses"
    } else {
        "Income"
    }
}

#[component]
pub(crate) fn BreakdownSheet(onclose: EventHandler<()>) -> Element {
    let mut resource =
        use_backend_resource(|backend| async move { backend.recurring_breakdown().await });
    rsx! { Sheet {title:"Recurring breakdown",close_label:"Close",onclose,
        match resource.state() {
            ResourceState::Loading => rsx!(Skeleton{rows:4}),
            ResourceState::Failed(error) => rsx!(ErrorState{message:error.to_string(),onretry:move |()|resource.restart()}),
            ResourceState::Ready(data) => rsx!(Breakdown{data}),
        }
    } }
}

#[component]
fn Breakdown(data: RecurringBreakdownData) -> Element {
    let mut period = use_signal(|| Period::Monthly);
    let p = period();
    let mut ranked: Vec<_> = data.rows.iter().collect();
    ranked.sort_by_key(|r| std::cmp::Reverse(r.averages.map(|a| p.value(a).unsigned_abs())));
    rsx! {
        div { class: "rec-equivalents",
            Segmented {
                label: "Average period",
                options: options([("Weekly", "Weekly"), ("Monthly", "Monthly"), ("Yearly", "Yearly")]),
                value: p.label(),
                onchange: move |key: String| period.set(match key.as_str() {
                    "Weekly" => Period::Weekly,
                    "Yearly" => Period::Yearly,
                    _ => Period::Monthly,
                }),
            }
            dl { class: "rec-rate-totals",
                for (label, rates) in [("Average expenses", data.expenses), ("Average income", data.income)] {
                    div { key: "{label}",
                        dt { "{label}" }
                        dd { {rates.map(|a| cash(p.value(a).saturating_abs())).unwrap_or_else(|| "Unavailable".to_owned())} }
                    }
                }
            }
            if ranked.is_empty() {
                p { class: "dim", "No active recurring items." }
            }
            for section in ["Expenses", "Income", "Transfers", "Equivalent unavailable"] {
                {
                    let rows: Vec<_> = ranked.iter().copied().filter(|row| group(row) == section).collect();
                    let largest = rows.iter().filter_map(|row| row.averages)
                        .map(|a| p.value(a).unsigned_abs()).max().unwrap_or(0).max(1);
                    rsx! {
                        if !rows.is_empty() {
                            h3 { "{section}" }
                            if section == "Transfers" {
                                p { class: "dim", "Excluded from expense and income totals." }
                            }
                            if section == "Equivalent unavailable" {
                                p { class: "dim", "These items have no supported average and are excluded from the totals." }
                            }
                            ul { class: "rec-rate-list",
                                for row in rows {
                                    li { key: "{row.id}",
                                        Link { to: fgbudget_webui_sitemap::path::recurring(&row.id), "{row.name}" }
                                        strong {
                                            if let Some(a) = row.averages { "{cash(p.value(a).saturating_abs())}" } else { "—" }
                                        }
                                        small {
                                            "{row.cadence}"
                                            if row.is_estimate { " · Estimated" }
                                            if let (Some(low), Some(high)) = (row.amount_low, row.amount_high) {
                                                if low != high { " · {cash(low)} to {cash(high)}" } else { " · {cash(low)}" }
                                            }
                                        }
                                        if let Some(a) = row.averages {
                                            svg { class: "rank-bar", view_box: "0 0 10000 2", "preserveAspectRatio": "none", "aria-hidden": "true",
                                                rect { width: "{u128::from(p.value(a).unsigned_abs()) * 10000 / u128::from(largest)}", height: "2" }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            p { class: "dim", "Scheduled averages use 52 weeks and 12 months per year. Upcoming shows the dates and amounts due." }
        }
    }
}
