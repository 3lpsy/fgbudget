//! The invented household the fixture starts from: every name and amount is made up.
use std::collections::BTreeSet;

use crate::mail_rows::MailBook;
use crate::reference_rows::ReferenceBook;
use crate::seed_bank::bank_accounts;
use crate::seed_ledger::seed_ledger;
use crate::seed_mail::seed_mail;
use crate::seed_proposals::seed_proposals;
use crate::seed_recurring::seed_recurring;
use crate::seed_reference::seed_reference;
use crate::state::{
    AccountRow, BudgetCell, CategoryRow, ConnectionRow, GroupRow, InboxRow, InboxRowKind, RuleRow,
    State,
};
use fgbudget_webui_model::{
    AccountKind, Action, ActionField, ApiKey, Clock, Condition, ConditionField, ConditionOp,
    Confidence, Date, Match, Month, Receipt, ReceiptLine, RuleInput, Suggestion, SyncState,
};

/// The fixture's clock stands still, so every screen and test sees the same day.
pub(super) fn clock() -> Clock {
    let today = Date::clamped(2026, 11, 16);
    Clock {
        today,
        now: today.unix() + 12 * 3_600,
    }
}

/// The first month the fixture has figures for.
pub(super) fn first_month() -> Month {
    Month::clamped(2026, 6)
}

/// Expense categories: id, group, name, this month's budget, a usual month's spending and
/// who it usually goes to. Whole currency units.
pub(super) const CATEGORIES: [(&str, &str, &str, i64, i64, &str); 16] = [
    ("rent", "bills", "Rent", 2_100, 2_100, "Maple Court Rentals"),
    (
        "utilities",
        "bills",
        "Utilities",
        240,
        224,
        "Brightline Energy",
    ),
    ("internet", "bills", "Internet", 70, 70, "Fiberloop"),
    ("phone", "bills", "Phone", 90, 90, "Ringtree Mobile"),
    (
        "insurance",
        "bills",
        "Insurance",
        220,
        220,
        "Granite Mutual",
    ),
    (
        "groceries",
        "everyday",
        "Groceries",
        900,
        870,
        "Fernhill Market",
    ),
    (
        "dining",
        "everyday",
        "Dining out",
        250,
        240,
        "Saffron Table",
    ),
    ("fuel", "everyday", "Fuel", 180, 170, "Northwind Fuel"),
    (
        "household",
        "everyday",
        "Household",
        150,
        140,
        "Harbor Hardware",
    ),
    ("pets", "everyday", "Pets", 120, 110, "Pawprint Supply"),
    (
        "subscriptions",
        "fun",
        "Subscriptions",
        60,
        60,
        "Lumen Streaming",
    ),
    ("hobbies", "fun", "Hobbies", 150, 130, "Kiln and Clay"),
    ("travel", "fun", "Travel", 300, 0, ""),
    ("emergency", "savings", "Emergency fund", 500, 0, ""),
    ("vacation", "savings", "Vacation", 150, 0, ""),
    ("car-repair", "savings", "Car repair", 100, 0, ""),
];

const GROUPS: [(&str, &str); 4] = [
    ("bills", "Bills"),
    ("everyday", "Everyday"),
    ("fun", "Fun"),
    ("savings", "Savings"),
];

fn groups() -> Vec<GroupRow> {
    let income = GroupRow {
        id: "group-income".into(),
        name: "Income".into(),
        is_income: true,
        hidden: false,
    };
    let expense = GROUPS.iter().map(|(id, name)| GroupRow {
        id: format!("group-{id}"),
        name: (*name).into(),
        is_income: false,
        hidden: false,
    });
    std::iter::once(income).chain(expense).collect()
}

