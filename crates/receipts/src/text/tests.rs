use chrono::NaiveDate;

use crate::text::{find_dates, tidy};

fn date(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

#[test]
fn unambiguous_dates_are_found_in_order() {
    let text = "Ordered 2026-03-09T10:15:00Z, shipped March 11, 2026, \
                delivered 12 Mar 2026 and billed Mon, Mar 9th, 2026 at 10:15 AM";
    assert_eq!(
        find_dates(text, 8),
        [
            date(2026, 3, 9),
            date(2026, 3, 11),
            date(2026, 3, 12),
            date(2026, 3, 9)
        ]
    );
    assert_eq!(find_dates(text, 2).len(), 2);
}

#[test]
fn ambiguous_or_impossible_dates_are_left_alone() {
    // Day and month order is a guess, the 30th of February is no day, 1987 is no receipt.
    for text in [
        "03/09/2026",
        "2026-02-30",
        "February 30, 2026",
        "May 5, 1987",
        "may 5",
    ] {
        assert!(find_dates(text, 8).is_empty(), "{text}");
    }
}

#[test]
fn tidy_keeps_lines_and_drops_what_hides() {
    let tidied = tidy(
        "  Latte \t  4.50\r\n\r\n\u{200b}\nTo\u{202e}tal\u{0} 4.50  ",
        100,
    );
    assert_eq!(tidied.text, "Latte 4.50\nTo tal 4.50");
    assert!(!tidied.is_truncated);
}

#[test]
fn tidy_cuts_at_whole_lines() {
    let tidied = tidy("one\ntwo\nthree", 7);
    assert_eq!(tidied.text, "one\ntwo");
    assert!(tidied.is_truncated);
}
