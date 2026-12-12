use std::time::Instant;

use chrono::{Duration, Utc};
use fgbudget_assistant::{
    Assistant, Outcome, PromptFacts, TurnEnd, TurnInput, run_turn, system_prompt,
};
use fgbudget_auth::Actor;
use fgbudget_conversations::{
    Conversation, Conversations, MAX_TEXT_CHARS, NewMessage, Role, cleaned,
};
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_proposals::Origin;
use fgbudget_tools::Caller;
use fgbudget_wire::{AssistantAskData, TurnData};
use fgbudget_wire_meta::{ApiError, ResponseData};

use crate::about::enabled;
use crate::data::{conversation_data, message_data, not_found, prior, store_error, turn_outcome};
use crate::journal::Kept;
use crate::list::owner;
use crate::toolbox::BudgetTools;

/// One message from the person and the turn it starts: in a new conversation when `id` is
/// `None`. Every refusal comes before anything is stored or counted.
pub(crate) async fn handle(
    state: &AppState,
    actor: &Actor,
    scope: &BudgetScope,
    id: Option<&str>,
    data: AssistantAskData,
    events: Option<crate::stream::Events>,
) -> Result<ResponseData<TurnData>, ApiError> {
    let assistant = enabled(state)?;
    let settings = assistant.settings();
    if data.text.chars().count() > settings.max_message_chars {
        let most = settings.max_message_chars;
        return Err(ApiError::invalid(format!(
            "A message is at most {most} characters"
        )));
    }
    let text = cleaned(&data.text, MAX_TEXT_CHARS);
    if text.is_empty() {
        return Err(ApiError::invalid("Write a message"));
    }
    let store = Conversations::new(state.db.clone());
    let owner = owner(actor, scope);
    let found = match id {
        Some(id) => Some(
            store
                .find(owner, id)
                .await
                .map_err(store_error)?
                .ok_or_else(not_found)?,
        ),
        None => None,
    };
    // Held to the end of the turn: one turn per person, `concurrency` across the server.
    let _place = assistant
        .admit(&actor.user_id)
        .map_err(|busy| ApiError::busy(busy.to_string()))?;
    let now = Utc::now();
    let today = store
        .turns_since(&actor.user_id, now - Duration::hours(24))
        .await;
    if today.map_err(store_error)? >= u64::from(settings.daily_turns) {
        return Err(ApiError::rate_limited(
            "You have taken the most assistant turns a day allows: try again later",
        ));
    }
    let conversation = match found {
        Some(conversation) => conversation,
        None => store.start(owner, &text, now).await.map_err(store_error)?,
    };
    let begun = store
        .begin_turn(owner, &conversation.id, settings.max_turns, now)
        .await;
    let turn = begun.map_err(store_error)?.ok_or_else(not_found)?;
    let ran = Turn {
        events,
        state,
        actor,
        scope,
        assistant,
        store: &store,
        conversation: &conversation,
    };
    let end = ran.run(turn, &text).await?;
    let read = store
        .read(owner, &conversation.id)
        .await
        .map_err(store_error)?;
    let (conversation, messages) = read.ok_or_else(not_found)?;
    let messages = messages.iter().filter(|message| message.turn == turn);
    Ok(ResponseData::from_data(TurnData {
        conversation: conversation_data(&conversation),
        outcome: turn_outcome(end.outcome),
        messages: messages.map(message_data).collect(),
    }))
}

/// What one turn runs with, once it has been admitted and counted.
struct Turn<'a> {
    events: Option<crate::stream::Events>,
    state: &'a AppState,
    actor: &'a Actor,
    scope: &'a BudgetScope,
    assistant: &'a Assistant,
    store: &'a Conversations,
    conversation: &'a Conversation,
}

impl Turn<'_> {
    async fn run(&self, turn: u32, text: &str) -> Result<TurnEnd, ApiError> {
        let (store, id) = (self.store, &self.conversation.id);
        let earlier = store.read(owner(self.actor, self.scope), id).await;
        let (_, messages) = earlier.map_err(store_error)?.ok_or_else(not_found)?;
        let prior = prior(&messages);
        let asked = NewMessage::text(Role::Person, text.to_owned());
        store
            .append(id, turn, asked, Utc::now())
            .await
            .map_err(store_error)?;
        if let Some(events) = &self.events {
            let _ = events
                .send(Ok(serde_json::json!({"event":"started","conversation":id})))
                .await;
        }
        let caller = Caller {
            actor: self.actor.clone(),
            origin: Origin::Assistant,
            origin_ref: Some(id.clone()),
            may_propose: self.assistant.settings().allow_proposals,
        };
        let toolbox = BudgetTools::new(self.state, caller, &self.scope.file().id);
        let facts = PromptFacts {
            today: Utc::now()
                .with_timezone(&self.state.scope.timezone)
                .date_naive(),
            currency_symbol: self.state.scope.locale.currency_symbol.clone(),
            can_propose: toolbox.is_proposing(),
        };
        let system = system_prompt(&facts);
        let journal = Kept {
            events: self.events.clone(),
            text: Default::default(),
            store: store.clone(),
            conversation_id: id.clone(),
            turn,
        };
        let input = TurnInput {
            system: &system,
            prior: &prior,
            asked: text,
        };
        let started = Instant::now();
        let limits = self.assistant.settings().limits;
        let mut end = run_turn(self.assistant.model(), &toolbox, &journal, input, limits).await;
        // A turn cut off mid-stream keeps the text the person watched arrive; its outcome says why.
        let is_cut_off = matches!(
            end.outcome,
            Outcome::Stopped | Outcome::ModelUnavailable | Outcome::Timeout
        );
        if is_cut_off && let Some(text) = journal.interrupted_text() {
            end.text = text;
        }
        let answer = NewMessage {
            outcome: Some(end.outcome.as_str().to_owned()),
            ..NewMessage::text(Role::Assistant, end.text.clone())
        };
        store
            .append(id, turn, answer, Utc::now())
            .await
            .map_err(store_error)?;
        tracing::info!(
            budget_id = %self.scope.file().id,
            conversation_id = %id,
            turn,
            turn_outcome = end.outcome.as_str(),
            tool_calls = end.tool_calls,
            elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
            "assistant turn"
        );
        Ok(end)
    }
}
