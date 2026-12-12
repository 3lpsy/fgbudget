use fgbudget_actual_queries::{PayeePage, payee_page, payee_usage};
use fgbudget_extractors::ReadBudget;
use fgbudget_wire::{PayeeData, SearchPageQuery};
use fgbudget_wire_meta::{ApiError, Cursor, CursorPage, PageLimits, ResponseData, take_page};

use fgbudget_handlers::accounts::count;
use fgbudget_handlers::errors::read_error;
use fgbudget_handlers::lookup::category_names;
use fgbudget_handlers::paging::Paging;
use fgbudget_handlers_rules::{payee_categories, stored_rules};

/// One page of the payees a person can pick, by name and then by id. The counts and dates
/// are read for the page's payees alone, in one statement.
pub async fn handle(
    budget: &mut ReadBudget<'_>,
    pages: &PageLimits,
    query: SearchPageQuery,
) -> Result<ResponseData<CursorPage<PayeeData>>, ApiError> {
    let paging = Paging::of(pages, query.size, query.after.as_deref())?;
    let wanted = PayeePage {
        search: query.wanted().map(str::to_owned),
        after: paging.after.map(|cursor| (cursor.key, cursor.id)),
        limit: paging.size,
    };
    let live = budget.db().await?;
    let mut found = payee_page(live, &wanted).await.map_err(read_error)?;
    let has_more = take_page(&mut found, paging.size);
    let last = found.last().filter(|_| has_more);
    let next = last.map(|payee| Cursor::new(&payee.name, &payee.id).encode());
    let ids: Vec<String> = found.iter().map(|payee| payee.id.clone()).collect();
    let usage = payee_usage(live, &ids).await.map_err(read_error)?;
    let rule_categories = payee_categories(&stored_rules(live).await?);
    let categories = category_names(live).await?;
    let items = found.into_iter().map(|payee| {
        let used = usage.get(&payee.id);
        PayeeData {
            transaction_count: count(used.map_or(0, |used| used.count)),
            last_used: used
                .and_then(|used| used.last_used)
                .map(|date| date.to_string()),
            rule_category_name: rule_categories
                .get(&payee.id)
                .and_then(|category| categories.get(category).cloned()),
            id: payee.id,
            name: payee.name,
        }
    });
    Ok(ResponseData::from_data(CursorPage {
        items: items.collect(),
        next,
    }))
}
