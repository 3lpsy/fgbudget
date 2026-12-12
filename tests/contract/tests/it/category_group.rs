//! CategoryApi and TransactionApi as a category group's page uses them: the group's history
//! and the list and summary narrowed to its categories.

use crate::common;
use crate::common::{UNKNOWN, account, entry, group, listed, this_month, today};
use fgbudget_contract::{Client, Household};
use fgbudget_webui_model::{
    BackendError, CategoryApi, CategoryGroup, CategoryInput, Date, GroupInput, MonthApi,
    MonthCategoryPatch, PlanPoint, SplitInput, TransactionApi, TransactionQuery,
    TransactionSummary,
};

/// A group named Outings with Dining and Fuel, as the server lists it.
async fn outings(client: &Client) -> CategoryGroup {
    let input = GroupInput {
        name: "Outings".to_owned(),
    };
    let made = client.create_category_group(input).await.unwrap();
    for name in ["Dining", "Fuel"] {
        let input = CategoryInput {
            group_id: made.id.clone(),
            name: name.to_owned(),
        };
        client.create_category(input).await.unwrap();
    }
    group(client, "Outings").await
}

fn of_group(id: &str) -> TransactionQuery {
    TransactionQuery {
        category_group_id: Some(id.to_owned()),
        ..TransactionQuery::default()
    }
}

#[tokio::test]
async fn contract_category_group_history_is_the_sum_of_its_categories_histories() {
    let (_household, client, _budget) = Household::with_budget().await;
    let this = this_month(&client);
    let last = this.previous();
    let checking = account(&client, "Checking", 0).await;
    let made = outings(&client).await;
    let (dining, fuel) = (made.categories[0].id.clone(), made.categories[1].id.clone());
    let earlier = Date::new(last.year(), last.month(), 1).unwrap();
    let spends = [
        (earlier, dining.as_str(), -1200),
        (earlier, fuel.as_str(), -3000),
        (today(&client), dining.as_str(), -700),
    ];
    for (date, category, amount) in spends {
        let spend = entry(
            date,
            &checking.id,
            "Fernhill Market",
            Some(category),
            amount,
        );
        client.create_transaction(spend).await.unwrap();
    }
    for (category, budgeted) in [(&dining, 5000), (&fuel, 4000)] {
        let patch = MonthCategoryPatch {
            budgeted: Some(budgeted),
            ..MonthCategoryPatch::default()
        };
        let saved = client.update_month_category(this, category, patch);
        saved.await.unwrap();
    }

    let history = client.category_group_history(&made.id, last, this);
    let history = history.await.unwrap();
    let point = |month, budgeted, spent| PlanPoint {
        month,
        budgeted,
        spent,
    };
    assert_eq!(history, vec![point(last, 0, 4200), point(this, 9000, 700)]);
    let mut summed = vec![point(last, 0, 0), point(this, 0, 0)];
    for category in [&dining, &fuel] {
        let one = client.category_history(category, last, this).await.unwrap();
        for (sum, point) in summed.iter_mut().zip(one) {
            assert_eq!(sum.month, point.month);
            sum.budgeted += point.budgeted;
            sum.spent += point.spent;
        }
    }
    assert_eq!(history, summed);

    let backwards = client.category_group_history(&made.id, this, last).await;
    assert!(
        matches!(backwards, Err(BackendError::Invalid(_))),
        "{backwards:?}"
    );
    let nothing = client.category_group_history(UNKNOWN, last, this).await;
    assert_eq!(nothing, Err(BackendError::NotFound));
    // A category's id names no group.
    let category = client.category_group_history(&dining, last, this).await;
    assert_eq!(category, Err(BackendError::NotFound));
}

#[tokio::test]
async fn contract_category_group_filter_lists_its_categories_and_the_summary_agrees() {
    let (_household, client, _budget) = Household::with_budget().await;
    let checking = account(&client, "Checking", 0).await;
    let made = outings(&client).await;
    let (dining, fuel) = (made.categories[0].id.clone(), made.categories[1].id.clone());
    let food = common::category_id(&client, "Food").await;
    let day = today(&client);
    for (category, amount) in [(&dining, -1200), (&fuel, -2500), (&food, -4000)] {
        let spend = entry(
            day,
            &checking.id,
            "Fernhill Market",
            Some(category.as_str()),
            amount,
        );
        client.create_transaction(spend).await.unwrap();
    }
    // A split with one part in the group and one outside it.
    let part = |category: &String, amount| SplitInput {
        category_id: Some(category.clone()),
        amount,
        notes: String::new(),
    };
    let mut split = entry(day, &checking.id, "Lantern Cafe", None, -1000);
    split.splits = vec![part(&dining, -700), part(&food, -300)];
    let split = client.create_transaction(split).await.unwrap();

    let rows = listed(&client, of_group(&made.id)).await;
    assert_eq!(rows.len(), 3);
    assert!(rows.iter().any(|row| row.id == split.id && row.is_split()));
    let summary = client.transaction_summary(of_group(&made.id)).await;
    let expected = TransactionSummary {
        count: 3,
        amount: -4400,
    };
    assert_eq!(summary.unwrap(), expected);

    // The group's summary is its categories' added up; the split is listed once for both.
    let mut amount = 0;
    for category in [&dining, &fuel] {
        let query = TransactionQuery {
            category_id: Some(category.clone()),
            ..TransactionQuery::default()
        };
        amount += client.transaction_summary(query).await.unwrap().amount;
    }
    assert_eq!(amount, expected.amount);
    let both = TransactionQuery {
        category_id: Some(dining.clone()),
        ..of_group(&made.id)
    };
    let narrowed = client.transaction_summary(both.clone()).await.unwrap();
    let expected = TransactionSummary {
        count: 2,
        amount: -1900,
    };
    assert_eq!(narrowed, expected);
    assert_eq!(listed(&client, both).await.len(), 2);

    // An unknown group lists nothing, as an unknown category does.
    assert!(listed(&client, of_group(UNKNOWN)).await.is_empty());
    let nothing = client.transaction_summary(of_group(UNKNOWN)).await;
    assert_eq!(nothing.unwrap(), TransactionSummary::default());
}
