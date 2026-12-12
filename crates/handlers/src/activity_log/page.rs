use std::collections::HashMap;

use fgbudget_auth::Actor;
use fgbudget_guards::ensure_admin;
use fgbudget_orm::{activity_entry, file};
use fgbudget_queries::{ActivityFilter, page_activity};
use fgbudget_wire::{ActivityData, ActivityPageQuery};
use fgbudget_wire_meta::{ApiError, Cursor, CursorPage, ResponseData};

use crate::AppState;
use crate::filing::names;
use crate::paging::Paging;

fn activity_data(entry: activity_entry::Model, names: &HashMap<String, String>) -> ActivityData {
    ActivityData {
        id: entry.id,
        at: entry.at.timestamp(),
        actor: entry.actor,
        user: entry.user_id.and_then(|id| names.get(&id).cloned()),
        action: entry.action,
        subject: entry.subject,
        detail: entry
            .detail
            .and_then(|detail| serde_json::from_str(&detail).ok()),
    }
}

/// One page of what features did to a budget, newest first, by cursor, of one action code
/// and one user's when the query names them. Admins only, as Settings shows it; a key acts
/// as the person who minted it.
pub async fn handle(
    state: &AppState,
    actor: &Actor,
    file: &file::Model,
    query: ActivityPageQuery,
) -> Result<ResponseData<CursorPage<ActivityData>>, ApiError> {
    ensure_admin(actor)
        .map_err(|_| ApiError::unauthorized("Only an admin may read the activity log"))?;
    let paging = Paging::of(&state.pages, query.size, query.after.as_deref())?;
    let after = match &paging.after {
        Some(cursor) => Some(cursor.id_number::<i64>()?),
        None => None,
    };
    let filter = ActivityFilter {
        action: query.action.as_deref(),
        user_id: query.user.as_deref(),
    };
    let entries = page_activity(&state.db, &file.id, filter, after, paging.size).await?;
    let people = entries.iter().filter_map(|entry| entry.user_id.as_deref());
    let names = names(&state.db, people).await?;
    Ok(ResponseData::from_data(CursorPage::cut(
        entries,
        paging.size,
        |entry| Cursor::of_id(entry.id),
        |entry| activity_data(entry, &names),
    )))
}
