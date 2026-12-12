//! The household grown past what one screen holds, for checking that long lists page and that
//! long names and large amounts keep their rows in shape.
use crate::recurring_rows::{RecurringRow, SuggestionRow, SuggestionState, annual, monthly};
use crate::seed::{clock, seed};
use crate::seed_mail_large::seed_mail_large;
use crate::seed_reference::seed_reference_large;
use crate::state::{BudgetCell, CategoryRow, GroupRow, RuleRow, State, TxRow};
use fgbudget_webui_model::{
    Action, ActionField, Condition, ConditionField, ConditionOp, Date, Match, RecurringCadence,
    RecurringStatus, RecurringSuggestion, RuleInput,
};

pub(super) const LARGE_GROUPS: usize = 20;
pub(super) const LARGE_CATEGORIES_EACH: usize = 10;
pub(super) const LARGE_TRANSACTIONS: usize = 5_000;
/// More rules than two steps of the rules list hold.
pub(super) const LARGE_RULES: usize = 120;
/// More recurring items and suggestions than one page of either holds.
pub(super) const LARGE_RECURRING: usize = 60;
pub(super) const LARGE_SUGGESTIONS: usize = 40;

/// A name longer than a phone's row, so wrapping and cutting show.
const LONG_PAYEE: &str =
    "Northgate Cooperative Hardware, Garden and Building Supply of the Lower Valley";
const LONG_GROUP: &str = "Household upkeep, repairs and the long list of things that never ends";
const LONG_CATEGORY: &str =
    "Repairs, maintenance and everything else the old house keeps asking for";
const LONG_ITEM: &str = "Membership, streaming bundle and the cloud storage plan nobody remembers";

/// The seeded household with 200 more categories, 120 more rules, 5,000 more transactions over
/// the last year, 60 more recurring items and 40 more suggestions. Every figure is worked out
/// from the row's number, so each load is the same.
pub(super) fn large() -> State {
    let mut state = seed();
    let today = clock().today;
    for group in 0..LARGE_GROUPS {
        let group_id = format!("group-large-{group}");
        state.groups.push(GroupRow {
            id: group_id.clone(),
            name: if group == 1 {
                LONG_GROUP.to_owned()
            } else {
                format!("Group {}", group + 1)
            },
            is_income: false,
            hidden: false,
        });
        for category in 0..LARGE_CATEGORIES_EACH {
            let id = format!("cat-large-{group}-{category}");
            let name = if group == 0 && category == 0 {
                LONG_CATEGORY.to_owned()
            } else {
                format!("Category {}.{}", group + 1, category + 1)
            };
            state.budgets.push(BudgetCell {
                month: today.month(),
                category_id: id.clone(),
                amount: 5_000 + 100 * (category as i64),
                carryover: false,
            });
            state.categories.push(CategoryRow {
                id,
                group_id: group_id.clone(),
                name,
                hidden: false,
            });
        }
    }
    for number in 0..LARGE_TRANSACTIONS {
        let transaction = transaction(&mut state, number, today);
        state.transactions.push(transaction);
    }
    for number in 0..LARGE_RULES {
        state.rules.push(rule(number));
    }
    for number in 0..LARGE_RECURRING {
        let row = recurring(&mut state, number, today);
        state.recurring.push(row);
    }
    for number in 0..LARGE_SUGGESTIONS {
        let suggestion = suggestion(&mut state, number, today);
        let open = SuggestionState::Open;
        state.recurring_suggestions.push(SuggestionRow {
            suggestion,
            state: open,
        });
    }
    seed_mail_large(&mut state);
    seed_reference_large(&mut state);
    state
}

fn days_from(today: Date, days: usize) -> Date {
    Date::from_days(today.days() + days as i64)
}

