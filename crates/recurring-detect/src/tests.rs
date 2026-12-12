use std::ops::RangeInclusive;

use chrono::{Days, NaiveDate};

use crate::{Cadence, Charge, Series, Settings, detect};

const ACCOUNT: &str = "account-checking";

fn day(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

fn charge(payee: &str, date: NaiveDate, amount: i64) -> Charge {
    Charge {
        id: format!("{payee}:{date}:{amount}"),
        date,
        amount,
        payee: payee.to_owned(),
        account: ACCOUNT.to_owned(),
    }
}

/// One charge on `day_of_month` in each of the 2026 months given.
fn monthly(
    payee: &str,
    amount: i64,
    months: RangeInclusive<u32>,
    day_of_month: u32,
) -> Vec<Charge> {
    months
        .map(|month| charge(payee, day(2026, month, day_of_month), amount))
        .collect()
}

/// `count` charges `step_days` apart, the last on `end`.
fn every(payee: &str, amount: i64, end: NaiveDate, step_days: u64, count: u64) -> Vec<Charge> {
    (0..count)
        .rev()
        .map(|back| {
            charge(
                payee,
                end.checked_sub_days(Days::new(step_days * back)).unwrap(),
                amount,
            )
        })
        .collect()
}

fn found(charges: &[Charge], today: NaiveDate) -> Vec<Series> {
    detect(charges, today, &Settings::default())
}

fn only(charges: &[Charge], today: NaiveDate) -> Series {
    let mut series = found(charges, today);
    assert_eq!(series.len(), 1, "{series:?}");
    series.remove(0)
}

#[test]
fn a_monthly_subscription_is_found_through_date_drift() {
    let dates = [
        day(2026, 1, 5),
        day(2026, 2, 7),
        day(2026, 3, 4),
        day(2026, 4, 6),
        day(2026, 5, 5),
    ];
    let charges: Vec<Charge> = dates
        .iter()
        .map(|&date| charge("payee-stream", date, -1299))
        .collect();

    let series = only(&charges, day(2026, 5, 20));
    assert_eq!(series.cadence, Cadence::Monthly);
    assert_eq!(
        (series.typical, series.lowest, series.highest),
        (-1299, -1299, -1299)
    );
    assert_eq!(
        (series.first, series.last),
        (day(2026, 1, 5), day(2026, 5, 5))
    );
    assert_eq!(series.next_due, day(2026, 6, 5));
    assert_eq!(
        (series.missed_cycles, series.price_steps, series.variable),
        (0, 0, false)
    );
    let ids: Vec<String> = charges.iter().map(|charge| charge.id.clone()).collect();
    assert_eq!(series.charges, ids);

    // A due date more than the drift in the past moves on one more step.
    assert_eq!(only(&charges, day(2026, 6, 20)).next_due, day(2026, 7, 5));
}

#[test]
fn week_cadences_are_not_confused() {
    let end = day(2026, 7, 20);
    let mut charges = every("payee-weekly", -450, end, 7, 6);
    charges.extend(every("payee-fortnight", -2100, end, 14, 6));
    charges.extend(every("payee-four-weeks", -3900, end, 28, 6));

    let series = found(&charges, day(2026, 7, 21));
    let cadences: Vec<(&str, Cadence)> = series
        .iter()
        .map(|one| (one.payee.as_str(), one.cadence))
        .collect();
    assert_eq!(
        cadences,
        [
            ("payee-fortnight", Cadence::EveryTwoWeeks),
            ("payee-four-weeks", Cadence::EveryFourWeeks),
            ("payee-weekly", Cadence::Weekly),
        ]
    );
    assert!(
        series
            .iter()
            .all(|one| one.charges.len() == 6 && one.missed_cycles == 0)
    );
    assert_eq!(series[2].next_due, day(2026, 7, 27));
}

#[test]
fn a_quarterly_bill_is_found() {
    let dates = [
        day(2025, 8, 15),
        day(2025, 11, 14),
        day(2026, 2, 16),
        day(2026, 5, 15),
    ];
    let charges: Vec<Charge> = dates
        .iter()
        .map(|&date| charge("payee-insure", date, -4500))
        .collect();

    let series = only(&charges, day(2026, 6, 1));
    assert_eq!(series.cadence, Cadence::Quarterly);
    assert_eq!(series.charges.len(), 4);
    assert_eq!(series.missed_cycles, 0);
    assert_eq!(series.next_due, day(2026, 8, 15));
}

#[test]
fn two_charges_are_enough_twice_a_year() {
    let charges = [
        charge("payee-domain", day(2025, 12, 10), -2400),
        charge("payee-domain", day(2026, 6, 11), -2400),
    ];
    let series = only(&charges, day(2026, 7, 1));
    assert_eq!(series.cadence, Cadence::TwiceAYear);
    assert_eq!(series.next_due, day(2026, 12, 11));
}

#[test]
fn two_charges_are_enough_yearly() {
    let charges = [
        charge("payee-club", day(2025, 3, 3), -9900),
        charge("payee-club", day(2026, 3, 4), -9900),
    ];
    let series = only(&charges, day(2026, 4, 1));
    assert_eq!(series.cadence, Cadence::Yearly);
    assert_eq!(series.missed_cycles, 0);
    assert_eq!(series.next_due, day(2027, 3, 4));
    assert!(series.confidence < 70, "{}", series.confidence);
}

#[test]
fn two_monthly_charges_are_not_a_series() {
    let charges = monthly("payee-stream", -1299, 4..=5, 5);
    assert!(found(&charges, day(2026, 5, 20)).is_empty());
}

fn two_subscriptions() -> Vec<Charge> {
    let mut charges = monthly("payee-cloud", -500, 1..=5, 3);
    charges.extend(monthly("payee-cloud", -2000, 1..=5, 3));
    charges
}

#[test]
fn two_subscriptions_at_one_payee_come_apart() {
    let series = found(&two_subscriptions(), day(2026, 5, 10));
    let typical: Vec<i64> = series.iter().map(|one| one.typical).collect();
    assert_eq!(typical, [-2000, -500]);
    assert!(
        series
            .iter()
            .all(|one| one.charges.len() == 5 && one.price_steps == 0)
    );
}

#[test]
fn a_price_step_joins_into_one_series() {
    let mut charges = monthly("payee-news", -999, 1..=4, 5);
    charges.extend(monthly("payee-news", -1199, 5..=8, 5));

    let series = only(&charges, day(2026, 8, 20));
    assert_eq!(series.cadence, Cadence::Monthly);
    assert_eq!(series.price_steps, 1);
    assert_eq!(
        (series.typical, series.lowest, series.highest),
        (-1199, -999, -1199)
    );
    assert_eq!(
        (series.first, series.last),
        (day(2026, 1, 5), day(2026, 8, 5))
    );
    assert_eq!(series.charges.len(), 8);
}

#[test]
fn a_price_step_shows_on_its_first_charge() {
    let mut charges = monthly("payee-news", -999, 1..=4, 5);
    charges.push(charge("payee-news", day(2026, 5, 5), -1199));

    let series = only(&charges, day(2026, 5, 20));
    assert_eq!((series.price_steps, series.typical), (1, -1199));
    assert_eq!(series.next_due, day(2026, 6, 5));
}

#[test]
fn a_refund_never_counts() {
    let mut charges = monthly("payee-stream", -1299, 1..=4, 5);
    let refund = charge("payee-stream", day(2026, 3, 5), 1299);
    charges.push(refund.clone());

    let series = only(&charges, day(2026, 4, 20));
    assert_eq!(series.charges.len(), 4);
    assert!(!series.charges.contains(&refund.id));
}

#[test]
fn a_missed_cycle_is_tolerated() {
    let mut charges = monthly("payee-gym", -3500, 1..=2, 8);
    charges.extend(monthly("payee-gym", -3500, 4..=6, 8));

    let series = only(&charges, day(2026, 6, 20));
    assert_eq!(series.cadence, Cadence::Monthly);
    assert_eq!(series.missed_cycles, 1);
    assert_eq!(series.charges.len(), 5);
}

#[test]
fn one_off_purchases_stay_out_and_do_not_break_the_series() {
    let mut charges = monthly("payee-market", -1500, 1..=5, 12);
    let one_offs = [
        charge("payee-market", day(2026, 2, 20), -4321),
        charge("payee-market", day(2026, 3, 3), -812),
        charge("payee-market", day(2026, 3, 25), -1500),
        charge("payee-market", day(2026, 4, 27), -6650),
    ];
    charges.extend(one_offs.iter().cloned());

    let series = only(&charges, day(2026, 5, 20));
    assert_eq!(series.cadence, Cadence::Monthly);
    assert_eq!(series.charges.len(), 5);
    assert!(
        one_offs
            .iter()
            .all(|one_off| !series.charges.contains(&one_off.id))
    );
    assert_eq!(
        (series.typical, series.price_steps, series.missed_cycles),
        (-1500, 0, 0)
    );
}

#[test]
fn a_variable_bill_reports_its_range() {
    let amounts = [-8420, -11250, -6890, -9975, -13310, -7640];
    let charges: Vec<Charge> = (1..=6)
        .zip(amounts)
        .map(|(month, amount)| charge("payee-power", day(2026, month, 15), amount))
        .collect();

    let series = only(&charges, day(2026, 6, 20));
    assert_eq!(series.cadence, Cadence::Monthly);
    assert!(series.variable);
    assert_eq!(
        (series.typical, series.lowest, series.highest),
        (-9975, -6890, -13310)
    );
    assert_eq!(series.charges.len(), 6);
}

#[test]
fn a_stale_series_is_dropped() {
    let charges = monthly("payee-stream", -1299, 1..=4, 5);
    // Two steps and the drift after the last charge is the 9th of June.
    assert_eq!(found(&charges, day(2026, 6, 9)).len(), 1);
    assert!(found(&charges, day(2026, 6, 10)).is_empty());
    assert!(found(&charges, day(2026, 7, 15)).is_empty());
}

#[test]
fn a_salary_is_not_suggested() {
    let charges = monthly("payee-employer", 250_000, 1..=5, 25);
    assert!(found(&charges, day(2026, 5, 28)).is_empty());
}

#[test]
fn the_fingerprint_is_stable_and_tells_subscriptions_apart() {
    let before = only(&monthly("payee-stream", -1299, 1..=4, 5), day(2026, 4, 20));
    let after = only(&monthly("payee-stream", -1299, 1..=5, 5), day(2026, 5, 20));
    assert_eq!(before.fingerprint(), after.fingerprint());

    let series = found(&two_subscriptions(), day(2026, 5, 10));
    assert_ne!(series[0].fingerprint(), series[1].fingerprint());
    assert_ne!(series[0].fingerprint(), before.fingerprint());
}

fn mixed() -> Vec<Charge> {
    let mut charges = two_subscriptions();
    charges.extend(monthly("payee-stream", -1299, 1..=5, 5));
    charges.extend(monthly("payee-news", -999, 1..=2, 7));
    charges.extend(monthly("payee-news", -1199, 3..=5, 7));
    charges.extend(every("payee-weekly", -450, day(2026, 5, 8), 7, 8));
    charges.push(charge("payee-stream", day(2026, 2, 19), -7300));
    charges.push(charge("payee-stream", day(2026, 3, 5), 1299));
    charges
}

#[test]
fn the_input_order_does_not_change_the_answer() {
    let charges = mixed();
    let today = day(2026, 5, 10);
    let expected = found(&charges, today);
    assert_eq!(expected.len(), 5, "{expected:?}");

    let mut reversed = charges.clone();
    reversed.reverse();
    assert_eq!(found(&reversed, today), expected);

    // A fixed scramble: a stride with no factor in common with the count visits each once.
    let stride = (1..)
        .map(|n| n * 7 + 1)
        .find(|n| gcd(*n, charges.len()) == 1)
        .unwrap();
    let scrambled: Vec<Charge> = (0..charges.len())
        .map(|at| charges[at * stride % charges.len()].clone())
        .collect();
    assert_eq!(found(&scrambled, today), expected);
}

fn gcd(a: usize, b: usize) -> usize {
    if b == 0 { a } else { gcd(b, a % b) }
}

#[test]
fn suggestions_are_sorted_and_capped() {
    let mut charges = Vec::new();
    for payee in ["payee-e", "payee-c", "payee-a", "payee-d", "payee-b"] {
        charges.extend(monthly(payee, -1000, 1..=5, 10));
    }
    // Two charges fewer: the lower confidence sorts it last whatever its name.
    charges.extend(monthly("payee-0", -1000, 3..=5, 10));
    let today = day(2026, 5, 20);

    let all = found(&charges, today);
    let payees: Vec<&str> = all.iter().map(|one| one.payee.as_str()).collect();
    assert_eq!(
        payees,
        [
            "payee-a", "payee-b", "payee-c", "payee-d", "payee-e", "payee-0"
        ]
    );

    let capped = detect(
        &charges,
        today,
        &Settings {
            max_suggestions: 2,
            ..Settings::default()
        },
    );
    let payees: Vec<&str> = capped.iter().map(|one| one.payee.as_str()).collect();
    assert_eq!(payees, ["payee-a", "payee-b"]);
}

#[test]
fn cadence_arithmetic() {
    let cases = [
        (Cadence::Weekly, 4333, 52_000, 7),
        (Cadence::EveryTwoWeeks, 2167, 26_000, 14),
        (Cadence::EveryFourWeeks, 1083, 13_000, 28),
        (Cadence::Monthly, 1000, 12_000, 30),
        (Cadence::Quarterly, 333, 4000, 91),
        (Cadence::TwiceAYear, 167, 2000, 182),
        (Cadence::Yearly, 83, 1000, 365),
    ];
    for (cadence, per_month, per_year, days) in cases {
        assert_eq!(cadence.monthly_equivalent(1000), per_month, "{cadence:?}");
        assert_eq!(cadence.monthly_equivalent(-1000), -per_month, "{cadence:?}");
        assert_eq!(cadence.annual(1000), per_year, "{cadence:?}");
        assert_eq!(cadence.annual(-1000), -per_year, "{cadence:?}");
        assert_eq!(cadence.typical_days(), days, "{cadence:?}");
        assert_eq!(Cadence::parse(cadence.as_str()), Some(cadence));
    }
    // Half rounds away from zero.
    assert_eq!(Cadence::Yearly.monthly_equivalent(6), 1);
    assert_eq!(Cadence::Yearly.monthly_equivalent(-6), -1);
    assert_eq!(Cadence::Yearly.monthly_equivalent(5), 0);
    assert_eq!(Cadence::parse("daily"), None);
}

#[test]
fn month_ends_count_as_one_day_of_the_month() {
    let strict = Settings {
        date_drift_days: 0,
        ..Settings::default()
    };
    let ends = [
        day(2026, 1, 31),
        day(2026, 2, 28),
        day(2026, 3, 31),
        day(2026, 4, 30),
    ];
    let charges: Vec<Charge> = ends
        .iter()
        .map(|&date| charge("payee-rent", date, -90_000))
        .collect();
    let series = detect(&charges, day(2026, 5, 2), &strict);
    assert_eq!(series.len(), 1);
    assert_eq!(series[0].cadence, Cadence::Monthly);
    assert_eq!(series[0].charges.len(), 4);
    assert_eq!(series[0].next_due, day(2026, 5, 31));
    assert_eq!(series[0].recurrence_start(), day(2026, 5, 31));

    // After the end of February the due date returns to the series' own day.
    for (own_day, due) in [
        (31, day(2026, 3, 31)),
        (30, day(2026, 3, 30)),
        (28, day(2026, 3, 28)),
    ] {
        let charges = [
            charge("payee-rent", day(2025, 12, own_day), -90_000),
            charge("payee-rent", day(2026, 1, own_day), -90_000),
            charge("payee-rent", day(2026, 2, 28), -90_000),
        ];
        let series = only(&charges, day(2026, 3, 1));
        assert_eq!(series.cadence, Cadence::Monthly, "{own_day}");
        assert_eq!(series.next_due, due, "{own_day}");
    }
}

#[test]
fn a_february_next_date_starts_the_schedule_a_month_before() {
    let charges = [
        charge("payee-rent", day(2025, 11, 30), -90_000),
        charge("payee-rent", day(2025, 12, 31), -90_000),
        charge("payee-rent", day(2026, 1, 31), -90_000),
    ];
    let series = only(&charges, day(2026, 2, 1));
    assert_eq!(series.next_due, day(2026, 2, 28));
    assert_eq!(series.recurrence_start(), day(2026, 1, 31));
}

#[test]
fn a_schedule_starts_on_the_next_due_date_when_no_short_month_cut_it() {
    // A 1st-of-month bill posted early on the 31st, a drifting mid-month one, and a yearly
    // charge first made on February 29 all keep their next due date's day.
    let cases = [
        [
            day(2025, 10, 1),
            day(2025, 10, 31),
            day(2025, 12, 1),
            day(2026, 1, 2),
        ],
        [
            day(2025, 10, 14),
            day(2025, 11, 17),
            day(2025, 12, 15),
            day(2026, 1, 15),
        ],
    ];
    for dates in cases {
        let charges: Vec<Charge> = dates
            .iter()
            .map(|&date| charge("payee-bill", date, -4_000))
            .collect();
        let series = only(&charges, day(2026, 1, 20));
        assert_eq!(series.cadence, Cadence::Monthly, "{dates:?}");
        assert_eq!(series.recurrence_start(), series.next_due, "{dates:?}");
    }
    let charges = [
        charge("payee-yearly", day(2024, 2, 29), -9_900),
        charge("payee-yearly", day(2025, 2, 28), -9_900),
    ];
    let series = only(&charges, day(2025, 6, 1));
    assert_eq!(series.cadence, Cadence::Yearly);
    assert_eq!(series.next_due, day(2026, 2, 28));
    assert_eq!(series.recurrence_start(), day(2026, 2, 28));
}

#[test]
fn one_early_or_late_charge_keeps_the_series_on_its_usual_day() {
    // Each case: the charges, today, the next due date, and where a schedule starts.
    let cases = [
        // The 1st, the last charge posted early on the 31st.
        (
            [
                day(2025, 10, 1),
                day(2025, 11, 1),
                day(2025, 12, 1),
                day(2025, 12, 31),
            ],
            day(2026, 1, 5),
            day(2026, 2, 1),
            day(2026, 2, 1),
        ),
        // The 15th, the last charge three days early, then three days late.
        (
            [
                day(2025, 10, 15),
                day(2025, 11, 15),
                day(2025, 12, 15),
                day(2026, 1, 12),
            ],
            day(2026, 1, 20),
            day(2026, 2, 15),
            day(2026, 2, 15),
        ),
        (
            [
                day(2025, 10, 15),
                day(2025, 11, 15),
                day(2025, 12, 15),
                day(2026, 1, 18),
            ],
            day(2026, 1, 20),
            day(2026, 2, 15),
            day(2026, 2, 15),
        ),
        // The month's last day, the last charge a day late on February 1: a month-end schedule.
        (
            [
                day(2025, 10, 31),
                day(2025, 11, 30),
                day(2025, 12, 31),
                day(2026, 2, 1),
            ],
            day(2026, 2, 3),
            day(2026, 2, 28),
            day(2026, 1, 31),
        ),
    ];
    for (dates, today, due, start) in cases {
        let charges: Vec<Charge> = dates
            .iter()
            .map(|&date| charge("payee-usual", date, -5_000))
            .collect();
        let series = only(&charges, today);
        assert_eq!(series.cadence, Cadence::Monthly, "{dates:?}");
        assert_eq!(series.next_due, due, "{dates:?}");
        assert_eq!(series.recurrence_start(), start, "{dates:?}");
    }

    // Mondays, the last one paid a day late on a Tuesday.
    let mut charges = every("payee-weekly", -700, day(2026, 6, 29), 7, 5);
    charges.push(charge("payee-weekly", day(2026, 7, 7), -700));
    let series = only(&charges, day(2026, 7, 8));
    assert_eq!(series.cadence, Cadence::Weekly);
    assert_eq!(series.next_due, day(2026, 7, 13));
    assert_eq!(series.day_of_month, None);
}
