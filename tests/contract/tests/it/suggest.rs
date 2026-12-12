//! TransactionApi's three questions to the model: what it proposes for a saved transaction,
//! for a form and for several rows, the refusals as the UI reads them, and that asking
//! writes nothing.

use crate::common::{UNKNOWN, account, category_id, entry, ledger, today};
use fgbudget_bridge_fixtures::FakeModel;
use fgbudget_contract::{Client, Household};
use fgbudget_webui_model::{
    BackendError, Confidence, PayeeApi, Suggested, SuggestionDraft, Transaction, TransactionApi,
};
use serde_json::json;

async fn entered(client: &Client, account_id: &str, payee: &str, amount: i64) -> Transaction {
    let input = entry(today(client), account_id, payee, None, amount);
    client.create_transaction(input).await.unwrap()
}

fn says(model: &FakeModel, category: &str, confidence: u8) {
    let reply = json!({"category": category, "confidence": confidence, "reason": "Looks like it"});
    model.reply("category_choice", reply);
}

fn draft(client: &Client, account_id: &str, payee: &str) -> SuggestionDraft {
    SuggestionDraft {
        payee_name: payee.to_owned(),
        amount: -1250,
        date: today(client),
        account_id: account_id.to_owned(),
        notes: String::new(),
    }
}

#[tokio::test]
async fn contract_suggest_for_answers_what_the_model_proposes_and_writes_nothing() {
    let (household, client, _bank, model) = Household::with_bridge().await;
    let checking = account(&client, "Checking", 0).await;
    let food = category_id(&client, "Food").await;
    let purchase = entered(&client, &checking.id, "Pelican Grocery", -1234).await;
    let before = ledger(&client).await;

    says(&model, &food, 92);
    let sure = client.suggest_for(&purchase.id).await.unwrap();
    let proposed = Suggested {
        category_id: Some(food.clone()),
        category_name: Some("Food".to_owned()),
        confidence: Confidence::High,
        reason: "Looks like it".to_owned(),
        payee_id: None,
        payee_name: None,
        notes: None,
    };
    assert_eq!(sure, proposed);
    says(&model, &food, 40);
    let unsure = client.suggest_for(&purchase.id).await.unwrap();
    assert_eq!(unsure.confidence, Confidence::Low);

    // A category the budget does not have is no category, with a sentence saying so.
    says(&model, "not-a-category", 99);
    let none = client.suggest_for(&purchase.id).await.unwrap();
    assert_eq!(
        (none.category_id, none.category_name, none.confidence),
        (None, None, Confidence::Low)
    );
    assert!(!none.reason.trim().is_empty());

    // Asking changes nothing in the budget, so a key that may only read may ask.
    says(&model, &food, 92);
    let reader = household.key("ada", true).await;
    assert_eq!(reader.suggest_for(&purchase.id).await.unwrap(), proposed);
    let unknown = client.suggest_for(UNKNOWN).await;
    assert_eq!(unknown.unwrap_err(), BackendError::NotFound);
    let nobody = household.anonymous().suggest_for(&purchase.id).await;
    assert_eq!(nobody.unwrap_err(), BackendError::Unauthenticated);
    assert_eq!(ledger(&client).await, before);
}

#[tokio::test]
async fn contract_suggest_model_down_is_said_in_the_servers_sentence() {
    let (_household, client, _bank, model) = Household::with_bridge().await;
    let checking = account(&client, "Checking", 0).await;
    let food = category_id(&client, "Food").await;
    says(&model, &food, 92);
    let purchase = entered(&client, &checking.id, "Pelican Grocery", -1234).await;

    model.fail(Some(503));
    let down = BackendError::Unavailable("The model could not be reached".to_owned());
    let refused = client.suggest_for(&purchase.id).await;
    assert_eq!(refused.unwrap_err(), down);
    let typed = draft(&client, &checking.id, "Pelican Grocery");
    assert_eq!(client.suggest_draft(typed).await.unwrap_err(), down);
    let rows = ledger(&client).await;
    assert_eq!(rows[0].category_id, None, "{rows:?}");
    // Working again, the same question is answered.
    model.fail(None);
    let answer = client.suggest_for(&purchase.id).await.unwrap();
    assert_eq!(answer.category_id.as_deref(), Some(food.as_str()));
}

