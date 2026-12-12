use chrono::NaiveDate;
use fgbudget_actual_schedules::{Amount, Terms, When, from_repr};

use crate::advance::paid_next;
use crate::figures::{flags, price_changes};
use crate::item::{Charge, Flags, Item, ItemStatus};
use crate::{
    Cadence, Draft, RecurringSettings, Summary, advances, cadence_of, commitments, recurs_for,
    upcoming,
};

fn day(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).expect("a real day")
}

fn charge(id: &str, on: NaiveDate, amount: i64) -> Charge {
    Charge {
        id: id.to_owned(),
        date: on,
        amount,
        category: Some("category-fun".to_owned()),
    }
}

fn item(id: &str, cadence: Cadence, start: NaiveDate, amount: i64, charges: Vec<Charge>) -> Item {
    let when = When::Recurs(recurs_for(cadence, start).config());
    Item {
        id: id.to_owned(),
        name: None,
        payee: Some("payee-stream".to_owned()),
        account: Some("account-card".to_owned()),
        category: Some("category-fun".to_owned()),
        cadence: Some(cadence),
        amount: Some(Amount::About(amount)),
        when,
        next_due: Some(start),
        stored_next: Some(start),
        status: ItemStatus::Active,
        is_set_aside: false,
        any_date: false,
        origin: "manual".to_owned(),
        posts_transaction: false,
        is_account_open: true,
        made: None,
        charges,
        price_changes: Vec::new(),
        flags: Flags::default(),
    }
}

#[test]
fn every_cadence_round_trips_through_the_recurrence_it_is_written_as() {
    let all = [
        Cadence::Weekly,
        Cadence::EveryTwoWeeks,
        Cadence::EveryFourWeeks,
        Cadence::Monthly,
        Cadence::Quarterly,
        Cadence::TwiceAYear,
        Cadence::Yearly,
    ];
    for cadence in all {
        let recurs = recurs_for(cadence, day(2026, 3, 9));
        assert_eq!(cadence_of(&recurs), Some(cadence));
    }
}

#[test]
fn a_draft_plans_the_schedule_and_rule_a_client_would_write() {
    let draft = Draft {
        name: Some("Streaming".to_owned()),
        payee: Some("payee-stream".to_owned()),
        account: Some("account-card".to_owned()),
        amount: Amount::About(-1299),
        cadence: Cadence::Monthly,
        start: day(2026, 10, 12),
    };
    let new = draft.plan(day(2026, 10, 13));
    assert_eq!(new.next_date.and_then(from_repr), Some(day(2026, 11, 12)));
    assert!(new.rule.actions.contains(&new.id));
    assert_eq!(new.rule.conditions_op, "and");
    let terms = Terms::read(&new.rule.conditions).expect("terms");
    assert_eq!(terms.payee.as_deref(), Some("payee-stream"));
    assert_eq!(terms.amount, Some(Amount::About(-1299)));
    assert_ne!(new.id, new.rule_id);
}

#[test]
fn a_price_change_is_a_move_beyond_the_tolerance_that_holds() {
    let charges = vec![
        charge("a", day(2026, 7, 12), -1000),
        charge("b", day(2026, 8, 12), -1040),
        charge("c", day(2026, 9, 12), -1300),
        charge("d", day(2026, 10, 12), -1300),
    ];
    let changes = price_changes(&charges, 15);
    assert_eq!(changes.len(), 1);
    assert_eq!((changes[0].from, changes[0].to), (-1000, -1300));
    assert_eq!(changes[0].date, day(2026, 9, 12));
}

#[test]
fn flags_say_what_a_person_should_look_at() {
    let settings = RecurringSettings::default();
    let today = day(2026, 11, 17);
    let mut up = item(
        "up",
        Cadence::Monthly,
        day(2026, 12, 12),
        -1300,
        vec![
            charge("a", day(2026, 10, 12), -1000),
            charge("b", day(2026, 11, 12), -1300),
        ],
    );
    up.price_changes = price_changes(&up.charges, 15);
    let found = flags(&up, Some(day(2026, 11, 1)), today, &settings);
    assert!(found.is_price_up && found.is_new);
    assert!(!found.is_missed && !found.is_charged_twice && !found.is_not_seen);

    let twice = item(
        "twice",
        Cadence::Monthly,
        day(2026, 12, 12),
        -900,
        vec![
            charge("a", day(2026, 11, 12), -900),
            charge("b", day(2026, 11, 14), -900),
        ],
    );
    assert!(flags(&twice, None, today, &settings).is_charged_twice);

    let missed = item(
        "missed",
        Cadence::Monthly,
        day(2026, 11, 5),
        -900,
        vec![charge("a", day(2026, 10, 5), -900)],
    );
    assert!(flags(&missed, None, today, &settings).is_missed);

    let mut paused = missed.clone();
    paused.status = ItemStatus::Paused;
    assert_eq!(flags(&paused, None, today, &settings), Flags::default());

    let gone = item(
        "gone",
        Cadence::Weekly,
        day(2026, 10, 1),
        -500,
        vec![charge("a", day(2026, 9, 24), -500)],
    );
    assert!(flags(&gone, None, today, &settings).is_not_seen);
}