fn categories() -> Vec<CategoryRow> {
    let income =
        [("income", "Income"), ("other-income", "Other income")].map(|(id, name)| CategoryRow {
            id: format!("cat-{id}"),
            group_id: "group-income".into(),
            name: name.into(),
            hidden: false,
        });
    let expense = CATEGORIES.iter().map(|(id, group, name, ..)| CategoryRow {
        id: format!("cat-{id}"),
        group_id: format!("group-{group}"),
        name: (*name).into(),
        hidden: false,
    });
    income.into_iter().chain(expense).collect()
}

/// What a category cost in an earlier month, in whole units: bills never move, the rest drift
/// a little. `index` counts months back from the last one.
pub(super) fn earlier_spend(index: i64, position: usize) -> i64 {
    let (_, group, _, _, usual, _) = CATEGORIES[position % CATEGORIES.len()];
    let drift = if group == "bills" || usual == 0 {
        0
    } else {
        (index + position as i64) % 3 * 5
    };
    usual - drift
}

/// Earlier months budgeted exactly what was spent, put fixed amounts aside and sent the rest of
/// their income to the emergency fund, so this month starts with nothing carried but savings.
fn budgets(current: Month) -> Vec<BudgetCell> {
    let mut cells = Vec::new();
    let mut month = first_month();
    while month <= current {
        let index = i64::from(current.since(month)) - 1;
        let mut left = 6_000;
        let mut month_cells = Vec::new();
        for (position, (id, _, _, budget, ..)) in CATEGORIES.iter().enumerate() {
            let amount = match *id {
                _ if month == current => *budget,
                "travel" | "car-repair" => 120,
                "vacation" => 240,
                "emergency" => 0,
                _ => earlier_spend(index, position),
            };
            left -= amount;
            month_cells.push(BudgetCell {
                month,
                category_id: format!("cat-{id}"),
                amount: amount * 100,
                carryover: false,
            });
        }
        if month < current
            && let Some(emergency) = month_cells
                .iter_mut()
                .find(|cell| cell.category_id == "cat-emergency")
        {
            emergency.amount = left * 100;
        }
        cells.extend(month_cells);
        month = month.next();
    }
    cells
}

fn accounts() -> Vec<AccountRow> {
    [
        (
            "checking",
            "Checking",
            AccountKind::Checking,
            true,
            Some("conn-meridian"),
        ),
        (
            "credit",
            "Credit card",
            AccountKind::Credit,
            true,
            Some("conn-meridian"),
        ),
        (
            "savings",
            "Savings",
            AccountKind::Savings,
            true,
            Some("conn-harborview"),
        ),
        (
            "retirement",
            "Retirement",
            AccountKind::Investment,
            false,
            None,
        ),
        ("car-loan", "Car loan", AccountKind::Loan, false, None),
    ]
    .into_iter()
    .map(|(id, name, kind, on_budget, connection)| AccountRow {
        id: format!("acct-{id}"),
        name: name.into(),
        kind,
        on_budget,
        connection_id: connection.map(Into::into),
        last_reconciled: on_budget.then(|| Date::clamped(2026, 10, 31)),
        closed: false,
    })
    .collect()
}

fn connections(now: i64) -> Vec<ConnectionRow> {
    vec![
        ConnectionRow {
            id: "conn-meridian".into(),
            institution: "Meridian Bank".into(),
            state: SyncState::Ok,
            last_sync_at: Some(now - 8 * 60),
            message: None,
            requests_used: 4,
            request_frees_at: Some(now + 9 * 3_600),
        },
        ConnectionRow {
            id: "conn-harborview".into(),
            institution: "Harborview Savings".into(),
            state: SyncState::NeedsReconnect,
            last_sync_at: Some(now - 3 * 86_400),
            message: Some("Bank sign-in expired".into()),
            requests_used: 0,
            request_frees_at: None,
        },
    ]
}

fn rule(
    conditions: &[(ConditionField, ConditionOp, &str)],
    actions: &[(ActionField, &str)],
) -> RuleInput {
    RuleInput {
        r#match: Match::All,
        conditions: conditions
            .iter()
            .map(|(field, op, value)| Condition {
                value_to: None,
                field: *field,
                op: *op,
                value: (*value).into(),
            })
            .collect(),
        actions: actions
            .iter()
            .map(|(field, value)| Action {
                recurring: None,
                field: *field,
                value: (*value).into(),
            })
            .collect(),
    }
}

