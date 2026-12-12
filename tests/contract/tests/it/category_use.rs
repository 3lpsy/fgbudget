//! CategoryApi and TransactionApi as the Categories page uses them: a category's and a
//! group's place, how much each category is used, its history, its top payees and the
//! summary of a filtered list.

use crate::common::{
    UNKNOWN, account, category_id, days_ago, entry, group, ledger, listed, this_month, today,
};
use fgbudget_contract::{Client, Household};
use fgbudget_webui_model::{
    BackendError, CategoryApi, CategoryGroup, CategoryInput, CategoryMove, Date, GroupInput,
    GroupMove, MonthApi, MonthCategoryPatch, PlanPoint, TransactionApi, TransactionQuery,
    TransactionSummary,
};

fn ids(group: &CategoryGroup) -> Vec<String> {
    let categories = group.categories.iter();
    categories.map(|category| category.id.clone()).collect()
}

fn place(group_id: &str, before_id: Option<&str>) -> CategoryMove {
    CategoryMove {
        group_id: group_id.to_owned(),
        before_id: before_id.map(str::to_owned),
    }
}

fn before(id: Option<&str>) -> GroupMove {
    GroupMove {
        before_id: id.map(str::to_owned),
    }
}

/// A group named Eating Out with three categories, as the server lists it.
async fn eating_out(client: &Client) -> CategoryGroup {
    let input = GroupInput {
        name: "Eating Out".to_owned(),
    };
    let made = client.create_category_group(input).await.unwrap();
    for name in ["Snacks", "Treats", "Dining"] {
        let input = CategoryInput {
            group_id: made.id.clone(),
            name: name.to_owned(),
        };
        client.create_category(input).await.unwrap();
    }
    group(client, "Eating Out").await
}

async fn expense_groups(client: &Client) -> Vec<String> {
    let groups = client.category_groups().await.unwrap();
    let expense = groups.into_iter().filter(|group| !group.is_income);
    expense.map(|group| group.id).collect()
}

#[tokio::test]
async fn contract_move_category_goes_before_another_or_last_and_into_another_group() {
    let (household, client, _budget) = Household::with_budget().await;
    let made = eating_out(&client).await;
    let at = ids(&made);
    let (first, middle, last) = (at[0].clone(), at[1].clone(), at[2].clone());

    let moved = client.move_category(&last, place(&made.id, Some(first.as_str())));
    moved.await.unwrap();
    let expected = [last.clone(), first.clone(), middle.clone()];
    assert_eq!(ids(&group(&client, "Eating Out").await), expected);
    client
        .move_category(&last, place(&made.id, None))
        .await
        .unwrap();
    let expected = [first.clone(), middle.clone(), last.clone()];
    assert_eq!(ids(&group(&client, "Eating Out").await), expected);

    let usual = group(&client, "Usual Expenses").await;
    client
        .move_category(&last, place(&usual.id, None))
        .await
        .unwrap();
    let grown = group(&client, "Usual Expenses").await;
    assert_eq!(grown.categories.len(), usual.categories.len() + 1);
    let arrived = grown.categories.last().unwrap();
    assert_eq!(
        (arrived.id.as_str(), arrived.group_id.as_str()),
        (last.as_str(), usual.id.as_str())
    );
    assert_eq!(
        ids(&group(&client, "Eating Out").await),
        [first.clone(), middle.clone()]
    );

    let income = group(&client, "Income").await;
    let other_kind = client.move_category(&first, place(&income.id, None)).await;
    assert!(
        matches!(other_kind, Err(BackendError::Invalid(_))),
        "{other_kind:?}"
    );
    let stranger = client
        .move_category(&first, place(&made.id, Some(last.as_str())))
        .await;
    assert!(
        matches!(stranger, Err(BackendError::Invalid(_))),
        "{stranger:?}"
    );
    let nothing = client.move_category(UNKNOWN, place(&made.id, None)).await;
    assert_eq!(nothing, Err(BackendError::NotFound));
    let nowhere = client.move_category(&first, place(UNKNOWN, None)).await;
    assert_eq!(nowhere, Err(BackendError::NotFound));
    let reader = household.key("ada", true).await;
    let refused = reader.move_category(&first, place(&made.id, None)).await;
    assert_eq!(refused, Err(BackendError::Forbidden));
    assert_eq!(ids(&group(&client, "Eating Out").await), [first, middle]);
}

