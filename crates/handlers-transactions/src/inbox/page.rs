use std::sync::Arc;

use chrono::Utc;
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::errors::inbox_error;
use fgbudget_handlers::lookup::Lookup;
use fgbudget_handlers::paging::{Paging, key_moment, moment_key};
use fgbudget_inbox::InboxPage;
use fgbudget_orm::inbox_item::Kind;
use fgbudget_wire::{InboxItemData, InboxKindName, InboxPageQuery};
use fgbudget_wire_meta::{ApiError, Cursor, CursorPage, PageLimits, ResponseData};
use fgbudget_worker_api::WorkerControl;

use super::data::item_data;

fn kind_of(name: InboxKindName) -> Kind {
    match name {
        InboxKindName::Categorize => Kind::Categorize,
        InboxKindName::Receipt => Kind::Receipt,
        InboxKindName::Duplicate => Kind::Duplicate,
    }
}

/// One page of the waiting items by cursor, newest first and then by id. The page's
/// transactions are read together. A server built without an inbox has an empty one.
pub async fn handle(
    bridge: Option<&Arc<dyn WorkerControl>>,
    scope: &BudgetScope,
    pages: &PageLimits,
    query: InboxPageQuery,
) -> Result<ResponseData<CursorPage<InboxItemData>>, ApiError> {
    let paging = Paging::of(pages, query.size, query.after.as_deref())?;
    let after = match paging.after {
        Some(cursor) => Some((key_moment(&cursor)?, cursor.id)),
        None => None,
    };
    let Some(worker) = bridge else {
        return Ok(ResponseData::from_data(CursorPage::empty()));
    };
    let wanted = InboxPage {
        kind: query.kind.map(kind_of),
        after,
        limit: paging.size,
    };
    // The inbox takes the budget itself, so it is read before this request opens it.
    let inbox = worker.inbox();
    let listed = inbox.page(&scope.file().id, Utc::now(), &wanted).await;
    let listed = listed.map_err(inbox_error)?;
    let mut budget = scope.read().await?;
    let lookup = Lookup::load(budget.db().await?).await?;
    let items = listed.items.into_iter();
    Ok(ResponseData::from_data(CursorPage {
        items: items.map(|item| item_data(item, &lookup)).collect(),
        next: listed
            .next
            .map(|(opened, id)| Cursor::new(moment_key(opened), id).encode()),
    }))
}
