//! Recurring items on the pretend server: the household's seed as the page reads it, pages by
//! cursor, decisions taken back, writes that show in every figure, and the refusals.
use super::{everything, now};
use crate::FixtureBackend;
use fgbudget_webui_model::{
    BackendError, Date, Id, Month, Page, PageRequest, RecurringApi, RecurringCadence,
    RecurringDecideInput, RecurringDecision, RecurringDue, RecurringInput, RecurringItem,
    RecurringPatch, RecurringQuery, RecurringStatus, RecurringSummary, RecurringUndo, SettingsApi,
    TransactionApi, TransactionQuery,
};

fn day(text: &str) -> Date {
    text.parse().unwrap()
}

fn walk<T>(read: impl Fn(PageRequest) -> Result<Page<T>, BackendError>, size: u32) -> Vec<T> {
    let mut items = Vec::new();
    let mut request = Some(PageRequest::first(size));
    while let Some(asked) = request {
        let page = read(asked.clone()).unwrap();
        assert!(page.items.len() <= size as usize);
        request = asked.following(&page);
        items.extend(page.items);
    }
    items
}

fn items(backend: &FixtureBackend, query: RecurringQuery) -> Vec<RecurringItem> {
    walk(|page| now(backend.recurring_page(query.clone(), page)), 3)
}

fn ids(items: &[RecurringItem]) -> Vec<&str> {
    items.iter().map(|item| item.id.as_str()).collect()
}

fn item(backend: &FixtureBackend, id: &str) -> RecurringItem {
    now(backend.recurring_item(id)).unwrap().item
}

fn linked(backend: &FixtureBackend, transaction: &str) -> Option<Id> {
    let rows = now(backend.transactions(TransactionQuery::default(), everything())).unwrap();
    let row = rows.items.into_iter().find(|row| row.id == transaction);
    row.unwrap().recurring_id
}

fn search(text: &str) -> RecurringQuery {
    RecurringQuery {
        status: None,
        search: text.to_owned(),
    }
}

fn decided(ids: &[&str], action: RecurringDecision) -> RecurringDecideInput {
    RecurringDecideInput {
        ids: ids.iter().map(|id| (*id).to_owned()).collect(),
        action,
    }
}

#[test]
fn recurring_fixture_seeds_the_items_the_page_shows() {
    let backend = FixtureBackend::default();
    assert!(now(backend.about()).unwrap().features.recurring);
    let all = items(&backend, RecurringQuery::default());
    assert_eq!(
        ids(&all),
        [
            "rec-tidewater",
            "rec-pawprint",
            "rec-brightline",
            "rec-lumen",
            "rec-car-insurance",
            "rec-gym",
            "rec-meal-kit",
        ]
    );
    let lumen = item(&backend, "rec-lumen");
    assert_eq!(lumen.name, "Lumen Streaming");
    assert_eq!(
        (lumen.account.as_deref(), lumen.category.as_deref()),
        (Some("Credit card"), Some("Subscriptions"))
    );
    assert_eq!(
        (lumen.amount, lumen.monthly, lumen.annual),
        (-1_500, Some(-1_500), Some(-18_000))
    );
    assert_eq!(
        (
            lumen.last_charge_date,
            lumen.last_charge_amount,
            lumen.charges
        ),
        (Some(day("2026-11-14")), Some(-1_500), 1)
    );
    assert!(lumen.flags.words().is_empty() && lumen.origin == "detected");
    assert_eq!(linked(&backend, "tx-lumen").as_deref(), Some("rec-lumen"));

    let brightline = now(backend.recurring_item("rec-brightline")).unwrap();
    let bill = &brightline.item;
    assert!(bill.is_range());
    assert_eq!(
        (bill.amount, bill.amount_low, bill.amount_high),
        (-11_200, -12_600, -9_800)
    );
    assert_eq!(bill.flags.words(), ["Price up"]);
    assert_eq!(brightline.price_changes[0].from, -9_800);
    assert_eq!(item(&backend, "rec-tidewater").flags.words(), ["Missed"]);
    let pawprint = item(&backend, "rec-pawprint");
    assert_eq!(
        (pawprint.monthly, pawprint.annual),
        (Some(-4_333), Some(-52_000))
    );
    let insurance = item(&backend, "rec-car-insurance");
    assert_eq!(
        (insurance.name.as_str(), insurance.payee.as_deref()),
        ("Car insurance", None)
    );
    assert_eq!(
        (insurance.monthly, insurance.origin.as_str()),
        (Some(-8_000), "client")
    );
    assert!(insurance.set_aside);
    assert_eq!(item(&backend, "rec-meal-kit").monthly, Some(-27_733));
    assert_eq!(item(&backend, "rec-gym").status, RecurringStatus::Paused);
    assert_eq!(
        now(backend.recurring_item("rec-none")),
        Err(BackendError::NotFound)
    );
}

