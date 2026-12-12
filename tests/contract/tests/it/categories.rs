//! CategoryApi: the groups and categories of a budget, made, edited and deleted.

use crate::common::{UNKNOWN, account, category_id, entry, group, ledger, today};
use fgbudget_contract::{Client, Household};
use fgbudget_webui_model::{
    BackendError, Category, CategoryApi, CategoryGroup, CategoryInput, CategoryPatch, GroupInput,
    GroupPatch, TransactionApi,
};

fn group_named(name: &str) -> GroupInput {
    GroupInput {
        name: name.to_owned(),
    }
}

fn category_in(group_id: &str, name: &str) -> CategoryInput {
    CategoryInput {
        group_id: group_id.to_owned(),
        name: name.to_owned(),
    }
}

fn sorted(mut names: Vec<String>) -> Vec<String> {
    names.sort();
    names
}

fn category_names(group: &CategoryGroup) -> Vec<String> {
    let names = group
        .categories
        .iter()
        .map(|category| category.name.clone());
    sorted(names.collect())
}

/// A group named Eating Out holding the categories named, in the order named.
async fn eating_out(client: &Client, categories: &[&str]) -> (CategoryGroup, Vec<Category>) {
    let made = client.create_category_group(group_named("Eating Out"));
    let made = made.await.unwrap();
    let mut inside = Vec::new();
    for name in categories {
        let category = client.create_category(category_in(&made.id, name));
        inside.push(category.await.unwrap());
    }
    (made, inside)
}

#[tokio::test]
async fn contract_category_groups_of_a_new_budget_are_the_defaults() {
    let (household, client, _budget) = Household::with_budget().await;
    let groups = client.category_groups().await.unwrap();
    let names = groups.iter().map(|group| group.name.clone()).collect();
    let expected = ["Income", "Investments and Savings", "Usual Expenses"];
    assert_eq!(sorted(names), expected);

    let usual = group(&client, "Usual Expenses").await;
    assert!(!usual.is_income && !usual.hidden);
    let expected = ["Bills", "Bills (Flexible)", "Food", "General"];
    assert_eq!(category_names(&usual), expected);
    let mut inside = usual.categories.iter();
    assert!(inside.all(|category| category.group_id == usual.id && !category.hidden));
    let saving = group(&client, "Investments and Savings").await;
    assert_eq!(category_names(&saving), ["Savings"]);
    let income = group(&client, "Income").await;
    assert!(income.is_income);
    assert_eq!(category_names(&income), ["Income", "Starting Balances"]);

    // A read-only key reads the same; nobody reads nothing.
    let reader = household.key("ada", true).await;
    assert_eq!(reader.category_groups().await.unwrap(), groups);
    let nobody = household.anonymous().category_groups().await;
    assert_eq!(nobody.unwrap_err(), BackendError::Unauthenticated);
}

#[tokio::test]
async fn contract_create_category_group_answers_what_category_groups_then_lists() {
    let (_household, client, _budget) = Household::with_budget().await;
    let made = client.create_category_group(group_named("  Travel "));
    let made = made.await.unwrap();
    let expected = CategoryGroup {
        id: made.id.clone(),
        name: "Travel".to_owned(),
        is_income: false,
        hidden: false,
        categories: Vec::new(),
    };
    assert_eq!(made, expected);
    assert_eq!(group(&client, "Travel").await, made);
    assert_eq!(client.category_groups().await.unwrap().len(), 4);
}

#[tokio::test]
async fn contract_create_category_group_refuses_a_taken_name_and_a_blank_one() {
    let (household, client, _budget) = Household::with_budget().await;
    let taken = client.create_category_group(group_named("usual expenses"));
    let taken = taken.await.unwrap_err();
    assert!(matches!(taken, BackendError::Conflict(_)), "{taken:?}");
    let blank = client.create_category_group(group_named("   "));
    let blank = blank.await.unwrap_err();
    assert!(matches!(blank, BackendError::Invalid(_)), "{blank:?}");
    let reader = household.key("ada", true).await;
    let refused = reader.create_category_group(group_named("Travel")).await;
    assert_eq!(refused.unwrap_err(), BackendError::Forbidden);
    assert_eq!(client.category_groups().await.unwrap().len(), 3);
}

#[tokio::test]
async fn contract_create_category_answers_what_its_group_then_lists() {
    let (_household, client, _budget) = Household::with_budget().await;
    let travel = client.create_category_group(group_named("Travel"));
    let travel = travel.await.unwrap();
    let made = client.create_category(category_in(&travel.id, " Flights "));
    let made = made.await.unwrap();
    let expected = Category {
        id: made.id.clone(),
        group_id: travel.id.clone(),
        name: "Flights".to_owned(),
        hidden: false,
    };
    assert_eq!(made, expected);
    assert_eq!(group(&client, "Travel").await.categories, vec![made]);
}

