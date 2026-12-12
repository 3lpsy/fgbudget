//! TransactionApi: entering, listing, replacing and deleting transactions, splits and
//! transfers included.

use crate::common::{
    UNKNOWN, account, category_id, days_ago, entry, ids, ledger, listed, listed_account, today,
};
use fgbudget_contract::{Client, Household};
use fgbudget_webui_model::{
    BackendError, Date, PageApi, PageRequest, PayeeApi, Split, SplitInput, Transaction,
    TransactionApi, TransactionQuery,
};

fn part(category_id: Option<&str>, amount: i64, notes: &str) -> SplitInput {
    SplitInput {
        category_id: category_id.map(str::to_owned),
        amount,
        notes: notes.to_owned(),
    }
}

fn searching(text: &str) -> TransactionQuery {
    TransactionQuery {
        search: text.to_owned(),
        ..TransactionQuery::default()
    }
}

/// What the model's own filter keeps of the whole ledger, newest first as the ledger is.
fn model_keeps<'a>(all: &'a [Transaction], query: &TransactionQuery) -> Vec<&'a str> {
    let kept = all.iter().filter(|row| query.is_match(row));
    kept.map(|row| row.id.as_str()).collect()
}

/// Three transactions a day apart over two accounts: their ids, oldest first.
async fn three_days(client: &Client) -> (String, String, [String; 3]) {
    let checking = account(client, "Checking", 0).await;
    let savings = account(client, "Savings", 0).await;
    let food = category_id(client, "Food").await;
    let general = category_id(client, "General").await;
    let first = entry(
        days_ago(client, 2),
        &checking.id,
        "Lantern Cafe",
        Some(food.as_str()),
        -1250,
    );
    let mut second = entry(
        days_ago(client, 1),
        &checking.id,
        "Fernhill Market",
        None,
        -300,
    );
    second.cleared = true;
    let mut third = entry(
        today(client),
        &savings.id,
        "Lantern Cafe",
        Some(general.as_str()),
        -8450,
    );
    third.notes = "weekly shop".to_owned();
    let mut made = Vec::new();
    for input in [first, second, third] {
        made.push(client.create_transaction(input).await.unwrap().id);
    }
    let made: [String; 3] = made.try_into().unwrap();
    (checking.id, food, made)
}

#[tokio::test]
async fn contract_create_transaction_answers_what_transactions_then_lists() {
    let (_household, client, _budget) = Household::with_budget().await;
    let checking = account(&client, "Checking", 0).await;
    let food = category_id(&client, "Food").await;
    let day = today(&client);
    let input = entry(
        day,
        &checking.id,
        "Lantern Cafe",
        Some(food.as_str()),
        -1250,
    );
    let made = client.create_transaction(input).await.unwrap();

    assert!(made.payee_id.is_some());
    assert!(made.categorized_at.is_some());
    let expected = Transaction {
        id: made.id.clone(),
        date: day,
        categorized_at: made.categorized_at.clone(),
        account_id: checking.id.clone(),
        account_name: "Checking".to_owned(),
        payee_id: made.payee_id.clone(),
        payee_name: "Lantern Cafe".to_owned(),
        category_id: Some(food.clone()),
        category_name: Some("Food".to_owned()),
        amount: -1250,
        notes: String::new(),
        cleared: false,
        reconciled: false,
        pending: false,
        imported: false,
        transfer_account_id: None,
        transfer_account_name: None,
        transfer_transaction_id: None,
        has_transfer_text: false,
        splits: Vec::new(),
        needs_category: false,
        merged: None,
        recurring_id: None,
        mail_id: None,
    };
    assert_eq!(made, expected);
    assert_eq!(ledger(&client).await, vec![made.clone()]);

    // The same name, case aside, is the same payee; no category on budget needs one.
    let input = entry(day, &checking.id, "lantern cafe", None, -300);
    let second = client.create_transaction(input).await.unwrap();
    assert_eq!(second.payee_id, made.payee_id);
    assert_eq!(second.payee_name, "Lantern Cafe");
    assert!(second.needs_category);
    assert_eq!(ledger(&client).await.len(), 2);
    let row = listed_account(&client, &checking.id).await;
    assert_eq!((row.balance, row.cleared_balance), (-1550, 0));
    assert_eq!(row.uncleared_count, 2);
    assert_eq!(row.updated, Some(day));
}