#[tokio::test]
async fn contract_suggest_draft_answers_for_a_form_and_makes_no_payee() {
    let (_household, client, _bank, model) = Household::with_bridge().await;
    let checking = account(&client, "Checking", 0).await;
    let food = category_id(&client, "Food").await;
    says(&model, &food, 92);
    let purchase = entered(&client, &checking.id, "Pelican Grocery", -1234).await;
    let before = ledger(&client).await;

    // A payee the budget has is named back, case aside; a new one is not made.
    let known = draft(&client, &checking.id, "pelican grocery");
    let known = client.suggest_draft(known).await.unwrap();
    assert_eq!(
        (
            known.category_id.as_deref(),
            known.confidence,
            known.payee_id,
            known.payee_name.as_deref()
        ),
        (
            Some(food.as_str()),
            Confidence::High,
            purchase.payee_id.clone(),
            Some("Pelican Grocery")
        )
    );
    let new = draft(&client, &checking.id, "Tidewater Books");
    let new = client.suggest_draft(new).await.unwrap();
    assert_eq!(
        (new.category_id.as_deref(), new.payee_id, new.payee_name),
        (Some(food.as_str()), None, None)
    );
    let payees = client.payees().await.unwrap();
    assert!(
        payees.iter().all(|payee| payee.name != "Tidewater Books"),
        "{payees:?}"
    );

    let nameless = draft(&client, &checking.id, " ");
    let refused = client.suggest_draft(nameless).await.unwrap_err();
    assert!(matches!(refused, BackendError::Invalid(_)), "{refused:?}");
    let elsewhere = draft(&client, UNKNOWN, "Pelican Grocery");
    let refused = client.suggest_draft(elsewhere).await;
    assert_eq!(refused.unwrap_err(), BackendError::NotFound);
    assert_eq!(ledger(&client).await, before);
}

#[tokio::test]
async fn contract_suggest_many_answers_each_row_or_says_why_not() {
    let (_household, client, _bank, model) = Household::with_bridge().await;
    let checking = account(&client, "Checking", 0).await;
    let savings = account(&client, "Savings", 0).await;
    let food = category_id(&client, "Food").await;
    says(&model, &food, 92);
    let purchase = entered(&client, &checking.id, "Pelican Grocery", -1234).await;
    let mut moved = entry(today(&client), &checking.id, "", None, -5000);
    moved.transfer_account_id = Some(savings.id.clone());
    let moved = client.create_transaction(moved).await.unwrap();
    let before = ledger(&client).await;

    let ids = [
        purchase.id.as_str(),
        UNKNOWN,
        moved.id.as_str(),
        purchase.id.as_str(),
    ];
    let asked: Vec<String> = ids.iter().map(|id| (*id).to_owned()).collect();
    let found = client.suggest_many(asked).await.unwrap().items;
    let said: Vec<(&str, Option<&str>, Option<&str>)> = found
        .iter()
        .map(|item| {
            let category = item.suggestion.as_ref();
            let category = category.and_then(|suggested| suggested.category_id.as_deref());
            (item.id.as_str(), category, item.error.as_deref())
        })
        .collect();
    assert_eq!(
        said,
        [
            (purchase.id.as_str(), Some(food.as_str()), None),
            (UNKNOWN, None, Some("not_found")),
            (moved.id.as_str(), None, Some("not_applicable")),
        ]
    );
    let nothing = client.suggest_many(Vec::new()).await.unwrap_err();
    assert!(matches!(nothing, BackendError::Invalid(_)), "{nothing:?}");
    assert_eq!(ledger(&client).await, before);
}

#[tokio::test]
async fn contract_suggest_without_a_model_is_feature_disabled() {
    let (_household, client, _budget) = Household::with_budget().await;
    let checking = account(&client, "Checking", 0).await;
    let purchase = entered(&client, &checking.id, "Pelican Grocery", -1234).await;
    let off = BackendError::FeatureDisabled;
    assert_eq!(client.suggest_for(&purchase.id).await.unwrap_err(), off);
    let typed = draft(&client, &checking.id, "Pelican Grocery");
    assert_eq!(client.suggest_draft(typed).await.unwrap_err(), off);
    let many = client.suggest_many(vec![purchase.id.clone()]).await;
    assert_eq!(many.unwrap_err(), off);
}