#[test]
fn recurring_fixture_adds_up_what_falls_due() {
    let backend = FixtureBackend::default();
    let summary = now(backend.recurring_summary()).unwrap();
    assert!(summary.enabled);
    assert_eq!((summary.monthly, summary.annual), (-27_233, -326_800));
    let counts = (
        summary.active,
        summary.paused,
        summary.cancelled,
        summary.ended,
    );
    assert_eq!(counts, (5, 1, 1, 0));
    assert_eq!((summary.flagged, summary.suggestions), (2, 3));
    assert_eq!((summary.due_7_count, summary.due_7_amount), (1, -2_200));
    assert_eq!((summary.due_30_count, summary.due_30_amount), (5, -21_100));

    let upcoming = now(backend.recurring_upcoming(30)).unwrap();
    let dates: Vec<(&str, String)> = upcoming
        .due
        .iter()
        .map(|due| (due.item_id.as_str(), due.date.to_string()))
        .collect();
    assert_eq!(
        dates,
        [
            ("rec-tidewater", "2026-11-08".to_owned()),
            ("rec-tidewater", "2026-12-08".to_owned()),
            ("rec-pawprint", "2026-12-12".to_owned()),
            ("rec-brightline", "2026-12-13".to_owned()),
            ("rec-lumen", "2026-12-14".to_owned()),
        ]
    );
    assert!(matches!(
        now(backend.recurring_upcoming(91)),
        Err(BackendError::Invalid(_))
    ));

    let december: Month = "2026-12".parse().unwrap();
    let month = now(backend.recurring_commitments(december)).unwrap();
    let committed: Vec<(&str, i64, usize)> = month
        .categories
        .iter()
        .map(|row| (row.category_id.as_str(), row.committed, row.due.len()))
        .collect();
    assert_eq!(
        committed,
        [
            ("cat-household", -8_000, 0),
            ("cat-pets", -4_333, 1),
            ("cat-subscriptions", -1_500, 1),
            ("cat-utilities", -11_200, 1),
        ]
    );
    assert_eq!(month.of("cat-pets").unwrap().due[0].name, "Pawprint Supply");
}

