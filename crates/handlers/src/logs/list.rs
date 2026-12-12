use fgbudget_auth::Actor;
use fgbudget_logging::LogQuery as Wanted;
use fgbudget_wire::{LogEntryData, LogQuery};
use fgbudget_wire_meta::{ApiError, Pagination, Paginator, ResponseData};

use super::data::{ensure_range, ensure_reader, entry_data, level_of, order_of};
use super::source::Source;
use crate::Observe;

/// One numbered page of the server's log, newest first unless asked otherwise: from the
/// stored log when it is kept, else from the buffer. Admins only: a log line can name any
/// user and any budget.
pub async fn handle(
    observe: &Observe,
    actor: &Actor,
    query: LogQuery,
) -> Result<ResponseData<Vec<LogEntryData>>, ApiError> {
    ensure_reader(actor)?;
    ensure_range(query.since, query.until)?;
    let pagination = Pagination {
        page: query.page,
        size: query.size,
    };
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
    let (entries, total) = source
        .search(&wanted, order, query.page, query.size)
        .await?;
    let data = entries.into_iter().map(entry_data).collect();
    Ok(ResponseData::from_page(
        data,
        Paginator::new(&pagination, total),
    ))
}