fn rules(state: &State) -> Vec<RuleRow> {
    let payee = |name: &str| {
        state
            .payees
            .iter()
            .find(|payee| payee.name == name)
            .map(|payee| payee.id.clone())
    };
    let mut rows = Vec::new();
    for (name, category) in [
        ("Fernhill Market", "cat-groceries"),
        ("Northwind Fuel", "cat-fuel"),
        ("Pawprint Supply", "cat-pets"),
        ("Saffron Table", "cat-dining"),
        ("Quill Stationers", "cat-household"),
    ] {
        if let Some(id) = payee(name) {
            rows.push(rule(
                &[(ConditionField::Payee, ConditionOp::Is, &id)],
                &[(ActionField::Category, category)],
            ));
        }
    }
    if let Some(id) = payee("Lumen Streaming") {
        rows.push(rule(
            &[(
                ConditionField::ImportedPayee,
                ConditionOp::Contains,
                "LUMEN",
            )],
            &[
                (ActionField::Payee, &id),
                (ActionField::Category, "cat-subscriptions"),
            ],
        ));
    }
    rows.push(rule(
        &[
            (ConditionField::Account, ConditionOp::Is, "acct-checking"),
            (ConditionField::Amount, ConditionOp::Is, "-210000"),
        ],
        &[
            (ActionField::Category, "cat-rent"),
            (ActionField::Cleared, "true"),
        ],
    ));
    rows.into_iter()
        .enumerate()
        .map(|(index, rule)| RuleRow {
            owner: None,
            id: format!("rule-{}", index + 1),
            rule,
        })
        .collect()
}

fn suggestion(
    category: &str,
    name: &str,
    confidence: Confidence,
    reason: &str,
) -> Option<Suggestion> {
    Some(Suggestion {
        category_id: category.into(),
        category_name: name.into(),
        confidence,
        reason: reason.into(),
    })
}

fn line(description: &str, amount: i64, category: &str, name: &str) -> ReceiptLine {
    ReceiptLine {
        description: description.into(),
        amount,
        category_id: Some(category.into()),
        category_name: Some(name.into()),
    }
}

fn inbox() -> Vec<InboxRow> {
    let receipt = |reference: &str, lines: Vec<ReceiptLine>, extra: i64| {
        let total = lines.iter().map(|line| line.amount).sum::<i64>() + extra;
        InboxRowKind::Receipt(Receipt {
            merchant: "Parcelbay".into(),
            reference: Some(reference.into()),
            lines,
            extra,
            total,
        })
    };
    let rows = [
        (
            "tx-harbor",
            InboxRowKind::Categorize(suggestion(
                "cat-household",
                "Household",
                Confidence::High,
                "9 of the last 10",
            )),
        ),
        (
            "tx-parcelbay-1",
            receipt(
                "order 4471",
                vec![
                    line("Dog food, 12 kg", 4_000, "cat-pets", "Pets"),
                    line("Dish soap, 3 pack", 1_600, "cat-household", "Household"),
                    line("Board game", 3_200, "cat-hobbies", "Hobbies"),
                ],
                800,
            ),
        ),
        (
            "tx-saffron-bank",
            InboxRowKind::Duplicate {
                other_id: "tx-saffron-entered".into(),
                entered_by: Some("Sam".into()),
            },
        ),
        (
            "tx-tidewater",
            InboxRowKind::Categorize(suggestion(
                "cat-household",
                "Household",
                Confidence::Low,
                "Not sure, new payee",
            )),
        ),
        (
            "tx-greenway",
            InboxRowKind::Categorize(suggestion(
                "cat-groceries",
                "Groceries",
                Confidence::High,
                "12 of the last 12",
            )),
        ),
        (
            "tx-parcelbay-2",
            receipt(
                "order 4502",
                vec![
                    line("Cat litter, 10 kg", 2_400, "cat-pets", "Pets"),
                    line("Light bulbs, 4 pack", 2_600, "cat-household", "Household"),
                ],
                400,
            ),
        ),
        (
            "tx-quill",
            InboxRowKind::Categorize(suggestion(
                "cat-hobbies",
                "Hobbies",
                Confidence::Low,
                "Similar to Kiln and Clay",
            )),
        ),
    ];
    rows.into_iter()
        .enumerate()
        .map(|(index, (transaction, kind))| InboxRow {
            id: format!("inbox-{}", index + 1),
            transaction_id: transaction.into(),
            kind,
        })
        .collect()
}

