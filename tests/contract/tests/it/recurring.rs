//! RecurringApi: a monthly series entered as transactions is found by a scan, confirmed into
//! an item and taken back; items are added, changed and deleted, and every read follows.

use crate::common::{UNKNOWN, account, category_id, days_ago, entry, ledger, this_month, today};
use fgbudget_contract::{Client, Household};
use fgbudget_webui_model::{
    BackendError, BudgetApi, BudgetInput, Date, PageRequest, RecurringApi, RecurringCadence,
    RecurringDecideInput, RecurringDecision, RecurringInput, RecurringItem, RecurringPatch,
    RecurringQuery, RecurringStatus, RecurringSuggestion, RecurringSummary, RecurringUndo,
    SettingsApi, TransactionApi,
};

/// The invented subscription the series is entered as, and what it charges each month.
const PAYEE: &str = "Lantern Radio";
const CHARGE: i64 = -1_299;

/// A server with recurring items on, and its owner's key with a new budget open.
async fn household() -> (Household, Client, String) {
    let household = Household::start_with(|_| "[recurring]\nenabled = true\n".to_owned()).await;
    let key = household.key("ada", false).await;
    let input = BudgetInput {
        name: "Home".to_owned(),
    };
    let budget = key.create_budget(input).await.unwrap();
    key.open_budget(&budget.id);
    (household, key, budget.id)
}

/// The same day, or the 28th: a day every month has, so a monthly step lands on it exactly.
fn steady(date: Date) -> Date {
    let month = date.month();
    Date::new(month.year(), month.month(), date.day().min(28)).unwrap()
}

/// Five monthly charges of one payee on one account, filed under Bills, the last about ten
/// days ago: what a scan finds.
struct Series {
    bills: String,
    ids: Vec<String>,
    dates: Vec<Date>,
}

async fn entered(client: &Client) -> Series {
    let everyday = account(client, "Everyday", 200_000).await;
    let bills = category_id(client, "Bills").await;
    let last = steady(days_ago(client, 10));
    let dates: Vec<Date> = (0..5)
        .rev()
        .map(|back| {
            let month = last.month().plus(-back);
            Date::new(month.year(), month.month(), last.day()).unwrap()
        })
        .collect();
    let mut ids = Vec::new();
    for date in &dates {
        let input = entry(*date, &everyday.id, PAYEE, Some(&bills), CHARGE);
        ids.push(client.create_transaction(input).await.unwrap().id);
    }
    Series { bills, ids, dates }
}

/// Scans the entered series and answers the one suggestion it makes.
async fn suggested(client: &Client) -> RecurringSuggestion {
    let scan = client.scan_recurring().await.unwrap();
    assert_eq!((scan.found, scan.new, scan.suggestions), (1, 1, 1));
    let page = client.recurring_suggestions_page(whole()).await.unwrap();
    assert!(page.next.is_none());
    let mut open = page.items.into_iter();
    let found = open.next().unwrap();
    assert!(open.next().is_none());
    found
}

/// The item each transaction of the series is linked to, oldest first.
async fn links(client: &Client, series: &Series) -> Vec<Option<String>> {
    let rows = ledger(client).await;
    let link = |id: &String| {
        let row = rows.iter().find(|row| row.id == *id);
        row.and_then(|row| row.recurring_id.clone())
    };
    series.ids.iter().map(link).collect()
}

fn whole() -> PageRequest {
    PageRequest::first(50)
}

fn ids_of(items: &[RecurringItem]) -> Vec<&str> {
    items.iter().map(|item| item.id.as_str()).collect()
}

fn decided(ids: &[&str], action: RecurringDecision) -> RecurringDecideInput {
    RecurringDecideInput {
        ids: ids.iter().map(|id| (*id).to_owned()).collect(),
        action,
    }
}

