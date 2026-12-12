use std::future::Future;
use std::task::{Context, Poll, Waker};

use fgbudget_webui_component_transactions::Period;
use fgbudget_webui_model::{BudgetMonth, CategoryApi, CategoryGroup, Date, Month, MonthApi};
use fgbudget_webui_model_fixture::FixtureBackend;

use crate::figures::{Row, Totals, rows, totals};
use crate::order::{is_step_possible, step};
use crate::period::query;
use crate::table::{cell, sub};

/// The fixture never waits, so one poll finishes any of its calls.
fn now<F: Future>(future: F) -> F::Output {
    let mut future = std::pin::pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(value) = future.as_mut().poll(&mut context) {
            return value;
        }
    }
}

fn november() -> Month {
    "2026-11".parse().unwrap()
}

fn loaded() -> (Vec<CategoryGroup>, BudgetMonth) {
    let backend = FixtureBackend::default();
    let groups = now(backend.category_groups()).unwrap();
    let month = now(backend.budget_month(november())).unwrap();
    (groups, month)
}

fn group(groups: &[CategoryGroup], id: &str) -> CategoryGroup {
    groups.iter().find(|group| group.id == id).unwrap().clone()
}

#[test]
fn group_rows_are_its_categories_and_the_totals_are_their_sums() {
    let (groups, month) = loaded();
    let everyday = group(&groups, "group-everyday");
    let lines = rows(&everyday, Some(&month));
    let ids: Vec<&str> = lines.iter().map(|row| row.id.as_str()).collect();
    let listed: Vec<&str> = everyday.categories.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, listed);
    let groceries = month.category("cat-groceries").unwrap();
    let row = lines.iter().find(|row| row.id == "cat-groceries").unwrap();
    assert_eq!(row.budgeted, Some(groceries.budgeted));
    assert_eq!(row.spent, Some(-groceries.spent));
    assert_eq!(row.balance, Some(groceries.balance));
    // The month's own group adds up the same categories.
    let figures = month.groups.iter().find(|one| one.id == everyday.id);
    let figures = figures.unwrap();
    let wanted = Totals {
        budgeted: Some(figures.budgeted),
        spent: Some(-figures.spent),
        balance: Some(figures.balance),
    };
    assert_eq!(totals(&lines), wanted);
}

#[test]
fn group_rows_wait_for_the_month_and_an_income_group_reads_what_it_received() {
    let (groups, month) = loaded();
    let everyday = group(&groups, "group-everyday");
    let waiting = rows(&everyday, None);
    assert_eq!(waiting.len(), everyday.categories.len());
    assert!(waiting.iter().all(|row| row.spent.is_none()));
    assert_eq!(totals(&waiting), Totals::default());
    assert_eq!(totals(&[]), Totals::default());

    let income = group(&groups, "group-income");
    let lines = rows(&income, Some(&month));
    assert!(lines.iter().all(|row| row.budgeted.is_none()));
    let sums = totals(&lines);
    assert_eq!(sums.spent, Some(month.income.received));
    assert_eq!((sums.budgeted, sums.balance), (None, None));
}

#[test]
fn group_cells_show_cents_only_when_the_month_has_any() {
    assert_eq!(cell(Some(123_450), true), "1,234.50");
    assert_eq!(cell(Some(123_400), false), "1,234");
    assert_eq!(cell(None, true), "");
    let row = Row {
        id: "cat-1".into(),
        name: "Dining".into(),
        is_hidden: false,
        budgeted: Some(20_000),
        spent: Some(12_300),
        balance: Some(7_700),
    };
    assert_eq!(sub(&row, false), "Spent 123 of 200");
    assert!(!row.is_over());
    let received = Row {
        budgeted: None,
        balance: None,
        ..row
    };
    assert_eq!(sub(&received, false), "");
}

#[test]
fn group_step_goes_before_the_one_above_or_after_the_one_below() {
    let ids = |names: &[&str]| -> Vec<String> { names.iter().map(|n| (*n).to_owned()).collect() };
    let all = ids(&["a", "hidden", "b", "c"]);
    let shown = ids(&["a", "b", "c"]);
    assert_eq!(step(&all, &shown, "b", true), Some(Some("a".to_owned())));
    assert_eq!(step(&all, &shown, "a", false), Some(Some("c".to_owned())));
    assert_eq!(step(&all, &shown, "b", false), Some(None));
    assert_eq!(step(&all, &shown, "a", true), None);
    assert_eq!(step(&all, &shown, "c", false), None);
    assert_eq!(step(&all, &shown, "nobody", true), None);
    assert!(is_step_possible(&shown, "b", true) && is_step_possible(&shown, "b", false));
    assert!(!is_step_possible(&shown, "a", true) && !is_step_possible(&shown, "c", false));
    assert!(!is_step_possible(&shown, "nobody", false));
}

#[test]
fn group_query_pins_the_group_and_the_period() {
    let all = query("group-fun", Period::All, november());
    assert_eq!(all.category_group_id.as_deref(), Some("group-fun"));
    assert_eq!((all.category_id, all.from, all.to), (None, None, None));
    let month = query("group-fun", Period::Month, november());
    let dates = (month.from, month.to);
    let text = |date: Option<Date>| date.map(|date| date.to_string());
    assert_eq!(text(dates.0).as_deref(), Some("2026-11-01"));
    assert_eq!(text(dates.1).as_deref(), Some("2026-11-30"));
}