#[tokio::test]
async fn contract_update_transaction_replaces_it_and_delete_transaction_removes_it() {
    let (_household, client, _budget) = Household::with_budget().await;
    let checking = account(&client, "Checking", 0).await;
    let food = category_id(&client, "Food").await;
    let day = today(&client);
    let input = entry(
        day,
        &checking.id,
        "Lantern Cafe",
        Some(food.as_str()),
        -1250,
    );
    let made = client.create_transaction(input).await.unwrap();

    let mut replaced = entry(days_ago(&client, 1), &checking.id, "", None, -1400);
    replaced.notes = "two coffees".to_owned();
    replaced.cleared = true;
    let after = client.update_transaction(&made.id, replaced).await.unwrap();
    assert_eq!(after.id, made.id);
    assert_eq!(after.date, days_ago(&client, 1));
    assert_eq!(after.amount, -1400);
    assert_eq!(
        (after.payee_id.as_ref(), after.payee_name.as_str()),
        (None, "")
    );
    assert_eq!(after.category_id, None);
    assert_eq!(after.category_name, None);
    assert_eq!(after.notes, "two coffees");
    assert!(after.cleared && after.needs_category);
    assert_eq!(ledger(&client).await, vec![after]);

    client.delete_transaction(&made.id).await.unwrap();
    assert_eq!(ledger(&client).await, vec![]);
    let gone = client.delete_transaction(&made.id).await;
    assert_eq!(gone.unwrap_err(), BackendError::NotFound);
    let edit = entry(day, &checking.id, "", None, -1);
    let gone = client.update_transaction(&made.id, edit).await;
    assert_eq!(gone.unwrap_err(), BackendError::NotFound);
}

#[tokio::test]
async fn contract_transactions_narrows_by_every_field_of_the_query() {
    let (household, client, _budget) = Household::with_budget().await;
    let (checking, food, [a, b, c]) = three_days(&client).await;
    let (a, b, c) = (a.as_str(), b.as_str(), c.as_str());
    let all = ledger(&client).await;
    // Newest first.
    assert_eq!(ids(&all), [c, b, a]);

    let blank = TransactionQuery::default;
    let cases = [
        (
            TransactionQuery {
                account_id: Some(checking.clone()),
                ..blank()
            },
            vec![b, a],
        ),
        (
            TransactionQuery {
                category_id: Some(food.clone()),
                ..blank()
            },
            vec![a],
        ),
        (
            TransactionQuery {
                uncategorized: true,
                ..blank()
            },
            vec![b],
        ),
        (
            TransactionQuery {
                uncleared: true,
                ..blank()
            },
            vec![c, a],
        ),
        (
            TransactionQuery {
                from: Some(days_ago(&client, 1)),
                ..blank()
            },
            vec![c, b],
        ),
        (
            TransactionQuery {
                to: Some(days_ago(&client, 1)),
                ..blank()
            },
            vec![b, a],
        ),
        (
            TransactionQuery {
                from: Some(days_ago(&client, 1)),
                to: Some(days_ago(&client, 1)),
                account_id: Some(checking.clone()),
                ..blank()
            },
            vec![b],
        ),
        (searching("LANTERN"), vec![c, a]),
        (searching("weekly"), vec![c]),
        (searching("84.50"), vec![c]),
        (searching("food"), vec![a]),
        (searching("nothing-like-it"), vec![]),
    ];
    for (query, expected) in cases {
        let found = listed(&client, query.clone()).await;
        assert_eq!(ids(&found), expected, "{query:?}");
        // The model's filter and the server's must keep the same rows.
        assert_eq!(model_keeps(&all, &query), expected, "{query:?}");
    }

    let reader = household.key("ada", true).await;
    assert_eq!(ledger(&reader).await, all);
    let nobody = household.anonymous();
    let refused = nobody.transactions(TransactionQuery::default(), 50).await;
    assert_eq!(refused.unwrap_err(), BackendError::Unauthenticated);
}