#[tokio::test]
async fn recurring_reads_start_empty_on_a_server_that_has_them() {
    let (_household, key, _budget) = household().await;
    assert!(key.about().await.unwrap().features.recurring);
    let summary = key.recurring_summary().await.unwrap();
    let enabled = RecurringSummary {
        enabled: true,
        ..RecurringSummary::default()
    };
    assert_eq!(summary, enabled);
    let page = key.recurring_page(RecurringQuery::default(), whole()).await;
    let page = page.unwrap();
    assert!(page.items.is_empty() && page.next.is_none());
    let upcoming = key.recurring_upcoming(30).await.unwrap();
    assert!(upcoming.enabled && upcoming.due.is_empty());
    assert_eq!(upcoming.days, 30);
    let month = key.recurring_commitments(this_month(&key)).await.unwrap();
    assert!(month.enabled && month.categories.is_empty());
    assert_eq!(month.month, this_month(&key));
    let open = key.recurring_suggestions_page(whole()).await.unwrap();
    assert!(open.items.is_empty());
    let scan = key.scan_recurring().await.unwrap();
    assert_eq!((scan.found, scan.new, scan.suggestions), (0, 0, 0));
}

#[tokio::test]
async fn recurring_scan_finds_a_series_and_confirm_makes_it_an_item() {
    let (_household, key, _budget) = household().await;
    let series = entered(&key).await;
    let found = suggested(&key).await;
    let named = (found.payee.as_deref(), found.account.as_deref());
    assert_eq!(named, (Some(PAYEE), Some("Everyday")));
    assert_eq!(found.cadence, RecurringCadence::Monthly);
    let amounts = (found.amount, found.amount_low, found.amount_high);
    assert_eq!(amounts, (CHARGE, CHARGE, CHARGE));
    assert_eq!(
        (found.first, found.last),
        (series.dates[0], series.dates[4])
    );
    assert!(found.next_due > today(&key));
    assert_eq!((found.missed_cycles, found.price_steps), (0, 0));
    assert_eq!((found.monthly, found.annual), (CHARGE, CHARGE * 12));
    let mut charged = found.transaction_ids.clone();
    charged.sort();
    let mut kept = series.ids.clone();
    kept.sort();
    assert_eq!(charged, kept);

    let confirm = decided(&[&found.id, UNKNOWN], RecurringDecision::Confirm);
    let done = key.decide_recurring(confirm).await.unwrap();
    assert_eq!((done.done, done.suggestions), (1, 0));
    assert_eq!(done.skipped, [UNKNOWN]);
    let undo = done.undo.unwrap();
    assert_eq!(undo.suggestion_ids, [found.id.as_str()]);
    assert_eq!(
        (undo.item_ids.len(), undo.action),
        (1, Some(RecurringDecision::Confirm))
    );
    let id = undo.item_ids[0].as_str();
    let detail = key.recurring_item(id).await.unwrap();
    let item = &detail.item;
    assert_eq!(
        (item.name.as_str(), item.payee.as_deref()),
        (PAYEE, Some(PAYEE))
    );
    assert_eq!(item.category_id.as_deref(), Some(series.bills.as_str()));
    assert_eq!(
        (item.status, item.origin.as_str()),
        (RecurringStatus::Active, "detected")
    );
    let figures = (item.amount, item.monthly, item.annual);
    assert_eq!(figures, (CHARGE, Some(CHARGE), Some(CHARGE * 12)));
    assert_eq!(
        (item.charges, item.last_charge_date),
        (5, Some(series.dates[4]))
    );
    assert_eq!(item.next_due, Some(found.next_due));
    assert!(item.flags.new && !item.flags.is_look_needed());
    assert!(detail.price_changes.is_empty());
    let linked = links(&key, &series).await;
    assert!(linked.iter().all(|link| link.as_deref() == Some(id)));

    let first = PageRequest::first(3);
    let page = key.recurring_charges_page(id, first.clone()).await.unwrap();
    let following = first.following(&page).unwrap();
    let rest = key.recurring_charges_page(id, following).await.unwrap();
    assert!(rest.next.is_none());
    let rows = page.items.iter().chain(&rest.items);
    let charged: Vec<(&str, i64)> = rows.map(|row| (row.id.as_str(), row.amount)).collect();
    let newest = series.ids.iter().rev().map(|id| (id.as_str(), CHARGE));
    let newest: Vec<(&str, i64)> = newest.collect();
    assert_eq!(charged, newest);

    let summary = key.recurring_summary().await.unwrap();
    let totals = (summary.active, summary.monthly, summary.annual);
    assert_eq!(totals, (1, CHARGE, CHARGE * 12));
    assert_eq!((summary.flagged, summary.suggestions), (0, 0));
    assert_eq!((summary.due_30_count, summary.due_30_amount), (1, CHARGE));
    let next = found.next_due;
    let upcoming = key.recurring_upcoming(30).await.unwrap();
    let due: Vec<(&str, Date, i64)> = upcoming
        .due
        .iter()
        .map(|due| (due.item_id.as_str(), due.date, due.amount))
        .collect();
    assert_eq!(due, [(id, next, CHARGE)]);
    let month = key.recurring_commitments(next.month()).await.unwrap();
    let bills = month.of(&series.bills).unwrap();
    assert_eq!((bills.committed, bills.due.len()), (CHARGE, 1));
    assert_eq!(bills.due[0].name, PAYEE);
    // A series an item tracks is not suggested again.
    let again = key.scan_recurring().await.unwrap();
    assert_eq!((again.found, again.new, again.suggestions), (0, 0, 0));
}

