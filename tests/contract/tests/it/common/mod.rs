//! What the contract tests share: the server's day as the client reads it, the new budget's
//! default rows by name, and the inputs most tests enter.
// Each test file is a crate of its own and uses only some of these.
#![allow(dead_code)]

use fgbudget_contract::Client;
use fgbudget_webui_model::{
    Account, AccountApi, AccountInput, AccountKind, CategoryApi, CategoryGroup, Date, Month,
    SessionApi, Transaction, TransactionApi, TransactionInput, TransactionQuery,
};

/// An id no budget has: well-formed, so the answer is "not found" and not "invalid".
pub const UNKNOWN: &str = "no-such-id";

/// More than any test enters, so one listing is the whole ledger.
pub const EVERYTHING: u32 = 500;

pub fn today(client: &Client) -> Date {
    client.clock().today
}

pub fn this_month(client: &Client) -> Month {
    today(client).month()
}

pub fn days_ago(client: &Client, days: i64) -> Date {
    Date::from_days(today(client).days() - days)
}

pub async fn group(client: &Client, name: &str) -> CategoryGroup {
    let groups = client.category_groups().await.unwrap();
    groups.into_iter().find(|group| group.name == name).unwrap()
}

/// The id of a category of the open budget, whichever group holds it.
pub async fn category_id(client: &Client, name: &str) -> String {
    let groups = client.category_groups().await.unwrap();
    let mut categories = groups.into_iter().flat_map(|group| group.categories);
    categories
        .find(|category| category.name == name)
        .unwrap()
        .id
}

pub async fn account(client: &Client, name: &str, starting_balance: i64) -> Account {
    let input = AccountInput {
        name: name.to_owned(),
        kind: AccountKind::Checking,
        on_budget: true,
        starting_balance,
    };
    client.create_account(input).await.unwrap()
}

pub async fn listed_account(client: &Client, id: &str) -> Account {
    let accounts = client.accounts().await.unwrap();
    accounts
        .into_iter()
        .find(|account| account.id == id)
        .unwrap()
}

/// A plain, uncleared transaction as the entry form sends one.
pub fn entry(
    date: Date,
    account_id: &str,
    payee: &str,
    category_id: Option<&str>,
    amount: i64,
) -> TransactionInput {
    TransactionInput {
        date,
        account_id: account_id.to_owned(),
        payee_name: payee.to_owned(),
        category_id: category_id.map(str::to_owned),
        amount,
        notes: String::new(),
        cleared: false,
        transfer_account_id: None,
        splits: Vec::new(),
    }
}

pub async fn listed(client: &Client, query: TransactionQuery) -> Vec<Transaction> {
    let listing = client.transactions(query, EVERYTHING).await.unwrap();
    assert!(!listing.has_more);
    listing.items
}

pub async fn ledger(client: &Client) -> Vec<Transaction> {
    listed(client, TransactionQuery::default()).await
}

pub fn ids(transactions: &[Transaction]) -> Vec<&str> {
    transactions.iter().map(|row| row.id.as_str()).collect()
}