#[tokio::test]
async fn contract_move_category_group_goes_before_another_or_last_among_expense_groups() {
    let (household, client, _budget) = Household::with_budget().await;
    eating_out(&client).await;
    let at = expense_groups(&client).await;
    assert_eq!(at.len(), 3);
    let (first, middle, last) = (at[0].clone(), at[1].clone(), at[2].clone());

    let moved = client.move_category_group(&last, before(Some(first.as_str())));
    moved.await.unwrap();
    let expected = [last.clone(), first.clone(), middle.clone()];
    assert_eq!(expense_groups(&client).await, expected);
    client
        .move_category_group(&last, before(None))
        .await
        .unwrap();
    let expected = [first.clone(), middle.clone(), last.clone()];
    assert_eq!(expense_groups(&client).await, expected);

    let income = group(&client, "Income").await;
    let fixed = client.move_category_group(&income.id, before(None)).await;
    assert!(matches!(fixed, Err(BackendError::Invalid(_))), "{fixed:?}");
    let onto = client
        .move_category_group(&first, before(Some(income.id.as_str())))
        .await;
    assert!(matches!(onto, Err(BackendError::Invalid(_))), "{onto:?}");
    let itself = client
        .move_category_group(&first, before(Some(first.as_str())))
        .await;
    assert!(
        matches!(itself, Err(BackendError::Invalid(_))),
        "{itself:?}"
    );
    let nothing = client.move_category_group(UNKNOWN, before(None)).await;
    assert_eq!(nothing, Err(BackendError::NotFound));
    let reader = household.key("ada", true).await;
    let refused = reader.move_category_group(&first, before(None)).await;
    assert_eq!(refused, Err(BackendError::Forbidden));
    assert_eq!(expense_groups(&client).await, [first, middle, last]);
}

#[tokio::test]
async fn contract_category_usage_counts_each_categorys_transactions_in_the_month_and_in_all() {
    let (household, client, _budget) = Household::with_budget().await;
    let this = this_month(&client);
    let last = this.previous();
    let checking = account(&client, "Checking", 0).await;
    let food = category_id(&client, "Food").await;
    let earlier = Date::new(last.year(), last.month(), 1).unwrap();
    for (day, amount) in [
        (today(&client), -700),
        (today(&client), -300),
        (earlier, -1200),
    ] {
        let spend = entry(
            day,
            &checking.id,
            "Fernhill Market",
            Some(food.as_str()),
            amount,
        );
        client.create_transaction(spend).await.unwrap();
    }

    let usage = client.category_usage(this).await.unwrap();
    assert_eq!(usage.month, this);
    let groups = client.category_groups().await.unwrap();
    let every: Vec<String> = groups.iter().flat_map(ids).collect();
    let counted: Vec<String> = usage
        .categories
        .iter()
        .map(|used| used.category_id.clone())
        .collect();
    assert_eq!(counted, every);
    let used = usage.of(&food).unwrap();
    assert_eq!(
        (used.month_count, used.total_count, used.declared),
        (2, 3, false)
    );
    let bills = category_id(&client, "Bills").await;
    let unused = usage.of(&bills).unwrap();
    assert_eq!((unused.month_count, unused.total_count), (0, 0));
    // No declared directory is configured, so nothing is marked.
    assert!(usage.declared_group_ids.is_empty());
    assert!(usage.categories.iter().all(|used| !used.declared));
    let before = client.category_usage(last).await.unwrap();
    assert_eq!(before.of(&food).map(|used| used.month_count), Some(1));

    let reader = household.key("ada", true).await;
    assert_eq!(reader.category_usage(this).await.unwrap(), usage);
    let nobody = household.anonymous().category_usage(this).await;
    assert_eq!(nobody.unwrap_err(), BackendError::Unauthenticated);
}