pub(super) fn api_keys(now: i64) -> Vec<ApiKey> {
    vec![
        ApiKey {
            id: 1,
            name: "Home dashboard".into(),
            prefix: "fgb_4c1e".into(),
            read_only: true,
            created_at: now - 40 * 86_400,
            last_used_at: Some(now - 5 * 60),
            revoked_at: None,
        },
        ApiKey {
            id: 2,
            name: "Statement importer".into(),
            prefix: "fgb_a07d".into(),
            read_only: false,
            created_at: now - 12 * 86_400,
            last_used_at: None,
            revoked_at: None,
        },
    ]
}

pub(super) const CATEGORY_CHANGE: &str = "2026-11-16T18:00:00.000Z";

pub(super) fn seed() -> State {
    let clock = clock();
    let mut state = State {
        next_id: 1_000,
        groups: groups(),
        categories: categories(),
        budgets: budgets(clock.today.month()),
        holds: Vec::new(),
        goal: Some(("group-savings".into(), 100_000)),
        accounts: accounts(),
        connections: connections(clock.now),
        bank_accounts: bank_accounts(),
        is_sync_asked: false,
        sync_reads_left: 0,
        is_bridge_spent: false,
        imported: BTreeSet::new(),
        transactions: Vec::new(),
        ignored: Vec::new(),
        categorized_at: Default::default(),
        payees: Vec::new(),
        rules: Vec::new(),
        inbox: inbox(),
        merges: Default::default(),
        proposals: Vec::new(),
        recurring: Vec::new(),
        recurring_suggestions: Vec::new(),
        mail: MailBook::default(),
        reference: ReferenceBook::default(),
    };
    seed_ledger(&mut state);
    state.categorized_at.extend([
        ("tx-copper-2".into(), "2026-11-16T17:42:00.000Z".into()),
        ("tx-pawprint-2".into(), "2026-11-16T16:08:00.000Z".into()),
        ("tx-northwind-2".into(), "2026-11-15T15:21:00.000Z".into()),
    ]);
    state.rules = rules(&state);
    state.proposals = seed_proposals(&state);
    seed_recurring(&mut state);
    seed_mail(&mut state);
    seed_reference(&mut state);
    state
}

/// A budget nobody has used yet: the income group every budget has, and nothing else.
pub(super) fn empty() -> State {
    let mut groups = groups();
    groups.truncate(1);
    let mut categories = categories();
    categories.truncate(2);
    State {
        next_id: 1,
        groups,
        categories,
        budgets: Vec::new(),
        holds: Vec::new(),
        goal: None,
        accounts: Vec::new(),
        connections: Vec::new(),
        bank_accounts: Vec::new(),
        is_sync_asked: false,
        sync_reads_left: 0,
        is_bridge_spent: false,
        imported: BTreeSet::new(),
        transactions: Vec::new(),
        ignored: Vec::new(),
        categorized_at: Default::default(),
        payees: Vec::new(),
        rules: Vec::new(),
        inbox: Vec::new(),
        merges: Default::default(),
        proposals: Vec::new(),
        recurring: Vec::new(),
        recurring_suggestions: Vec::new(),
        mail: MailBook::default(),
        reference: ReferenceBook::default(),
    }
}