#[test]
fn a_paid_next_date_moves_to_the_first_occurrence_on_or_after_today() {
    let today = day(2026, 11, 17);
    let paid_by = |item: &Item| paid_next(&item.when, item.stored_next, &item.charges, today);
    let paid = item(
        "paid",
        Cadence::Monthly,
        day(2026, 11, 12),
        -1000,
        vec![charge("a", day(2026, 11, 10), -1000)],
    );
    assert_eq!(paid_by(&paid), Some(day(2026, 12, 12)));
    let waiting = item(
        "waiting",
        Cadence::Monthly,
        day(2026, 11, 20),
        -1000,
        Vec::new(),
    );
    assert_eq!(paid_by(&waiting), None);
    // Three days early is the charge before, not this one.
    let early = item(
        "early",
        Cadence::Monthly,
        day(2026, 11, 12),
        -1000,
        vec![charge("a", day(2026, 11, 9), -1000)],
    );
    assert_eq!(paid_by(&early), None);
    // Upstream jumps to the occurrence on or after today, not one cycle on.
    let behind = item(
        "behind",
        Cadence::Weekly,
        day(2026, 10, 1),
        -500,
        vec![charge("a", day(2026, 10, 15), -500)],
    );
    assert_eq!(paid_by(&behind), Some(day(2026, 11, 19)));
}

#[test]
fn only_a_schedule_a_client_would_move_is_written_back() {
    let mut moved = item(
        "moved",
        Cadence::Monthly,
        day(2026, 11, 12),
        -1000,
        Vec::new(),
    );
    moved.next_due = Some(day(2026, 12, 12));
    let mut posted = moved.clone();
    posted.id = "posted".to_owned();
    posted.posts_transaction = true;
    let mut closed = moved.clone();
    closed.id = "closed".to_owned();
    closed.is_account_open = false;
    let mut cancelled = moved.clone();
    cancelled.id = "cancelled".to_owned();
    cancelled.status = ItemStatus::Cancelled;
    let still = item(
        "still",
        Cadence::Monthly,
        day(2026, 11, 20),
        -1000,
        Vec::new(),
    );
    let found = advances(&[moved, posted, closed, cancelled, still]);
    let found: Vec<(&str, NaiveDate)> = found
        .iter()
        .map(|advance| (advance.schedule_id.as_str(), advance.next))
        .collect();
    assert_eq!(found, vec![("moved", day(2026, 12, 12))]);
}

#[test]
fn the_summary_counts_what_still_costs_money_and_what_falls_due() {
    let today = day(2026, 11, 17);
    let monthly = item(
        "monthly",
        Cadence::Monthly,
        day(2026, 11, 20),
        -1200,
        Vec::new(),
    );
    let yearly = item(
        "yearly",
        Cadence::Yearly,
        day(2027, 3, 1),
        -12000,
        Vec::new(),
    );
    let mut paused = item(
        "paused",
        Cadence::Monthly,
        day(2026, 11, 18),
        -700,
        Vec::new(),
    );
    paused.status = ItemStatus::Paused;
    let items = [monthly, yearly, paused];
    let summary = Summary::of(&items, today);
    assert_eq!((summary.active, summary.paused), (2, 1));
    assert_eq!((summary.due_7_count, summary.due_7_amount), (1, -1200));
    assert_eq!(summary.due_30_count, 1);
    let due = upcoming(&items, today, 60);
    let dates: Vec<NaiveDate> = due.iter().map(|due| due.date).collect();
    assert_eq!(dates, vec![day(2026, 11, 20), day(2026, 12, 20)]);
}

