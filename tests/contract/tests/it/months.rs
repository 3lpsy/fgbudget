//! MonthApi: a month of the budget, what is budgeted and moved within it, its hold and the
//! savings goal.

use crate::common::{UNKNOWN, account, category_id, entry, group, this_month, today};
use fgbudget_contract::{Client, Household};
use fgbudget_webui_model::{
    BackendError, ExpenseCategory, HoldInput, Month, MonthApi, MonthCategoryPatch, MonthSummary,
    MoveMoney, SavingsGoal, SavingsGoalInput, TransactionApi,
};

fn budgeted(amount: i64) -> MonthCategoryPatch {
    MonthCategoryPatch {
        budgeted: Some(amount),
        ..MonthCategoryPatch::default()
    }
}

fn moving(from: Option<&str>, to: Option<&str>, amount: i64) -> MoveMoney {
    MoveMoney {
        from_category_id: from.map(str::to_owned),
        to_category_id: to.map(str::to_owned),
        amount,
    }
}

fn goal(group_id: &str, target: i64) -> Option<SavingsGoalInput> {
    Some(SavingsGoalInput {
        group_id: group_id.to_owned(),
        target,
    })
}

/// The row of a category in a month, by its name.
async fn row(client: &Client, month: Month, name: &str) -> ExpenseCategory {
    let view = client.budget_month(month).await.unwrap();
    let mut categories = view.groups.into_iter().flat_map(|group| group.categories);
    categories.find(|category| category.name == name).unwrap()
}

/// What the month holds and what it has left to budget.
async fn held_and_left(client: &Client, month: Month) -> (i64, i64) {
    let summary = client.budget_month(month).await.unwrap().summary;
    (summary.held, summary.to_budget)
}

/// An on-budget account that was paid 500.00 today.
async fn paid(client: &Client) {
    let checking = account(client, "Checking", 0).await;
    let income = category_id(client, "Income").await;
    let mut pay = entry(
        today(client),
        &checking.id,
        "Brightwater Mill",
        Some(income.as_str()),
        50_000,
    );
    pay.cleared = true;
    client.create_transaction(pay).await.unwrap();
}

#[tokio::test]
async fn contract_budget_month_of_a_new_budget_is_its_groups_with_nothing_in_them() {
    let (household, client, _budget) = Household::with_budget().await;
    let month = this_month(&client);
    let view = client.budget_month(month).await.unwrap();
    assert_eq!(view.month, month);
    assert_eq!(view.summary, MonthSummary::default());
    assert_eq!(view.goal, None);

    let income = group(&client, "Income").await;
    assert_eq!(view.income.id, income.id);
    assert_eq!(view.income.name, "Income");
    assert_eq!(view.income.received, 0);
    let mut names: Vec<&str> = view
        .income
        .categories
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["Income", "Starting Balances"]);
    let mut names: Vec<&str> = view
        .groups
        .iter()
        .map(|group| group.name.as_str())
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["Investments and Savings", "Usual Expenses"]);
    let usual = group(&client, "Usual Expenses").await;
    let shown = view
        .groups
        .iter()
        .find(|group| group.id == usual.id)
        .unwrap();
    assert_eq!(shown.categories.len(), 4);
    assert_eq!((shown.budgeted, shown.spent, shown.balance), (0, 0, 0));
    for category in view.groups.iter().flat_map(|group| &group.categories) {
        let expected = ExpenseCategory {
            id: category.id.clone(),
            name: category.name.clone(),
            hidden: false,
            budgeted: 0,
            spent: 0,
            balance: 0,
            carryover: false,
            previous_spent: 0,
            average_spent: 0,
        };
        assert_eq!(*category, expected);
    }

    let reader = household.key("ada", true).await;
    assert_eq!(reader.budget_month(month).await.unwrap(), view);
    let nobody = household.anonymous().budget_month(month).await;
    assert_eq!(nobody.unwrap_err(), BackendError::Unauthenticated);
}

#[tokio::test]
async fn contract_budget_month_reaches_24_months_ahead_and_no_further() {
    let (_household, client, _budget) = Household::with_budget().await;
    let month = this_month(&client);
    let last = client.budget_month(month.plus(24)).await.unwrap();
    assert_eq!(last.month, month.plus(24));
    let before = client.budget_month(month.plus(-12)).await.unwrap();
    assert_eq!(before.month, month.plus(-12));
    let far = client.budget_month(month.plus(25)).await.unwrap_err();
    assert!(matches!(far, BackendError::Invalid(_)), "{far:?}");
}

