//! What a bank reports twice: one payment seen from both accounts, two plain rows that are the
//! halves of one transfer until someone links them, and the arrival of a transfer that is
//! already entered.
use crate::state::{State, TxRow};
use fgbudget_webui_model::Date;

/// Money out of Checking and into the credit card on one day, both from the bank.
const CARD_PAYMENT: [(&str, &str, i64); 2] = [
    ("tx-card-payment-out", "acct-checking", -25_000),
    ("tx-card-payment-in", "acct-credit", 25_000),
];

pub(super) fn seed_card_payment(state: &mut State) {
    let payee_id = state.payee_for("Card payment");
    for (id, account, amount) in CARD_PAYMENT {
        state.imported.insert(id.to_owned());
        state.transactions.push(TxRow {
            id: id.to_owned(),
            date: Date::clamped(2026, 11, 9),
            account_id: account.to_owned(),
            payee_id: payee_id.clone(),
            category_id: None,
            amount,
            notes: String::new(),
            cleared: true,
            reconciled: false,
            pending: false,
            transfer_account_id: None,
            peer_id: None,
            splits: Vec::new(),
        });
    }
}

/// The bank's own record of the money arriving in Savings: a second row for the other side
/// of the month's transfer from Checking, there to be merged into it.
pub(super) fn seed_arrival(state: &mut State) {
    let id = "tx-savings-arrival";
    let payee_id = state.payee_for("Deposit");
    state.imported.insert(id.to_owned());
    state.transactions.push(TxRow {
        id: id.to_owned(),
        date: Date::clamped(2026, 11, 14),
        account_id: "acct-savings".to_owned(),
        payee_id,
        category_id: None,
        amount: 50_000,
        notes: String::new(),
        cleared: true,
        reconciled: false,
        pending: false,
        transfer_account_id: None,
        peer_id: None,
        splits: Vec::new(),
    });
}

/// Two unpaid imports for the browser journey: one lacks a peer, the other has two candidates.
pub(super) fn payment_review(state: &mut State) {
    use crate::state::{InboxRow, InboxRowKind};
    let received = state.payee_for("Payment received");
    let sent = state.payee_for("Online payment");
    for (name, account, amount) in [
        ("lone", "acct-credit", 8_500),
        ("ambiguous", "acct-credit", 12_300),
        ("checking", "acct-checking", -12_300),
        ("savings", "acct-savings", -12_300),
    ] {
        let id = format!("tx-review-{name}");
        state.imported.insert(id.clone());
        if amount > 0 {
            state.inbox.insert(
                0,
                InboxRow {
                    id: format!("review-{name}"),
                    transaction_id: id.clone(),
                    kind: InboxRowKind::Categorize(None),
                },
            );
        }
        state.transactions.push(TxRow {
            id,
            date: Date::clamped(2026, 11, 15),
            account_id: account.to_owned(),
            payee_id: if amount > 0 {
                received.clone()
            } else {
                sent.clone()
            },
            category_id: None,
            amount,
            notes: String::new(),
            cleared: true,
            reconciled: false,
            pending: false,
            transfer_account_id: None,
            peer_id: None,
            splits: Vec::new(),
        });
    }
}
