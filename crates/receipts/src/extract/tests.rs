//! Amounts and the pattern pre-pass. Merchants, items and amounts are invented.

use chrono::NaiveDate;

use crate::extract::{AmountError, parse_minor, prepass};

const BODY: &str = "Pelican Grocery\n\
Order #PG-10442 placed March 9, 2026\n\
2 x Oat milk 6.98\n\
Sourdough loaf 5.50\n\
Member discount -1.00\n\
Subtotal 11.48\n\
Sales tax 0.92\n\
Total $12.40\n\
Paid with card ending 4417";

#[test]
fn amounts_become_minor_units_without_a_float() {
    assert_eq!(parse_minor("12.40", 2), Ok(1240));
    assert_eq!(parse_minor("12.4", 2), Ok(1240));
    assert_eq!(parse_minor("12", 2), Ok(1200));
    assert_eq!(parse_minor("-0.05", 2), Ok(-5));
    assert_eq!(parse_minor("0.29", 2), Ok(29));
    // The yen has no minor unit and the dinar has three places.
    assert_eq!(parse_minor("1200", 0), Ok(1200));
    assert_eq!(parse_minor("1.234", 3), Ok(1234));
    for text in [
        "", "-", ".5", "5.", "1,234.00", "+1.00", "1.2.3", " 1.00", "١٢", "12.5 ",
    ] {
        assert_eq!(
            parse_minor(text, 2),
            Err(AmountError::Malformed),
            "{text:?}"
        );
    }
    assert_eq!(parse_minor("12.5", 0), Err(AmountError::Malformed));
    assert_eq!(parse_minor("10000000000.01", 2), Err(AmountError::TooLarge));
}

#[test]
fn the_pre_pass_finds_labelled_totals_and_dates_without_a_model() {
    let found = prepass(BODY);
    assert_eq!(found.totals, [1240]);
    assert_eq!(found.dates, [NaiveDate::from_ymd_opt(2026, 3, 9).unwrap()]);

    let table = "Sub-total: 1,180.00\nTotal tax 94.40\nTotal savings 20.00\n\
                 ORDER TOTAL\n$1,274.40\nTotal items 3\nGrand Total: USD 1,274.40\n\
                 Amount charged to card 1274.4\nTotal due 2026-03-10: 1 274,40";
    let found = prepass(table);
    assert_eq!(found.totals, [127_440]);
    assert_eq!(found.dates, [NaiveDate::from_ymd_opt(2026, 3, 10).unwrap()]);
    assert_eq!(prepass("Thanks for your order!"), Default::default());
}
