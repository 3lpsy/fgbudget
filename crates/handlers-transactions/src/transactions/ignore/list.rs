use fgbudget_handlers::paging::Paging;

use super::handle::group_id;
use fgbudget_extractors::ReadBudget;
use fgbudget_orm::DbConnection;
use fgbudget_queries::ignored_page;
use fgbudget_wire::{IgnoredTransactionData, ScopedPageQuery};
use fgbudget_wire_meta::{ApiError, Cursor, CursorPage, PageLimits, ResponseData};

pub async fn list(
    db: &DbConnection,
    budget: &ReadBudget<'_>,
    pages: &PageLimits,
    query: ScopedPageQuery,
) -> Result<ResponseData<CursorPage<IgnoredTransactionData>>, ApiError> {
    let page = Paging::of(pages, query.size, query.after.as_deref())?;
    let after = page
        .after
        .map(|cursor| cursor.id_number::<i64>())
        .transpose()?;
    let rows = ignored_page(
        db,
        &budget.file().id,
        group_id(budget.file())?,
        after,
        page.size,
    )
    .await?;
    Ok(ResponseData::from_data(CursorPage::cut(
        rows,
        page.size,
        |row| Cursor::of_id(row.id),
        |row| IgnoredTransactionData {
            id: row.root_id,
            date: row.date,
            account_name: row.account_name,
            payee_name: row.payee_name,
            amount: row.amount,
            ignored_at: row.ignored_at,
            member_count: row.member_count as u32,
        },
    )))
}
