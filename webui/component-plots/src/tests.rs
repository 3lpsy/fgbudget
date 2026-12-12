use fgbudget_webui_model::{CategorySeries, SpendingReport};

use crate::chart::{
    BOTTOM, HEIGHT, LEFT, SPARK_HEIGHT, SPARK_WIDTH, TOP, WIDTH, axis_label, ceiling, height,
    month_totals, slot, spark_bars, stacked,
};

fn series(name: &str, spent: &[i64]) -> CategorySeries {
    CategorySeries {
        category_id: name.to_lowercase(),
        category_name: name.into(),
        group_name: "Everyday".into(),
        spent: spent.to_vec(),
        pseudo: false,
    }
}

#[test]
fn the_axis_tops_out_on_a_round_figure_at_or_above_the_largest_value() {
    assert_eq!(ceiling(0), 100);
    assert_eq!(ceiling(402_200), 500_000);
    assert_eq!(ceiling(180_000), 200_000);
    assert_eq!(ceiling(200_000), 200_000);
    assert_eq!(ceiling(210_000), 250_000);
    assert_eq!(ceiling(99_900), 100_000);
    assert_eq!(
        (axis_label(500_000), axis_label(250_000), axis_label(40_000)),
        ("$5k".into(), "$2.5k".into(), "$400".into())
    );
}

#[test]
fn bars_fit_the_plot() {
    let top = ceiling(402_200);
    assert_eq!(height(top, top), HEIGHT - TOP - BOTTOM);
    assert_eq!(height(0, top), 0);
    assert_eq!(height(-5, top), 0);
    assert_eq!(height(100, 0), 0);
    for count in [1, 6, 12, 24] {
        let (first, width) = slot(0, count);
        let (last, _) = slot(count - 1, count);
        assert!(
            first >= LEFT && last + width <= WIDTH && width > 0,
            "{count} bars"
        );
    }
}

#[test]
fn the_biggest_categories_are_named_and_the_rest_summed_without_losing_a_cent() {
    let report = SpendingReport {
        months: vec!["2026-10".parse().unwrap(), "2026-11".parse().unwrap()],
        categories: vec![
            series("Rent", &[210_000, 210_000]),
            series("Groceries", &[70_000, 54_000]),
            series("Fuel", &[9_000, 7_000]),
            series("Dining", &[20_000, 26_000]),
            series("Pets", &[4_000, 4_000]),
            series("Hobbies", &[3_000, 2_050]),
            series("Gifts", &[0, 1_000]),
            series("Unused", &[0, 0]),
        ],
        plan: Vec::new(),
    };
    let drawn = stacked(&report);
    let names: Vec<&str> = drawn
        .iter()
        .map(|series| series.category_name.as_str())
        .collect();
    assert_eq!(
        names,
        ["Rent", "Groceries", "Dining", "Fuel", "Pets", "Other"]
    );
    assert_eq!(drawn[5].spent, [3_000, 3_050]);
    let all: i64 = report.categories.iter().map(CategorySeries::total).sum();
    assert_eq!(month_totals(&drawn, 2).iter().sum::<i64>(), all);

    let few = SpendingReport {
        categories: report.categories[..2].to_vec(),
        ..report
    };
    assert_eq!(stacked(&few).len(), 2);
}

#[test]
fn plots_spark_bars_fit_their_box_and_mark_an_empty_month() {
    let bars = spark_bars(&[0, 50, 100, 25, 100, 75]);
    assert_eq!(bars.len(), 6);
    assert_eq!(bars[0], (0, SPARK_HEIGHT - 1, 8, 1));
    assert_eq!(bars[2], (20, 0, 8, SPARK_HEIGHT));
    for (x, y, width, tall) in bars {
        assert!(x >= 0 && x + width <= SPARK_WIDTH);
        assert_eq!(y + tall, SPARK_HEIGHT);
    }
    assert!(spark_bars(&[]).is_empty());
    assert_eq!(spark_bars(&[0, 0]), [(0, 17, 28, 1), (30, 17, 28, 1)]);
}

#[test]
fn the_axis_writes_the_budgets_currency_and_places() {
    use fgbudget_webui_money::{Style, set_style};
    set_style(Style::new("dot-comma", "€", 2, false));
    assert_eq!(axis_label(250_000), "€2,5k");
    set_style(Style::new("comma-dot", "¥", 0, false));
    assert_eq!((ceiling(4_022), axis_label(5_000)), (5_000, "¥5k".into()));
    assert_eq!(ceiling(0), 1);
}