#[tokio::test]
async fn recurring_undo_takes_a_confirmation_and_a_dismissal_back() {
    let (_household, key, _budget) = household().await;
    let series = entered(&key).await;
    let found = suggested(&key).await;
    let confirm = decided(&[&found.id], RecurringDecision::Confirm);
    let undo = key.decide_recurring(confirm).await.unwrap().undo.unwrap();
    let made = undo.item_ids[0].clone();
    let back = key.undo_recurring(undo).await.unwrap();
    assert_eq!((back.done, back.suggestions, back.undo), (1, 1, None));
    let gone = key.recurring_item(&made).await.unwrap_err();
    assert_eq!(gone, BackendError::NotFound);
    assert!(links(&key, &series).await.iter().all(Option::is_none));
    assert_eq!(key.recurring_summary().await.unwrap().active, 0);

    let dismiss = decided(&[&found.id], RecurringDecision::Dismiss);
    let dismissed = key.decide_recurring(dismiss).await.unwrap();
    assert_eq!((dismissed.done, dismissed.suggestions), (1, 0));
    let undo = dismissed.undo.unwrap();
    assert!(undo.item_ids.is_empty());
    // Dismissed series are excluded before filling the suggestion limit.
    let scan = key.scan_recurring().await.unwrap();
    assert_eq!((scan.found, scan.new, scan.suggestions), (0, 0, 0));
    let reopened = key.undo_recurring(undo).await.unwrap();
    assert_eq!((reopened.done, reopened.suggestions), (1, 1));
    let open = key.recurring_suggestions_page(whole()).await.unwrap();
    assert_eq!(open.items[0].id, found.id);

    let none = key
        .decide_recurring(decided(&[], RecurringDecision::Dismiss))
        .await;
    assert!(matches!(none.unwrap_err(), BackendError::Invalid(_)));
    let unsaid = RecurringUndo {
        suggestion_ids: vec![found.id.clone()],
        item_ids: Vec::new(),
        action: None,
    };
    let unsaid = key.undo_recurring(unsaid).await.unwrap_err();
    assert!(matches!(unsaid, BackendError::Invalid(_)));
}

