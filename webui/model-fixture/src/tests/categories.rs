//! What the Categories page asks of the pretend server: order, use, history and top payees.
use super::{everything, november, now};
use crate::FixtureBackend;
use fgbudget_webui_model::{
    BackendError, CategoryApi, CategoryInput, CategoryMove, CategoryPatch, GroupInput, GroupMove,
    MonthApi, TransactionApi, TransactionQuery,
};

fn names(backend: &FixtureBackend, group: &str) -> Vec<String> {
    let groups = now(backend.category_groups()).unwrap();
    let group = groups.into_iter().find(|one| one.id == group).unwrap();
    group.categories.into_iter().map(|c| c.name).collect()
}

fn to(group: &str, before: Option<&str>) -> CategoryMove {
    CategoryMove {
        group_id: group.into(),
        before_id: before.map(Into::into),
    }
}

#[test]
fn fixture_category_moves_within_its_group_and_into_another_of_its_kind() {
    let backend = FixtureBackend::default();
    now(backend.move_category("cat-dining", to("group-everyday", Some("cat-groceries")))).unwrap();
    assert_eq!(
        names(&backend, "group-everyday")[..2],
        ["Dining out", "Groceries"]
    );
    now(backend.move_category("cat-dining", to("group-everyday", None))).unwrap();
    assert_eq!(
        names(&backend, "group-everyday").last().unwrap(),
        "Dining out"
    );
    now(backend.move_category("cat-travel", to("group-savings", Some("cat-emergency")))).unwrap();
    assert_eq!(names(&backend, "group-savings")[0], "Travel");
    assert!(!names(&backend, "group-fun").contains(&"Travel".to_owned()));
    for refused in [
        to("group-income", None),
        to("group-fun", Some("cat-groceries")),
        to("group-savings", Some("cat-travel")),
    ] {
        let answer = now(backend.move_category("cat-travel", refused));
        assert!(matches!(answer, Err(BackendError::Invalid(_))));
    }
    let nowhere = now(backend.move_category("cat-none", to("group-fun", None)));
    assert_eq!(nowhere, Err(BackendError::NotFound));
}

#[test]
fn fixture_group_moves_among_the_expense_groups_only() {
    let backend = FixtureBackend::default();
    let order = || {
        let groups = now(backend.category_groups()).unwrap();
        let expense = groups.into_iter().filter(|group| !group.is_income);
        expense.map(|group| group.name).collect::<Vec<_>>()
    };
    let before = |id: Option<&str>| GroupMove {
        before_id: id.map(Into::into),
    };
    now(backend.move_category_group("group-fun", before(Some("group-bills")))).unwrap();
    assert_eq!(order(), ["Fun", "Bills", "Everyday", "Savings"]);
    now(backend.move_category_group("group-fun", before(None))).unwrap();
    assert_eq!(order(), ["Bills", "Everyday", "Savings", "Fun"]);
    for (id, place) in [
        ("group-income", before(None)),
        ("group-fun", before(Some("group-income"))),
        ("group-fun", before(Some("group-fun"))),
    ] {
        let answer = now(backend.move_category_group(id, place));
        assert!(matches!(answer, Err(BackendError::Invalid(_))));
    }
}

#[test]
fn fixture_category_usage_counts_what_the_list_and_the_summary_show() {
    let backend = FixtureBackend::default();
    let usage = now(backend.category_usage(november())).unwrap();
    let groups = now(backend.category_groups()).unwrap();
    let every: usize = groups.iter().map(|group| group.categories.len()).sum();
    assert_eq!(usage.categories.len(), every);
    assert!(usage.of("cat-rent").unwrap().declared);
    assert!(!usage.of("cat-groceries").unwrap().declared);
    assert!(usage.is_declared_group("group-bills"));
    assert!(!usage.is_declared_group("group-fun"));
    let groceries = usage.of("cat-groceries").unwrap();
    assert!(groceries.total_count > 0 && groceries.month_count <= groceries.total_count);
    let query = TransactionQuery {
        category_id: Some("cat-groceries".into()),
        ..Default::default()
    };
    let listed = now(backend.transactions(query.clone(), everything())).unwrap();
    let summary = now(backend.transaction_summary(query)).unwrap();
    assert_eq!(summary.count, u64::from(groceries.total_count));
    assert_eq!(listed.items.len() as u64, summary.count);
    assert!(summary.amount < 0);
}

#[test]
fn fixture_category_history_is_the_months_figures_made_positive() {
    let backend = FixtureBackend::default();
    let from = "2025-12".parse().unwrap();
    let history = now(backend.category_history("cat-groceries", from, november())).unwrap();
    // The fixture's budget begins in June 2026.
    assert_eq!(history.len(), 6);
    assert_eq!(history[0].month, "2026-06".parse().unwrap());
    let month = now(backend.budget_month(november())).unwrap();
    let figures = month.category("cat-groceries").unwrap();
    let last = history.last().unwrap();
    assert_eq!(
        (last.month, last.budgeted, last.spent),
        (november(), figures.budgeted, -figures.spent)
    );
    let income = now(backend.category_history("cat-income", november(), november())).unwrap();
    assert_eq!(income[0].budgeted, 0);
    assert!(income[0].spent > 0);
    let backwards = now(backend.category_history("cat-groceries", november(), from));
    assert!(matches!(backwards, Err(BackendError::Invalid(_))));
    let nothing = now(backend.category_history("cat-none", from, november()));
    assert_eq!(nothing, Err(BackendError::NotFound));
}

