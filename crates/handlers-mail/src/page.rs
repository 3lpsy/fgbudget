use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_handlers::paging::{Paging, key_moment, moment_key};
use fgbudget_mail::{MessagePage, page_messages};
use fgbudget_wire::{MailMessageData, MailPageQuery};
use fgbudget_wire_meta::{ApiError, Cursor, CursorPage, ResponseData};

use super::data::{mail_error, message_data, service, state_of};

/// One page of a budget's received mail, newest first. Empty while the feature is off.
pub async fn handle(
    state: &AppState,
    scope: &BudgetScope,
    query: MailPageQuery,
) -> Result<ResponseData<CursorPage<MailMessageData>>, ApiError> {
    let paging = Paging::of(&state.pages, query.size, query.after.as_deref())?;
    if service(state).is_none() {
        return Ok(ResponseData::from_data(CursorPage {
            items: Vec::new(),
            next: None,
        }));
    }
    let after = match &paging.after {
        Some(cursor) => Some((key_moment(cursor)?, cursor.id.clone())),
        None => None,
    };
    // The store reads one past the page, which says whether another follows.
    let page = MessagePage {
        state: query.state.map(state_of),
        search: query.wanted().map(str::to_owned),
        after,
        limit: paging.size,
    };
    let mut found = page_messages(&state.db, &scope.file().id, &page)
        .await
        .map_err(mail_error)?;
    let size = paging.size as usize;
    let next = (found.len() > size)
        .then(|| found.get(size.saturating_sub(1)))
        .flatten()
        .map(|last| Cursor::new(moment_key(last.received_at), last.id.clone()).encode());
    found.truncate(size);
    Ok(ResponseData::from_data(CursorPage {
        items: found.into_iter().map(message_data).collect(),
        next,
    }))
}