#[tokio::test]
async fn recurring_items_are_added_changed_and_deleted() {
    let (_household, key, _budget) = household().await;
    let everyday = account(&key, "Everyday", 200_000).await;
    let bills = category_id(&key, "Bills").await;
    let paid = steady(days_ago(&key, 3));
    let water = entry(paid, &everyday.id, "Copperleaf Water", Some(&bills), -4_250);
    let water = key.create_transaction(water).await.unwrap();
    let from_charge = RecurringInput {
        transaction_id: Some(water.id.clone()),
        cadence: Some(RecurringCadence::Monthly),
        ..RecurringInput::default()
    };
    let made = key.add_recurring(from_charge).await.unwrap().item;
    assert_eq!(
        (made.name.as_str(), made.amount),
        ("Copperleaf Water", -4_250)
    );
    assert_eq!(made.payee_id, water.payee_id);
    assert_eq!(made.account_id.as_deref(), Some(everyday.id.as_str()));
    assert_eq!(made.category_id.as_deref(), Some(bills.as_str()));
    assert_eq!(made.origin, "manual");
    assert_eq!((made.charges, made.last_charge_date), (1, Some(paid)));
    let month = paid.month().next();
    let next = Date::new(month.year(), month.month(), paid.day()).unwrap();
    assert_eq!(made.next_due, Some(next));
    let rows = ledger(&key).await;
    let row = rows.iter().find(|row| row.id == water.id).unwrap();
    assert_eq!(row.recurring_id.as_deref(), Some(made.id.as_str()));

    // A quarterly series starting after the 28th uses the last day of its due month.
    let year = today(&key).month().year() + 1;
    let start = Date::new(year, 1, 29).unwrap();
    let first_due = Date::new(year, 1, 31).unwrap();
    let filter = RecurringInput {
        name: Some(" Water filter ".to_owned()),
        payee_id: water.payee_id.clone(),
        account_id: Some(everyday.id.clone()),
        category_id: Some(bills.clone()),
        cadence: Some(RecurringCadence::Quarterly),
        amount_low: Some(-1_500),
        amount_high: Some(-2_500),
        start: Some(start),
        set_aside: Some(true),
        any_date: Some(true),
        ..RecurringInput::default()
    };
    let kept = key.add_recurring(filter.clone()).await.unwrap().item;
    assert_eq!(kept.name, "Water filter");
    let range = (kept.amount, kept.amount_low, kept.amount_high);
    assert_eq!(range, (-2_000, -2_500, -1_500));
    assert_eq!((kept.next_due, kept.monthly), (Some(first_due), Some(-667)));
    assert!(kept.set_aside && kept.any_date && kept.charges == 0);
    let taken = key.add_recurring(filter.clone()).await.unwrap_err();
    assert!(matches!(taken, BackendError::Conflict(_)));
    let stranger = RecurringInput {
        payee_id: Some(UNKNOWN.to_owned()),
        ..filter.clone()
    };
    assert_eq!(
        key.add_recurring(stranger).await.unwrap_err(),
        BackendError::NotFound
    );
    let unknown = RecurringInput {
        transaction_id: Some(UNKNOWN.to_owned()),
        cadence: Some(RecurringCadence::Monthly),
        ..RecurringInput::default()
    };
    assert_eq!(
        key.add_recurring(unknown).await.unwrap_err(),
        BackendError::NotFound
    );
    let refused = [
        RecurringInput {
            cadence: None,
            ..filter.clone()
        },
        RecurringInput {
            amount: Some(-100),
            ..filter.clone()
        },
        RecurringInput {
            payee_id: None,
            ..filter.clone()
        },
    ];
    for input in refused {
        let answer = key.add_recurring(input).await;
        assert!(
            matches!(answer, Err(BackendError::Invalid(_))),
            "{answer:?}"
        );
    }

    let paused = RecurringPatch {
        name: Some("Water filters".to_owned()),
        status: Some(RecurringStatus::Paused),
        set_aside: Some(false),
        ..RecurringPatch::default()
    };
    let changed = key.update_recurring(&kept.id, paused).await.unwrap().item;
    let shown = (changed.name.as_str(), changed.status, changed.set_aside);
    assert_eq!(shown, ("Water filters", RecurringStatus::Paused, false));
    let later = Date::from_days(start.days() + 7);
    let moved = RecurringPatch {
        next_due: Some(later),
        amount: Some(-2_200),
        ..RecurringPatch::default()
    };
    let moved = key.update_recurring(&kept.id, moved).await.unwrap().item;
    assert_eq!(
        (moved.next_due, moved.amount, moved.amount_low),
        (Some(later), -2_200, -2_200)
    );
    let ended = RecurringPatch {
        status: Some(RecurringStatus::Ended),
        ..RecurringPatch::default()
    };
    let ended = key.update_recurring(&made.id, ended).await.unwrap_err();
    assert!(matches!(ended, BackendError::Invalid(_)));
    let filed = RecurringPatch {
        category_id: Some(UNKNOWN.to_owned()),
        ..RecurringPatch::default()
    };
    let filed = key.update_recurring(&made.id, filed).await.unwrap_err();
    assert_eq!(filed, BackendError::NotFound);
    let renamed = RecurringPatch {
        name: Some("Water filters".to_owned()),
        ..RecurringPatch::default()
    };
    let renamed = key.update_recurring(&made.id, renamed).await.unwrap_err();
    assert!(matches!(renamed, BackendError::Conflict(_)));
    let nothing = key
        .update_recurring(UNKNOWN, RecurringPatch::default())
        .await;
    assert_eq!(nothing.unwrap_err(), BackendError::NotFound);

    let only_paused = RecurringQuery {
        status: Some(RecurringStatus::Paused),
        search: String::new(),
    };
    let listed = key.recurring_page(only_paused, whole()).await.unwrap();
    assert_eq!(ids_of(&listed.items), [kept.id.as_str()]);
    let searched = RecurringQuery {
        status: None,
        search: " FILTERS ".to_owned(),
    };
    let listed = key.recurring_page(searched, whole()).await.unwrap();
    assert_eq!(ids_of(&listed.items), [kept.id.as_str()]);
    // What still costs money lists first.
    let first = PageRequest::first(1);
    let page = key
        .recurring_page(RecurringQuery::default(), first.clone())
        .await;
    let page = page.unwrap();
    let following = first.following(&page).unwrap();
    let rest = key
        .recurring_page(RecurringQuery::default(), following)
        .await;
    let rest = rest.unwrap();
    assert_eq!(ids_of(&page.items), [made.id.as_str()]);
    assert_eq!(ids_of(&rest.items), [kept.id.as_str()]);
    assert!(rest.next.is_none());
    let summary = key.recurring_summary().await.unwrap();
    let counted = (summary.active, summary.paused, summary.monthly);
    assert_eq!(counted, (1, 1, -4_250));

    assert_eq!(key.delete_recurring(&made.id).await, Ok(()));
    let gone = key.recurring_item(&made.id).await.unwrap_err();
    assert_eq!(gone, BackendError::NotFound);
    let rows = ledger(&key).await;
    let row = rows.iter().find(|row| row.id == water.id).unwrap();
    assert_eq!(row.recurring_id, None);
    let again = key.delete_recurring(&made.id).await.unwrap_err();
    assert_eq!(again, BackendError::NotFound);
}