#[tokio::test]
async fn contract_update_month_category_sets_the_budgeted_amount_and_the_carryover() {
    let (_household, client, _budget) = Household::with_budget().await;
    let month = this_month(&client);
    let food = category_id(&client, "Food").await;
    let patch = MonthCategoryPatch {
        budgeted: Some(95_000),
        carryover: Some(true),
    };
    client
        .update_month_category(month, &food, patch)
        .await
        .unwrap();

    let expected = ExpenseCategory {
        id: food.clone(),
        name: "Food".to_owned(),
        hidden: false,
        budgeted: 95_000,
        spent: 0,
        balance: 95_000,
        carryover: true,
        previous_spent: 0,
        average_spent: 0,
    };
    assert_eq!(row(&client, month, "Food").await, expected);
    let view = client.budget_month(month).await.unwrap();
    assert_eq!(view.summary.total_budgeted, -95_000);
    assert_eq!(view.summary.to_budget, -95_000);
    let usual = view
        .groups
        .iter()
        .find(|group| group.name == "Usual Expenses");
    assert_eq!(usual.unwrap().budgeted, 95_000);

    // A field left out stays as it is.
    let patch = MonthCategoryPatch {
        carryover: Some(false),
        ..MonthCategoryPatch::default()
    };
    client
        .update_month_category(month, &food, patch)
        .await
        .unwrap();
    let after = row(&client, month, "Food").await;
    assert_eq!((after.budgeted, after.carryover), (95_000, false));
    client
        .update_month_category(month, &food, budgeted(0))
        .await
        .unwrap();
    let after = row(&client, month, "Food").await;
    assert_eq!((after.budgeted, after.balance), (0, 0));
}

#[tokio::test]
async fn contract_update_month_category_refuses_what_cannot_be_budgeted() {
    let (household, client, _budget) = Household::with_budget().await;
    let month = this_month(&client);
    let food = category_id(&client, "Food").await;

    let negative = client.update_month_category(month, &food, budgeted(-1));
    let negative = negative.await.unwrap_err();
    assert!(matches!(negative, BackendError::Invalid(_)), "{negative:?}");
    let unknown = client.update_month_category(month, UNKNOWN, budgeted(5));
    assert_eq!(unknown.await.unwrap_err(), BackendError::NotFound);
    let far = client.update_month_category(month.plus(25), &food, budgeted(5));
    let far = far.await.unwrap_err();
    assert!(matches!(far, BackendError::Invalid(_)), "{far:?}");
    let reader = household.key("ada", true).await;
    let refused = reader.update_month_category(month, &food, budgeted(5));
    assert_eq!(refused.await.unwrap_err(), BackendError::Forbidden);
    let nobody = household.anonymous();
    let refused = nobody.update_month_category(month, &food, budgeted(5));
    assert_eq!(refused.await.unwrap_err(), BackendError::Unauthenticated);
    assert_eq!(row(&client, month, "Food").await.budgeted, 0);
}

#[tokio::test]
async fn contract_move_money_moves_between_categories_and_the_month_to_budget() {
    let (_household, client, _budget) = Household::with_budget().await;
    let month = this_month(&client);
    let food = category_id(&client, "Food").await;
    let general = category_id(&client, "General").await;
    let (from, to) = (Some(food.as_str()), Some(general.as_str()));
    client
        .update_month_category(month, &food, budgeted(5000))
        .await
        .unwrap();

    client
        .move_money(month, moving(from, to, 2000))
        .await
        .unwrap();
    assert_eq!(row(&client, month, "Food").await.budgeted, 3000);
    assert_eq!(row(&client, month, "General").await.budgeted, 2000);
    // From to budget, and back to it.
    client
        .move_money(month, moving(None, to, 1000))
        .await
        .unwrap();
    client
        .move_money(month, moving(from, None, 500))
        .await
        .unwrap();
    assert_eq!(row(&client, month, "Food").await.budgeted, 2500);
    assert_eq!(row(&client, month, "General").await.budgeted, 3000);
    let summary = client.budget_month(month).await.unwrap().summary;
    assert_eq!(summary.total_budgeted, -5500);
}

#[tokio::test]
async fn contract_move_money_refuses_sides_that_cannot_trade() {
    let (household, client, _budget) = Household::with_budget().await;
    let month = this_month(&client);
    let food = category_id(&client, "Food").await;
    let general = category_id(&client, "General").await;
    let income = category_id(&client, "Income").await;
    let (from, to) = (Some(food.as_str()), Some(general.as_str()));

    for transfer in [
        moving(None, None, 100),
        moving(from, from, 100),
        moving(from, to, 0),
        moving(from, to, -5),
    ] {
        let refused = client.move_money(month, transfer.clone()).await;
        let refused = refused.unwrap_err();
        assert!(
            matches!(refused, BackendError::Invalid(_)),
            "{transfer:?}: {refused:?}"
        );
    }
    let nowhere = client.move_money(month, moving(from, Some(UNKNOWN), 1));
    assert_eq!(nowhere.await.unwrap_err(), BackendError::NotFound);
    // Income has no budget to move: the budget's state refuses, not the request's shape.
    let earned = client.move_money(month, moving(Some(income.as_str()), to, 1));
    let earned = earned.await.unwrap_err();
    assert!(matches!(earned, BackendError::Conflict(_)), "{earned:?}");
    let reader = household.key("ada", true).await;
    let refused = reader.move_money(month, moving(from, to, 1)).await;
    assert_eq!(refused.unwrap_err(), BackendError::Forbidden);
    assert_eq!(row(&client, month, "General").await.budgeted, 0);
}