#[test]
fn recurring_fixture_lists_page_by_cursor_and_narrow() {
    let backend = FixtureBackend::default();
    let paused = RecurringQuery {
        status: Some(RecurringStatus::Paused),
        search: String::new(),
    };
    assert_eq!(ids(&items(&backend, paused)), ["rec-gym"]);
    assert_eq!(ids(&items(&backend, search("  LUMEN "))), ["rec-lumen"]);
    // The payee is searched as well as the name.
    assert_eq!(ids(&items(&backend, search("saffron"))), ["rec-meal-kit"]);
    let long = search(&"x".repeat(201));
    let refused = now(backend.recurring_page(long, PageRequest::default()));
    assert!(matches!(refused, Err(BackendError::Invalid(_))));
    let none = PageRequest::first(0);
    let refused = now(backend.recurring_page(RecurringQuery::default(), none));
    assert!(matches!(refused, Err(BackendError::Invalid(_))));

    let open = walk(|page| now(backend.recurring_suggestions_page(page)), 2);
    let open: Vec<(&str, u8)> = open
        .iter()
        .map(|row| (row.id.as_str(), row.confidence))
        .collect();
    assert_eq!(
        open,
        [
            ("sug-greenway", 72),
            ("sug-northwind", 58),
            ("sug-harbor", 41)
        ]
    );
    let charges = now(backend.recurring_charges_page("rec-lumen", PageRequest::default()));
    assert_eq!(charges.unwrap().items[0].id, "tx-lumen");
    let gone = now(backend.recurring_charges_page("rec-none", PageRequest::default()));
    assert_eq!(gone.unwrap_err(), BackendError::NotFound);

    let large = FixtureBackend::large();
    let first = now(large.recurring_page(RecurringQuery::default(), PageRequest::default()));
    let first = first.unwrap();
    assert_eq!(first.items.len(), 50);
    assert!(first.next.is_some());
    let every = walk(
        |page| now(large.recurring_page(RecurringQuery::default(), page)),
        25,
    );
    assert_eq!(every.len(), 67);
    let suggested = walk(|page| now(large.recurring_suggestions_page(page)), 20);
    assert_eq!(suggested.len(), 43);
    let surest = (suggested[0].id.as_str(), suggested[1].id.as_str());
    assert_eq!(surest, ("sug-large-00", "sug-large-01"));
    assert!(
        suggested
            .windows(2)
            .all(|pair| pair[0].confidence >= pair[1].confidence)
    );
}

#[test]
fn recurring_fixture_confirms_dismisses_and_takes_both_back() {
    let backend = FixtureBackend::default();
    let named = ["sug-greenway", "sug-none", "sug-greenway"];
    let done = now(backend.decide_recurring(decided(&named, RecurringDecision::Confirm))).unwrap();
    assert_eq!((done.done, done.suggestions), (1, 2));
    assert_eq!(done.skipped, ["sug-none"]);
    let undo = done.undo.unwrap();
    assert_eq!(undo.suggestion_ids, ["sug-greenway"]);
    let made = item(&backend, &undo.item_ids[0]);
    assert_eq!(
        (made.name.as_str(), made.cadence),
        ("Greenway Co-op", RecurringCadence::Weekly)
    );
    assert_eq!(
        (made.origin.as_str(), made.next_due),
        ("detected", Some(day("2026-11-19")))
    );
    assert!(made.flags.new && made.charges == 1);
    assert_eq!(linked(&backend, "tx-greenway"), Some(made.id.clone()));
    assert_eq!(now(backend.recurring_summary()).unwrap().active, 6);
    let again = decided(&["sug-greenway"], RecurringDecision::Confirm);
    let again = now(backend.decide_recurring(again)).unwrap();
    assert_eq!((again.done, again.undo), (0, None));

    let back = now(backend.undo_recurring(undo)).unwrap();
    assert_eq!((back.done, back.suggestions), (1, 3));
    assert_eq!(
        now(backend.recurring_item(&made.id)),
        Err(BackendError::NotFound)
    );
    assert_eq!(linked(&backend, "tx-greenway"), None);

    // A bill that varies becomes a range, filed where its charges are.
    let fuel = decided(&["sug-northwind"], RecurringDecision::Confirm);
    let fuel = now(backend.decide_recurring(fuel)).unwrap().undo.unwrap();
    let bill = item(&backend, &fuel.item_ids[0]);
    assert_eq!(
        (bill.amount, bill.amount_low, bill.amount_high),
        (-5_200, -5_600, -4_800)
    );
    assert_eq!(bill.category_id.as_deref(), Some("cat-fuel"));

    let dismiss = decided(&["sug-harbor"], RecurringDecision::Dismiss);
    let dismissed = now(backend.decide_recurring(dismiss)).unwrap();
    assert_eq!((dismissed.done, dismissed.suggestions), (1, 1));
    assert!(dismissed.undo.as_ref().unwrap().item_ids.is_empty());
    let scan = now(backend.scan_recurring()).unwrap();
    assert_eq!((scan.found, scan.new, scan.suggestions), (1, 0, 1));
    let reopened = now(backend.undo_recurring(dismissed.undo.unwrap())).unwrap();
    assert_eq!(reopened.suggestions, 2);
    let unsaid = RecurringUndo {
        suggestion_ids: vec!["sug-harbor".into()],
        item_ids: Vec::new(),
        action: None,
    };
    assert!(matches!(
        now(backend.undo_recurring(unsaid)),
        Err(BackendError::Invalid(_))
    ));
    let empty = decided(&[], RecurringDecision::Dismiss);
    assert!(matches!(
        now(backend.decide_recurring(empty)),
        Err(BackendError::Invalid(_))
    ));
}

