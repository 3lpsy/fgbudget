//! The fixture's transactions: this month written out, earlier months generated.
use crate::seed::{CATEGORIES, earlier_spend, first_month};
use crate::seed_transfer::{seed_arrival, seed_card_payment};
use crate::state::{State, TxRow};
use fgbudget_webui_model::{Date, Month};

/// November 2026: id, day, account, payee, category and amount in minor units. `u` marks an
/// uncleared transaction and `p` a pending one.
const THIS_MONTH: [(&str, u8, &str, &str, &str, i64, &str); 38] = [
    (
        "fernhill-4",
        16,
        "credit",
        "Fernhill Market",
        "groceries",
        -8_450,
        "",
    ),
    (
        "copper-2",
        16,
        "credit",
        "Copper Kettle Cafe",
        "dining",
        -1_800,
        "p",
    ),
    (
        "paycheck-2",
        15,
        "checking",
        "Paycheck",
        "income",
        300_000,
        "",
    ),
    ("parcelbay-1", 15, "credit", "Parcelbay", "", -9_600, ""),
    (
        "northwind-2",
        15,
        "credit",
        "Northwind Fuel",
        "fuel",
        -5_200,
        "",
    ),
    ("harbor", 14, "credit", "Harbor Hardware", "", -3_500, ""),
    (
        "pawprint-2",
        14,
        "checking",
        "Pawprint Supply",
        "pets",
        -4_000,
        "u",
    ),
    (
        "lumen",
        14,
        "credit",
        "Lumen Streaming",
        "subscriptions",
        -1_500,
        "",
    ),
    (
        "brightline",
        13,
        "checking",
        "Brightline Energy",
        "utilities",
        -11_200,
        "",
    ),
    (
        "saffron-bank",
        13,
        "credit",
        "Saffron Table",
        "",
        -6_400,
        "",
    ),
    (
        "saffron-entered",
        13,
        "credit",
        "Saffron Table",
        "dining",
        -6_400,
        "u",
    ),
    (
        "tidewater",
        12,
        "checking",
        "Tidewater Pharmacy",
        "",
        -2_200,
        "u",
    ),
    (
        "mail-bramble",
        12,
        "credit",
        "Bramble Books",
        "hobbies",
        -2_900,
        "u",
    ),
    ("greenway", 12, "credit", "Greenway Co-op", "", -4_600, ""),
    (
        "greenway-2",
        11,
        "credit",
        "Greenway Co-op",
        "groceries",
        -20_000,
        "",
    ),
    ("parcelbay-2", 11, "credit", "Parcelbay", "", -5_400, ""),
    ("quill", 10, "checking", "Quill Stationers", "", -1_800, ""),
    (
        "copper-1",
        10,
        "credit",
        "Copper Kettle Cafe",
        "dining",
        -2_400,
        "",
    ),
    (
        "fernhill-3",
        9,
        "credit",
        "Fernhill Market",
        "groceries",
        -5_550,
        "",
    ),
    ("tidy", 9, "credit", "Tidy Home", "household", -3_500, ""),
    ("noodle", 8, "credit", "Noodle Harbor", "dining", -5_000, ""),
    ("kiln", 8, "credit", "Kiln and Clay", "hobbies", -4_000, ""),
    (
        "juniper-2",
        7,
        "credit",
        "Juniper Bistro",
        "dining",
        -9_000,
        "",
    ),
    (
        "juniper-1",
        6,
        "credit",
        "Juniper Bistro",
        "dining",
        -6_400,
        "",
    ),
    (
        "greenway-1",
        6,
        "credit",
        "Greenway Co-op",
        "groceries",
        -18_000,
        "",
    ),
    (
        "clearwater",
        5,
        "checking",
        "Clearwater Utility",
        "utilities",
        -10_000,
        "",
    ),
    (
        "pawprint-1",
        5,
        "checking",
        "Pawprint Supply",
        "pets",
        -4_000,
        "",
    ),
    (
        "ringtree",
        4,
        "checking",
        "Ringtree Mobile",
        "phone",
        -9_000,
        "",
    ),
    (
        "northwind-1",
        4,
        "credit",
        "Northwind Fuel",
        "fuel",
        -6_800,
        "",
    ),
    (
        "fiberloop",
        3,
        "checking",
        "Fiberloop",
        "internet",
        -7_000,
        "",
    ),
    (
        "harbor-1",
        3,
        "credit",
        "Harbor Hardware",
        "household",
        -6_000,
        "",
    ),
    (
        "granite",
        2,
        "checking",
        "Granite Mutual",
        "insurance",
        -22_000,
        "",
    ),
    (
        "fernhill-1",
        2,
        "credit",
        "Fernhill Market",
        "groceries",
        -12_000,
        "",
    ),
    (
        "maple",
        1,
        "checking",
        "Maple Court Rentals",
        "rent",
        -210_000,
        "",
    ),
    (
        "pagefold",
        1,
        "credit",
        "Pagefold Books",
        "subscriptions",
        -3_000,
        "",
    ),
    (
        "paycheck-1",
        1,
        "checking",
        "Paycheck",
        "income",
        300_000,
        "",
    ),
    (
        "retirement",
        1,
        "retirement",
        "Balance update",
        "",
        4_820_000,
        "",
    ),
    (
        "car-loan",
        1,
        "car-loan",
        "Balance update",
        "",
        -940_000,
        "",
    ),
];

