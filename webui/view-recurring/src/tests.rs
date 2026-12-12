use fgbudget_webui_model::{
    Date, RecurringCadence, RecurringDecision, RecurringFlags, RecurringItem, RecurringPatch,
    RecurringScan, RecurringStatus,
};

use crate::charges::charges_line;
use crate::draft::{Amounts, Draft};
use crate::words::{
    count_line, day_words, decide_words, decided_words, expected, flag_tags, grouped, moves,
    scan_words, toggled,
};

fn day(text: &str) -> Date {
    text.parse().unwrap()
}

fn item(id: &str, status: RecurringStatus) -> RecurringItem {
    RecurringItem {
        id: id.to_owned(),
        name: format!("Item {id}"),
        payee_id: Some("payee-1".to_owned()),
        payee: Some("Lumen Streaming".to_owned()),
        account_id: None,
        account: None,
        category_id: Some("cat-1".to_owned()),
        category: Some("Subscriptions".to_owned()),
        cadence: RecurringCadence::Monthly,
        amount: -1500,
        amount_low: -1500,
        amount_high: -1500,
        next_due: Some(day("2026-12-14")),
        last_charge_date: None,
        last_charge_amount: None,
        status,
        annual: Some(-18000),
        monthly: Some(-1500),
        set_aside: false,
        any_date: false,
        origin: "manual".to_owned(),
        charges: 3,
        flags: RecurringFlags::default(),
    }
}

#[test]
fn amounts_dates_and_counts_read_as_the_page_shows_them() {
    assert_eq!(expected(-1500, -1500), "\u{2212}15.00");
    assert_eq!(expected(-12600, -9800), "\u{2212}98.00 to \u{2212}126.00");
    let today = day("2026-11-16");
    assert_eq!(day_words(day("2026-12-14"), today), "Dec 14");
    assert_eq!(day_words(day("2027-03-01"), today), "Mar 1, 2027");
    assert_eq!(count_line(50, true, "item", "items"), "The first 50");
    assert_eq!(count_line(1, false, "item", "items"), "1 item");
    assert_eq!(count_line(60, false, "item", "items"), "60 items");
    assert_eq!(charges_line(12, false), "12 charges");
    assert_eq!(charges_line(50, true), "The newest 50");
}

#[test]
fn decisions_count_what_is_ticked_and_say_what_was_skipped() {
    assert_eq!(decide_words(RecurringDecision::Confirm, 0), "Confirm");
    assert_eq!(decide_words(RecurringDecision::Confirm, 2), "Confirm 2");
    assert_eq!(decide_words(RecurringDecision::Dismiss, 1), "Dismiss 1");
    assert_eq!(
        decided_words(RecurringDecision::Confirm, 2, 0),
        "Confirmed 2"
    );
    assert_eq!(
        decided_words(RecurringDecision::Dismiss, 1, 1),
        "Dismissed 1, 1 already decided"
    );
    let said = |found, new| {
        scan_words(RecurringScan {
            found,
            new,
            suggestions: 0,
        })
    };
    assert_eq!(said(0, 0), "Nothing recurring found");
    assert_eq!(said(3, 0), "Found 3, none new");
    assert_eq!(said(3, 1), "Found 3, 1 new");
    let ticks = toggled(&["a".to_owned()], "b");
    assert_eq!(ticks, ["a", "b"]);
    assert_eq!(toggled(&ticks, "a"), ["b"]);
}

#[test]
fn items_group_by_status_and_the_menu_offers_what_the_status_allows() {
    let items = [
        item("1", RecurringStatus::Active),
        item("2", RecurringStatus::Cancelled),
        item("3", RecurringStatus::Paused),
        item("4", RecurringStatus::Active),
    ];
    let found = grouped(&items);
    let groups: Vec<(RecurringStatus, Vec<&str>)> = found
        .iter()
        .map(|(status, rows)| (*status, rows.iter().map(|row| row.id.as_str()).collect()))
        .collect();
    assert_eq!(
        groups,
        [
            (RecurringStatus::Active, vec!["1", "4"]),
            (RecurringStatus::Paused, vec!["3"]),
            (RecurringStatus::Cancelled, vec!["2"]),
        ]
    );
    let labels = |status| {
        moves(status)
            .into_iter()
            .map(|(label, ..)| label)
            .collect::<Vec<_>>()
    };
    assert_eq!(labels(RecurringStatus::Active), ["Pause", "Mark cancelled"]);
    assert_eq!(
        labels(RecurringStatus::Paused),
        ["Resume", "Mark cancelled"]
    );
    assert_eq!(labels(RecurringStatus::Ended), ["Reactivate"]);
    let flags = RecurringFlags {
        missed: true,
        new: true,
        ..RecurringFlags::default()
    };
    let words: Vec<&str> = flag_tags(flags).into_iter().map(|(word, _)| word).collect();
    assert_eq!(words, ["Missed", "New"]);
}

#[test]
fn a_draft_signs_what_was_typed_and_refuses_what_cannot_be_sent() {
    let today = day("2026-11-16");
    let mut draft = Draft::blank(today);
    draft.name = "Water bill".to_owned();
    draft.amount = "45.00".to_owned();
    assert_eq!(draft.amounts(), Ok(Amounts::One(-4500)));
    assert_eq!(draft.input(None).unwrap_err(), "Choose a payee");
    draft.payee_id = "payee-1".to_owned();
    let input = draft.input(None).unwrap();
    assert_eq!(input.amount, Some(-4500));
    assert_eq!(input.start, Some(today));
    assert_eq!(input.cadence, Some(RecurringCadence::Monthly));
    draft.set_varies(true);
    draft.high = "50".to_owned();
    assert_eq!(draft.amounts(), Ok(Amounts::Range(-5000, -4500)));
    draft.high = "45".to_owned();
    assert!(draft.amounts().is_err());
    draft.name.clear();
    assert!(draft.input(None).is_err());
}

#[test]
fn an_edit_sends_only_what_changed() {
    let item = item("1", RecurringStatus::Active);
    let mut draft = Draft::of_item(&item);
    assert_eq!(draft.amount, "15.00");
    assert_eq!(draft.patch(&item).unwrap(), RecurringPatch::default());
    draft.set_varies(true);
    draft.high = "18.00".to_owned();
    draft.set_aside = true;
    let patch = draft.patch(&item).unwrap();
    assert_eq!(
        (patch.amount, patch.amount_low, patch.amount_high),
        (None, Some(-1800), Some(-1500))
    );
    assert_eq!(
        (patch.set_aside, patch.name, patch.next_due),
        (Some(true), None, None)
    );
}