#[test]
fn recurring_fixture_adds_changes_and_deletes() {
    let backend = FixtureBackend::default();
    let from_kiln = RecurringInput {
        transaction_id: Some("tx-kiln".into()),
        cadence: Some(RecurringCadence::Monthly),
        ..RecurringInput::default()
    };
    let kiln = now(backend.add_recurring(from_kiln)).unwrap().item;
    assert_eq!((kiln.name.as_str(), kiln.amount), ("Kiln and Clay", -4_000));
    assert_eq!((kiln.next_due, kiln.charges), (Some(day("2026-12-08")), 1));
    let filed = (kiln.category_id.as_deref(), kiln.origin.as_str());
    assert_eq!(filed, (Some("cat-hobbies"), "manual"));
    assert_eq!(linked(&backend, "tx-kiln"), Some(kiln.id.clone()));

    let payee = item(&backend, "rec-lumen").payee_id;
    let filter = RecurringInput {
        name: Some(" Water filter ".into()),
        payee_id: payee,
        account_id: Some("acct-checking".into()),
        category_id: Some("cat-household".into()),
        cadence: Some(RecurringCadence::Quarterly),
        amount_low: Some(-1_500),
        amount_high: Some(-2_500),
        start: Some(day("2026-12-05")),
        set_aside: Some(true),
        ..RecurringInput::default()
    };
    let made = now(backend.add_recurring(filter.clone())).unwrap().item;
    assert_eq!(made.name, "Water filter");
    assert_eq!(
        (made.amount, made.amount_low, made.amount_high),
        (-2_000, -2_500, -1_500)
    );
    assert_eq!(
        (made.next_due, made.monthly),
        (Some(day("2026-12-05")), Some(-667))
    );
    let taken = now(backend.add_recurring(filter.clone()));
    assert!(matches!(taken, Err(BackendError::Conflict(_))));
    let refused = [
        RecurringInput {
            cadence: None,
            ..filter.clone()
        },
        RecurringInput {
            cadence: Some(RecurringCadence::Other),
            ..filter.clone()
        },
        RecurringInput {
            amount: Some(-100),
            ..filter.clone()
        },
        RecurringInput {
            amount_low: Some(100),
            ..filter.clone()
        },
        RecurringInput {
            payee_id: None,
            name: None,
            ..filter.clone()
        },
    ];
    for input in refused {
        let answer = now(backend.add_recurring(input));
        assert!(
            matches!(answer, Err(BackendError::Invalid(_))),
            "{answer:?}"
        );
    }
    let unknown = RecurringInput {
        payee_id: Some("payee-none".into()),
        ..filter.clone()
    };
    assert_eq!(
        now(backend.add_recurring(unknown)),
        Err(BackendError::NotFound)
    );

    let renamed = RecurringPatch {
        name: Some("Lumen Plus".into()),
        ..RecurringPatch::default()
    };
    let lumen = now(backend.update_recurring("rec-lumen", renamed)).unwrap();
    assert_eq!(lumen.item.name, "Lumen Plus");
    let changed = RecurringPatch {
        name: Some(String::new()),
        category_id: Some(String::new()),
        cadence: Some(RecurringCadence::Quarterly),
        amount: Some(-1_800),
        ..RecurringPatch::default()
    };
    let lumen = now(backend.update_recurring("rec-lumen", changed))
        .unwrap()
        .item;
    assert_eq!(
        (lumen.name.as_str(), lumen.category_id),
        ("Lumen Streaming", None)
    );
    assert_eq!(lumen.cadence, RecurringCadence::Quarterly);
    assert_eq!(lumen.next_due, Some(day("2026-12-14")));
    assert_eq!(lumen.monthly, Some(-600));
    let moved = RecurringPatch {
        next_due: Some(day("2026-12-20")),
        ..RecurringPatch::default()
    };
    let lumen = now(backend.update_recurring("rec-lumen", moved))
        .unwrap()
        .item;
    assert_eq!(lumen.next_due, Some(day("2026-12-20")));

    // A cancelled item has no date for a new cadence to start from.
    let monthly = RecurringPatch {
        cadence: Some(RecurringCadence::Monthly),
        ..RecurringPatch::default()
    };
    let undated = now(backend.update_recurring("rec-meal-kit", monthly));
    assert!(matches!(undated, Err(BackendError::Conflict(_))));
    let ended = RecurringPatch {
        status: Some(RecurringStatus::Ended),
        ..RecurringPatch::default()
    };
    let ended = now(backend.update_recurring("rec-gym", ended));
    assert!(matches!(ended, Err(BackendError::Invalid(_))));
    let filed = RecurringPatch {
        category_id: Some("cat-none".into()),
        ..RecurringPatch::default()
    };
    assert_eq!(
        now(backend.update_recurring("rec-gym", filed)),
        Err(BackendError::NotFound)
    );
    let nothing = RecurringPatch::default();
    assert_eq!(
        now(backend.update_recurring("rec-none", nothing)),
        Err(BackendError::NotFound)
    );

    assert_eq!(now(backend.delete_recurring("rec-lumen")), Ok(()));
    assert_eq!(
        now(backend.recurring_item("rec-lumen")),
        Err(BackendError::NotFound)
    );
    assert_eq!(linked(&backend, "tx-lumen"), None);
    assert_eq!(
        now(backend.delete_recurring("rec-lumen")),
        Err(BackendError::NotFound)
    );
}