#[tokio::test]
async fn contract_transactions_stops_at_the_limit_and_says_whether_more_follow() {
    let (_household, client, _budget) = Household::with_budget().await;
    let (_, _, [a, b, c]) = three_days(&client).await;
    let everything = TransactionQuery::default;

    let one = client.transactions(everything(), 1).await.unwrap();
    assert_eq!(ids(&one.items), [c.as_str()]);
    assert!(one.has_more);
    // The cursor it stopped at reads on from there, a page at a time.
    let after = PageRequest {
        size: Some(1),
        after: one.next.clone(),
    };
    let on = client.transactions_page(everything(), after).await.unwrap();
    assert_eq!(ids(&on.items), [b.as_str()]);
    let two = client.transactions(everything(), 2).await.unwrap();
    assert_eq!(ids(&two.items), [c.as_str(), b.as_str()]);
    assert!(two.has_more);
    let three = client.transactions(everything(), 3).await.unwrap();
    assert_eq!(ids(&three.items), [c.as_str(), b.as_str(), a.as_str()]);
    assert!(!three.has_more && three.next.is_none());
    // A limit past what one request may ask for is asked for in pages.
    let many = client.transactions(everything(), 2000).await.unwrap();
    assert_eq!(many.items.len(), 3);
    assert!(!many.has_more);
}

#[tokio::test]
async fn contract_transactions_refuses_an_unknown_budget_row_filter_quietly() {
    let (_household, client, _budget) = Household::with_budget().await;
    three_days(&client).await;
    // A filter that names nothing narrows to nothing: it is a filter, not a lookup.
    let query = TransactionQuery {
        account_id: Some(UNKNOWN.to_owned()),
        ..TransactionQuery::default()
    };
    assert_eq!(listed(&client, query).await, vec![]);
    let long = searching(&"x".repeat(201));
    let refused = client.transactions(long, 50).await.unwrap_err();
    assert!(matches!(refused, BackendError::Invalid(_)), "{refused:?}");
}

#[tokio::test]
async fn contract_create_transaction_split_keeps_its_parts_and_update_changes_them() {
    let (_household, client, _budget) = Household::with_budget().await;
    let checking = account(&client, "Checking", 0).await;
    let food = category_id(&client, "Food").await;
    let general = category_id(&client, "General").await;
    let day = today(&client);
    let mut split = entry(day, &checking.id, "Fernhill Market", None, -9000);
    split.splits = vec![
        part(Some(food.as_str()), -6000, "party"),
        part(Some(general.as_str()), -3000, ""),
    ];
    let made = client.create_transaction(split.clone()).await.unwrap();

    let expected = vec![
        Split {
            category_id: Some(food.clone()),
            category_name: Some("Food".to_owned()),
            amount: -6000,
            notes: "party".to_owned(),
        },
        Split {
            category_id: Some(general.clone()),
            category_name: Some("General".to_owned()),
            amount: -3000,
            notes: String::new(),
        },
    ];
    assert_eq!(made.splits, expected);
    assert_eq!(made.amount, -9000);
    assert_eq!(made.category_id, None);
    assert!(!made.needs_category);
    // A part's category finds the whole split, once.
    let query = TransactionQuery {
        category_id: Some(general.clone()),
        ..TransactionQuery::default()
    };
    assert_eq!(listed(&client, query).await, vec![made.clone()]);
    assert_eq!(ledger(&client).await, vec![made.clone()]);

    split.splits = vec![
        part(Some(food.as_str()), -5000, "party"),
        part(None, -4000, ""),
    ];
    let moved = client.update_transaction(&made.id, split.clone()).await;
    let moved = moved.unwrap();
    assert_eq!(moved.id, made.id);
    assert_eq!(moved.splits.len(), 2);
    assert_eq!(moved.splits[0].amount, -5000);
    assert_eq!(moved.splits[1].category_id, None);
    assert_eq!(moved.splits[1].amount, -4000);
    assert!(moved.needs_category);

    let plain = entry(
        day,
        &checking.id,
        "Fernhill Market",
        Some(food.as_str()),
        -9000,
    );
    let plain = client.update_transaction(&made.id, plain).await.unwrap();
    assert_eq!(plain.splits, vec![]);
    assert_eq!(plain.category_name.as_deref(), Some("Food"));
    assert_eq!(ledger(&client).await, vec![plain]);
}

