use axum::Json;
use fgbudget_extractors::{BudgetScope, Query};
use fgbudget_handlers::reports;
use fgbudget_wire::api::REPORT_SPENDING;
use fgbudget_wire::{SpendingQuery, SpendingReportData};

use crate::reply::Reply;
use fgbudget_route_table::{Protocol, Route, Routes};

pub(crate) fn routes() -> Vec<Route> {
    Routes::new(Protocol::Api)
        .read(REPORT_SPENDING, spending)
        .done()
}

/// GET /reports/spending?from=YYYY-MM&to=YYYY-MM
async fn spending(
    scope: BudgetScope,
    Query(query): Query<SpendingQuery>,
) -> Reply<SpendingReportData> {
    let mut budget = scope.read().await?;
    Ok(Json(reports::spending::handle(&mut budget, query).await?))
}