#[test]
fn recurring_fixture_summary_follows_a_write() {
    let backend = FixtureBackend::default();
    let paused = RecurringPatch {
        status: Some(RecurringStatus::Paused),
        ..RecurringPatch::default()
    };
    now(backend.update_recurring("rec-brightline", paused)).unwrap();
    let summary = now(backend.recurring_summary()).unwrap();
    assert_eq!(
        (summary.monthly, summary.active, summary.paused),
        (-16_033, 4, 2)
    );
    assert_eq!((summary.flagged, summary.due_30_count), (1, 4));
    let paid_later = RecurringPatch {
        next_due: Some(day("2026-12-08")),
        ..RecurringPatch::default()
    };
    now(backend.update_recurring("rec-tidewater", paid_later)).unwrap();
    let summary = now(backend.recurring_summary()).unwrap();
    assert_eq!(
        (summary.flagged, summary.due_7_count, summary.due_30_count),
        (0, 0, 3)
    );
    assert!(item(&backend, "rec-tidewater").flags.words().is_empty());
}

#[test]
fn recurring_fixture_counts_an_overdue_date_once() {
    let backend = FixtureBackend::default();
    let missed = RecurringPatch {
        cadence: Some(RecurringCadence::Weekly),
        next_due: Some(day("2026-10-26")),
        ..RecurringPatch::default()
    };
    now(backend.update_recurring("rec-lumen", missed)).unwrap();
    let upcoming = now(backend.recurring_upcoming(30)).unwrap();
    let lumen = |due: &[RecurringDue]| -> Vec<String> {
        let own = due.iter().filter(|due| due.item_id.as_str() == "rec-lumen");
        own.map(|due| due.date.to_string()).collect()
    };
    let weeks = [
        "2026-11-16",
        "2026-11-23",
        "2026-11-30",
        "2026-12-07",
        "2026-12-14",
    ];
    let expected: Vec<&str> = ["2026-10-26"].into_iter().chain(weeks).collect();
    assert_eq!(lumen(&upcoming.due), expected);
    // The seed's one overdue bill, then the missed date, today and next week.
    let summary = now(backend.recurring_summary()).unwrap();
    assert_eq!(
        (summary.due_7_count, summary.due_7_amount),
        (4, -2_200 - 3 * 1_500)
    );
    let november = now(backend.recurring_commitments("2026-11".parse().unwrap())).unwrap();
    let subscriptions = november.of("cat-subscriptions").unwrap();
    assert_eq!(lumen(&subscriptions.due), &weeks[..3]);
}

