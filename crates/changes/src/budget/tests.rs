use super::notes::{currency, reassigned_line};
use crate::Now;

#[test]
fn amounts_print_as_the_client_prints_them() {
    assert_eq!(currency(1500), "15.00");
    assert_eq!(currency(5), "0.05");
    assert_eq!(currency(123_456), "1,234.56");
    assert_eq!(currency(100_000_000), "1,000,000.00");
    assert_eq!(currency(-99_999), "-999.99");
}

#[test]
fn a_reassigned_line_names_both_ends_and_the_day() {
    let now = Now {
        millis: 0,
        today: "2026-03-05".parse().unwrap(),
    };
    let line = reassigned_line(now, 1500, "Food", "Bills");
    assert_eq!(line, "- Reassigned 15.00 from Food → Bills on March 05");
}
