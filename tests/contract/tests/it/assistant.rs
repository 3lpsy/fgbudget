//! AssistantApi: off, every read answers as off and every act is refused; on, a turn runs the
//! real loop against a scripted model on loopback, and a conversation is listed, read,
//! continued and deleted, by its owner only.

use crate::common::account;
use fgbudget_bridge_fixtures::FakeChat;
use fgbudget_contract::{Client, Household};
use fgbudget_webui_model::{
    AssistantApi, AssistantRole, BackendError, BudgetApi, BudgetInput, PageRequest, SettingsApi,
    StepOutcome, TurnOutcome,
};
use serde_json::json;

/// Shaped like a conversation's id and nobody's.
const NO_CONVERSATION: &str = "1c2d3e4f-5a6b-4c7d-8e9f-0a1b2c3d4e5f";

/// A server as `config` says, and Ada signed in with a new budget open.
async fn household(config: String) -> (Household, Client) {
    let household = Household::start_with(|_| config).await;
    let person = household.session("ada").await;
    let input = BudgetInput {
        name: "Home".to_owned(),
    };
    let budget = person.create_budget(input).await.unwrap();
    person.open_budget(&budget.id);
    (household, person)
}

fn on(chat: &FakeChat) -> String {
    let url = chat.url();
    format!("[assistant]\nenabled = true\nbase_url = {url:?}\nmodel = \"invented-large\"\n")
}

#[tokio::test]
async fn assistant_off_reads_as_off_and_refuses_every_act() {
    let (_household, person) = household(String::new()).await;
    assert!(!person.about().await.unwrap().features.assistant);
    let info = person.assistant().await.unwrap();
    assert!(!info.enabled && !info.can_propose && info.model.is_none());
    let page = person
        .conversations_page(PageRequest::first(10))
        .await
        .unwrap();
    assert!(page.items.is_empty() && page.next.is_none());
    let off = Err(BackendError::FeatureDisabled);
    assert_eq!(person.start_conversation("Hello").await.map(drop), off);
    assert_eq!(
        person.take_turn(NO_CONVERSATION, "Hello").await.map(drop),
        off
    );
    assert_eq!(person.conversation(NO_CONVERSATION).await.map(drop), off);
    assert_eq!(person.delete_conversation(NO_CONVERSATION).await, off);
}

#[tokio::test]
async fn assistant_turn_reads_through_a_tool_and_keeps_the_conversation() {
    let chat = FakeChat::start().await;
    let (household, person) = household(on(&chat)).await;
    account(&person, "Lantern Savings", 125_000).await;
    let info = person.assistant().await.unwrap();
    assert!(info.enabled && !info.can_propose);
    assert_eq!(info.model.as_deref(), Some("invented-large"));
    assert!(person.about().await.unwrap().features.assistant);

    chat.calls("list_accounts", json!({}));
    chat.says("You have one account, Lantern Savings.");
    let turn = person
        .start_conversation("Which accounts do I have?")
        .await
        .unwrap();
    assert_eq!(turn.outcome, TurnOutcome::Answered);
    let roles: Vec<AssistantRole> = turn.messages.iter().map(|message| message.role).collect();
    assert_eq!(
        roles,
        [
            AssistantRole::Person,
            AssistantRole::Tool,
            AssistantRole::Assistant
        ]
    );
    let step = turn.messages[1].step.clone().unwrap();
    assert_eq!(
        (step.name.as_str(), step.outcome),
        ("list_accounts", StepOutcome::Done)
    );
    assert_eq!(
        turn.messages[2].text.as_deref(),
        Some("You have one account, Lantern Savings.")
    );
    // The model saw the account through the tool, and never a budget to choose.
    let requests = chat.requests();
    let tools = requests[0]["tools"].as_array().unwrap();
    assert!(tools.iter().all(|tool| {
        tool["function"]["parameters"]["properties"]
            .get("budget")
            .is_none()
    }));
    assert!(requests[1].to_string().contains("Lantern Savings"));

    let id = turn.conversation.id.clone();
    chat.says("Still the one.");
    let next = person.take_turn(&id, "And now?").await.unwrap();
    assert_eq!(next.conversation.turns, 2);
    let page = person
        .conversations_page(PageRequest::first(10))
        .await
        .unwrap();
    assert_eq!(page.items.len(), 1);
    assert_eq!(page.items[0].title, "Which accounts do I have?");
    let detail = person.conversation(&id).await.unwrap();
    assert_eq!(detail.messages.len(), 5);

    // Bo shares the server, not the conversation.
    let other = household.session("bo").await;
    let budget = other
        .create_budget(BudgetInput {
            name: "Bo's".to_owned(),
        })
        .await
        .unwrap();
    other.open_budget(&budget.id);
    assert_eq!(
        other.conversation(&id).await.map(drop),
        Err(BackendError::NotFound)
    );
    let reader = household.key("ada", true).await;
    assert_eq!(
        reader.delete_conversation(&id).await,
        Err(BackendError::Forbidden)
    );

    person.delete_conversation(&id).await.unwrap();
    assert_eq!(
        person.conversation(&id).await.map(drop),
        Err(BackendError::NotFound)
    );
}

#[tokio::test]
async fn assistant_refuses_an_empty_or_long_message_and_says_when_the_model_is_down() {
    let chat = FakeChat::start().await;
    let (_household, person) = household(on(&chat)).await;
    let blank = person.start_conversation("   ").await;
    assert!(matches!(blank, Err(BackendError::Invalid(_))), "{blank:?}");
    let long = person.start_conversation(&"word ".repeat(500)).await;
    assert!(matches!(long, Err(BackendError::Invalid(_))), "{long:?}");
    // Nothing is scripted: the model answers 503, and the turn ends in the server's words.
    let down = person.start_conversation("Hello").await.unwrap();
    assert_eq!(down.outcome, TurnOutcome::ModelUnavailable);
    assert_eq!(down.messages[1].ended, Some(TurnOutcome::ModelUnavailable));
}