#[test]
fn recurring_fixture_off_reads_empty_and_refuses_every_write() {
    let off = FixtureBackend::without_features();
    assert!(!now(off.about()).unwrap().features.recurring);
    assert_eq!(
        now(off.recurring_summary()),
        Ok(RecurringSummary::default())
    );
    let page = now(off.recurring_page(RecurringQuery::default(), PageRequest::default()));
    assert!(page.unwrap().items.is_empty());
    let open = now(off.recurring_suggestions_page(PageRequest::default()));
    assert!(open.unwrap().items.is_empty());
    let charges = now(off.recurring_charges_page("rec-lumen", PageRequest::default()));
    assert!(charges.unwrap().items.is_empty());
    let upcoming = now(off.recurring_upcoming(30)).unwrap();
    assert!(!upcoming.enabled && upcoming.due.is_empty());
    let month = now(off.recurring_commitments("2026-11".parse().unwrap())).unwrap();
    assert!(!month.enabled && month.categories.is_empty());

    const OFF: BackendError = BackendError::FeatureDisabled;
    assert_eq!(now(off.recurring_item("rec-lumen")).unwrap_err(), OFF);
    let input = RecurringInput {
        transaction_id: Some("tx-kiln".into()),
        cadence: Some(RecurringCadence::Monthly),
        ..RecurringInput::default()
    };
    assert_eq!(now(off.add_recurring(input.clone())).unwrap_err(), OFF);
    let patch = RecurringPatch::default();
    assert_eq!(
        now(off.update_recurring("rec-lumen", patch.clone())).unwrap_err(),
        OFF
    );
    assert_eq!(now(off.delete_recurring("rec-lumen")).unwrap_err(), OFF);
    let confirm = decided(&["sug-greenway"], RecurringDecision::Confirm);
    assert_eq!(now(off.decide_recurring(confirm.clone())).unwrap_err(), OFF);
    let undo = RecurringUndo {
        suggestion_ids: vec!["sug-greenway".into()],
        item_ids: Vec::new(),
        action: Some(RecurringDecision::Confirm),
    };
    assert_eq!(now(off.undo_recurring(undo.clone())).unwrap_err(), OFF);
    assert_eq!(now(off.scan_recurring()).unwrap_err(), OFF);

    let reader = FixtureBackend::read_only();
    assert!(now(reader.recurring_summary()).unwrap().enabled);
    assert_eq!(
        now(reader.add_recurring(input)).unwrap_err(),
        BackendError::Forbidden
    );
    let refused = now(reader.update_recurring("rec-lumen", patch));
    assert_eq!(refused.unwrap_err(), BackendError::Forbidden);
    assert_eq!(
        now(reader.decide_recurring(confirm)).unwrap_err(),
        BackendError::Forbidden
    );
    assert_eq!(
        now(reader.undo_recurring(undo)).unwrap_err(),
        BackendError::Forbidden
    );
    assert_eq!(
        now(reader.scan_recurring()).unwrap_err(),
        BackendError::Forbidden
    );
}