#[tokio::test]
async fn recurring_reads_refuse_what_names_nothing() {
    let (_household, key, _budget) = household().await;
    let item = key.recurring_item(UNKNOWN).await.unwrap_err();
    assert_eq!(item, BackendError::NotFound);
    let charges = key
        .recurring_charges_page(UNKNOWN, whole())
        .await
        .unwrap_err();
    assert_eq!(charges, BackendError::NotFound);
    let far = key.recurring_upcoming(91).await.unwrap_err();
    assert!(matches!(far, BackendError::Invalid(_)));
    let empty = PageRequest::first(0);
    let page = key.recurring_page(RecurringQuery::default(), empty).await;
    assert!(matches!(page.unwrap_err(), BackendError::Invalid(_)));
}

#[tokio::test]
async fn recurring_a_read_only_key_reads_but_may_not_change() {
    let (household, key, budget) = household().await;
    let series = entered(&key).await;
    let found = suggested(&key).await;
    let reader = household.key("ada", true).await;
    reader.open_budget(&budget);
    assert_eq!(reader.recurring_summary().await.unwrap().suggestions, 1);
    let open = reader.recurring_suggestions_page(whole()).await.unwrap();
    assert_eq!(open.items[0].id, found.id);
    let no = BackendError::Forbidden;
    assert_eq!(reader.scan_recurring().await.unwrap_err(), no);
    let confirm = decided(&[&found.id], RecurringDecision::Confirm);
    assert_eq!(reader.decide_recurring(confirm).await.unwrap_err(), no);
    let undo = RecurringUndo {
        suggestion_ids: vec![found.id.clone()],
        item_ids: Vec::new(),
        action: Some(RecurringDecision::Dismiss),
    };
    assert_eq!(reader.undo_recurring(undo).await.unwrap_err(), no);
    let input = RecurringInput {
        transaction_id: Some(series.ids[4].clone()),
        cadence: Some(RecurringCadence::Monthly),
        ..RecurringInput::default()
    };
    assert_eq!(reader.add_recurring(input).await.unwrap_err(), no);
    let patch = RecurringPatch {
        name: Some("Radio".to_owned()),
        ..RecurringPatch::default()
    };
    assert_eq!(
        reader.update_recurring(UNKNOWN, patch).await.unwrap_err(),
        no
    );
    assert_eq!(reader.delete_recurring(UNKNOWN).await.unwrap_err(), no);
    assert_eq!(key.recurring_summary().await.unwrap().suggestions, 1);
}

