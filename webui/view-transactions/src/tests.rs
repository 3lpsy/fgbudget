use crate::filters::Filters;

#[test]
fn the_row_becomes_a_query_and_a_pinned_account_wins() {
    let filters = Filters {
        search: "  fern ".into(),
        account_id: "acct-credit".into(),
        category_id: "cat-groceries".into(),
        ..Default::default()
    };
    let query = filters.query(None);
    assert_eq!(
        (
            query.search.as_str(),
            query.account_id.as_deref(),
            query.category_id.as_deref()
        ),
        ("fern", Some("acct-credit"), Some("cat-groceries"))
    );
    assert_eq!(
        filters.query(Some("acct-checking")).account_id.as_deref(),
        Some("acct-checking")
    );
    assert!(filters.is_active() && !Filters::default().is_active());
    assert!(!Filters::default().query(None).is_narrowed());
}

#[test]
fn needs_a_category_overrides_a_chosen_category() {
    let filters = Filters {
        category_id: "cat-groceries".into(),
        uncategorized: true,
        uncleared: true,
        ..Default::default()
    };
    let query = filters.query(None);
    assert!(query.uncategorized && query.uncleared && query.category_id.is_none());
}

#[test]
fn a_period_from_the_address_covers_its_months_to_the_last_day() {
    let (june, february) = ("2026-06".parse().unwrap(), "2028-02".parse().unwrap());
    let filters = Filters {
        uncategorized: true,
        period: Some((june, february)),
        ..Default::default()
    };
    let query = filters.query(None);
    let day = |date: Option<fgbudget_webui_model::Date>| date.map(|date| date.to_string());
    assert_eq!(day(query.from).as_deref(), Some("2026-06-01"));
    assert_eq!(day(query.to).as_deref(), Some("2028-02-29"));
    assert!(query.uncategorized && filters.is_active());
    assert_eq!(crate::filters::period_words(june, june), "June 2026");
    assert_eq!(
        crate::filters::period_words(june, february),
        "June 2026 to February 2028"
    );
}
