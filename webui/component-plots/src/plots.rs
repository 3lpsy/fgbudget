use dioxus::prelude::*;
use fgbudget_webui_model::{CategorySeries, Month, PlanPoint};

use crate::chart::{
    BOTTOM, HEIGHT, LEFT, SPARK_HEIGHT, SPARK_WIDTH, WIDTH, across, axis_label, ceiling, height,
    month_totals, slot, spark_bars,
};

/// The gridlines with their figures, and the month names under the slots.
#[component]
fn Axes(top: i64, months: Vec<Month>) -> Element {
    let count = months.len();
    rsx! {
        for step in 0..=2_i64 {
            g { key: "g{step}",
            line {
                class: "grid",
                x1: "{across(LEFT)}",
                x2: "{across(WIDTH)}",
                y1: "{HEIGHT - BOTTOM - height(top * step / 2, top)}",
                y2: "{HEIGHT - BOTTOM - height(top * step / 2, top)}",
            }
            text {
                x: "{across(LEFT - 12)}",
                y: "{HEIGHT - BOTTOM - height(top * step / 2, top) + 4}",
                "text-anchor": "end",
                "{axis_label(top * step / 2)}"
            }
            }
        }
        for (index, month) in months.iter().enumerate() {
            text {
                key: "m{index}",
                x: "{across(slot(index, count).0 + slot(index, count).1 / 2)}",
                y: "{HEIGHT - 6}",
                "text-anchor": "middle",
                "{month.short()}"
            }
        }
    }
}

/// Spending per month, stacked by category. Colors are the stylesheet's `c0` to `c5`.
#[component]
pub fn SpendingPlot(months: Vec<Month>, series: Vec<CategorySeries>) -> Element {
    let count = months.len();
    let totals = month_totals(&series, count);
    let top = ceiling(totals.iter().copied().max().unwrap_or(0));
    // Each bar is built from the axis up, so a part's base is the height of those before it.
    let mut parts = Vec::new();
    for month in 0..count {
        let (x, width) = slot(month, count);
        let mut below = 0;
        for (index, one) in series.iter().enumerate() {
            let value = one.spent.get(month).copied().unwrap_or(0);
            let (from, to) = (height(below, top), height(below + value, top));
            below += value;
            if to > from {
                parts.push((
                    format!("{month}-{index}"),
                    index,
                    x,
                    width,
                    HEIGHT - BOTTOM - to,
                    to - from,
                ));
            }
        }
    }
    rsx! {
        svg {
            class: "plot",
            role: "img",
            "aria-label": "Spending by category for {count} months. The table below has the figures.",
            Axes { top, months }
            for (key, index, x, width, y, tall) in parts {
                rect { key: "{key}", class: "c{index}", x: "{across(x)}", y: "{y}", width: "{across(width)}", height: "{tall}" }
            }
        }
        div { class: "legend", "aria-hidden": "true",
            for (index, one) in series.iter().enumerate() {
                span { key: "{index}",
                    svg { "viewBox": "0 0 10 10",
                        rect { class: "c{index}", width: "10", height: "10" }
                    }
                    "{one.category_name}"
                }
            }
        }
    }
}

/// The plan beside what was spent, month by month. A month over plan is drawn in the
/// overspent color and marked with a line at the plan, so it reads without color too.
#[component]
pub fn PlanPlot(plan: Vec<PlanPoint>) -> Element {
    let count = plan.len();
    let top = ceiling(
        plan.iter()
            .map(|point| point.budgeted.max(point.spent))
            .max()
            .unwrap_or(0),
    );
    let months: Vec<Month> = plan.iter().map(|point| point.month).collect();
    rsx! {
        svg {
            class: "plot",
            role: "img",
            "aria-label": "Plan against actual spending for {count} months. The table below has the figures.",
            Axes { top, months }
            for (index, point) in plan.iter().enumerate() {
                g { key: "p{index}",
                rect {
                    class: "plan",
                    x: "{across(slot(index, count).0)}",
                    y: "{HEIGHT - BOTTOM - height(point.budgeted, top)}",
                    width: "{across(slot(index, count).1 / 2)}",
                    height: "{height(point.budgeted, top)}",
                }
                rect {
                    class: if point.spent > point.budgeted { "act over" } else { "act" },
                    x: "{across(slot(index, count).0 + slot(index, count).1 / 2)}",
                    y: "{HEIGHT - BOTTOM - height(point.spent, top)}",
                    width: "{across(slot(index, count).1 / 2)}",
                    height: "{height(point.spent, top)}",
                }
                if point.spent > point.budgeted {
                    line {
                        class: "mark",
                        x1: "{across(slot(index, count).0 - 6)}",
                        x2: "{across(slot(index, count).0 + slot(index, count).1 + 6)}",
                        y1: "{HEIGHT - BOTTOM - height(point.budgeted, top)}",
                        y2: "{HEIGHT - BOTTOM - height(point.budgeted, top)}",
                    }
                }
                }
            }
        }
        div { class: "legend", "aria-hidden": "true",
            span {
                svg { "viewBox": "0 0 10 10",
                    rect { class: "plan", width: "10", height: "10" }
                }
                "Plan"
            }
            span {
                svg { "viewBox": "0 0 10 10",
                    rect { class: "act", width: "10", height: "10" }
                }
                "Spent"
            }
            span {
                svg { "viewBox": "0 0 10 10",
                    rect { class: "act over", width: "10", height: "10" }
                }
                "Over plan"
            }
        }
    }
}

/// A few months of one figure as small bars, oldest first, the last one stressed. `label`
/// says what a screen reader hears instead.
#[component]
pub fn Sparkline(values: Vec<i64>, label: String) -> Element {
    let last = values.len().saturating_sub(1);
    rsx! {
        svg {
            class: "spark",
            role: "img",
            "aria-label": "{label}",
            "viewBox": "0 0 {SPARK_WIDTH} {SPARK_HEIGHT}",
            for (index, (x, y, width, tall)) in spark_bars(&values).into_iter().enumerate() {
                rect {
                    key: "{index}",
                    class: if index == last { "now" },
                    x: "{x}",
                    y: "{y}",
                    width: "{width}",
                    height: "{tall}",
                }
            }
        }
    }
}
