//! The changes that wait for approval in the invented household: one per origin, every one made up.
use crate::seed::clock;
use crate::state::{State, StoredProposal};
use fgbudget_webui_model::{
    Action, ActionField, Condition, ConditionField, ConditionOp, Match, Month, Proposal,
    ProposalAction, ProposalOrigin, ProposalPreview, ProposalRow, ProposalState, RuleInput,
    TransactionInput,
};

const DAY: i64 = 86_400;

/// A proposal made `hours_ago`, pending, with the preview stored when it was made.
fn waiting(
    number: usize,
    hours_ago: i64,
    (origin, origin_ref, proposed_by): (ProposalOrigin, Option<&str>, Option<&str>),
    note: &str,
    action: ProposalAction,
    preview: ProposalPreview,
) -> StoredProposal {
    let created_at = clock().now - hours_ago * 3_600;
    let proposal = Proposal {
        id: format!("prop-{number}"),
        kind: action.kind().to_owned(),
        origin,
        origin_ref: origin_ref.map(str::to_owned),
        proposed_by: proposed_by.map(str::to_owned),
        note: note.to_owned(),
        action,
        preview,
        state: ProposalState::Pending,
        reason: None,
        created_at,
        revised_at: None,
        expires_at: created_at + 14 * DAY,
        decided_at: None,
        decided_by: None,
        undo: None,
    };
    StoredProposal {
        proposal,
        fresh: None,
    }
}

fn preview(summary: &str, rows: Vec<ProposalRow>, more: u32) -> ProposalPreview {
    let count = |is_skipped: bool| {
        let rows = rows
            .iter()
            .filter(|row| row.skipped.is_some() == is_skipped);
        u32::try_from(rows.count()).unwrap_or(u32::MAX)
    };
    ProposalPreview {
        summary: summary.to_owned(),
        affected: count(false) + more,
        skipped: count(true),
        rows,
        more,
    }
}

fn named(id: &str, label: &str, field: &str, change: (Option<&str>, Option<&str>)) -> ProposalRow {
    ProposalRow {
        id: id.to_owned(),
        label: label.to_owned(),
        field: field.to_owned(),
        before: change.0.map(str::to_owned),
        after: change.1.map(str::to_owned),
        ..ProposalRow::default()
    }
}

/// A row about one of the household's transactions: its category as it is, then `after`.
fn filed(state: &State, id: &str, after: &str, skipped: Option<&str>) -> ProposalRow {
    let Some(shown) = state.transaction_by_id(id) else {
        return ProposalRow {
            id: id.to_owned(),
            skipped: Some("not_found".to_owned()),
            ..ProposalRow::default()
        };
    };
    ProposalRow {
        id: shown.id,
        label: shown.payee_name,
        date: Some(shown.date.to_string()),
        account: Some(shown.account_name),
        amount: Some(shown.amount),
        field: if skipped.is_some() { "" } else { "Category" }.to_owned(),
        before: shown.category_name.filter(|_| skipped.is_none()),
        after: skipped.is_none().then(|| after.to_owned()),
        skipped: skipped.map(str::to_owned),
        ..ProposalRow::default()
    }
}

fn budgeted(before: i64, after: i64) -> ProposalPreview {
    let row = ProposalRow {
        id: "cat-dining".to_owned(),
        label: "Dining out".to_owned(),
        date: Some("2026-11".to_owned()),
        field: "Budgeted".to_owned(),
        before_amount: Some(before),
        after_amount: Some(after),
        ..ProposalRow::default()
    };
    preview(
        "Change what Dining out is budgeted in November 2026",
        vec![row],
        0,
    )
}

fn ids(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| format!("tx-{name}")).collect()
}

fn pharmacy_rule(state: &State) -> RuleInput {
    let payee = state.payees.iter().find(|p| p.name == "Tidewater Pharmacy");
    RuleInput {
        r#match: Match::All,
        conditions: vec![Condition {
            value_to: None,
            field: ConditionField::Payee,
            op: ConditionOp::Is,
            value: payee.map(|payee| payee.id.clone()).unwrap_or_default(),
        }],
        actions: vec![Action {
            recurring: None,
            field: ActionField::Category,
            value: "cat-household".to_owned(),
        }],
    }
}

