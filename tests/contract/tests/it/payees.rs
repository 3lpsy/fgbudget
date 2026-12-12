//! PayeeApi: the payees of a budget, made, renamed, deleted and merged.

use crate::common::{UNKNOWN, account, days_ago, entry, ledger, today};
use fgbudget_contract::{Client, Household};
use fgbudget_webui_model::{
    BackendError, MergePayeesInput, Payee, PayeeApi, PayeeInput, TransactionApi,
};

fn named(name: &str) -> PayeeInput {
    PayeeInput {
        name: name.to_owned(),
    }
}

fn merging(payees: &[&Payee]) -> MergePayeesInput {
    MergePayeesInput {
        payee_ids: payees.iter().map(|payee| payee.id.clone()).collect(),
    }
}

async fn payee(client: &Client, name: &str) -> Payee {
    client.create_payee(named(name)).await.unwrap()
}

fn names(payees: &[Payee]) -> Vec<&str> {
    payees.iter().map(|payee| payee.name.as_str()).collect()
}

#[tokio::test]
async fn contract_create_payee_answers_what_payees_then_lists() {
    let (household, client, _budget) = Household::with_budget().await;
    assert_eq!(client.payees().await.unwrap(), vec![]);
    let market = payee(&client, "  Fernhill Market ").await;
    let expected = Payee {
        id: market.id.clone(),
        name: "Fernhill Market".to_owned(),
        transaction_count: 0,
        last_used: None,
        rule_category_name: None,
    };
    assert_eq!(market, expected);
    let cafe = payee(&client, "lantern Cafe").await;
    let bakery = payee(&client, "Alder Bakery").await;
    // By name, case aside, each as its create answered it.
    let listed = client.payees().await.unwrap();
    assert_eq!(listed, vec![bakery, market, cafe]);

    let reader = household.key("ada", true).await;
    assert_eq!(reader.payees().await.unwrap(), listed);
    let nobody = household.anonymous().payees().await;
    assert_eq!(nobody.unwrap_err(), BackendError::Unauthenticated);
}

#[tokio::test]
async fn contract_payees_counts_the_transactions_of_each_and_its_last_day() {
    let (_household, client, _budget) = Household::with_budget().await;
    let checking = account(&client, "Checking", 0).await;
    let cafe = payee(&client, "Lantern Cafe").await;
    for (days, amount) in [(3, -450), (1, -500)] {
        let spend = entry(
            days_ago(&client, days),
            &checking.id,
            "Lantern Cafe",
            None,
            amount,
        );
        let made = client.create_transaction(spend).await.unwrap();
        assert_eq!(made.payee_id.as_deref(), Some(cafe.id.as_str()));
    }
    let expected = Payee {
        transaction_count: 2,
        last_used: Some(days_ago(&client, 1)),
        ..cafe
    };
    assert_eq!(client.payees().await.unwrap(), vec![expected]);
}

#[tokio::test]
async fn contract_create_payee_refuses_a_taken_name_and_a_blank_one() {
    let (household, client, _budget) = Household::with_budget().await;
    let cafe = payee(&client, "Lantern Cafe").await;
    let taken = client
        .create_payee(named("LANTERN CAFE"))
        .await
        .unwrap_err();
    assert!(matches!(taken, BackendError::Conflict(_)), "{taken:?}");
    let blank = client.create_payee(named("   ")).await.unwrap_err();
    assert!(matches!(blank, BackendError::Invalid(_)), "{blank:?}");
    let reader = household.key("ada", true).await;
    let refused = reader.create_payee(named("Fernhill Market")).await;
    assert_eq!(refused.unwrap_err(), BackendError::Forbidden);
    let nobody = household.anonymous();
    let refused = nobody.create_payee(named("Fernhill Market")).await;
    assert_eq!(refused.unwrap_err(), BackendError::Unauthenticated);
    assert_eq!(client.payees().await.unwrap(), vec![cafe]);
}

#[tokio::test]
async fn contract_update_payee_renames_it_where_it_is_used() {
    let (_household, client, _budget) = Household::with_budget().await;
    let checking = account(&client, "Checking", 0).await;
    let spend = entry(today(&client), &checking.id, "Lantern Cafe", None, -450);
    let spent = client.create_transaction(spend).await.unwrap();
    let cafe = client.payees().await.unwrap().remove(0);
    assert_eq!(Some(&cafe.id), spent.payee_id.as_ref());

    client
        .update_payee(&cafe.id, named(" Lantern Coffee House "))
        .await
        .unwrap();
    let listed = client.payees().await.unwrap();
    assert_eq!(names(&listed), ["Lantern Coffee House"]);
    assert_eq!(listed[0].id, cafe.id);
    assert_eq!(ledger(&client).await[0].payee_name, "Lantern Coffee House");
    // Its own name in another case is no clash.
    client
        .update_payee(&cafe.id, named("LANTERN COFFEE HOUSE"))
        .await
        .unwrap();
    let listed = client.payees().await.unwrap();
    assert_eq!(names(&listed), ["LANTERN COFFEE HOUSE"]);
}

