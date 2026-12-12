use serde_json::{Value, json};

use crate::home::at;

/// One transaction as the bridge reports it, posted at noon of `day`.
pub fn bank_transaction(id: &str, day: &str, amount: &str, payee: &str) -> Value {
    json!({
        "id": id,
        "posted": at(day).timestamp(),
        "amount": amount,
        "description": payee.to_uppercase(),
        "payee": payee,
    })
}

/// An account of the fixture's usual bank, Harbor Credit Union.
pub fn bank_account(id: &str, name: &str, balance: &str, transactions: Vec<Value>) -> Value {
    let org = ("Harbor Credit Union", Some("harbor.example.test"));
    bank_account_at(org.0, org.1, id, name, balance, transactions)
}

/// An account of a named institution, so one bridge can offer accounts of several. It names
/// no `balance-date`: the bridge answers with a fresh one, as a bridge that keeps up does.
pub fn bank_account_at(
    org_name: &str,
    org_domain: Option<&str>,
    id: &str,
    name: &str,
    balance: &str,
    transactions: Vec<Value>,
) -> Value {
    json!({
        "org": {"domain": org_domain, "name": org_name},
        "id": id,
        "name": name,
        "currency": "USD",
        "balance": balance,
        "transactions": transactions,
    })
}
