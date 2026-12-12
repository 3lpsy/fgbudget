use fgbudget_webui_model::{CategorySeries, SpendingReport};
use fgbudget_webui_money::style;

/// Across, the plot is measured in thousandths of its width, so it fills a phone or a desktop
/// column with text that stays its own size. Down, it is pixels.
pub const WIDTH: i64 = 1_000;
pub const HEIGHT: i64 = 220;
/// Room for the axis figures on the left and the month names below.
pub const LEFT: i64 = 110;
pub const BOTTOM: i64 = 22;
pub const TOP: i64 = 8;

/// How many categories get a color of their own; the rest are summed as "Other".
pub const NAMED: usize = 5;

/// The axis top for a largest value: the next of 1, 2, 2.5 or 5 times a power of ten, in
/// whole currency units, so the gridlines land on figures a person would choose.
pub fn ceiling(largest: i64) -> i64 {
    let unit = unit();
    let mut step = unit;
    loop {
        for factor in [10, 20, 25, 50] {
            let candidate = step * factor / 10;
            if candidate >= largest {
                return candidate.max(unit);
            }
        }
        step *= 10;
    }
}

/// Minor units in one whole unit of the budget's currency.
fn unit() -> i64 {
    i64::try_from(style().unit()).unwrap_or(1)
}

/// A value's height in the plot under an axis that tops out at `top`.
pub fn height(value: i64, top: i64) -> i64 {
    if top <= 0 {
        return 0;
    }
    value.max(0) * (HEIGHT - TOP - BOTTOM) / top
}

/// The left edge and width of slot `index` of `count` across the plot, with a gap between.
pub fn slot(index: usize, count: usize) -> (i64, i64) {
    let count = count.max(1) as i64;
    let each = (WIDTH - LEFT) / count;
    let width = (each * 7 / 10).min(120);
    (LEFT + each * index as i64 + (each - width) / 2, width)
}

/// Thousandths of the width as the percentage an SVG attribute takes: `125` is `12.5%`.
pub fn across(thousandths: i64) -> String {
    format!("{}.{}%", thousandths / 10, thousandths.rem_euclid(10))
}

/// The series to draw: the `NAMED` categories that spent the most, largest first, then
/// everything else as "Other" when there is anything else.
pub fn stacked(report: &SpendingReport) -> Vec<CategorySeries> {
    let mut sorted: Vec<CategorySeries> = report
        .categories
        .iter()
        .filter(|series| series.total() > 0)
        .cloned()
        .collect();
    sorted.sort_by(|a, b| {
        b.total()
            .cmp(&a.total())
            .then_with(|| a.category_name.cmp(&b.category_name))
    });
    let rest = sorted.split_off(sorted.len().min(NAMED));
    if !rest.is_empty() {
        let spent = (0..report.months.len())
            .map(|month| {
                rest.iter()
                    .map(|series| series.spent.get(month).copied().unwrap_or(0))
                    .sum()
            })
            .collect();
        sorted.push(CategorySeries {
            category_id: String::new(),
            category_name: "Other".to_owned(),
            group_name: String::new(),
            spent,
            pseudo: false,
        });
    }
    sorted
}

/// Each month's total over `series`.
pub fn month_totals(series: &[CategorySeries], months: usize) -> Vec<i64> {
    (0..months)
        .map(|month| {
            series
                .iter()
                .map(|one| one.spent.get(month).copied().unwrap_or(0))
                .sum()
        })
        .collect()
}

/// The axis figure in the budget's currency mark and decimal mark: `$1.5k`, `$400`.
pub fn axis_label(minor: i64) -> String {
    let style = style();
    let (symbol, units) = (style.symbol(), minor / unit());
    if units >= 1_000 && units % 100 == 0 {
        let (thousands, tenth) = (units / 1_000, units % 1_000 / 100);
        if tenth == 0 {
            format!("{symbol}{thousands}k")
        } else {
            format!("{symbol}{thousands}{}{tenth}k", style.decimal_mark())
        }
    } else {
        format!("{symbol}{units}")
    }
}

/// A sparkline's box: small enough to sit in a table row.
pub const SPARK_WIDTH: i64 = 60;
pub const SPARK_HEIGHT: i64 = 18;

/// One bar per value across the sparkline, as `(x, y, width, height)`. Every bar is at least
/// one unit tall, so a month with nothing still marks its place.
pub fn spark_bars(values: &[i64]) -> Vec<(i64, i64, i64, i64)> {
    let count = values.len().max(1) as i64;
    let each = SPARK_WIDTH / count;
    let largest = values.iter().copied().max().unwrap_or(0).max(1);
    let bar = |(index, value): (usize, &i64)| {
        let tall = ((*value).max(0) * SPARK_HEIGHT / largest).max(1);
        (
            each * index as i64,
            SPARK_HEIGHT - tall,
            (each - 2).max(1),
            tall,
        )
    };
    values.iter().enumerate().map(bar).collect()
}