#[tokio::test]
async fn contract_update_payee_refuses_a_taken_name_a_blank_one_and_an_unknown_id() {
    let (household, client, _budget) = Household::with_budget().await;
    let cafe = payee(&client, "Lantern Cafe").await;
    payee(&client, "Fernhill Market").await;

    let taken = client.update_payee(&cafe.id, named("fernhill market"));
    let taken = taken.await.unwrap_err();
    assert!(matches!(taken, BackendError::Conflict(_)), "{taken:?}");
    let blank = client.update_payee(&cafe.id, named(" ")).await.unwrap_err();
    assert!(matches!(blank, BackendError::Invalid(_)), "{blank:?}");
    let unknown = client.update_payee(UNKNOWN, named("Alder Bakery")).await;
    assert_eq!(unknown.unwrap_err(), BackendError::NotFound);
    let reader = household.key("ada", true).await;
    let refused = reader.update_payee(&cafe.id, named("Alder Bakery")).await;
    assert_eq!(refused.unwrap_err(), BackendError::Forbidden);
    let listed = client.payees().await.unwrap();
    assert_eq!(names(&listed), ["Fernhill Market", "Lantern Cafe"]);
}

#[tokio::test]
async fn contract_delete_payee_removes_it_and_a_second_delete_is_not_found() {
    let (household, client, _budget) = Household::with_budget().await;
    let cafe = payee(&client, "Lantern Cafe").await;
    let market = payee(&client, "Fernhill Market").await;

    let reader = household.key("ada", true).await;
    let refused = reader.delete_payee(&cafe.id).await;
    assert_eq!(refused.unwrap_err(), BackendError::Forbidden);
    client.delete_payee(&cafe.id).await.unwrap();
    assert_eq!(client.payees().await.unwrap(), vec![market]);
    let gone = client.delete_payee(&cafe.id).await;
    assert_eq!(gone.unwrap_err(), BackendError::NotFound);
    let unknown = client.delete_payee(UNKNOWN).await;
    assert_eq!(unknown.unwrap_err(), BackendError::NotFound);
}

#[tokio::test]
async fn contract_merge_payees_leaves_the_target_with_every_transaction() {
    let (_household, client, _budget) = Household::with_budget().await;
    let checking = account(&client, "Checking", 0).await;
    let day = today(&client);
    for name in ["Lantern Cafe", "Lantern Cafe #2", "LANTERN CAFE 0114"] {
        let spend = entry(day, &checking.id, name, None, -450);
        client.create_transaction(spend).await.unwrap();
    }
    let listed = client.payees().await.unwrap();
    let find = |name: &str| listed.iter().find(|payee| payee.name == name).unwrap();
    let target = find("Lantern Cafe");
    let others = [find("Lantern Cafe #2"), find("LANTERN CAFE 0114")];

    client
        .merge_payees(&target.id, merging(&others))
        .await
        .unwrap();
    let expected = Payee {
        transaction_count: 3,
        ..target.clone()
    };
    assert_eq!(client.payees().await.unwrap(), vec![expected]);
    let rows = ledger(&client).await;
    assert_eq!(rows.len(), 3);
    assert!(rows.iter().all(|row| row.payee_name == "Lantern Cafe"));
    assert!(
        rows.iter()
            .all(|row| row.payee_id.as_ref() == Some(&target.id))
    );
}

#[tokio::test]
async fn contract_merge_payees_refuses_a_list_that_cannot_merge() {
    let (household, client, _budget) = Household::with_budget().await;
    let cafe = payee(&client, "Lantern Cafe").await;
    let market = payee(&client, "Fernhill Market").await;
    let list = |ids: &[&str]| MergePayeesInput {
        payee_ids: ids.iter().map(|id| (*id).to_owned()).collect(),
    };
    let (cafe_id, market_id) = (cafe.id.as_str(), market.id.as_str());

    for ids in [
        vec![],
        vec![cafe_id],
        vec![market_id, market_id],
        vec![market_id, UNKNOWN],
    ] {
        let refused = client.merge_payees(cafe_id, list(&ids)).await.unwrap_err();
        assert!(
            matches!(refused, BackendError::Invalid(_)),
            "{ids:?}: {refused:?}"
        );
    }
    let unknown = client.merge_payees(UNKNOWN, list(&[market_id])).await;
    assert_eq!(unknown.unwrap_err(), BackendError::NotFound);
    let reader = household.key("ada", true).await;
    let refused = reader.merge_payees(cafe_id, list(&[market_id])).await;
    assert_eq!(refused.unwrap_err(), BackendError::Forbidden);
    let listed = client.payees().await.unwrap();
    assert_eq!(names(&listed), ["Fernhill Market", "Lantern Cafe"]);
}
