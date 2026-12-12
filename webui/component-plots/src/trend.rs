use dioxus::prelude::*;
use fgbudget_webui_model::PlanPoint;
use fgbudget_webui_money::{is_fractional, plain, style};

use crate::chart::{across, axis_label};

fn tick_label(value: i64) -> String {
    if is_fractional(value) {
        format!("{}{}", style().symbol(), plain(value))
    } else {
        axis_label(value)
    }
}

// Percent coordinates keep the text upright on a narrow plot and give the paths the same scale.
/// Each month's net spending against its allocation. `unfiled` is the part of each month's
/// spending no category holds, one value per point, drawn as a third line when there is any.
#[component]
pub fn TrendPlot(plan: Vec<PlanPoint>, #[props(default)] unfiled: Vec<i64>) -> Element {
    let has_unfiled = unfiled.len() == plan.len() && unfiled.iter().any(|value| *value != 0);
    let values = plan.iter().flat_map(|p| [p.budgeted, p.spent]);
    let low = values.clone().min().unwrap_or(0).min(0);
    let high = values.max().unwrap_or(0).max(0);
    let range = (i128::from(high) - i128::from(low)).max(1);
    let y = |value| 184 - (i128::from(value) - i128::from(low)) * 162 / range;
    let x = |index: usize| {
        if plan.len() < 2 {
            600
        } else {
            200 + (index * 760 / (plan.len() - 1)) as i64
        }
    };
    let ticks = if high > 0 && low < 0 {
        vec![high, 0, low]
    } else if low == high {
        vec![0]
    } else {
        vec![high, ((i128::from(high) + i128::from(low)) / 2) as i64, low]
    };
    let step = plan.len().div_ceil(6).max(1);
    rsx! {
        svg { class: "plot report-trend", role: "img", "aria-label": "Monthly net spending and allocation. Exact amounts follow in Monthly totals.",
            for (i, tick) in ticks.iter().enumerate() {
                g { key: "tick{i}",
                    line { class: "grid", x1: "20%", x2: "96%", y1: "{y(*tick)}", y2: "{y(*tick)}" }
                    text { x: "18%", y: "{y(*tick) + 4}", "text-anchor": "end", "{tick_label(*tick)}" }
                }
            }
            for (i, p) in plan.iter().enumerate() {
                g { key: "{p.month}",
                    if let Some(next) = plan.get(i + 1) {
                        line { class: "allocated-line", x1: "{across(x(i))}", y1: "{y(p.budgeted)}", x2: "{across(x(i+1))}", y2: "{y(next.budgeted)}" }
                        line { class: "spent-line", x1: "{across(x(i))}", y1: "{y(p.spent)}", x2: "{across(x(i+1))}", y2: "{y(next.spent)}" }
                    }
                    if has_unfiled {
                        if i + 1 < plan.len() {
                            line { class: "unfiled-line", x1: "{across(x(i))}", y1: "{y(unfiled[i])}", x2: "{across(x(i+1))}", y2: "{y(unfiled[i + 1])}" }
                        }
                        circle { class: "unfiled-dot", cx: "{across(x(i))}", cy: "{y(unfiled[i])}", r: "3" }
                    }
                    circle { class: "allocated-dot", cx: "{across(x(i))}", cy: "{y(p.budgeted)}", r: "3" }
                    circle { class: "spent-dot", cx: "{across(x(i))}", cy: "{y(p.spent)}", r: "3" }
                    if i.is_multiple_of(step) || (i + 1 == plan.len() && i % step != 1) {
                        text { x: "{across(x(i))}", y: "213", "text-anchor": "middle", "{p.month.short()}" }
                    }
                }
            }
        }
        div { class: "report-legend", "aria-hidden": "true",
            span { "Net spending" }
            span { "Allocated" }
            if has_unfiled {
                span { class: "unfiled", "Uncategorized" }
            }
        }
    }
}
