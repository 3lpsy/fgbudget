use chrono::{DateTime, Utc};
use fgbudget_orm::{DbConnection, assistant_conversation as conversation, assistant_message};
use fgbudget_queries::is_id;
use sea_orm::sea_query::{Expr, ExprTrait};
use sea_orm::{
    ActiveModelTrait, ActiveValue, ColumnTrait, Condition, EntityTrait, QueryFilter, QueryOrder,
    QuerySelect,
};

use crate::{ConversationError, Message, NewMessage, cleaned, title};

// The API's ceiling on any page.
const MAX_LIMIT: u32 = 5_000;
const MAX_ARGUMENTS_CHARS: usize = 4_000;
const MAX_SUMMARY_CHARS: usize = 200;

/// Whose conversations are meant: one user's, in one budget. Every query filters by both.
#[derive(Debug, Clone, Copy)]
pub struct Owner<'a> {
    pub file_id: &'a str,
    pub user_id: &'a str,
}

/// One conversation as listed.
pub type Conversation = conversation::Model;

/// The stored conversations of every budget. Cheap to clone.
#[derive(Clone)]
pub struct Conversations {
    db: DbConnection,
}

fn ensure_ids(owner: Owner<'_>, id: Option<&str>) -> Result<(), ConversationError> {
    let is_valid = is_id(owner.file_id) && is_id(owner.user_id) && id.is_none_or(is_id);
    if is_valid {
        Ok(())
    } else {
        Err(ConversationError::Invalid("an id is malformed"))
    }
}

fn owned(owner: Owner<'_>, id: &str) -> Condition {
    Condition::all()
        .add(conversation::Column::Id.eq(id))
        .add(conversation::Column::FileId.eq(owner.file_id))
        .add(conversation::Column::UserId.eq(owner.user_id))
}

impl Conversations {
    pub fn new(db: DbConnection) -> Self {
        Self { db }
    }

    pub(crate) fn db(&self) -> &DbConnection {
        &self.db
    }

    /// Stores a new conversation, titled by its first message, with no turn yet.
    pub async fn start(
        &self,
        owner: Owner<'_>,
        first: &str,
        now: DateTime<Utc>,
    ) -> Result<Conversation, ConversationError> {
        ensure_ids(owner, None)?;
        let row = conversation::ActiveModel {
            id: ActiveValue::Set(uuid::Uuid::new_v4().to_string()),
            file_id: ActiveValue::Set(owner.file_id.to_owned()),
            user_id: ActiveValue::Set(owner.user_id.to_owned()),
            title: ActiveValue::Set(title(first)),
            turns: ActiveValue::Set(0),
            created_at: ActiveValue::Set(now),
            updated_at: ActiveValue::Set(now),
        };
        Ok(row.insert(&self.db).await?)
    }

    /// The conversation, when it is this owner's.
    pub async fn find(
        &self,
        owner: Owner<'_>,
        id: &str,
    ) -> Result<Option<Conversation>, ConversationError> {
        ensure_ids(owner, Some(id))?;
        let found = conversation::Entity::find().filter(owned(owner, id));
        Ok(found.one(&self.db).await?)
    }

    /// The conversation and every message of it in order, when it is this owner's.
    pub async fn read(
        &self,
        owner: Owner<'_>,
        id: &str,
    ) -> Result<Option<(Conversation, Vec<Message>)>, ConversationError> {
        let Some(found) = self.find(owner, id).await? else {
            return Ok(None);
        };
        let rows = assistant_message::Entity::find()
            .filter(assistant_message::Column::ConversationId.eq(id))
            .order_by_asc(assistant_message::Column::Id)
            .all(&self.db)
            .await?;
        let messages = rows.into_iter().map(Message::try_from);
        Ok(Some((found, messages.collect::<Result<_, _>>()?)))
    }