#[tokio::test]
async fn contract_create_transaction_transfer_writes_both_sides_and_delete_removes_both() {
    let (_household, client, _budget) = Household::with_budget().await;
    let checking = account(&client, "Checking", 0).await;
    let savings = account(&client, "Savings", 0).await;
    let mut transfer = entry(today(&client), &checking.id, "", None, -2500);
    transfer.transfer_account_id = Some(savings.id.clone());
    let sent = client.create_transaction(transfer).await.unwrap();

    assert_eq!(sent.account_id, checking.id);
    assert_eq!(sent.amount, -2500);
    assert_eq!(sent.transfer_account_id, Some(savings.id.clone()));
    assert_eq!(sent.transfer_account_name.as_deref(), Some("Savings"));
    assert_eq!(sent.payee_name, "Transfer to Savings");
    assert_eq!(sent.payee_id, None);
    assert!(!sent.needs_category);
    let other_side = TransactionQuery {
        account_id: Some(savings.id.clone()),
        ..TransactionQuery::default()
    };
    let received = listed(&client, other_side.clone()).await;
    assert_eq!(received.len(), 1);
    assert_eq!(received[0].amount, 2500);
    assert_eq!(received[0].payee_name, "Transfer from Checking");
    assert_eq!(received[0].transfer_account_id, Some(checking.id.clone()));
    assert_eq!(listed_account(&client, &savings.id).await.balance, 2500);
    assert_eq!(listed_account(&client, &checking.id).await.balance, -2500);
    // The payees that stand for accounts are not listed.
    assert_eq!(client.payees().await.unwrap(), vec![]);

    client.delete_transaction(&sent.id).await.unwrap();
    assert_eq!(listed(&client, other_side).await, vec![]);
    assert_eq!(ledger(&client).await, vec![]);
}

#[tokio::test]
async fn contract_create_transaction_refuses_what_cannot_be_before_anything_is_written() {
    let (household, client, _budget) = Household::with_budget().await;
    let checking = account(&client, "Checking", 0).await;
    let food = category_id(&client, "Food").await;
    let day = today(&client);
    let plain = || entry(day, &checking.id, "Lantern Cafe", None, -5);

    let mut one_part = plain();
    one_part.splits = vec![part(Some(food.as_str()), -5, "")];
    let mut uneven = plain();
    uneven.splits = vec![part(Some(food.as_str()), -2, ""), part(None, -2, "")];
    let mut both = plain();
    both.category_id = Some(food.clone());
    both.splits = vec![part(Some(food.as_str()), -2, ""), part(None, -3, "")];
    let mut to_itself = entry(day, &checking.id, "", None, -5);
    to_itself.transfer_account_id = Some(checking.id.clone());
    let mut paid_transfer = plain();
    paid_transfer.transfer_account_id = Some(checking.id.clone());
    for input in [one_part, uneven, both, to_itself, paid_transfer] {
        let refused = client.create_transaction(input.clone()).await;
        let refused = refused.unwrap_err();
        assert!(
            matches!(refused, BackendError::Invalid(_)),
            "{input:?}: {refused:?}"
        );
    }

    let nowhere = entry(day, UNKNOWN, "Lantern Cafe", None, -5);
    let nowhere = client.create_transaction(nowhere).await;
    assert_eq!(nowhere.unwrap_err(), BackendError::NotFound);
    let uncategory = entry(day, &checking.id, "Lantern Cafe", Some(UNKNOWN), -5);
    let uncategory = client.create_transaction(uncategory).await;
    assert_eq!(uncategory.unwrap_err(), BackendError::NotFound);
    let mut to_nowhere = entry(day, &checking.id, "", None, -5);
    to_nowhere.transfer_account_id = Some(UNKNOWN.to_owned());
    let to_nowhere = client.create_transaction(to_nowhere).await;
    assert_eq!(to_nowhere.unwrap_err(), BackendError::NotFound);

    let reader = household.key("ada", true).await;
    let refused = reader.create_transaction(plain()).await;
    assert_eq!(refused.unwrap_err(), BackendError::Forbidden);
    let nobody = household.anonymous();
    let refused = nobody.create_transaction(plain()).await;
    assert_eq!(refused.unwrap_err(), BackendError::Unauthenticated);

    // None of the refusals left a transaction or a payee behind.
    assert_eq!(ledger(&client).await, vec![]);
    assert_eq!(client.payees().await.unwrap(), vec![]);
}