#[tokio::test]
async fn contract_hold_for_next_month_replaces_the_hold_and_reset_hold_releases_it() {
    let (_household, client, _budget) = Household::with_budget().await;
    let month = this_month(&client);
    paid(&client).await;
    let view = client.budget_month(month).await.unwrap();
    assert_eq!(view.summary.total_income, 50_000);
    assert_eq!(view.income.received, 50_000);
    assert_eq!((view.summary.held, view.summary.to_budget), (0, 50_000));

    let hold = HoldInput { amount: 30_000 };
    client.hold_for_next_month(month, hold).await.unwrap();
    assert_eq!(held_and_left(&client, month).await, (30_000, 20_000));
    // The amount replaces what was held; it is not added to it.
    let hold = HoldInput { amount: 10_000 };
    client.hold_for_next_month(month, hold).await.unwrap();
    assert_eq!(held_and_left(&client, month).await, (10_000, 40_000));
    let hold = HoldInput { amount: 50_000 };
    client.hold_for_next_month(month, hold).await.unwrap();
    assert_eq!(held_and_left(&client, month).await, (50_000, 0));

    client.reset_hold(month).await.unwrap();
    assert_eq!(held_and_left(&client, month).await, (0, 50_000));
    // Nothing held is nothing to release.
    client.reset_hold(month).await.unwrap();
    assert_eq!(held_and_left(&client, month).await, (0, 50_000));
}

#[tokio::test]
async fn contract_hold_for_next_month_refuses_more_than_the_month_has() {
    let (household, client, _budget) = Household::with_budget().await;
    let month = this_month(&client);
    paid(&client).await;

    for amount in [50_001, 0, -5] {
        let refused = client.hold_for_next_month(month, HoldInput { amount });
        let refused = refused.await.unwrap_err();
        assert!(
            matches!(refused, BackendError::Invalid(_)),
            "{amount}: {refused:?}"
        );
    }
    let far = client.hold_for_next_month(month.plus(25), HoldInput { amount: 1 });
    let far = far.await.unwrap_err();
    assert!(matches!(far, BackendError::Invalid(_)), "{far:?}");
    let far = client.reset_hold(month.plus(25)).await.unwrap_err();
    assert!(matches!(far, BackendError::Invalid(_)), "{far:?}");

    let reader = household.key("ada", true).await;
    let refused = reader.hold_for_next_month(month, HoldInput { amount: 1 });
    assert_eq!(refused.await.unwrap_err(), BackendError::Forbidden);
    let refused = reader.reset_hold(month).await;
    assert_eq!(refused.unwrap_err(), BackendError::Forbidden);
    assert_eq!(held_and_left(&client, month).await, (0, 50_000));
}

#[tokio::test]
async fn contract_set_savings_goal_shows_in_the_month_and_none_removes_it() {
    let (_household, client, _budget) = Household::with_budget().await;
    let month = this_month(&client);
    let saving = group(&client, "Investments and Savings").await;
    let savings = category_id(&client, "Savings").await;
    client
        .update_month_category(month, &savings, budgeted(95_000))
        .await
        .unwrap();

    let set = goal(&saving.id, 100_000);
    client.set_savings_goal(set).await.unwrap();
    let expected = SavingsGoal {
        group_id: saving.id.clone(),
        target: 100_000,
        saved: 95_000,
    };
    let view = client.budget_month(month).await.unwrap();
    assert_eq!(view.goal, Some(expected));
    // One goal per budget: setting it again replaces it.
    let set = goal(&saving.id, 120_000);
    client.set_savings_goal(set).await.unwrap();
    let view = client.budget_month(month).await.unwrap();
    assert_eq!(view.goal.map(|goal| goal.target), Some(120_000));

    client.set_savings_goal(None).await.unwrap();
    assert_eq!(client.budget_month(month).await.unwrap().goal, None);
}

#[tokio::test]
async fn contract_set_savings_goal_refuses_an_unknown_group_and_a_target_of_nothing() {
    let (household, client, _budget) = Household::with_budget().await;
    let month = this_month(&client);
    let saving = group(&client, "Investments and Savings").await;
    let income = group(&client, "Income").await;

    let unknown = client.set_savings_goal(goal(UNKNOWN, 5)).await;
    assert_eq!(unknown.unwrap_err(), BackendError::NotFound);
    let nothing = client.set_savings_goal(goal(&saving.id, 0)).await;
    let nothing = nothing.unwrap_err();
    assert!(matches!(nothing, BackendError::Invalid(_)), "{nothing:?}");
    let earned = client.set_savings_goal(goal(&income.id, 5)).await;
    let earned = earned.unwrap_err();
    assert!(matches!(earned, BackendError::Invalid(_)), "{earned:?}");
    let reader = household.key("ada", true).await;
    let refused = reader.set_savings_goal(goal(&saving.id, 5)).await;
    assert_eq!(refused.unwrap_err(), BackendError::Forbidden);
    let refused = reader.set_savings_goal(None).await;
    assert_eq!(refused.unwrap_err(), BackendError::Forbidden);
    assert_eq!(client.budget_month(month).await.unwrap().goal, None);
}