#[test]
fn fixture_top_payees_are_largest_first_and_agree_with_the_payee_filter() {
    let backend = FixtureBackend::default();
    let top = now(backend.category_top_payees("cat-groceries", None, None)).unwrap();
    assert!(!top.is_empty() && top.len() <= 10);
    assert!(
        top.windows(2)
            .all(|pair| pair[0].amount.abs() >= pair[1].amount.abs())
    );
    let first = &top[0];
    let query = TransactionQuery {
        category_id: Some("cat-groceries".into()),
        payee_id: first.payee_id.clone(),
        ..Default::default()
    };
    let summary = now(backend.transaction_summary(query)).unwrap();
    assert_eq!(summary.amount, first.amount);
    let none = now(backend.category_top_payees(
        "cat-groceries",
        Some("2031-01-01".parse().unwrap()),
        None,
    ));
    assert_eq!(none, Ok(Vec::new()));
}

#[test]
fn fixture_group_history_is_the_sum_of_its_categories_histories() {
    let backend = FixtureBackend::default();
    let from = "2025-12".parse().unwrap();
    let groups = now(backend.category_groups()).unwrap();
    for group in &groups {
        let history = now(backend.category_group_history(&group.id, from, november())).unwrap();
        assert_eq!(history.len(), 6, "group history {}", group.id);
        let mut summed = vec![(0_i64, 0_i64); history.len()];
        for category in &group.categories {
            let one = now(backend.category_history(&category.id, from, november())).unwrap();
            for (sum, point) in summed.iter_mut().zip(one) {
                *sum = (sum.0 + point.budgeted, sum.1 + point.spent);
            }
        }
        let answered: Vec<(i64, i64)> = history.iter().map(|p| (p.budgeted, p.spent)).collect();
        assert_eq!(answered, summed, "group history {}", group.id);
    }
    let everyday = now(backend.category_group_history("group-everyday", november(), november()));
    assert!(everyday.unwrap()[0].spent > 0);
    let backwards = now(backend.category_group_history("group-everyday", november(), from));
    assert!(matches!(backwards, Err(BackendError::Invalid(_))));
    let nothing = now(backend.category_group_history("group-none", from, november()));
    assert_eq!(nothing, Err(BackendError::NotFound));
}

#[test]
fn fixture_group_filter_lists_every_category_of_the_group_and_the_summary_agrees() {
    let backend = FixtureBackend::default();
    let of_group = |group: &str| TransactionQuery {
        category_group_id: Some(group.into()),
        ..Default::default()
    };
    let listed = now(backend.transactions(of_group("group-everyday"), everything())).unwrap();
    let summary = now(backend.transaction_summary(of_group("group-everyday"))).unwrap();
    assert!(!listed.items.is_empty());
    assert_eq!(listed.items.len() as u64, summary.count);
    let groups = now(backend.category_groups()).unwrap();
    let everyday = groups
        .iter()
        .find(|one| one.id == "group-everyday")
        .unwrap();
    let is_ours = |id: &Option<String>| {
        let mut ours = everyday.categories.iter();
        id.as_ref().is_some_and(|id| ours.any(|c| c.id == *id))
    };
    // Each listed row is in the group, by its own category or by a part; only those add up.
    let mut amount = 0_i64;
    for row in &listed.items {
        let parts = row.splits.iter().filter(|part| is_ours(&part.category_id));
        let parts: Vec<i64> = parts.map(|part| part.amount).collect();
        assert!(is_ours(&row.category_id) || !parts.is_empty(), "{}", row.id);
        amount += if row.is_split() {
            parts.iter().sum::<i64>()
        } else {
            row.amount
        };
    }
    assert_eq!(summary.amount, amount);
    // One category of the group lists no more than the group, and both together only its own.
    let groceries = TransactionQuery {
        category_id: Some("cat-groceries".into()),
        ..Default::default()
    };
    let alone = now(backend.transaction_summary(groceries.clone())).unwrap();
    let both = TransactionQuery {
        category_group_id: Some("group-everyday".into()),
        ..groceries
    };
    assert_eq!(now(backend.transaction_summary(both)).unwrap(), alone);
    assert!(alone.count <= summary.count);
    let nothing = now(backend.transaction_summary(of_group("group-none"))).unwrap();
    assert_eq!((nothing.count, nothing.amount), (0, 0));
}

#[test]
fn fixture_refuses_the_uncategorized_name_for_a_category_or_a_group() {
    let backend = FixtureBackend::default();
    let new = CategoryInput {
        group_id: "group-everyday".into(),
        name: " Uncategorised".into(),
    };
    assert!(now(backend.create_category(new)).is_err());
    let group = GroupInput {
        name: "uncategorized".into(),
    };
    assert!(now(backend.create_category_group(group)).is_err());
    let rename = CategoryPatch {
        name: Some("Uncategorized".into()),
        hidden: None,
    };
    assert!(now(backend.update_category("cat-dining", rename)).is_err());
}