#[tokio::test]
async fn contract_update_and_delete_transaction_refuse_who_may_not_write() {
    let (household, client, _budget) = Household::with_budget().await;
    let checking = account(&client, "Checking", 0).await;
    let day = today(&client);
    let input = entry(day, &checking.id, "Lantern Cafe", None, -5);
    let made = client.create_transaction(input.clone()).await.unwrap();

    let reader = household.key("ada", true).await;
    let refused = reader.update_transaction(&made.id, input.clone()).await;
    assert_eq!(refused.unwrap_err(), BackendError::Forbidden);
    let refused = reader.delete_transaction(&made.id).await;
    assert_eq!(refused.unwrap_err(), BackendError::Forbidden);
    let mut uneven = input;
    uneven.splits = vec![part(None, -1, ""), part(None, -1, "")];
    let refused = client.update_transaction(&made.id, uneven).await;
    let refused = refused.unwrap_err();
    assert!(matches!(refused, BackendError::Invalid(_)), "{refused:?}");
    assert_eq!(ledger(&client).await, vec![made]);
}

// The three tests below hold the server to what the model and API.md say. Each fails while
// the two sides disagree; see the mismatch list of the contract suite.

#[tokio::test]
async fn contract_refused_transaction_with_a_new_payee_leaves_no_payee_behind() {
    let (_household, client, _budget) = Household::with_budget().await;
    let checking = account(&client, "Checking", 0).await;
    // The model's `Date` holds any year; the server takes none before 1995.
    let long_ago = Date::new(1994, 12, 31).unwrap();
    let input = entry(long_ago, &checking.id, "Lantern Cafe", None, -5);
    let refused = client.create_transaction(input).await.unwrap_err();
    assert!(matches!(refused, BackendError::Invalid(_)), "{refused:?}");
    assert_eq!(ledger(&client).await, vec![]);
    assert_eq!(client.payees().await.unwrap(), vec![]);
}

#[tokio::test]
async fn contract_transactions_search_by_account_name_agrees_with_the_model_filter() {
    let (_household, client, _budget) = Household::with_budget().await;
    three_days(&client).await;
    let all = ledger(&client).await;
    let query = searching("savings");
    let found = listed(&client, query.clone()).await;
    assert_eq!(ids(&found), model_keeps(&all, &query));
}

#[tokio::test]
async fn contract_transactions_search_by_amount_prefix_agrees_with_the_model_filter() {
    let (_household, client, _budget) = Household::with_budget().await;
    three_days(&client).await;
    let all = ledger(&client).await;
    // "12" is the start of 12.50 to the model and exactly 12.00 to the server.
    let query = searching("12");
    let found = listed(&client, query.clone()).await;
    assert_eq!(ids(&found), model_keeps(&all, &query));
}
