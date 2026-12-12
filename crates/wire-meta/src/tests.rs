use serde::{Deserialize, Serialize};

use crate::*;

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Thing {
    id: i64,
}
impl ResponsableData for Thing {}

#[test]
fn the_error_envelope_has_its_documented_shape_and_status() {
    let error = ApiError::not_found("No such key");
    assert_eq!(error.status(), 404);
    let envelope: ResponseData<()> = error.into();
    assert_eq!(
        serde_json::to_string(&envelope).unwrap(),
        r#"{"data":null,"errors":{"id":[{"code":"exists","message":"No such key"}]},"paginator":null}"#
    );
    assert_eq!(ApiError::unauthenticated("x").status(), 401);
    assert_eq!(ApiError::unauthorized("x").status(), 403);
    assert_eq!(ApiError::rate_limited("x").status(), 429);
    assert_eq!(ApiError::invalid("x").status(), 400);
}

#[test]
fn the_data_envelope_round_trips_a_frozen_literal() {
    let body =
        r#"{"data":[{"id":7}],"errors":null,"paginator":{"page":0,"size":10,"pages":1,"total":1}}"#;
    let envelope: ResponseData<Vec<Thing>> = serde_json::from_str(body).unwrap();
    assert_eq!(envelope.data, Some(vec![Thing { id: 7 }]));
    let page = ResponseData::from_page(
        vec![Thing { id: 7 }],
        Paginator::new(&Pagination::default(), 1),
    );
    assert_eq!(serde_json::to_string(&page).unwrap(), body);
}

#[test]
fn a_cursor_round_trips_any_key_and_id_and_refuses_what_it_did_not_write() {
    for (key, id) in [
        ("", "7"),
        ("Lantern Cafe", "4c1e-22"),
        ("12~ab~", "~x~"),
        ("Émile's", "payee-é"),
    ] {
        let cursor = Cursor::new(key, id);
        assert_eq!(Cursor::decode(&cursor.encode()).unwrap(), cursor);
    }
    assert_eq!(Cursor::of_id(42).encode(), "0~42");
    assert_eq!(Cursor::of_id(42).id_number::<i64>().unwrap(), 42);
    let long = format!("0~{}", "a".repeat(MAX_CURSOR_BYTES));
    for bad in [
        "", "7", "~7", "x~7", "3~ab", "2~ab", "1~é", "0~a\u{7}", "99999~a", &long,
    ] {
        assert_eq!(Cursor::decode(bad).unwrap_err().status(), 400, "{bad}");
    }
    assert!(Cursor::of(None).unwrap().is_none());
    assert!(Cursor::new("", "x").id_number::<i64>().is_err());
}

#[test]
fn page_limits_default_and_refuse_a_size_out_of_range() {
    let limits = PageLimits {
        default_size: 20,
        max_size: 100,
    };
    assert_eq!(limits.size(None).unwrap(), 20);
    assert_eq!(limits.size(Some(100)).unwrap(), 100);
    assert_eq!(limits.size(Some(101)).unwrap_err().status(), 400);
    assert_eq!(limits.size(Some(0)).unwrap_err().status(), 400);
    assert_eq!(PageLimits::default().size(None).unwrap(), 50);
}

#[test]
fn a_page_is_cut_from_one_row_more_and_names_its_last_row() {
    let page = CursorPage::cut(
        vec![3, 2, 1],
        2,
        |row| Cursor::of_id(row),
        |row| Thing { id: row },
    );
    assert_eq!(
        serde_json::to_string(&ResponseData::from_data(page)).unwrap(),
        r#"{"data":{"items":[{"id":3},{"id":2}],"next":"0~2"},"errors":null,"paginator":null}"#
    );
    let last = CursorPage::cut(
        vec![1],
        2,
        |row| Cursor::of_id(row),
        |row| Thing { id: row },
    );
    assert_eq!(last.next, None);
    assert_eq!(last.items.len(), 1);
    let query: CursorQuery = serde_json::from_str(r#"{"size":2,"after":"0~2"}"#).unwrap();
    assert_eq!((query.size, query.after.as_deref()), (Some(2), Some("0~2")));
}