#[test]
fn a_category_commits_the_monthly_share_or_the_whole_bill_when_due() {
    let first = day(2026, 11, 1);
    let last = day(2026, 11, 30);
    let monthly = item(
        "monthly",
        Cadence::Monthly,
        day(2026, 11, 20),
        -1200,
        Vec::new(),
    );
    let mut set_aside = item(
        "yearly",
        Cadence::Yearly,
        day(2027, 3, 1),
        -12000,
        Vec::new(),
    );
    set_aside.is_set_aside = true;
    let mut due_now = item(
        "quarterly",
        Cadence::Quarterly,
        day(2026, 11, 25),
        -3000,
        Vec::new(),
    );
    due_now.category = Some("category-home".to_owned());
    let mut later = item(
        "later",
        Cadence::Quarterly,
        day(2026, 12, 25),
        -3000,
        Vec::new(),
    );
    later.category = Some("category-later".to_owned());
    let items = [monthly, set_aside, due_now, later];
    let found = commitments(&items, day(2026, 11, 17), (first, last));
    let by: Vec<(&str, i64, usize)> = found
        .iter()
        .map(|c| (c.category.as_str(), c.committed, c.due.len()))
        .collect();
    assert_eq!(
        by,
        vec![("category-fun", -2200, 1), ("category-home", -3000, 1)]
    );
}

#[test]
fn weekend_adjusted_weekly_bills_keep_all_occurrences_and_totals() {
    let mut weekly = item(
        "weekly",
        Cadence::Weekly,
        day(2026, 11, 1),
        -500,
        Vec::new(),
    );
    let When::Recurs(config) = &mut weekly.when else {
        unreachable!()
    };
    config["skipWeekend"] = serde_json::json!(true);
    config["weekendSolveMode"] = serde_json::json!("before");
    weekly.next_due = Some(day(2026, 10, 30));
    let items = [weekly];
    let dates: Vec<_> = upcoming(&items, day(2026, 10, 30), 30)
        .into_iter()
        .map(|due| due.date)
        .collect();
    assert_eq!(
        dates,
        vec![
            day(2026, 10, 30),
            day(2026, 11, 6),
            day(2026, 11, 13),
            day(2026, 11, 20),
            day(2026, 11, 27)
        ]
    );
    let summary = Summary::of(&items, day(2026, 10, 30));
    assert_eq!((summary.due_30_count, summary.due_30_amount), (5, -2500));
    let november = (day(2026, 11, 1), day(2026, 11, 30));
    let committed = commitments(&items, day(2026, 10, 30), november);
    assert_eq!(committed[0].due.len(), 4);
}

#[test]
fn an_overdue_date_falls_due_once_and_the_rest_from_today() {
    let today = day(2026, 11, 17);
    let dates = |items: &[Item], days| -> Vec<NaiveDate> {
        let due = upcoming(items, today, days).into_iter();
        due.map(|due| due.date).collect()
    };
    let weekly = |start| [item("weekly", Cadence::Weekly, start, -500, Vec::new())];
    let overdue = day(2026, 10, 27);
    let missed = weekly(overdue);
    let november = [day(2026, 11, 17), day(2026, 11, 24)];
    let december = [day(2026, 12, 1), day(2026, 12, 8), day(2026, 12, 15)];
    let expected: Vec<NaiveDate> = [overdue]
        .into_iter()
        .chain(november)
        .chain(december)
        .collect();
    assert_eq!(dates(&missed, 30), expected);
    let summary = Summary::of(&missed, today);
    assert_eq!((summary.due_7_count, summary.due_7_amount), (3, -1500));
    assert_eq!((summary.due_30_count, summary.due_30_amount), (6, -3000));
    let committed = commitments(&missed, today, (day(2026, 11, 1), day(2026, 11, 30)));
    let due: Vec<NaiveDate> = committed[0].due.iter().map(|due| due.date).collect();
    assert_eq!(due, november);

    // Missed for three years, it still reaches what is coming.
    let years = day(2023, 11, 14);
    let expected: Vec<NaiveDate> = [years].into_iter().chain(november).collect();
    assert_eq!(dates(&weekly(years), 7), expected);
}

#[test]
fn old_overdue_cycles_do_not_displace_the_requested_forecast() {
    let weekly = item("old", Cadence::Weekly, day(2020, 1, 1), -500, Vec::new());
    let items = [weekly];
    let today = day(2026, 11, 1);
    let dates: Vec<_> = upcoming(&items, today, 30)
        .into_iter()
        .map(|due| due.date)
        .collect();
    assert_eq!(
        dates,
        vec![
            day(2020, 1, 1),
            day(2026, 11, 4),
            day(2026, 11, 11),
            day(2026, 11, 18),
            day(2026, 11, 25),
        ]
    );
    let summary = Summary::of(&items, today);
    assert_eq!((summary.due_7_count, summary.due_7_amount), (2, -1000));
    assert_eq!((summary.due_30_count, summary.due_30_amount), (5, -2500));
    let month = commitments(&items, today, (today, day(2026, 11, 30)));
    assert_eq!(month.len(), 1);
    assert_eq!(
        month[0].due.iter().map(|due| due.date).collect::<Vec<_>>(),
        dates[1..]
    );
}
