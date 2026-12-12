use crate::{
    Key, Keypad, ParseError, Style, amount, figure, flip_sign, grouped, is_balanced, is_fractional,
    parse, plain, remainder, rounded, set_style, signed, spread, symbol, whole,
};

#[test]
fn amounts_group_thousands_and_mark_negatives_with_a_real_minus() {
    assert_eq!(amount(0), "0.00");
    assert_eq!(amount(5), "0.05");
    assert_eq!(amount(123_456_789), "1,234,567.89");
    assert_eq!(amount(-111_200), "\u{2212}1,112.00");
    assert_eq!(amount(-5), "\u{2212}0.05");
    assert_eq!(whole(210_000), "2,100");
    assert_eq!(whole(-6_000), "\u{2212}60");
    assert_eq!(signed(300_000), "+3,000.00");
    assert_eq!(signed(-8_450), "\u{2212}84.50");
    assert_eq!(signed(0), "0.00");
    assert_eq!(figure(42_000, false), "$420");
    assert_eq!(figure(-6_050, true), "\u{2212}$60.50");
    assert_eq!(amount(i64::MIN).chars().next(), Some('\u{2212}'));
    assert_eq!(grouped(1_234_567), "1,234,567");
    assert_eq!(grouped(999), "999");
}

#[test]
fn a_mean_without_cents_is_rounded_where_whole_cuts_it() {
    // 100 spent over six months averages 16.66.
    assert_eq!(
        (whole(-1_666), rounded(-1_666)),
        ("\u{2212}16".to_owned(), "\u{2212}17".to_owned())
    );
    assert_eq!(
        (rounded(1_650), rounded(1_649)),
        ("17".to_owned(), "16".to_owned())
    );
    assert_eq!(rounded(-40), "0");
}

#[test]
fn typed_text_parses_to_minor_units() {
    for (text, minor) in [
        ("42.5", 4_250),
        ("42.50", 4_250),
        ("1,234.50", 123_450),
        // As an Actual client reads it: a comma with two digits after is the decimal mark.
        ("12,50", 1_250),
        (".5", 50),
        ("7.", 700),
        ("-12", -1_200),
        ("\u{2212}12.01", -1_201),
        ("$12", 1_200),
        ("-$0.05", -5),
        (" +3 ", 300),
        ("0", 0),
    ] {
        assert_eq!(parse(text), Ok(minor), "{text}");
    }
}

#[test]
fn text_that_is_not_an_amount_says_why() {
    assert_eq!(parse(""), Err(ParseError::Empty));
    assert_eq!(parse(" - "), Err(ParseError::Empty));
    assert_eq!(parse("."), Err(ParseError::NotANumber));
    assert_eq!(parse("12a"), Err(ParseError::NotANumber));
    assert_eq!(parse("1.2.3"), Err(ParseError::NotANumber));
    assert_eq!(parse("1e3"), Err(ParseError::NotANumber));
    assert_eq!(parse("1.005"), Err(ParseError::TooPrecise));
    assert_eq!(parse("99999999999999999999"), Err(ParseError::TooLarge));
    assert_eq!(parse("22517998136852.48"), Err(ParseError::TooLarge));
    assert_eq!(parse("22517998136852.47"), Ok((1 << 51) - 1));
}

#[test]
fn a_field_round_trips_through_plain_text() {
    for minor in [0, 5, -5, 4_250, -123_456, 100] {
        assert_eq!(parse(&plain(minor)), Ok(minor));
    }
}

#[test]
fn the_keypad_builds_an_amount_key_by_key() {
    let mut pad = Keypad::default();
    assert_eq!((pad.text().as_str(), pad.minor()), ("0", 0));
    for key in [
        Key::Digit(0),
        Key::Digit(4),
        Key::Digit(2),
        Key::Point,
        Key::Digit(5),
    ] {
        pad.press(key);
    }
    assert_eq!((pad.text().as_str(), pad.minor()), ("42.5", 4_250));
    // A third decimal and a second point are ignored.
    for key in [Key::Digit(0), Key::Digit(9), Key::Point] {
        pad.press(key);
    }
    assert_eq!((pad.text().as_str(), pad.minor()), ("42.50", 4_250));
    for _ in 0..3 {
        pad.press(Key::Back);
    }
    assert_eq!((pad.text().as_str(), pad.minor()), ("42", 4_200));
    for _ in 0..5 {
        pad.press(Key::Back);
    }
    assert!(pad.is_zero());
    assert_eq!(Keypad::from_minor(-8_450).text(), "84.50");
    assert_eq!(Keypad::from_minor(9_600).text(), "96");
}

#[test]
fn the_keypad_stops_before_an_amount_could_overflow() {
    let mut pad = Keypad::default();
    for _ in 0..40 {
        pad.press(Key::Digit(9));
    }
    assert_eq!(pad.minor(), 99_999_999_900);
}

#[test]
fn a_split_balances_only_when_it_sums_exactly() {
    assert_eq!(remainder(-9_600, &[-4_000, -1_600]), Some(-4_000));
    assert!(is_balanced(-9_600, &[-4_000, -1_600, -4_000]));
    assert!(!is_balanced(-9_600, &[-4_000, -1_600, -3_999]));
    assert!(!is_balanced(100, &[i64::MAX, 1]));
    assert!(is_balanced(0, &[]));
}

