//! The assistant of the pretend server: the person's conversations per budget, and a turn
//! answered by `assistant_script`. Its limits are the server's defaults.

use async_trait::async_trait;

use crate::assistant_script::{Chat, Script, accounts, propose};
use crate::backend::FixtureBackend;
use crate::pages::{cut, nothing};
use crate::seed::clock;
use crate::state::Outcome;
use fgbudget_webui_model::{
    AssistantApi, AssistantInfo, AssistantRole, BackendError, Conversation, ConversationDetail,
    Page, PageRequest, Turn, TurnOutcome,
};

const MAX_MESSAGE_CHARS: u32 = 2_000;
const MAX_TURNS: u32 = 40;
const TITLE_CHARS: usize = 80;

fn title(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= TITLE_CHARS {
        return line;
    }
    let cut: String = line.chars().take(TITLE_CHARS).collect();
    format!("{}…", cut.trim_end())
}

fn is_change(text: &str) -> bool {
    let text = text.to_lowercase();
    ["propose", "suggest", "add a category", "new category"]
        .iter()
        .any(|word| text.contains(word))
}

impl FixtureBackend {
    fn open_budget_id(&self) -> Outcome<String> {
        let books = self.books.borrow();
        let book = books.get(self.open.get());
        let book = book.ok_or_else(|| BackendError::Conflict("Create a budget first".into()))?;
        Ok(book.budget.id.clone())
    }

    fn checked(&self, text: &str) -> Outcome<String> {
        self.ensure_signed_in()?;
        self.ensure_feature()?;
        let text = text.trim();
        if text.is_empty() {
            return Err(BackendError::invalid("Write a message"));
        }
        if text.chars().count() > MAX_MESSAGE_CHARS as usize {
            return Err(BackendError::invalid(
                "A message is at most 2000 characters",
            ));
        }
        Ok(text.to_owned())
    }

    /// Runs one turn of `chats[at]`, as the server does: the person's words, then the script.
    fn turn(&self, at: usize, text: &str) -> Outcome<Turn> {
        let (turn, next_id, chat_id) = {
            let chats = self.chats.borrow();
            let chat = &chats[at];
            if chat.conversation.turns >= MAX_TURNS {
                return Err(BackendError::Conflict(format!(
                    "This conversation holds {MAX_TURNS} turns, the most it may: start a new one"
                )));
            }
            let next = chat.messages.last().map_or(0, |message| message.id);
            (
                chat.conversation.turns + 1,
                next,
                chat.conversation.id.clone(),
            )
        };
        let mut script = Script::new(turn, next_id);
        script.said(AssistantRole::Person, text);
        let can_propose = self.has_features && self.can_write;
        if is_change(text) {
            let by = if self.is_member { "Alex" } else { "Sam" };
            self.look(|state| propose(&mut script, state, by, &chat_id, can_propose))?;
        } else {
            self.read(|state| {
                accounts(&mut script, state);
                Ok(())
            })?;
        }
        let mut chats = self.chats.borrow_mut();
        let chat = &mut chats[at];
        chat.conversation.turns = turn;
        chat.conversation.updated_at = clock().now;
        chat.messages.extend(script.messages.iter().cloned());
        Ok(Turn {
            conversation: chat.conversation.clone(),
            outcome: TurnOutcome::Answered,
            messages: script.messages,
        })
    }

    fn find_chat(&self, id: &str) -> Outcome<usize> {
        let budget = self.open_budget_id()?;
        let chats = self.chats.borrow();
        let found = chats
            .iter()
            .position(|chat| chat.budget_id == budget && chat.conversation.id == id);
        found.ok_or(BackendError::NotFound)
    }
}

#[async_trait(?Send)]
impl AssistantApi for FixtureBackend {
    async fn assistant(&self) -> Outcome<AssistantInfo> {
        self.ensure_signed_in()?;
        self.ensure_data_available()?;
        let is_on = self.has_features;
        Ok(AssistantInfo {
            enabled: is_on,
            can_propose: is_on && self.can_write,
            model: is_on.then(|| "local-large".to_owned()),
            max_message_chars: if is_on { MAX_MESSAGE_CHARS } else { 0 },
            max_turns: if is_on { MAX_TURNS } else { 0 },
        })
    }

    async fn conversations_page(&self, page: PageRequest) -> Outcome<Page<Conversation>> {
        self.ensure_signed_in()?;
        self.ensure_data_available()?;
        if !self.has_features {
            return nothing(&page);
        }
        let budget = self.open_budget_id()?;
        let chats = self.chats.borrow();
        let mut mine: Vec<Conversation> = chats
            .iter()
            .filter(|chat| chat.budget_id == budget)
            .map(|chat| chat.conversation.clone())
            .collect();
        mine.sort_by(|a, b| b.updated_at.cmp(&a.updated_at).then(a.id.cmp(&b.id)));
        cut(mine, &page, |row| row.id.clone())
    }

    async fn conversation(&self, id: &str) -> Outcome<ConversationDetail> {
        self.ensure_signed_in()?;
        self.ensure_feature()?;
        let at = self.find_chat(id)?;
        let chats = self.chats.borrow();
        Ok(ConversationDetail {
            conversation: chats[at].conversation.clone(),
            messages: chats[at].messages.clone(),
        })
    }

    async fn start_conversation(&self, text: &str) -> Outcome<Turn> {
        let text = self.checked(text)?;
        let budget_id = self.open_budget_id()?;
        let at = {
            let mut chats = self.chats.borrow_mut();
            let id = format!("chat-{}", 100 + chats.len());
            let now = clock().now;
            let conversation = Conversation {
                id,
                title: title(&text),
                turns: 0,
                created_at: now,
                updated_at: now,
            };
            chats.push(Chat {
                budget_id,
                conversation,
                messages: Vec::new(),
            });
            chats.len() - 1
        };
        self.turn(at, &text)
    }

    async fn take_turn(&self, id: &str, text: &str) -> Outcome<Turn> {
        let text = self.checked(text)?;
        let at = self.find_chat(id)?;
        self.turn(at, &text)
    }

    // Browser journeys can minimize the drawer or stop before the scripted tool runs.
    #[cfg(target_arch = "wasm32")]
    async fn stream_turn(
        &self,
        id: Option<&str>,
        text: &str,
        update: std::rc::Rc<dyn Fn(fgbudget_webui_model::TurnUpdate)>,
    ) -> Outcome<Turn> {
        self.checked(text)?;
        if let Some(id) = id {
            update(fgbudget_webui_model::TurnUpdate::Started(id.into()));
        }
        gloo_timers::future::TimeoutFuture::new(900).await;
        let turn = match id {
            Some(id) => self.take_turn(id, text).await?,
            None => self.start_conversation(text).await?,
        };
        update(fgbudget_webui_model::TurnUpdate::Started(
            turn.conversation.id.clone(),
        ));
        for msg in &turn.messages {
            if msg.step.is_some() {
                update(fgbudget_webui_model::TurnUpdate::Step(msg.clone()));
            }
            if msg.role == AssistantRole::Assistant
                && let Some(text) = &msg.text
            {
                update(fgbudget_webui_model::TurnUpdate::Text(text.clone()));
            }
        }
        Ok(turn)
    }

    async fn delete_conversation(&self, id: &str) -> Outcome {
        self.ensure_signed_in()?;
        self.ensure_writer()?;
        self.ensure_feature()?;
        let at = self.find_chat(id)?;
        self.chats.borrow_mut().remove(at);
        Ok(())
    }
}
