use super::{Cursor, TransactionFilter};

#[test]
fn a_cursor_reads_back_what_it_prints() {
    let cursor = Cursor {
        date: "2026-03-04".parse().unwrap(),
        starting_balance_flag: true,
        sort_order: -1773576002000.5,
        id: "a~b".to_owned(),
    };
    assert_eq!(cursor.to_string().parse::<Cursor>().unwrap(), cursor);
}

#[test]
fn a_cursor_not_handed_out_is_refused() {
    for text in [
        "",
        "20260304",
        "20260304~2~1~x",
        "20260230~0~1~x",
        "20260304~0~NaN~x",
        "20260304~0~1~",
    ] {
        assert!(text.parse::<Cursor>().is_err(), "{text}");
    }
}

#[test]
fn a_filter_that_cannot_match_is_refused() {
    let invalid = [
        TransactionFilter {
            account: Some(String::new()),
            ..Default::default()
        },
        TransactionFilter {
            search: Some("x".repeat(201)),
            ..Default::default()
        },
        TransactionFilter {
            search: Some(String::new()),
            ..Default::default()
        },
        TransactionFilter {
            from: Some("2026-03-02".parse().unwrap()),
            to: Some("2026-03-01".parse().unwrap()),
            ..Default::default()
        },
        TransactionFilter {
            min_amount: Some(5),
            max_amount: Some(4),
            ..Default::default()
        },
    ];
    for filter in invalid {
        assert!(filter.validate().is_err(), "{filter:?}");
    }
    assert!(TransactionFilter::default().validate().is_ok());
}

#[test]
fn search_is_bound_folded_and_literal_at_every_use() {
    let filter = TransactionFilter {
        search: Some("50%_OFF at Café".to_owned()),
        ..Default::default()
    };
    let (sql, values) = filter.conditions();
    let marks: usize = sql.iter().map(|part| part.matches('?').count()).sum();
    assert_eq!(marks, values.len());
    assert!(!sql.iter().any(|part| part.contains("LIKE")), "{sql:?}");
    assert!(
        values
            .iter()
            .all(|v| *v == sea_orm::Value::from("50%_off at cafe"))
    );
}

#[test]
fn a_search_that_reads_as_money_also_matches_the_amount_of_either_sign() {
    let filter = TransactionFilter {
        search: Some("12.50".to_owned()),
        search_amount: Some(-1250),
        ..Default::default()
    };
    let (sql, values) = filter.conditions();
    let marks: usize = sql.iter().map(|part| part.matches('?').count()).sum();
    assert_eq!(marks, values.len());
    assert!(sql.iter().any(|part| part.contains("ABS(t.amount) = ?")));
    assert_eq!(values.last(), Some(&sea_orm::Value::from(1250_i64)));
}

#[test]
fn a_filter_id_of_128_multi_byte_characters_is_valid_as_the_wire_says() {
    // 128 characters in 384 bytes: the bound is characters, as request validation counts.
    let wide = |chars: usize| TransactionFilter {
        account: Some("預".repeat(chars)),
        ..Default::default()
    };
    assert!(wide(128).validate().is_ok());
    assert!(wide(129).validate().is_err());
}
