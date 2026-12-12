use fgbudget_auth::Actor;
use fgbudget_logging::LogQuery as Wanted;
use fgbudget_wire::{LogEntryData, LogPageQuery};
use fgbudget_wire_meta::{ApiError, Cursor, CursorPage, PageLimits, ResponseData};

use super::data::{ensure_range, ensure_reader, entry_data, level_of, order_of};
use super::source::Source;
use crate::Observe;
use crate::paging::Paging;

/// One page of the server's log by cursor, newest first unless asked otherwise: from the
/// stored log when it is kept, else from the buffer. A record's `seq` rises with each
/// record, so it is the order and its own tiebreak. Admins only.
pub async fn handle(
    observe: &Observe,
    actor: &Actor,
    pages: &PageLimits,
    query: LogPageQuery,
) -> Result<ResponseData<CursorPage<LogEntryData>>, ApiError> {
    ensure_reader(actor)?;
    ensure_range(query.since, query.until)?;
    let paging = Paging::of(pages, query.size, query.after.as_deref())?;
    let cursor = paging.after.as_ref().map(Cursor::id_number::<u64>);
    let wanted = Wanted {
        level: query.level.map(level_of),
        target_prefix: query.target,
        text: query.text,
        request_id: query.request_id,
        since_ms: query.since,
        until_ms: query.until,
    };
    let source = Source::of(observe);
    let order = order_of(query.order);
    let entries = source
        .page(&wanted, order, cursor.transpose()?, paging.size)
        .await?;
    Ok(ResponseData::from_data(CursorPage::cut(
        entries,
        paging.size,
        |entry| Cursor::of_id(entry.seq),
        entry_data,
    )))
}
