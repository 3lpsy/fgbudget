use super::{InvalidMonth, Month};

#[test]
fn both_file_forms_read_and_print() {
    let month = Month::new(2026, 1).unwrap();
    assert_eq!(Month::from_yyyymm(202601), Ok(month));
    assert_eq!("2026-01".parse(), Ok(month));
    assert_eq!(month.to_string(), "2026-01");
    assert_eq!(month.to_yyyymm(), 202601);
}

#[test]
fn malformed_months_are_refused() {
    for text in [
        "2026-1",
        "2026-13",
        "2026-00",
        "0000-01",
        "26-01",
        "2026/01",
        "+026-01",
        "2026-01-01",
    ] {
        assert_eq!(text.parse::<Month>(), Err(InvalidMonth), "{text}");
    }
    for value in [-202601, 202600, 202613, 1, 1000001] {
        assert_eq!(Month::from_yyyymm(value), Err(InvalidMonth), "{value}");
    }
}

#[test]
fn a_range_crosses_the_year_end() {
    let months: Vec<String> = Month::new(2025, 11)
        .unwrap()
        .through(Month::new(2026, 2).unwrap())
        .map(|m| m.to_string())
        .collect();
    assert_eq!(months, ["2025-11", "2025-12", "2026-01", "2026-02"]);
    assert_eq!(
        Month::new(2026, 2)
            .unwrap()
            .through(Month::new(2026, 1).unwrap())
            .count(),
        0
    );
}
