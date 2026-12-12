//! The invented household's subscriptions and bills and the series waiting to be confirmed.
//! Every one rests on the seeded ledger's own payees and accounts.
use crate::recurring_rows::{RecurringRow, SuggestionRow, SuggestionState, annual, monthly};
use crate::seed::clock;
use crate::state::State;
use fgbudget_webui_model::{
    Date, RecurringCadence, RecurringPriceChange, RecurringStatus, RecurringSuggestion,
};

fn day(year: u16, month: u8, day: u8) -> Date {
    Date::clamped(year, month, day)
}

/// An active, manual item on Checking, fixed in price, linked to nothing and long known;
/// each seed below says what differs.
fn item(
    state: &mut State,
    (id, payee): (&str, Option<&str>),
    cadence: RecurringCadence,
    amount: i64,
    next_due: Date,
) -> RecurringRow {
    RecurringRow {
        id: format!("rec-{id}"),
        name: None,
        payee_id: payee.and_then(|name| state.payee_for(name)),
        account_id: Some("acct-checking".to_owned()),
        category_id: None,
        cadence,
        low: amount,
        high: amount,
        anchor: next_due,
        next_due: Some(next_due),
        status: RecurringStatus::Active,
        set_aside: false,
        any_date: false,
        origin: "manual",
        made: day(2026, 6, 1),
        links: Vec::new(),
        price_changes: Vec::new(),
    }
}

fn some(id: &str) -> Option<String> {
    Some(id.to_owned())
}

fn items(state: &mut State) -> Vec<RecurringRow> {
    use RecurringCadence::{EveryFourWeeks, Monthly, Weekly, Yearly};
    // A monthly bill named after its payee's first word.
    let billed = |state: &mut State, payee: &str, amount: i64, next_due: Date| {
        let id = payee.split(' ').next().unwrap_or(payee).to_lowercase();
        item(state, (id.as_str(), Some(payee)), Monthly, amount, next_due)
    };
    let lumen = RecurringRow {
        account_id: some("acct-credit"),
        category_id: some("cat-subscriptions"),
        origin: "detected",
        links: vec!["tx-lumen".to_owned()],
        ..billed(state, "Lumen Streaming", -1_500, day(2026, 12, 14))
    };
    let brightline = RecurringRow {
        category_id: some("cat-utilities"),
        low: -12_600,
        high: -9_800,
        origin: "detected",
        links: vec!["tx-brightline".to_owned()],
        price_changes: vec![RecurringPriceChange {
            date: day(2026, 11, 13),
            from: -9_800,
            to: -11_200,
        }],
        ..billed(state, "Brightline Energy", -11_200, day(2026, 12, 13))
    };
    let pawprint = RecurringRow {
        category_id: some("cat-pets"),
        links: vec!["tx-pawprint-2".to_owned()],
        ..item(
            state,
            ("pawprint", Some("Pawprint Supply")),
            EveryFourWeeks,
            -4_000,
            day(2026, 12, 12),
        )
    };
    // Known since October: missed, and not yet unseen for three cycles.
    let tidewater = RecurringRow {
        made: day(2026, 10, 1),
        ..billed(state, "Tidewater Pharmacy", -2_200, day(2026, 11, 8))
    };
    let insurance = RecurringRow {
        name: some("Car insurance"),
        category_id: some("cat-household"),
        set_aside: true,
        any_date: false,
        origin: "client",
        ..item(
            state,
            ("car-insurance", None),
            Yearly,
            -96_000,
            day(2027, 3, 1),
        )
    };
    let gym = RecurringRow {
        name: some("Gym membership"),
        account_id: some("acct-credit"),
        category_id: some("cat-hobbies"),
        status: RecurringStatus::Paused,
        ..item(state, ("gym", None), Monthly, -3_900, day(2026, 12, 1))
    };
    let meal_kit = RecurringRow {
        name: some("Meal kit"),
        account_id: some("acct-credit"),
        category_id: some("cat-dining"),
        status: RecurringStatus::Cancelled,
        origin: "detected",
        next_due: None,
        ..item(
            state,
            ("meal-kit", Some("Saffron Table")),
            Weekly,
            -6_400,
            day(2026, 9, 2),
        )
    };
    vec![
        lumen, brightline, pawprint, tidewater, insurance, gym, meal_kit,
    ]
}

/// A series on the credit card with nothing it rests on yet; each seed below fills it in.
fn series(
    state: &mut State,
    (id, payee): (&str, &str),
    cadence: RecurringCadence,
    amount: i64,
) -> RecurringSuggestion {
    let today = clock().today;
    RecurringSuggestion {
        id: format!("sug-{id}"),
        payee_id: state.payee_for(payee).unwrap_or_default(),
        payee: some(payee),
        account_id: "acct-credit".to_owned(),
        account: state.account_name("acct-credit"),
        cadence,
        amount,
        amount_low: amount,
        amount_high: amount,
        first: today,
        last: today,
        next_due: today,
        confidence: 0,
        missed_cycles: 0,
        price_steps: 0,
        annual: annual(cadence, amount).unwrap_or(0),
        monthly: monthly(cadence, amount).unwrap_or(0),
        transaction_ids: Vec::new(),
    }
}

/// Older charges the seeded ledger does not reach back to, then the ones it holds.
fn charges(payee: &str, older: &[&str], held: &[&str]) -> Vec<String> {
    let older = older.iter().map(|on| format!("tx-{payee}-{on}"));
    older
        .chain(held.iter().map(|id| format!("tx-{id}")))
        .collect()
}

fn suggestions(state: &mut State) -> Vec<RecurringSuggestion> {
    use RecurringCadence::{EveryTwoWeeks, Quarterly, Weekly};
    let greenway = RecurringSuggestion {
        confidence: 72,
        first: day(2026, 9, 24),
        last: day(2026, 11, 12),
        next_due: day(2026, 11, 19),
        transaction_ids: charges(
            "greenway",
            &["0924", "1001", "1008", "1015", "1022", "1029", "1105"],
            &["greenway"],
        ),
        ..series(state, ("greenway", "Greenway Co-op"), Weekly, -4_600)
    };
    // A bill that varies: its range by value, as an item's.
    let northwind = RecurringSuggestion {
        amount_low: -5_600,
        amount_high: -4_800,
        confidence: 58,
        first: day(2026, 8, 23),
        last: day(2026, 11, 15),
        next_due: day(2026, 11, 29),
        transaction_ids: charges(
            "northwind",
            &["0823", "0906", "0920", "1004", "1018", "1101"],
            &["northwind-2"],
        ),
        ..series(
            state,
            ("northwind", "Northwind Fuel"),
            EveryTwoWeeks,
            -5_200,
        )
    };
    let harbor = RecurringSuggestion {
        confidence: 41,
        first: day(2026, 5, 14),
        last: day(2026, 11, 14),
        next_due: day(2027, 2, 14),
        transaction_ids: charges("harbor", &["0514", "0814"], &["harbor"]),
        ..series(state, ("harbor", "Harbor Hardware"), Quarterly, -3_500)
    };
    vec![greenway, northwind, harbor]
}

pub(super) fn seed_recurring(state: &mut State) {
    let rows = items(state);
    state.recurring = rows;
    let open = suggestions(state)
        .into_iter()
        .map(|suggestion| SuggestionRow {
            suggestion,
            state: SuggestionState::Open,
        });
    state.recurring_suggestions = open.collect();
}
