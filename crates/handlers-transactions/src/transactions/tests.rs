use fgbudget_config::{Locale, NumberFormat};

use super::search_amount::search_amount;

fn locale(format: NumberFormat, symbol: &str, places: u8) -> Locale {
    Locale {
        number_format: format,
        currency_symbol: symbol.to_owned(),
        decimal_places: places,
        ..Locale::default()
    }
}

#[test]
fn search_amount_reads_money_as_the_default_locale_writes_it() {
    let usd = Locale::default();
    for (text, minor) in [
        ("84.50", 8450),
        ("84", 8400),
        ("1,250.5", 125_050),
        ("-$12.34", 1234),
        ("$-12.34", 1234),
        ("\u{2212}7", 700),
    ] {
        assert_eq!(search_amount(text, &usd), Some(minor), "{text}");
    }
    for text in ["", "coffee", "1.234", "12a", "1.2.3", "1234567890123"] {
        assert_eq!(search_amount(text, &usd), None, "{text}");
    }
}

#[test]
fn search_amount_follows_the_configured_marks_symbol_and_fraction() {
    let euro = locale(NumberFormat::DotComma, "€", 2);
    assert_eq!(search_amount("€1.250,5", &euro), Some(125_050));
    assert_eq!(search_amount("84,50", &euro), Some(8450));
    let spaced = locale(NumberFormat::SpaceComma, "kr", 2);
    assert_eq!(search_amount("kr1 250,50", &spaced), Some(125_050));
    let swiss = locale(NumberFormat::ApostropheDot, "CHF", 2);
    assert_eq!(search_amount("CHF1'250.50", &swiss), Some(125_050));
    let yen = locale(NumberFormat::CommaDot, "¥", 0);
    assert_eq!(search_amount("¥1,250", &yen), Some(1250));
    assert_eq!(search_amount("12.5", &yen), None);
    let dinar = locale(NumberFormat::CommaDot, "BD", 3);
    assert_eq!(search_amount("1.5", &dinar), Some(1500));
}