#[tokio::test]
async fn contract_create_category_refuses_a_taken_name_an_unknown_group_and_a_blank_name() {
    let (household, client, _budget) = Household::with_budget().await;
    let usual = group(&client, "Usual Expenses").await;
    let taken = client.create_category(category_in(&usual.id, "food"));
    let taken = taken.await.unwrap_err();
    assert!(matches!(taken, BackendError::Conflict(_)), "{taken:?}");
    let orphan = client.create_category(category_in(UNKNOWN, "Trains"));
    assert_eq!(orphan.await.unwrap_err(), BackendError::NotFound);
    let blank = client.create_category(category_in(&usual.id, "  "));
    let blank = blank.await.unwrap_err();
    assert!(matches!(blank, BackendError::Invalid(_)), "{blank:?}");
    let reader = household.key("ada", true).await;
    let refused = reader.create_category(category_in(&usual.id, "Trains"));
    assert_eq!(refused.await.unwrap_err(), BackendError::Forbidden);
    assert_eq!(group(&client, "Usual Expenses").await, usual);
}

#[tokio::test]
async fn contract_update_category_group_renames_and_hides() {
    let (household, client, _budget) = Household::with_budget().await;
    let (travel, _) = eating_out(&client, &["Dining"]).await;

    let patch = GroupPatch {
        name: Some("Trips".to_owned()),
        hidden: Some(true),
    };
    client
        .update_category_group(&travel.id, patch)
        .await
        .unwrap();
    let row = group(&client, "Trips").await;
    assert_eq!(row.id, travel.id);
    assert!(row.hidden);
    // A field left out stays as it is.
    let patch = GroupPatch {
        hidden: Some(false),
        ..GroupPatch::default()
    };
    client
        .update_category_group(&travel.id, patch)
        .await
        .unwrap();
    let row = group(&client, "Trips").await;
    assert!(!row.hidden);
    assert_eq!(category_names(&row), ["Dining"]);

    let patch = GroupPatch {
        hidden: Some(true),
        ..GroupPatch::default()
    };
    let unknown = client.update_category_group(UNKNOWN, patch.clone()).await;
    assert_eq!(unknown.unwrap_err(), BackendError::NotFound);
    let reader = household.key("ada", true).await;
    let refused = reader.update_category_group(&travel.id, patch).await;
    assert_eq!(refused.unwrap_err(), BackendError::Forbidden);
    let blank = GroupPatch {
        name: Some(String::new()),
        ..GroupPatch::default()
    };
    let blank = client.update_category_group(&travel.id, blank).await;
    let blank = blank.unwrap_err();
    assert!(matches!(blank, BackendError::Invalid(_)), "{blank:?}");
}

#[tokio::test]
async fn contract_update_category_renames_and_hides() {
    let (household, client, _budget) = Household::with_budget().await;
    let (eating, inside) = eating_out(&client, &["Dining"]).await;
    let dining = &inside[0];

    let patch = CategoryPatch {
        name: Some("Restaurants".to_owned()),
        hidden: Some(true),
    };
    client.update_category(&dining.id, patch).await.unwrap();
    let expected = Category {
        id: dining.id.clone(),
        group_id: eating.id.clone(),
        name: "Restaurants".to_owned(),
        hidden: true,
    };
    assert_eq!(
        group(&client, "Eating Out").await.categories,
        vec![expected]
    );

    let patch = CategoryPatch {
        hidden: Some(false),
        ..CategoryPatch::default()
    };
    let unknown = client.update_category(UNKNOWN, patch.clone()).await;
    assert_eq!(unknown.unwrap_err(), BackendError::NotFound);
    let reader = household.key("ada", true).await;
    let refused = reader.update_category(&dining.id, patch).await;
    assert_eq!(refused.unwrap_err(), BackendError::Forbidden);
    let blank = CategoryPatch {
        name: Some(String::new()),
        ..CategoryPatch::default()
    };
    let blank = client.update_category(&dining.id, blank).await.unwrap_err();
    assert!(matches!(blank, BackendError::Invalid(_)), "{blank:?}");
}

#[tokio::test]
async fn contract_delete_category_hands_its_transactions_to_the_one_named() {
    let (_household, client, _budget) = Household::with_budget().await;
    let checking = account(&client, "Checking", 0).await;
    let (_, inside) = eating_out(&client, &["Dining", "Snacks", "Treats"]).await;
    let (dining, snacks, treats) = (&inside[0], &inside[1], &inside[2]);
    let day = today(&client);
    let spend = entry(
        day,
        &checking.id,
        "Lantern Cafe",
        Some(snacks.id.as_str()),
        -700,
    );
    let first = client.create_transaction(spend).await.unwrap();
    let spend = entry(
        day,
        &checking.id,
        "Lantern Cafe",
        Some(treats.id.as_str()),
        -300,
    );
    let second = client.create_transaction(spend).await.unwrap();

    let moved = client.delete_category(&snacks.id, Some(dining.id.as_str()));
    moved.await.unwrap();
    let rows = ledger(&client).await;
    let row = rows.iter().find(|row| row.id == first.id).unwrap();
    assert_eq!(row.category_id.as_deref(), Some(dining.id.as_str()));
    assert_eq!(row.category_name.as_deref(), Some("Dining"));
    assert!(!row.needs_category);

    // Without a target its transactions are left without a category.
    client.delete_category(&treats.id, None).await.unwrap();
    let rows = ledger(&client).await;
    let row = rows.iter().find(|row| row.id == second.id).unwrap();
    assert_eq!(row.category_id, None);
    assert!(row.needs_category);
    let left = group(&client, "Eating Out").await;
    assert_eq!(left.categories, vec![dining.clone()]);
}