    /// One page of the owner's conversations, last changed first and then by id, read one
    /// past `limit` so the caller knows whether more follow.
    pub async fn page(
        &self,
        owner: Owner<'_>,
        after: Option<(DateTime<Utc>, String)>,
        limit: u32,
    ) -> Result<Vec<Conversation>, ConversationError> {
        ensure_ids(owner, after.as_ref().map(|(_, id)| id.as_str()))?;
        if !(1..=MAX_LIMIT).contains(&limit) {
            return Err(ConversationError::Invalid("limit must be 1 to 5000"));
        }
        let mut wanted = Condition::all()
            .add(conversation::Column::FileId.eq(owner.file_id))
            .add(conversation::Column::UserId.eq(owner.user_id));
        if let Some((changed, id)) = &after {
            let same_moment = Condition::all()
                .add(conversation::Column::UpdatedAt.eq(*changed))
                .add(conversation::Column::Id.gt(id.as_str()));
            let earlier = conversation::Column::UpdatedAt.lt(*changed);
            wanted = wanted.add(Condition::any().add(earlier).add(same_moment));
        }
        Ok(conversation::Entity::find()
            .filter(wanted)
            .order_by_desc(conversation::Column::UpdatedAt)
            .order_by_asc(conversation::Column::Id)
            .limit(u64::from(limit) + 1)
            .all(&self.db)
            .await?)
    }

    /// Counts a new turn, unless the conversation holds `max_turns` already, and answers its
    /// number. One conditional update: two turns cannot both take the last place.
    pub async fn begin_turn(
        &self,
        owner: Owner<'_>,
        id: &str,
        max_turns: u32,
        now: DateTime<Utc>,
    ) -> Result<Option<u32>, ConversationError> {
        ensure_ids(owner, Some(id))?;
        let below = i32::try_from(max_turns).unwrap_or(i32::MAX);
        let counted = conversation::Entity::update_many()
            .col_expr(
                conversation::Column::Turns,
                Expr::col(conversation::Column::Turns).add(1),
            )
            .col_expr(conversation::Column::UpdatedAt, Expr::value(now))
            .filter(owned(owner, id))
            .filter(conversation::Column::Turns.lt(below))
            .exec(&self.db)
            .await?;
        let Some(found) = self.find(owner, id).await? else {
            return Ok(None);
        };
        if counted.rows_affected == 0 {
            return Err(ConversationError::Full(max_turns));
        }
        Ok(Some(u32::try_from(found.turns).unwrap_or(0)))
    }

    /// Appends one message to a conversation the caller has just found as the owner's.
    pub async fn append(
        &self,
        conversation_id: &str,
        turn: u32,
        message: NewMessage,
        now: DateTime<Utc>,
    ) -> Result<Message, ConversationError> {
        if !is_id(conversation_id) {
            return Err(ConversationError::Invalid("an id is malformed"));
        }
        let bounded = |value: Option<String>, max: usize| value.map(|text| cleaned(&text, max));
        let row = assistant_message::ActiveModel {
            id: ActiveValue::NotSet,
            conversation_id: ActiveValue::Set(conversation_id.to_owned()),
            turn: ActiveValue::Set(i32::try_from(turn).unwrap_or(i32::MAX)),
            role: ActiveValue::Set(message.role.as_str().to_owned()),
            text: ActiveValue::Set(bounded(message.text, crate::MAX_TEXT_CHARS)),
            tool: ActiveValue::Set(bounded(message.tool, 128)),
            arguments: ActiveValue::Set(bounded(message.arguments, MAX_ARGUMENTS_CHARS)),
            outcome: ActiveValue::Set(bounded(message.outcome, 32)),
            summary: ActiveValue::Set(bounded(message.summary, MAX_SUMMARY_CHARS)),
            proposal_id: ActiveValue::Set(message.proposal_id.filter(|id| is_id(id))),
            created_at: ActiveValue::Set(now),
        };
        Message::try_from(row.insert(&self.db).await?)
    }

    /// Deletes the owner's conversation and its messages. False when there was none.
    pub async fn delete(&self, owner: Owner<'_>, id: &str) -> Result<bool, ConversationError> {
        ensure_ids(owner, Some(id))?;
        let gone = conversation::Entity::delete_many()
            .filter(owned(owner, id))
            .exec(&self.db)
            .await?;
        Ok(gone.rows_affected > 0)
    }
}
