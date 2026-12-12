use chrono::DateTime;
use fgbudget_auth::Actor;
use fgbudget_conversations::{Conversations, Owner};
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_wire::{ConversationData, ConversationDetailData, ScopedPageQuery};
use fgbudget_wire_meta::{ApiError, Cursor, CursorPage, ResponseData};

use crate::about::enabled;
use crate::data::{conversation_data, message_data, not_found, store_error};

/// The caller's own conversations in this budget. Nobody else's are ever read, an
/// administrator's request included.
pub(crate) fn owner<'a>(actor: &'a Actor, scope: &'a BudgetScope) -> Owner<'a> {
    Owner {
        file_id: &scope.file().id,
        user_id: &actor.user_id,
    }
}

/// One page of the caller's conversations, last changed first. Empty while the assistant
/// is off.
pub(crate) async fn page(
    state: &AppState,
    actor: &Actor,
    scope: &BudgetScope,
    query: ScopedPageQuery,
) -> Result<ResponseData<CursorPage<ConversationData>>, ApiError> {
    let size = state.pages.size(query.size)?;
    let after = Cursor::of(query.after.as_deref())?;
    if state.assistant.is_none() {
        return Ok(ResponseData::from_data(CursorPage::empty()));
    }
    let after = match after {
        Some(cursor) => {
            let at = DateTime::from_timestamp_nanos(cursor.key_number::<i64>()?);
            Some((at, cursor.id))
        }
        None => None,
    };
    let store = Conversations::new(state.db.clone());
    let mut rows = store
        .page(owner(actor, scope), after, size)
        .await
        .map_err(store_error)?;
    let has_more = rows.len() > size as usize;
    rows.truncate(size as usize);
    let next = rows.last().filter(|_| has_more).map(|last| {
        let key = last.updated_at.timestamp_nanos_opt().unwrap_or_default();
        Cursor::new(key.to_string(), last.id.clone()).encode()
    });
    Ok(ResponseData::from_data(CursorPage {
        items: rows.iter().map(conversation_data).collect(),
        next,
    }))
}

/// One of the caller's conversations with every message, oldest first.
pub(crate) async fn get(
    state: &AppState,
    actor: &Actor,
    scope: &BudgetScope,
    id: &str,
) -> Result<ResponseData<ConversationDetailData>, ApiError> {
    enabled(state)?;
    let store = Conversations::new(state.db.clone());
    let read = store.read(owner(actor, scope), id).await;
    let (conversation, messages) = read.map_err(store_error)?.ok_or_else(not_found)?;
    Ok(ResponseData::from_data(ConversationDetailData {
        conversation: conversation_data(&conversation),
        messages: messages.iter().map(message_data).collect(),
    }))
}

/// Deletes one of the caller's conversations and its messages. Its proposals stay.
pub(crate) async fn delete(
    state: &AppState,
    actor: &Actor,
    scope: &BudgetScope,
    id: &str,
) -> Result<ResponseData<()>, ApiError> {
    enabled(state)?;
    let store = Conversations::new(state.db.clone());
    let is_deleted = store.delete(owner(actor, scope), id).await;
    if !is_deleted.map_err(store_error)? {
        return Err(not_found());
    }
    tracing::info!(budget_id = %scope.file().id, conversation_id = %id, "assistant conversation deleted");
    Ok(ResponseData::from_data(()))
}