fn garden_purchase() -> TransactionInput {
    TransactionInput {
        date: clock().today,
        account_id: "acct-checking".to_owned(),
        payee_name: "Juniper Garden Centre".to_owned(),
        category_id: Some("cat-household".to_owned()),
        amount: -4_250,
        notes: String::new(),
        cleared: false,
        transfer_account_id: None,
        splits: Vec::new(),
    }
}

/// Seven waiting changes, newest first: rows that are skipped, more rows than are kept, a
/// preview that has fallen behind the budget, and a rule that is no longer there.
pub(super) fn seed_proposals(state: &State) -> Vec<StoredProposal> {
    use ProposalOrigin as Origin;
    let sam = Some("Sam");
    let groceries = ["greenway", "tidewater", "to-savings", "long-gone"];
    let trip = [
        "fernhill-4",
        "greenway-2",
        "northwind-2",
        "lumen",
        "brightline",
    ];
    let mut stale = waiting(
        2,
        5,
        (Origin::Mcp, Some("budget-tools"), sam),
        "Dining out has run over three months in a row.",
        ProposalAction::SetBudgeted {
            month: Month::clamped(2026, 11),
            category_id: "cat-dining".to_owned(),
            budgeted: 30_000,
        },
        budgeted(24_000, 30_000),
    );
    stale.fresh = Some(budgeted(25_000, 30_000));
    let garden = ProposalRow {
        label: "Juniper Garden Centre".to_owned(),
        date: Some(clock().today.to_string()),
        account: Some("Checking".to_owned()),
        amount: Some(-4_250),
        ..named("", "", "New transaction", (None, Some("Household")))
    };
    vec![
        waiting(
            1,
            2,
            (Origin::Assistant, Some("chat-41"), sam),
            "These look like groceries.",
            ProposalAction::SetCategory {
                transaction_ids: ids(&groceries),
                category_id: Some("cat-groceries".to_owned()),
            },
            preview(
                "Set category to Groceries on 2 transactions",
                vec![
                    filed(state, "tx-greenway", "Groceries", None),
                    filed(state, "tx-tidewater", "Groceries", None),
                    filed(state, "tx-to-savings", "", Some("transfer")),
                    filed(state, "tx-long-gone", "", None),
                ],
                0,
            ),
        ),
        stale,
        waiting(
            3,
            9,
            (Origin::ApiKey, Some("2"), sam),
            "",
            ProposalAction::CreateRule {
                rule: pharmacy_rule(state),
            },
            preview(
                "Add a rule",
                vec![named(
                    "",
                    "When Payee is Tidewater Pharmacy",
                    "New rule",
                    (None, Some("Set category Household")),
                )],
                0,
            ),
        ),
        waiting(
            4,
            20,
            (Origin::Mail, Some("msg-7719"), None),
            "From a forwarded receipt.",
            ProposalAction::CreateTransaction {
                transaction: garden_purchase(),
            },
            preview("Add a transaction to Checking", vec![garden], 0),
        ),
        waiting(
            5,
            26,
            (Origin::Reference, Some("job-318"), None),
            "The name the reference list uses.",
            ProposalAction::RenameCategory {
                category_id: "cat-pets".to_owned(),
                name: "Pets and vet".to_owned(),
            },
            preview(
                "Rename a category",
                vec![named(
                    "cat-pets",
                    "Pets",
                    "Name",
                    (Some("Pets"), Some("Pets and vet")),
                )],
                0,
            ),
        ),
        waiting(
            6,
            30,
            (Origin::Person, None, Some("Alex")),
            "All from the weekend at the coast.",
            ProposalAction::SetCategory {
                transaction_ids: ids(&trip),
                category_id: Some("cat-travel".to_owned()),
            },
            preview(
                "Set category to Travel on 5 transactions",
                trip[..3]
                    .iter()
                    .map(|name| filed(state, &format!("tx-{name}"), "Travel", None))
                    .collect(),
                2,
            ),
        ),
        waiting(
            7,
            50,
            (Origin::Assistant, Some("chat-38"), sam),
            "This rule repeats another.",
            ProposalAction::DeleteRule {
                rule_id: "rule-retired".to_owned(),
            },
            preview(
                "Delete a rule",
                vec![named(
                    "rule-retired",
                    "When Payee is Kiln and Clay",
                    "Rule",
                    (Some("Set category Hobbies"), None),
                )],
                0,
            ),
        ),
    ]
}