#[test]
fn an_extra_spreads_by_weight_and_always_sums_exactly() {
    // Shipping and tax of 8.00 over lines of 40, 16 and 32.
    assert_eq!(spread(800, &[4_000, 1_600, 3_200]), vec![364, 145, 291]);
    assert_eq!(spread(100, &[1, 1, 1]), vec![34, 33, 33]);
    assert_eq!(spread(-100, &[1, 1, 1]), vec![-34, -33, -33]);
    assert_eq!(spread(5, &[0, 0]), vec![5, 0]);
    assert_eq!(spread(5, &[]), Vec::<i64>::new());
    for (extra, weights) in [
        (799, vec![3, 7, 11, 13]),
        (1, vec![5, 5]),
        (-12_345, vec![1, 2, 3, 4, 5]),
    ] {
        assert_eq!(spread(extra, &weights).iter().sum::<i64>(), extra);
    }
}

#[test]
fn a_budgets_own_format_writes_its_marks_and_groups() {
    set_style(Style::new("dot-comma", "€", 2, false));
    assert_eq!(amount(123_456_789), "1.234.567,89");
    assert_eq!(figure(-6_050, true), "\u{2212}€60,50");
    assert_eq!(plain(-123_456), "-1234,56");
    assert_eq!(symbol(), "€");
    set_style(Style::new("space-comma", "$", 2, false));
    assert_eq!(amount(123_456_789), "1\u{a0}234\u{a0}567,89");
    set_style(Style::new("apostrophe-dot", "$", 2, false));
    assert_eq!(whole(123_456_789), "1\u{2019}234\u{2019}567");
    set_style(Style::new("comma-dot-in", "₹", 2, false));
    assert_eq!(amount(1_000_000_033), "1,00,00,000.33");
    assert_eq!(amount(10_000_033), "1,00,000.33");
    assert_eq!(amount(99_900), "999.00");
    set_style(Style::new("comma-dot", "¥", 0, false));
    assert_eq!(
        (amount(1_234), plain(-1_234)),
        ("1,234".into(), "-1234".into())
    );
    assert!(!is_fractional(1_234));
    set_style(Style::new("comma-dot", "$", 3, false));
    assert_eq!(amount(1_234_005), "1,234.005");
    assert!(is_fractional(1_005) && !is_fractional(2_000));
}

#[test]
fn a_hidden_fraction_rounds_what_is_shown_and_keeps_what_is_edited() {
    set_style(Style::new("comma-dot", "$", 2, true));
    assert_eq!(amount(123_450), "1,235");
    assert_eq!(amount(-123_449), "\u{2212}1,234");
    assert_eq!(signed(-8_450), "\u{2212}85");
    assert_eq!(figure(6_050, true), "$61");
    assert_eq!(plain(-8_450), "-84.50");
    assert_eq!(parse("84.50"), Ok(8_450));
}

#[test]
fn typed_text_parses_in_the_budgets_own_format() {
    set_style(Style::new("dot-comma", "€", 2, false));
    for (text, minor) in [
        ("1.234,50", 123_450),
        ("12,5", 1_250),
        ("1.234", 123_400),
        // The last mark is the fraction's when fewer than three digits follow it.
        ("12.50", 1_250),
        ("-€3", -300),
    ] {
        assert_eq!(parse(text), Ok(minor), "{text}");
    }
    assert_eq!(parse(&plain(-123_456)), Ok(-123_456));
    assert_eq!(parse("1,234.50"), Err(ParseError::NotANumber));
    set_style(Style::new("space-comma", "$", 2, false));
    assert_eq!(parse("1 234,50"), Ok(123_450));
    assert_eq!(parse(&amount(123_450)), Ok(123_450));
    set_style(Style::new("apostrophe-dot", "$", 2, false));
    assert_eq!(parse("1'234.50"), Ok(123_450));
    set_style(Style::new("comma-dot", "¥", 0, false));
    assert_eq!(parse("1,234"), Ok(1_234));
    assert_eq!(parse("12.5"), Err(ParseError::TooPrecise));
    assert_eq!(ParseError::TooPrecise.message(), "Whole amounts only");
}

#[test]
fn the_keypad_types_the_budgets_own_mark_and_places() {
    set_style(Style::new("dot-comma", "€", 2, false));
    let mut pad = Keypad::default();
    for key in [Key::Digit(7), Key::Point, Key::Digit(5)] {
        pad.press(key);
    }
    assert_eq!((pad.text().as_str(), pad.minor()), ("7,5", 750));
    set_style(Style::new("comma-dot", "¥", 0, false));
    let mut pad = Keypad::default();
    for key in [Key::Digit(7), Key::Point, Key::Digit(5)] {
        pad.press(key);
    }
    assert_eq!((pad.text().as_str(), pad.minor()), ("75", 75));
    assert_eq!(Keypad::from_minor(-1_234).text(), "1234");
}

#[test]
fn a_sign_turns_on_text_as_typed() {
    assert_eq!(flip_sign(""), "-");
    assert_eq!(flip_sign("12.50"), "-12.50");
    assert_eq!(flip_sign(" -12.50 "), "12.50");
    assert_eq!(flip_sign("\u{2212}7"), "7");
    assert_eq!(flip_sign("+3"), "-3");
    assert_eq!(parse(&flip_sign(&flip_sign("4.25"))), Ok(425));
}
