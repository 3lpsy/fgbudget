use fgbudget_actual_math::Month;
use fgbudget_auth::Actor;
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::{AppState, accounts, bank, months, reports, session};
use fgbudget_handlers_categories as categories;
use fgbudget_handlers_mail as mail;
use fgbudget_handlers_payees as payees;
use fgbudget_handlers_proposals::proposals;
use fgbudget_handlers_recurring as recurring;
use fgbudget_handlers_rules as rules;
use fgbudget_handlers_transactions::{inbox, transactions};
use fgbudget_wire_meta::{ApiError, PageLimits, ResponsableData, ResponseData};
use serde::de::DeserializeOwned;
use serde_json::{Value as Json, json};
use validator::Validate;

use super::Read;
use crate::props::DEFAULT_PAGE_ROWS;

/// The budgets the caller may open: the one read that names no budget.
pub(crate) async fn budgets(state: &AppState, actor: &Actor) -> Result<Json, ApiError> {
    let answer = session::budgets::handle(&state.db, actor, &state.scope).await?;
    listed("budgets", answer)
}

/// Answers a read through the API's own handler, with the arguments as that route's query.
pub(crate) async fn run(
    state: &AppState,
    scope: &BudgetScope,
    actor: &Actor,
    read: Read,
    arguments: Json,
) -> Result<Json, ApiError> {
    let pages = &state.pages;
    match read {
        Read::Detail(read) => super::detail_run::run(state, scope, actor, read, arguments).await,
        Read::Budgets => Err(ApiError::panic("Internal server error")),
        Read::Accounts => {
            let mut budget = scope.read().await?;
            let bank = state.bridge.as_ref().and_then(|worker| worker.bank());
            listed(
                "accounts",
                accounts::list::handle(&state.db, &mut budget, bank).await?,
            )
        }
        Read::Spending => {
            let query = query(arguments)?;
            let mut budget = scope.read().await?;
            data(reports::spending::handle(&mut budget, query).await?)
        }
        Read::BankStatus => {
            let query = query(paged(arguments, pages))?;
            let page =
                bank::page::handle(state.bridge.as_ref(), scope.file(), pages, query).await?;
            let page = page
                .data
                .ok_or_else(|| ApiError::panic("Internal server error"))?;
            let items:Vec<_>=page.items.into_iter().map(|link|json!({
                "id":link.id,"institution":link.institution,"state":link.state,"last_sync_at":link.last_sync_at,
                "feeds":link.feeds
            })).collect();
            let enabled = state
                .bridge
                .as_ref()
                .and_then(|worker| worker.bank())
                .is_some();
            Ok(json!({"enabled":enabled,"items":items,"next":page.next}))
        }
        Read::Categories => {
            let mut budget = scope.read().await?;
            listed(
                "groups",
                categories::list_groups::handle(&mut budget).await?,
            )
        }
        Read::Month => {
            let month = arguments.get("month").and_then(Json::as_str);
            let month = month.and_then(|text| text.parse::<Month>().ok());
            let month =
                month.ok_or_else(|| ApiError::invalid("month: A month is written YYYY-MM"))?;
            let mut budget = scope.read().await?;
            data(months::get::handle(&state.db, &mut budget, month).await?)
        }
        Read::Transactions => {
            let query = query(paged(arguments, pages))?;
            let mut budget = scope.read().await?;
            data(transactions::list::handle(&state.db, &mut budget, pages, query).await?)
        }
        Read::Payees => {
            let query = query(paged(arguments, pages))?;
            let mut budget = scope.read().await?;
            data(payees::page::handle(&mut budget, pages, query).await?)
        }
        Read::Rules => {
            let query = query(paged(arguments, pages))?;
            let mut budget = scope.read().await?;
            data(rules::page::handle(state, &mut budget, pages, query).await?)
        }
        Read::Recurring => {
            let query = query(paged(arguments, pages))?;
            data(recurring::page::handle(state, scope, query).await?)
        }
        Read::Upcoming => data(recurring::upcoming::handle(state, scope, query(arguments)?).await?),
        Read::Inbox => {
            let query = query(paged(arguments, pages))?;
            data(inbox::page::handle(state.bridge.as_ref(), scope, pages, query).await?)
        }
        Read::MailSummary => data(mail::summary::handle(state, scope).await?),
        Read::Mail => {
            let query = query(paged(arguments, pages))?;
            data(mail::page::handle(state, scope, query).await?)
        }
        Read::Proposals => {
            let query = query(paged(arguments, pages))?;
            data(proposals::page::handle(state, scope.file(), query).await?)
        }
    }
}

/// A tool's page holds fewer rows than the API's by default, and never more than it allows.
pub(super) fn paged(mut arguments: Json, pages: &PageLimits) -> Json {
    if let Json::Object(map) = &mut arguments {
        let size = DEFAULT_PAGE_ROWS.min(pages.max_size);
        map.entry("size").or_insert(json!(size));
    }
    arguments
}

/// The arguments as the route's own query type, validated as the route validates it.
pub(crate) fn query<T: DeserializeOwned + Validate>(arguments: Json) -> Result<T, ApiError> {
    // Serde's words can repeat what was sent; the schema check named the field already.
    let query: T = serde_json::from_value(arguments)
        .map_err(|_| ApiError::parsing("The arguments do not fit the tool"))?;
    query.validate()?;
    Ok(query)
}

pub(crate) fn data<T: ResponsableData>(answer: ResponseData<T>) -> Result<Json, ApiError> {
    let data = answer
        .data
        .ok_or_else(|| ApiError::panic("Internal server error"))?;
    serde_json::to_value(data).map_err(|_| ApiError::panic("Internal server error"))
}

// A list is answered inside an object, which is what a tool's result must be.
pub(super) fn listed<T: ResponsableData>(
    key: &str,
    answer: ResponseData<T>,
) -> Result<Json, ApiError> {
    Ok(json!({ key: data(answer)? }))
}