/// What each budgeted account holds today, which the starting balances are worked back from.
const BALANCES: [(&str, i64); 3] = [
    ("checking", 294_000),
    ("credit", -111_200),
    ("savings", 655_000),
];

fn row(
    state: &mut State,
    id: &str,
    date: Date,
    account: &str,
    payee: &str,
    category: &str,
    amount: i64,
) -> TxRow {
    TxRow {
        id: format!("tx-{id}"),
        date,
        account_id: format!("acct-{account}"),
        payee_id: state.payee_for(payee),
        category_id: (!category.is_empty()).then(|| format!("cat-{category}")),
        amount,
        notes: String::new(),
        cleared: true,
        reconciled: false,
        pending: false,
        transfer_account_id: None,
        peer_id: None,
        splits: Vec::new(),
    }
}

/// One earlier month: two paychecks and one payment per category, a little under or at its
/// usual amount, all reconciled.
fn earlier_month(state: &mut State, month: Month, index: i64) {
    let day = |day: u8| Date::clamped(month.year(), month.month(), day);
    let tag = month.to_string();
    for (number, pay_day) in [(1, 1), (2, 15)] {
        let mut paycheck = row(
            state,
            &format!("{tag}-paycheck-{number}"),
            day(pay_day),
            "checking",
            "Paycheck",
            "income",
            300_000,
        );
        paycheck.reconciled = true;
        state.transactions.push(paycheck);
    }
    for (position, (id, group, _, _, usual, payee)) in CATEGORIES.iter().enumerate() {
        if *usual == 0 {
            continue;
        }
        let account = if *group == "bills" {
            "checking"
        } else {
            "credit"
        };
        let pay_day = u8::try_from(2 + position * 3 / 2).unwrap_or(2);
        let mut payment = row(
            state,
            &format!("{tag}-{id}"),
            day(pay_day),
            account,
            payee,
            id,
            -earlier_spend(index, position) * 100,
        );
        payment.reconciled = true;
        state.transactions.push(payment);
    }
}

fn transfer(state: &mut State, id: &str, date: Date, from: &str, to: &str, amount: i64) {
    let mut out = row(state, id, date, from, "", "", -amount);
    let mut back = row(state, &format!("{id}-in"), date, to, "", "", amount);
    out.transfer_account_id = Some(back.account_id.clone());
    back.transfer_account_id = Some(out.account_id.clone());
    out.peer_id = Some(back.id.clone());
    back.peer_id = Some(out.id.clone());
    state.transactions.extend([out, back]);
}

pub(super) fn seed_ledger(state: &mut State) {
    for (id, day, account, payee, category, amount, mark) in THIS_MONTH {
        let mut transaction = row(
            state,
            id,
            Date::clamped(2026, 11, day),
            account,
            payee,
            category,
            amount,
        );
        transaction.cleared = mark.is_empty();
        transaction.pending = mark == "p";
        // Every account of the month is fed by a bank; only what someone typed is not imported.
        if mark != "u" {
            state.imported.insert(transaction.id.clone());
        }
        state.transactions.push(transaction);
    }
    seed_card_payment(state);
    transfer(
        state,
        "to-savings",
        Date::clamped(2026, 11, 14),
        "checking",
        "savings",
        50_000,
    );
    seed_arrival(state);
    let mut month = Month::clamped(2026, 10);
    let mut index = 0;
    while month >= first_month() {
        earlier_month(state, month, index);
        // The card is paid off from Checking at each month's end.
        let last_day = Date::clamped(month.year(), month.month(), 31);
        let owed: i64 = state
            .transactions
            .iter()
            .filter(|transaction| {
                transaction.account_id == "acct-credit" && transaction.date.month() == month
            })
            .map(|transaction| transaction.amount)
            .sum();
        transfer(
            state,
            &format!("{month}-card-payment"),
            last_day,
            "checking",
            "credit",
            -owed,
        );
        month = month.previous();
        index += 1;
    }
    // Opening balances sit before the first budget month, so no month counts them as income.
    let opening = Date::clamped(2026, 5, 31);
    for (account, target) in BALANCES {
        let id = format!("acct-{account}");
        let sum: i64 = state
            .transactions
            .iter()
            .filter(|t| t.account_id == id)
            .map(|t| t.amount)
            .sum();
        let mut start = row(
            state,
            &format!("start-{account}"),
            opening,
            account,
            "Starting balance",
            "other-income",
            target - sum,
        );
        start.reconciled = true;
        state.transactions.push(start);
    }
}
