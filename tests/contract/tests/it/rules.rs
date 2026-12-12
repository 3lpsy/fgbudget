//! RuleApi: the rules that fill in transactions, made, replaced and deleted.

use crate::common::{UNKNOWN, account, category_id};
use fgbudget_contract::{Client, Household};
use fgbudget_webui_model::{
    Action, ActionField, BackendError, Condition, ConditionField, ConditionOp, Match, Payee,
    PayeeApi, PayeeInput, Rule, RuleApi, RuleInput,
};

fn when(field: ConditionField, op: ConditionOp, value: &str) -> Condition {
    Condition {
        value_to: None,
        field,
        op,
        value: value.to_owned(),
    }
}

fn then(field: ActionField, value: &str) -> Action {
    Action {
        recurring: None,
        field,
        value: value.to_owned(),
    }
}

async fn payee(client: &Client, name: &str) -> Payee {
    let input = PayeeInput {
        name: name.to_owned(),
    };
    client.create_payee(input).await.unwrap()
}

/// The rule most payees get: this payee goes in that category.
fn files(payee_id: &str, category_id: &str) -> RuleInput {
    RuleInput {
        r#match: Match::All,
        conditions: vec![when(ConditionField::Payee, ConditionOp::Is, payee_id)],
        actions: vec![then(ActionField::Category, category_id)],
    }
}

#[tokio::test]
async fn contract_create_rule_answers_it_in_words_and_rules_then_lists_it() {
    let (household, client, _budget) = Household::with_budget().await;
    assert_eq!(client.rules().await.unwrap(), vec![]);
    let cafe = payee(&client, "Lantern Cafe").await;
    let food = category_id(&client, "Food").await;
    let input = RuleInput {
        r#match: Match::Any,
        conditions: vec![
            when(ConditionField::Payee, ConditionOp::Is, &cafe.id),
            when(ConditionField::Amount, ConditionOp::LessThan, "-500"),
            when(ConditionField::Notes, ConditionOp::Contains, "coffee"),
        ],
        actions: vec![
            then(ActionField::Category, &food),
            then(ActionField::Cleared, "true"),
        ],
    };
    let made = client.create_rule(input.clone()).await.unwrap();

    let summary = "Payee is Lantern Cafe or Amount is less than -5.00 or \
                   Notes contains \u{201c}coffee\u{201d}";
    let expected = Rule {
        recurring_id: None,
        id: made.id.clone(),
        r#match: Match::Any,
        conditions: input.conditions,
        actions: input.actions,
        summary: summary.to_owned(),
        outcome: "Set category Food, Mark cleared".to_owned(),
        editable: true,
        problems: Vec::new(),
    };
    assert_eq!(made, expected);
    assert_eq!(client.rules().await.unwrap(), vec![made.clone()]);

    let reader = household.key("ada", true).await;
    assert_eq!(reader.rules().await.unwrap(), vec![made]);
    let nobody = household.anonymous().rules().await;
    assert_eq!(nobody.unwrap_err(), BackendError::Unauthenticated);
}

#[tokio::test]
async fn contract_create_rule_of_one_payee_names_its_category_on_the_payee() {
    let (_household, client, _budget) = Household::with_budget().await;
    let cafe = payee(&client, "Lantern Cafe").await;
    let food = category_id(&client, "Food").await;
    let made = client.create_rule(files(&cafe.id, &food)).await.unwrap();
    assert_eq!(made.summary, "Payee is Lantern Cafe");
    assert_eq!(made.outcome, "Set category Food");

    let listed = client.payees().await.unwrap();
    assert_eq!(listed[0].rule_category_name.as_deref(), Some("Food"));
    client.delete_rule(&made.id).await.unwrap();
    let listed = client.payees().await.unwrap();
    assert_eq!(listed[0].rule_category_name, None);
}

#[tokio::test]
async fn contract_update_rule_replaces_its_conditions_and_actions() {
    let (_household, client, _budget) = Household::with_budget().await;
    let cafe = payee(&client, "Lantern Cafe").await;
    let checking = account(&client, "Checking", 0).await;
    let food = category_id(&client, "Food").await;
    let made = client.create_rule(files(&cafe.id, &food)).await.unwrap();

    let replaced = RuleInput {
        r#match: Match::All,
        conditions: vec![
            when(ConditionField::Account, ConditionOp::IsNot, &checking.id),
            when(
                ConditionField::ImportedPayee,
                ConditionOp::Contains,
                "LANTERN",
            ),
        ],
        actions: vec![
            then(ActionField::Payee, &cafe.id),
            then(ActionField::Notes, "morning"),
        ],
    };
    client
        .update_rule(&made.id, replaced.clone())
        .await
        .unwrap();
    let summary = "Account is not Checking and Bank text contains \u{201c}LANTERN\u{201d}";
    let expected = Rule {
        recurring_id: None,
        id: made.id.clone(),
        r#match: Match::All,
        conditions: replaced.conditions,
        actions: replaced.actions,
        summary: summary.to_owned(),
        outcome: "Set payee Lantern Cafe, Set notes \u{201c}morning\u{201d}".to_owned(),
        editable: true,
        problems: Vec::new(),
    };
    assert_eq!(client.rules().await.unwrap(), vec![expected]);
}

#[tokio::test]
async fn contract_delete_rule_removes_it_and_a_second_delete_is_not_found() {
    let (household, client, _budget) = Household::with_budget().await;
    let cafe = payee(&client, "Lantern Cafe").await;
    let food = category_id(&client, "Food").await;
    let made = client.create_rule(files(&cafe.id, &food)).await.unwrap();

    let reader = household.key("ada", true).await;
    let refused = reader.delete_rule(&made.id).await;
    assert_eq!(refused.unwrap_err(), BackendError::Forbidden);
    client.delete_rule(&made.id).await.unwrap();
    assert_eq!(client.rules().await.unwrap(), vec![]);
    let gone = client.delete_rule(&made.id).await;
    assert_eq!(gone.unwrap_err(), BackendError::NotFound);
    let gone = client.update_rule(&made.id, files(&cafe.id, &food)).await;
    assert_eq!(gone.unwrap_err(), BackendError::NotFound);
}

