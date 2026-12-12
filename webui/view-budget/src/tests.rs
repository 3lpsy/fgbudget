use fgbudget_webui_component_kit::PickOption;
use fgbudget_webui_model::{
    BudgetMonth, ExpenseCategory, ExpenseGroup, IncomeGroup, MonthSummary, Uncategorized,
};

use crate::logic::{
    average_cell, cell, cover_source, figure_width, hidden_count, is_untouched, places,
    shown_groups, side,
};

fn category(id: &str, balance: i64, hidden: bool) -> ExpenseCategory {
    ExpenseCategory {
        id: id.into(),
        name: id.to_uppercase(),
        hidden,
        budgeted: 10_000,
        spent: balance - 10_000,
        balance,
        carryover: false,
        previous_spent: 0,
        average_spent: 0,
    }
}

fn month(to_budget: i64) -> BudgetMonth {
    let group = |id: &str, hidden: bool, categories: Vec<ExpenseCategory>| ExpenseGroup {
        id: id.into(),
        name: id.into(),
        hidden,
        budgeted: 0,
        spent: 0,
        balance: 0,
        previous_spent: 0,
        average_spent: 0,
        categories,
    };
    BudgetMonth {
        month: "2026-11".parse().unwrap(),
        summary: MonthSummary {
            to_budget,
            ..Default::default()
        },
        goal: None,
        income: IncomeGroup {
            id: "income".into(),
            name: "Income".into(),
            received: 0,
            categories: Vec::new(),
        },
        uncategorized: Uncategorized::default(),
        groups: vec![
            group(
                "everyday",
                false,
                vec![
                    category("groceries", 26_000, false),
                    category("dining", -6_000, false),
                    category("old", 90_000, true),
                ],
            ),
            group("fun", false, vec![category("travel", 90_000, false)]),
            group("archive", true, vec![category("gone", 500_000, false)]),
        ],
    }
}

#[test]
fn hidden_groups_and_categories_show_only_when_asked() {
    let month = month(0);
    let shown = shown_groups(&month, false);
    assert_eq!(shown.len(), 2);
    assert_eq!(shown[0].categories.len(), 2);
    assert_eq!(shown_groups(&month, true)[0].categories.len(), 3);
    assert_eq!(hidden_count(&month), 2);
}

#[test]
fn an_overspend_is_covered_from_to_budget_first_then_the_fullest_category() {
    assert_eq!(cover_source(&month(42_000), "dining", 6_000), Some(None));
    // Hidden categories and the overspent one itself are never offered.
    assert_eq!(
        cover_source(&month(1_000), "dining", 6_000),
        Some(Some("travel".into()))
    );
    let mut broke = month(0);
    for group in &mut broke.groups {
        for category in &mut group.categories {
            category.balance = 0;
        }
    }
    assert_eq!(cover_source(&broke, "dining", 6_000), None);
}

#[test]
fn places_list_to_budget_and_each_visible_category_with_its_balance() {
    let places = places(&month(42_000));
    let shown = |index: usize| {
        let place: &PickOption = &places[index];
        (
            place.value.as_str(),
            place.label.as_str(),
            place.group.is_empty(),
        )
    };
    // To budget stands above the groups; a category stands under its own.
    assert_eq!(shown(0), ("", "To budget (420)", true));
    assert_eq!(shown(2), ("dining", "DINING (\u{2212}60)", false));
    assert_eq!(places.len(), 4);
    assert_eq!(
        (side(""), side("dining")),
        (None, Some("dining".to_owned()))
    );
    assert_eq!(
        (cell(-6_050, true), cell(-6_000, false)),
        ("\u{2212}60.50".to_owned(), "\u{2212}60".to_owned())
    );
    // An average of 16.66 in a month without cents reads 17, not 16.
    assert_eq!(
        (average_cell(-1_666, false), average_cell(-1_666, true)),
        ("\u{2212}17".to_owned(), "\u{2212}16.66".to_owned())
    );
}

#[test]
fn the_table_widens_for_long_figures_and_a_new_month_is_untouched() {
    let mut shown = month(0);
    assert_eq!(figure_width(&shown), "");
    assert!(!is_untouched(&shown) || shown.summary == MonthSummary::default());
    shown.groups[0].categories[0].balance = 12_345_678;
    assert_eq!(figure_width(&shown), "figs-wide");
    shown.groups[0].categories[0].spent = -123_456_789;
    assert_eq!(figure_width(&shown), "figs-huge");
    shown.summary = MonthSummary::default();
    assert!(is_untouched(&shown));
    shown.summary.total_income = 1;
    assert!(!is_untouched(&shown));
}

#[test]
fn rail_shows_the_newest_few_inbox_items_with_the_count_of_all_that_wait() {
    use fgbudget_webui_model::InboxApi;
    use fgbudget_webui_model_fixture::FixtureBackend;

    let backend = FixtureBackend::default();
    let whole = block(backend.inbox()).unwrap();
    assert!(whole.items.len() > crate::rail::RAIL_ITEMS);
    let shown = block(crate::rail::waiting(&backend)).unwrap();
    assert_eq!(
        shown.items.as_slice(),
        &whole.items[..crate::rail::RAIL_ITEMS]
    );
    assert_eq!(shown.counts, whole.counts);
}

fn block<T>(future: impl Future<Output = T>) -> T {
    let mut future = std::pin::pin!(future);
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    match future.as_mut().poll(&mut context) {
        std::task::Poll::Ready(value) => value,
        std::task::Poll::Pending => panic!("the fixture answers at once"),
    }
}

#[test]
fn allocations_count_each_leaf_once_and_separate_negative_adjustments() {
    use crate::distribution::Distribution;
    let mut month = month(-200);
    month.groups[0].categories[0].budgeted = -7000;
    month.groups[0].budgeted = 13000;
    let result = Distribution::new(&month.groups);
    assert_eq!((result.positive, result.adjustment), (40000, -7000));
    assert_eq!(result.groups[0].amount, 20000);
    assert_eq!(result.groups[0].end, 50000);
    assert_eq!(result.groups.last().unwrap().end, 100000);
    for cat in month.groups.iter_mut().flat_map(|g| &mut g.categories) {
        cat.budgeted = cat.budgeted.min(0);
    }
    let result = Distribution::new(&month.groups);
    assert_eq!((result.positive, result.adjustment), (0, -7000));
    assert!(result.groups.iter().all(|g| (g.start, g.end) == (0, 0)));
}