#[tokio::test]
async fn contract_delete_category_refuses_a_target_that_cannot_take_it() {
    let (household, client, _budget) = Household::with_budget().await;
    let (_, inside) = eating_out(&client, &["Dining", "Snacks"]).await;
    let snacks = &inside[1];
    let income = category_id(&client, "Income").await;

    let other_kind = client.delete_category(&snacks.id, Some(income.as_str()));
    let other_kind = other_kind.await.unwrap_err();
    assert!(
        matches!(other_kind, BackendError::Invalid(_)),
        "{other_kind:?}"
    );
    let itself = client.delete_category(&snacks.id, Some(snacks.id.as_str()));
    let itself = itself.await.unwrap_err();
    assert!(matches!(itself, BackendError::Invalid(_)), "{itself:?}");
    let nowhere = client.delete_category(&snacks.id, Some(UNKNOWN)).await;
    assert_eq!(nowhere.unwrap_err(), BackendError::NotFound);
    let unknown = client.delete_category(UNKNOWN, None).await;
    assert_eq!(unknown.unwrap_err(), BackendError::NotFound);
    let reader = household.key("ada", true).await;
    let refused = reader.delete_category(&snacks.id, None).await;
    assert_eq!(refused.unwrap_err(), BackendError::Forbidden);
    let untouched = group(&client, "Eating Out").await;
    assert_eq!(category_names(&untouched), ["Dining", "Snacks"]);

    client.delete_category(&snacks.id, None).await.unwrap();
    let gone = client.delete_category(&snacks.id, None).await;
    assert_eq!(gone.unwrap_err(), BackendError::NotFound);
}

#[tokio::test]
async fn contract_delete_category_group_takes_its_categories_with_it() {
    let (_household, client, _budget) = Household::with_budget().await;
    let checking = account(&client, "Checking", 0).await;
    let (eating, inside) = eating_out(&client, &["Dining"]).await;
    let dining = &inside[0];
    let spend = entry(
        today(&client),
        &checking.id,
        "Lantern Cafe",
        Some(dining.id.as_str()),
        -700,
    );
    let spent = client.create_transaction(spend).await.unwrap();
    let food = category_id(&client, "Food").await;

    let deleted = client.delete_category_group(&eating.id, Some(food.as_str()));
    deleted.await.unwrap();
    let groups = client.category_groups().await.unwrap();
    assert_eq!(groups.len(), 3);
    assert!(groups.iter().all(|group| group.id != eating.id));
    let rows = ledger(&client).await;
    let row = rows.iter().find(|row| row.id == spent.id).unwrap();
    assert_eq!(row.category_name.as_deref(), Some("Food"));

    // Without a target the group's categories are simply gone.
    let (again, _) = eating_out(&client, &["Dining"]).await;
    client.delete_category_group(&again.id, None).await.unwrap();
    assert_eq!(client.category_groups().await.unwrap().len(), 3);
}

#[tokio::test]
async fn contract_delete_category_group_refuses_the_income_group_and_a_target_inside() {
    let (household, client, _budget) = Household::with_budget().await;
    let (eating, inside) = eating_out(&client, &["Dining"]).await;
    let income = group(&client, "Income").await;

    let kept = client.delete_category_group(&income.id, None).await;
    let kept = kept.unwrap_err();
    assert!(matches!(kept, BackendError::Invalid(_)), "{kept:?}");
    let within = client.delete_category_group(&eating.id, Some(inside[0].id.as_str()));
    let within = within.await.unwrap_err();
    assert!(matches!(within, BackendError::Invalid(_)), "{within:?}");
    let nowhere = client.delete_category_group(&eating.id, Some(UNKNOWN));
    assert_eq!(nowhere.await.unwrap_err(), BackendError::NotFound);
    let unknown = client.delete_category_group(UNKNOWN, None).await;
    assert_eq!(unknown.unwrap_err(), BackendError::NotFound);
    let reader = household.key("ada", true).await;
    let refused = reader.delete_category_group(&eating.id, None).await;
    assert_eq!(refused.unwrap_err(), BackendError::Forbidden);
    assert_eq!(client.category_groups().await.unwrap().len(), 4);
}