#[tokio::test]
async fn contract_create_rule_refuses_a_rule_that_says_nothing_or_cannot_be_compared() {
    let (household, client, _budget) = Household::with_budget().await;
    let cafe = payee(&client, "Lantern Cafe").await;
    let food = category_id(&client, "Food").await;
    let good = files(&cafe.id, &food);
    let with_condition = |condition: Condition| RuleInput {
        conditions: vec![condition],
        ..good.clone()
    };

    let no_conditions = RuleInput {
        conditions: Vec::new(),
        ..good.clone()
    };
    let no_actions = RuleInput {
        actions: Vec::new(),
        ..good.clone()
    };
    let not_a_switch = RuleInput {
        actions: vec![then(ActionField::Cleared, "maybe")],
        ..good.clone()
    };
    for input in [
        no_conditions,
        no_actions,
        not_a_switch,
        with_condition(when(ConditionField::Notes, ConditionOp::Contains, "  ")),
        with_condition(when(
            ConditionField::Account,
            ConditionOp::Contains,
            "Checking",
        )),
        with_condition(when(ConditionField::Amount, ConditionOp::Is, "five")),
    ] {
        let refused = client.create_rule(input.clone()).await.unwrap_err();
        assert!(
            matches!(refused, BackendError::Invalid(_)),
            "{input:?}: {refused:?}"
        );
    }

    let stranger = client.create_rule(files(UNKNOWN, &food)).await;
    assert_eq!(stranger.unwrap_err(), BackendError::NotFound);
    let nowhere = client.create_rule(files(&cafe.id, UNKNOWN)).await;
    assert_eq!(nowhere.unwrap_err(), BackendError::NotFound);
    let reader = household.key("ada", true).await;
    let refused = reader.create_rule(good.clone()).await;
    assert_eq!(refused.unwrap_err(), BackendError::Forbidden);
    let nobody = household.anonymous();
    let refused = nobody.create_rule(good).await;
    assert_eq!(refused.unwrap_err(), BackendError::Unauthenticated);
    assert_eq!(client.rules().await.unwrap(), vec![]);
}

#[tokio::test]
async fn contract_update_rule_refuses_what_create_rule_refuses() {
    let (household, client, _budget) = Household::with_budget().await;
    let cafe = payee(&client, "Lantern Cafe").await;
    let food = category_id(&client, "Food").await;
    let good = files(&cafe.id, &food);
    let made = client.create_rule(good.clone()).await.unwrap();

    let empty = RuleInput {
        conditions: Vec::new(),
        ..good.clone()
    };
    let empty = client.update_rule(&made.id, empty).await.unwrap_err();
    assert!(matches!(empty, BackendError::Invalid(_)), "{empty:?}");
    let nowhere = client.update_rule(&made.id, files(&cafe.id, UNKNOWN));
    assert_eq!(nowhere.await.unwrap_err(), BackendError::NotFound);
    let unknown = client.update_rule(UNKNOWN, good.clone()).await;
    assert_eq!(unknown.unwrap_err(), BackendError::NotFound);
    let reader = household.key("ada", true).await;
    let refused = reader.update_rule(&made.id, good).await;
    assert_eq!(refused.unwrap_err(), BackendError::Forbidden);
    assert_eq!(client.rules().await.unwrap(), vec![made]);
}

#[tokio::test]
async fn transfer_rule_round_trips_with_an_account_and_literal_bank_text() {
    let (_home, client, _budget) = Household::with_budget().await;
    let spending = account(&client, "Spending", 0).await;
    let checking = account(&client, "Checking", 0).await;
    let mut input = RuleInput {
        r#match: Match::All,
        conditions: vec![
            when(ConditionField::Account, ConditionOp::Is, &spending.id),
            when(
                ConditionField::ImportedPayee,
                ConditionOp::StartsWith,
                "Online Transfer from Checking",
            ),
        ],
        actions: vec![then(ActionField::TransferAccount, &checking.id)],
    };
    let made = client.create_rule(input.clone()).await.unwrap();
    assert!(made.editable);
    assert_eq!(made.outcome, "Transfer with Checking");
    assert_eq!(made.actions, input.actions);
    assert_eq!(made.conditions, input.conditions);
    input.conditions.push(when(
        ConditionField::Payee,
        ConditionOp::EndsWith,
        ".[West]",
    ));
    input.conditions.push(Condition {
        value_to: Some("-9000".into()),
        ..when(ConditionField::Amount, ConditionOp::IsBetween, "-10000")
    });
    client.update_rule(&made.id, input.clone()).await.unwrap();
    let rules = client.rules().await.unwrap();
    assert_eq!(rules[0].conditions, input.conditions);
    assert_eq!(rules[0].actions, input.actions);
    assert!(
        rules[0]
            .summary
            .contains("Amount is between -100.00 and -90.00")
    );
    input.conditions.last_mut().unwrap().value_to = Some("-10001".into());
    assert!(matches!(
        client.update_rule(&made.id, input.clone()).await,
        Err(BackendError::Invalid(_))
    ));
    input.conditions.pop();
    input.actions[0].value = UNKNOWN.into();
    assert_eq!(
        client.update_rule(&made.id, input).await.unwrap_err(),
        BackendError::NotFound
    );
    assert_eq!(client.rules().await.unwrap(), rules);
}
