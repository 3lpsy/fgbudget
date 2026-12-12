use super::edit::compact_json;

#[test]
fn compacting_keeps_strings_and_order() {
    assert_eq!(
        compact_json(r#"{"source": "notes"}"#),
        r#"{"source":"notes"}"#
    );
    assert_eq!(
        compact_json("{ \"b\" : [1, 2], \"a\":\"x y\" }"),
        r#"{"b":[1,2],"a":"x y"}"#
    );
    assert_eq!(
        compact_json(r#"{"q": "say \"hi there\""}"#),
        r#"{"q":"say \"hi there\""}"#
    );
}
