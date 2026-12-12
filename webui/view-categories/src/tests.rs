use std::future::Future;
use std::task::{Context, Poll, Waker};

use fgbudget_webui_model::{
    BudgetMonth, CategoryApi, CategoryGroup, CategoryUsage, Month, MonthApi, ReportApi, Rule,
    RuleApi, SpendingReport,
};
use fgbudget_webui_model_fixture::FixtureBackend;

use crate::order::{is_step_possible, step};
use crate::rows::{Block, blocks, hidden_count, shown};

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

struct Loaded {
    groups: Vec<CategoryGroup>,
    month: BudgetMonth,
    usage: CategoryUsage,
    report: SpendingReport,
    rules: Vec<Rule>,
}

fn loaded() -> Loaded {
    let backend = FixtureBackend::default();
    let november: Month = "2026-11".parse().unwrap();
    Loaded {
        groups: now(backend.category_groups()).unwrap(),
        month: now(backend.budget_month(november)).unwrap(),
        usage: now(backend.category_usage(november)).unwrap(),
        report: now(backend.spending_report(november.plus(-5), november)).unwrap(),
        rules: now(backend.rules()).unwrap(),
    }
}

fn all(loaded: &Loaded) -> Vec<Block> {
    blocks(
        &loaded.groups,
        Some(&loaded.month),
        Some(&loaded.usage),
        Some(&loaded.report),
        &loaded.rules,
    )
}

fn ids(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn categories_rows_put_income_last_and_carry_the_months_figures() {
    let loaded = loaded();
    let rows = all(&loaded);
    assert_eq!(rows.len(), loaded.groups.len());
    assert!(rows.last().unwrap().group.is_income);
    assert!(
        rows[..rows.len() - 1]
            .iter()
            .all(|block| !block.group.is_income)
    );
    let bills = rows
        .iter()
        .find(|block| block.group.id == "group-bills")
        .unwrap();
    assert!(bills.is_declared);
    let rent = bills
        .lines
        .iter()
        .find(|line| line.category.id == "cat-rent")
        .unwrap();
    let figures = loaded.month.category("cat-rent").unwrap();
    assert_eq!(rent.budgeted, Some(figures.budgeted));
    assert_eq!(rent.moved, Some(-figures.spent));
    assert_eq!(rent.balance, Some(figures.balance));
    assert!(rent.is_declared && !rent.is_edited);
    // One declared row was changed here, and only that one says so.
    assert_eq!(bills.lines.iter().filter(|l| l.is_edited).count(), 1);
    assert_eq!(rent.history.len(), 6);
    assert_eq!(rent.average(), Some(rent.history.iter().sum::<i64>() / 6));
    let budgeted: i64 = bills.lines.iter().filter_map(|l| l.budgeted).sum();
    assert_eq!(bills.budgeted(), Some(budgeted));
    let income = rows.last().unwrap();
    assert!(
        income
            .lines
            .iter()
            .all(|line| line.budgeted.is_none() && line.history.is_empty())
    );
    assert!(income.moved().unwrap() > 0);
    assert_eq!(income.lines[0].average(), None);
}

#[test]
fn categories_rows_wait_for_figures_without_inventing_them() {
    let loaded = loaded();
    let rows = blocks(&loaded.groups, None, None, None, &[]);
    let every = rows.iter().flat_map(|block| &block.lines);
    assert!(
        every
            .clone()
            .all(|line| line.budgeted.is_none() && line.moved.is_none())
    );
    assert!(
        every
            .clone()
            .all(|line| !line.is_declared && line.rules == 0)
    );
    assert!(
        rows.iter()
            .all(|block| block.budgeted().is_none() && !block.has_goal)
    );
}

#[test]
fn categories_rows_count_the_rules_that_file_into_a_category() {
    let loaded = loaded();
    let rows = all(&loaded);
    let counted: usize = rows
        .iter()
        .flat_map(|block| &block.lines)
        .map(|line| line.rules)
        .sum();
    assert!(counted > 0 && counted <= loaded.rules.len());
}

#[test]
fn categories_search_keeps_a_matching_group_whole_and_other_groups_matching_rows() {
    let loaded = loaded();
    let rows = all(&loaded);
    let found = shown(&rows, " everyDAY ", false);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].lines.len(), 5);
    let found = shown(&rows, "RENT", false);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].group.name, "Bills");
    assert_eq!(found[0].lines.len(), 1);
    assert!(shown(&rows, "no such thing", false).is_empty());
    assert_eq!(shown(&rows, "", false).len(), rows.len());
}

#[test]
fn categories_hidden_rows_show_only_when_asked_for() {
    let mut loaded = loaded();
    let fun = loaded
        .groups
        .iter_mut()
        .find(|group| group.id == "group-fun")
        .unwrap();
    fun.hidden = true;
    let bills = loaded
        .groups
        .iter_mut()
        .find(|group| group.id == "group-bills")
        .unwrap();
    bills.categories[0].hidden = true;
    let rows = all(&loaded);
    assert_eq!(hidden_count(&rows), 2);
    let plain = shown(&rows, "", false);
    assert!(plain.iter().all(|block| block.group.id != "group-fun"));
    let bills = plain
        .iter()
        .find(|block| block.group.id == "group-bills")
        .unwrap();
    assert_eq!(bills.lines.len(), 4);
    assert_eq!(shown(&rows, "", true).len(), rows.len());
    assert!(shown(&rows, "rent", false).is_empty());
}

#[test]
fn categories_a_step_names_the_row_to_go_before_and_passes_over_hidden_ones() {
    let every = ids(&["a", "h", "b", "c"]);
    let seen = ids(&["a", "b", "c"]);
    assert_eq!(step(&every, &seen, "b", true), Some(Some("a".into())));
    assert_eq!(step(&every, &seen, "a", true), None);
    assert_eq!(step(&every, &seen, "a", false), Some(Some("c".into())));
    assert_eq!(step(&every, &seen, "b", false), Some(None));
    assert_eq!(step(&every, &seen, "c", false), None);
    assert_eq!(step(&every, &seen, "h", true), None);
    // Down past the row just under it, which a hidden one follows.
    let every = ids(&["a", "b", "h"]);
    assert_eq!(
        step(&every, &ids(&["a", "b"]), "a", false),
        Some(Some("h".into()))
    );
    assert!(is_step_possible(&seen, "b", true) && is_step_possible(&seen, "b", false));
    assert!(!is_step_possible(&seen, "a", true) && !is_step_possible(&seen, "c", false));
    assert!(!is_step_possible(&seen, "h", false));
}
