use crate::words::{counted, delete_label, fate};

#[test]
fn categories_words_say_how_many_transactions_move_and_where() {
    assert_eq!(counted(1), "1 transaction");
    assert_eq!(counted(0), "0 transactions");
    assert_eq!(fate(Some(0), Some("Food")), "It has no transactions.");
    assert_eq!(fate(Some(1), Some("Food")), "1 transaction moves to Food.");
    assert_eq!(
        fate(Some(12), Some("Food")),
        "12 transactions move to Food."
    );
    assert_eq!(fate(Some(1), None), "1 transaction loses its category.");
    assert_eq!(fate(Some(3), None), "3 transactions lose their category.");
}

#[test]
fn categories_words_never_say_none_before_the_usage_has_loaded() {
    assert_eq!(fate(None, None), "Its transactions are not counted yet.");
    assert_eq!(fate(None, Some("Food")), "Its transactions move to Food.");
    assert_eq!(
        delete_label("Dining out", None, Some("Food")),
        "Merge into Food"
    );
}

#[test]
fn categories_words_call_a_delete_that_hands_transactions_on_a_merge() {
    assert_eq!(
        delete_label("Dining out", Some(4), Some("Food")),
        "Merge into Food"
    );
    assert_eq!(
        delete_label("Dining out", Some(0), Some("Food")),
        "Delete Dining out"
    );
    assert_eq!(
        delete_label("Dining out", Some(4), None),
        "Delete Dining out"
    );
}

#[test]
fn categories_words_refuse_the_uncategorized_name_before_the_server_does() {
    use crate::words::{RESERVED_NAME, reserved_problem};
    assert_eq!(
        reserved_problem(" uncategorised ", None),
        Some(RESERVED_NAME)
    );
    assert_eq!(
        reserved_problem("Uncategorized", Some("Rent")),
        Some(RESERVED_NAME)
    );
    assert_eq!(
        reserved_problem("Uncategorized", Some("Uncategorized")),
        None
    );
    assert_eq!(reserved_problem("Uncategorized fees", None), None);
}