/// Every cadence and status in turn, some named and some ranged, all due ahead.
fn recurring(state: &mut State, number: usize, today: Date) -> RecurringRow {
    let cadence = match number % 15 {
        14 => RecurringCadence::Other,
        _ => RecurringCadence::CHOICES[number % RecurringCadence::CHOICES.len()],
    };
    let status = match number % 10 {
        7 => RecurringStatus::Paused,
        8 => RecurringStatus::Cancelled,
        9 => RecurringStatus::Ended,
        _ => RecurringStatus::Active,
    };
    let name = match number % 4 {
        0 if number == 0 => Some(LONG_ITEM.to_owned()),
        0 => Some(format!("Plan {}", number + 1)),
        _ => None,
    };
    let amount = -(500 + (number as i64 * 733) % 40_000);
    let next_due = days_from(today, 1 + number * 3 % 90);
    let account = if number.is_multiple_of(3) {
        "acct-checking"
    } else {
        "acct-credit"
    };
    RecurringRow {
        id: format!("rec-large-{number:02}"),
        name,
        payee_id: state.payee_for(&format!("Shop {}", number % 60 + 1)),
        account_id: Some(account.to_owned()),
        category_id: Some(format!(
            "cat-large-{}-{}",
            number % LARGE_GROUPS,
            number % LARGE_CATEGORIES_EACH
        )),
        cadence,
        // Every sixth is a bill that varies.
        low: amount - 2_000 * i64::from(number % 6 == 5),
        high: amount,
        anchor: next_due,
        next_due: (status == RecurringStatus::Active || status == RecurringStatus::Paused)
            .then_some(next_due),
        status,
        set_aside: number % 8 == 3,
        any_date: false,
        origin: ["detected", "manual", "client"][number % 3],
        made: Date::from_days(today.days() - 31 - (number % 60) as i64),
        links: Vec::new(),
        price_changes: Vec::new(),
    }
}

/// Two at each confidence, so the id breaks the ties; each rests on one large transaction.
fn suggestion(state: &mut State, number: usize, today: Date) -> RecurringSuggestion {
    let cadence = RecurringCadence::CHOICES[number % RecurringCadence::CHOICES.len()];
    let amount = -(300 + (number as i64 * 517) % 20_000);
    let account = if number.is_multiple_of(2) {
        "acct-credit"
    } else {
        "acct-checking"
    };
    let payee = format!("Shop {}", number % 60 + 1);
    RecurringSuggestion {
        id: format!("sug-large-{number:02}"),
        payee_id: state.payee_for(&payee).unwrap_or_default(),
        payee: Some(payee),
        account_id: account.to_owned(),
        account: state.account_name(account),
        cadence,
        amount,
        amount_low: amount,
        amount_high: amount,
        first: Date::from_days(today.days() - 200),
        last: Date::from_days(today.days() - (number % 20) as i64),
        next_due: days_from(today, 1 + number % 20),
        confidence: u8::try_from(90 - number / 2).unwrap_or(0),
        missed_cycles: u32::try_from(number % 3).unwrap_or(0),
        price_steps: u32::try_from(number % 2).unwrap_or(0),
        annual: annual(cadence, amount).unwrap_or(0),
        monthly: monthly(cadence, amount).unwrap_or(0),
        transaction_ids: vec![format!("tx-large-{}", number * 7)],
    }
}

/// The bank's text for a shop filed under one of the added categories.
fn rule(number: usize) -> RuleRow {
    let (group, category) = (number % LARGE_GROUPS, number % LARGE_CATEGORIES_EACH);
    RuleRow {
        owner: None,
        id: format!("rule-large-{number:03}"),
        rule: RuleInput {
            r#match: Match::All,
            conditions: vec![Condition {
                value_to: None,
                field: ConditionField::ImportedPayee,
                op: ConditionOp::Contains,
                value: format!("SHOP {}", number + 1),
            }],
            actions: vec![Action {
                recurring: None,
                field: ActionField::Category,
                value: format!("cat-large-{group}-{category}"),
            }],
        },
    }
}

fn transaction(state: &mut State, number: usize, today: Date) -> TxRow {
    let (group, category) = (number % LARGE_GROUPS, (number / 7) % LARGE_CATEGORIES_EACH);
    let payee = match number % 97 {
        0 => LONG_PAYEE.to_owned(),
        other => format!("Shop {}", other % 60 + 1),
    };
    // Mostly small spending; now and then a refund, and one figure wider than its column.
    let amount = match number % 211 {
        0 => -123_456_789,
        1..=9 => 1_500 + (number % 400) as i64,
        _ => -(250 + ((number * 37) % 9_000) as i64),
    };
    TxRow {
        id: format!("tx-large-{number}"),
        date: Date::from_days(today.days() - (number as i64 * 365 / LARGE_TRANSACTIONS as i64)),
        account_id: if number.is_multiple_of(3) {
            "acct-checking".into()
        } else {
            "acct-credit".into()
        },
        payee_id: state.payee_for(&payee),
        category_id: Some(format!("cat-large-{group}-{category}")),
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