#[tokio::test]
async fn contract_category_history_is_budgeted_against_spent_month_by_month() {
    let (_household, client, _budget) = Household::with_budget().await;
    let this = this_month(&client);
    let last = this.previous();
    let checking = account(&client, "Checking", 0).await;
    let food = category_id(&client, "Food").await;
    let income = category_id(&client, "Income").await;
    let earlier = Date::new(last.year(), last.month(), 1).unwrap();
    let spend = entry(
        earlier,
        &checking.id,
        "Fernhill Market",
        Some(food.as_str()),
        -1200,
    );
    client.create_transaction(spend).await.unwrap();
    let pay = entry(
        today(&client),
        &checking.id,
        "Larkspur Works",
        Some(income.as_str()),
        300_000,
    );
    client.create_transaction(pay).await.unwrap();
    let patch = MonthCategoryPatch {
        budgeted: Some(5000),
        ..MonthCategoryPatch::default()
    };
    client
        .update_month_category(this, &food, patch)
        .await
        .unwrap();

    let history = client.category_history(&food, last, this).await.unwrap();
    let point = |month, budgeted, spent| PlanPoint {
        month,
        budgeted,
        spent,
    };
    assert_eq!(history, vec![point(last, 0, 1200), point(this, 5000, 0)]);
    let received = client.category_history(&income, this, this).await.unwrap();
    assert_eq!(received, vec![point(this, 0, 300_000)]);

    let backwards = client.category_history(&food, this, last).await;
    assert!(
        matches!(backwards, Err(BackendError::Invalid(_))),
        "{backwards:?}"
    );
    let nothing = client.category_history(UNKNOWN, last, this).await;
    assert_eq!(nothing, Err(BackendError::NotFound));
}

#[tokio::test]
async fn contract_category_top_payees_and_the_summary_agree_with_the_filtered_list() {
    let (_household, client, _budget) = Household::with_budget().await;
    let checking = account(&client, "Checking", 0).await;
    let food = category_id(&client, "Food").await;
    let day = today(&client);
    for (payee, amount) in [
        ("Fernhill Market", -1200),
        ("Lantern Cafe", -500),
        ("Fernhill Market", -800),
    ] {
        let spend = entry(day, &checking.id, payee, Some(food.as_str()), amount);
        client.create_transaction(spend).await.unwrap();
    }
    let elsewhere = entry(day, &checking.id, "Fernhill Market", None, -4000);
    client.create_transaction(elsewhere).await.unwrap();

    let top = client.category_top_payees(&food, None, None).await.unwrap();
    let seen: Vec<(&str, u32, i64)> = top
        .iter()
        .map(|payee| (payee.payee_name.as_str(), payee.count, payee.amount))
        .collect();
    assert_eq!(
        seen,
        [("Fernhill Market", 2, -2000), ("Lantern Cafe", 1, -500)]
    );
    let market = top[0].payee_id.clone().unwrap();
    let ranged = client.category_top_payees(&food, Some(days_ago(&client, 1)), Some(day));
    assert_eq!(ranged.await.unwrap(), top);
    let past = client.category_top_payees(&food, None, Some(days_ago(&client, 1)));
    assert_eq!(past.await.unwrap(), Vec::new());
    let nothing = client.category_top_payees(UNKNOWN, None, None).await;
    assert_eq!(nothing, Err(BackendError::NotFound));

    let in_food = TransactionQuery {
        category_id: Some(food.clone()),
        ..TransactionQuery::default()
    };
    let summary = client.transaction_summary(in_food.clone()).await.unwrap();
    assert_eq!(
        summary,
        TransactionSummary {
            count: 3,
            amount: -2500
        }
    );
    assert_eq!(listed(&client, in_food.clone()).await.len(), 3);
    let from_market = TransactionQuery {
        payee_id: Some(market.clone()),
        ..in_food
    };
    let summary = client
        .transaction_summary(from_market.clone())
        .await
        .unwrap();
    assert_eq!(
        summary,
        TransactionSummary {
            count: 2,
            amount: -2000
        }
    );
    let rows = listed(&client, from_market).await;
    assert_eq!(rows.len(), 2);
    assert!(
        rows.iter()
            .all(|row| row.payee_id.as_deref() == Some(market.as_str()))
    );
    let whole = client
        .transaction_summary(TransactionQuery::default())
        .await
        .unwrap();
    assert_eq!(whole.count, ledger(&client).await.len() as u64);
    assert_eq!(whole.amount, -6500);
}