#[tokio::test]
async fn recurring_off_reads_are_empty_and_every_write_says_switched_off() {
    let (_household, client, _budget) = Household::with_budget().await;
    assert!(!client.about().await.unwrap().features.recurring);
    let summary = client.recurring_summary().await.unwrap();
    assert_eq!(summary, RecurringSummary::default());
    let page = client
        .recurring_page(RecurringQuery::default(), whole())
        .await;
    let page = page.unwrap();
    assert!(page.items.is_empty() && page.next.is_none());
    let charges = client
        .recurring_charges_page(UNKNOWN, whole())
        .await
        .unwrap();
    assert!(charges.items.is_empty());
    let open = client.recurring_suggestions_page(whole()).await.unwrap();
    assert!(open.items.is_empty());
    let upcoming = client.recurring_upcoming(30).await.unwrap();
    assert!(!upcoming.enabled && upcoming.due.is_empty());
    let month = client
        .recurring_commitments(this_month(&client))
        .await
        .unwrap();
    assert!(!month.enabled && month.categories.is_empty());

    let off = BackendError::FeatureDisabled;
    assert_eq!(client.recurring_item(UNKNOWN).await.unwrap_err(), off);
    // Valid bodies: a body is checked before the handler says the feature is off.
    let input = RecurringInput {
        payee_id: Some(UNKNOWN.to_owned()),
        cadence: Some(RecurringCadence::Monthly),
        amount: Some(-1_000),
        ..RecurringInput::default()
    };
    assert_eq!(client.add_recurring(input).await.unwrap_err(), off);
    let patch = RecurringPatch {
        name: Some("Radio".to_owned()),
        ..RecurringPatch::default()
    };
    assert_eq!(
        client.update_recurring(UNKNOWN, patch).await.unwrap_err(),
        off
    );
    assert_eq!(client.delete_recurring(UNKNOWN).await.unwrap_err(), off);
    let dismiss = decided(&[UNKNOWN], RecurringDecision::Dismiss);
    assert_eq!(client.decide_recurring(dismiss).await.unwrap_err(), off);
    let undo = RecurringUndo {
        suggestion_ids: vec![UNKNOWN.to_owned()],
        item_ids: Vec::new(),
        action: Some(RecurringDecision::Dismiss),
    };
    assert_eq!(client.undo_recurring(undo).await.unwrap_err(), off);
    assert_eq!(client.scan_recurring().await.unwrap_err(), off);
}
