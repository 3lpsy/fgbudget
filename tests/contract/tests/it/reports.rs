//! ReportApi: spending by category and the plan against it, over a range of months.

use crate::common::{account, category_id, entry, this_month};
use fgbudget_contract::Household;
use fgbudget_webui_model::{
    BackendError, CategorySeries, Date, MonthApi, MonthCategoryPatch, PlanPoint, ReportApi,
    TransactionApi, TransactionQuery,
};

#[tokio::test]
async fn contract_spending_report_counts_what_was_spent_in_each_month() {
    let (household, client, _budget) = Household::with_budget().await;
    let this = this_month(&client);
    let last = this.previous();
    let checking = account(&client, "Checking", 0).await;
    let food = category_id(&client, "Food").await;
    // The first of last month: a day every month has.
    let day = Date::new(last.year(), last.month(), 1).unwrap();
    let spend = entry(
        day,
        &checking.id,
        "Fernhill Market",
        Some(food.as_str()),
        -1200,
    );
    client.create_transaction(spend).await.unwrap();
    let patch = MonthCategoryPatch {
        budgeted: Some(5000),
        ..MonthCategoryPatch::default()
    };
    client
        .update_month_category(this, &food, patch)
        .await
        .unwrap();

    let report = client.spending_report(last, this).await.unwrap();
    assert_eq!(report.months, vec![last, this]);
    let expected = CategorySeries {
        category_id: food.clone(),
        category_name: "Food".to_owned(),
        group_name: "Usual Expenses".to_owned(),
        spent: vec![1200, 0],
        pseudo: false,
    };
    assert_eq!(report.categories, vec![expected]);
    let plan = vec![
        PlanPoint {
            month: last,
            budgeted: 0,
            spent: 1200,
        },
        PlanPoint {
            month: this,
            budgeted: 5000,
            spent: 0,
        },
    ];
    assert_eq!(report.plan, plan);

    // One month is a report too, and a read-only key reads it.
    let reader = household.key("ada", true).await;
    let one = reader.spending_report(last, last).await.unwrap();
    assert_eq!(one.months, vec![last]);
    assert_eq!(one.categories[0].spent, vec![1200]);
    assert_eq!(one.plan.len(), 1);
}

#[tokio::test]
async fn contract_spending_report_of_a_budget_nothing_was_spent_in_has_no_categories() {
    let (_household, client, _budget) = Household::with_budget().await;
    let this = this_month(&client);
    let report = client.spending_report(this.previous(), this).await.unwrap();
    assert_eq!(report.months, vec![this.previous(), this]);
    assert_eq!(report.categories, vec![]);
    assert_eq!(report.plan.len(), 2);
    let all_empty = report
        .plan
        .iter()
        .all(|point| point.budgeted == 0 && point.spent == 0);
    assert!(all_empty, "{:?}", report.plan);
}

#[tokio::test]
async fn contract_spending_report_covers_1_to_24_months_in_order() {
    let (household, client, _budget) = Household::with_budget().await;
    let this = this_month(&client);

    // Months before the budget began are left out, so the widest report is shorter than asked.
    let widest = client.spending_report(this.plus(-23), this).await.unwrap();
    assert!(!widest.months.is_empty() && widest.months.len() <= 24);
    assert_eq!(widest.months.last(), Some(&this));
    assert_eq!(widest.plan.len(), widest.months.len());
    let before = client.spending_report(this.plus(-30), this.plus(-20));
    assert_eq!(before.await.unwrap().months, vec![]);
    let too_wide = client.spending_report(this.plus(-24), this).await;
    let too_wide = too_wide.unwrap_err();
    assert!(matches!(too_wide, BackendError::Invalid(_)), "{too_wide:?}");
    let backwards = client.spending_report(this, this.previous()).await;
    let backwards = backwards.unwrap_err();
    assert!(
        matches!(backwards, BackendError::Invalid(_)),
        "{backwards:?}"
    );
    let nobody = household.anonymous().spending_report(this, this).await;
    assert_eq!(nobody.unwrap_err(), BackendError::Unauthenticated);
}

#[tokio::test]
async fn contract_spending_without_a_category_is_the_pseudo_category_of_month_and_report() {
    let (_household, client, _budget) = Household::with_budget().await;
    let this = this_month(&client);
    let checking = account(&client, "Checking", 0).await;
    let day = Date::new(this.year(), this.month(), 1).unwrap();
    let open = entry(day, &checking.id, "Fernhill Market", None, -1200);
    client.create_transaction(open).await.unwrap();

    let month = client.budget_month(this).await.unwrap();
    let unfiled = &month.uncategorized;
    assert_eq!(unfiled.id, "fgbudget:uncategorized");
    assert!(unfiled.pseudo && unfiled.is_shown());
    assert_eq!(
        (unfiled.spent, unfiled.count, unfiled.received),
        (-1200, 1, 0)
    );
    assert_eq!(month.summary.total_spent, -1200);
    assert_eq!(month.summary.to_budget, 0);

    let report = client.spending_report(this, this).await.unwrap();
    let series = report.uncategorized().unwrap();
    assert_eq!(series.spent, vec![1200]);
    assert_eq!(
        (series.category_id.as_str(), series.group_name.as_str()),
        (unfiled.id.as_str(), "")
    );
    assert_eq!(report.plan[0].spent, 1200);
    // The list behind it, for the same month.
    let query = TransactionQuery {
        uncategorized: true,
        from: Some(day),
        to: Some(Date::last_of(this)),
        ..TransactionQuery::default()
    };
    let summary = client.transaction_summary(query).await.unwrap();
    assert_eq!((summary.count, summary.amount), (1, -1200));
}
