use fgbudget_webui_model::{
    Date, RecurringCadence, RecurringCommitment, RecurringDue, Transaction,
};

use crate::{cadence_named, is_makeable, is_short, wanted};

fn commitment(committed: i64) -> RecurringCommitment {
    let due = RecurringDue {
        item_id: "item-1".to_owned(),
        name: "Invented Streaming".to_owned(),
        date: Date::new(2026, 12, 14).unwrap(),
        amount: committed,
        category_id: Some("cat-1".to_owned()),
        flags: Default::default(),
    };
    RecurringCommitment {
        category_id: "cat-1".to_owned(),
        committed,
        due: vec![due],
    }
}

#[test]
fn budget_it_asks_for_what_the_bills_commit_and_nothing_for_income() {
    assert_eq!(wanted(&commitment(-1_500)), 1_500);
    assert!(is_short(&commitment(-1_500), 1_000));
    assert!(!is_short(&commitment(-1_500), 1_500), "already budgeted");
    assert_eq!(wanted(&commitment(250_000)), 0, "income commits nothing");
    assert!(!is_short(&commitment(250_000), 0));
}

#[test]
fn a_cadence_is_read_back_from_its_value() {
    for cadence in RecurringCadence::CHOICES {
        assert_eq!(cadence_named(cadence.as_str()), cadence);
    }
    assert_eq!(cadence_named("fortnightly"), RecurringCadence::Monthly);
}

fn charge() -> Transaction {
    Transaction {
        categorized_at: None,
        id: "tx-1".into(),
        date: Date::new(2026, 11, 14).unwrap(),
        account_id: "acct-credit".into(),
        account_name: "Credit card".into(),
        payee_id: Some("payee-lumen".into()),
        payee_name: "Lumen Streaming".into(),
        category_id: None,
        category_name: None,
        amount: -1_500,
        notes: String::new(),
        cleared: true,
        reconciled: false,
        imported: true,
        pending: false,
        transfer_account_id: None,
        transfer_account_name: None,
        transfer_transaction_id: None,
        has_transfer_text: false,
        splits: Vec::new(),
        needs_category: true,
        merged: None,
        recurring_id: None,
        mail_id: None,
    }
}

#[test]
fn only_a_payment_to_a_payee_not_yet_linked_starts_an_item() {
    assert!(is_makeable(&charge()));
    let linked = Transaction {
        recurring_id: Some("sched-1".into()),
        ..charge()
    };
    assert!(!is_makeable(&linked), "already an item's");
    let nobody = Transaction {
        payee_id: None,
        ..charge()
    };
    assert!(!is_makeable(&nobody), "the server needs a payee");
    let moved = Transaction {
        transfer_account_id: Some("acct-savings".into()),
        ..charge()
    };
    assert!(!is_makeable(&moved), "a transfer is no bill");
}
