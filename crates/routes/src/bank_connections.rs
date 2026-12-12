use axum::Json;
use axum::extract::State;
use fgbudget_extractors::{Actor, Body, BudgetScope, EntityId, ExternalAccountId, Query};
use fgbudget_handlers::AppState;
use fgbudget_handlers::bank;
use fgbudget_wire::api::{
    BANK_CONNECTION, BANK_CONNECTION_ACCOUNTS, BANK_CONNECTION_ACCOUNTS_PAGE,
    BANK_CONNECTION_EXPORT_RANGE, BANK_CONNECTION_LINK, BANK_CONNECTION_RECONNECT,
    BANK_CONNECTION_SYNC_RANGE, BANK_CONNECTIONS, BANK_CONNECTIONS_PAGE, BANK_SYNC,
};
use fgbudget_wire::{
    BankConnectionData, BankConnectionsData, BankLinkPutData, BankRangeData, BankRangeExportData,
    BankRangeExportInputData, BankRangeSyncData, BankTokenData, ProviderAccountsData,
    ProviderAccountsPageData, ScopedPageQuery, SyncRequestData,
};
use fgbudget_wire_meta::CursorPage;

use crate::reply::{Created, Reply, created};
use fgbudget_route_table::{Protocol, Route, Routes};

pub(crate) fn routes() -> Vec<Route> {
    Routes::new(Protocol::Api)
        .read(BANK_CONNECTIONS, list)
        .read(BANK_CONNECTIONS_PAGE, page)
        .post(BANK_CONNECTIONS, post)
        .long()
        .post(BANK_SYNC, sync)
        .post(BANK_CONNECTION_SYNC_RANGE, sync_range)
        .long()
        .post(BANK_CONNECTION_EXPORT_RANGE, export_range)
        .long()
        .post(BANK_CONNECTION_RECONNECT, reconnect)
        .long()
        .delete(BANK_CONNECTION, delete)
        .read(BANK_CONNECTION_ACCOUNTS, accounts)
        .long()
        .read(BANK_CONNECTION_ACCOUNTS_PAGE, accounts_page)
        .long()
        .put(BANK_CONNECTION_LINK, put_link)
        .delete(BANK_CONNECTION_LINK, delete_link)
        .done()
}

/// GET /bank-connections
async fn list(State(state): State<AppState>, scope: BudgetScope) -> Reply<BankConnectionsData> {
    let answer = bank::list::handle(state.bridge.as_ref(), scope.file()).await?;
    Ok(Json(answer))
}

/// GET /bank-connections/page?size=&after=
async fn page(
    State(state): State<AppState>,
    scope: BudgetScope,
    Query(query): Query<ScopedPageQuery>,
) -> Reply<CursorPage<BankConnectionData>> {
    let (bridge, pages) = (state.bridge.as_ref(), &state.pages);
    let answer = bank::page::handle(bridge, scope.file(), pages, query).await?;
    Ok(Json(answer))
}

/// POST /bank-connections. The body is a credential: nothing here logs it.
async fn post(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    Body(data): Body<BankTokenData>,
) -> Created<BankConnectionData> {
    created(bank::post::handle(state.bridge.as_ref(), &actor, scope.file(), data).await?)
}

/// POST /bank-connections/sync
async fn sync(State(state): State<AppState>, scope: BudgetScope) -> Reply<SyncRequestData> {
    let answer = bank::sync::handle(state.bridge.as_ref(), scope.file()).await?;
    Ok(Json(answer))
}

/// POST /bank-connections/{id}/sync-range
async fn sync_range(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    EntityId(id): EntityId,
    Body(data): Body<BankRangeData>,
) -> Reply<BankRangeSyncData> {
    let (bridge, file) = (state.bridge.as_ref(), scope.file());
    let answer = bank::sync_range::handle(bridge, &actor, file, &id, data).await?;
    Ok(Json(answer))
}

/// POST /bank-connections/{id}/export-range
async fn export_range(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    EntityId(id): EntityId,
    Body(data): Body<BankRangeExportInputData>,
) -> Reply<BankRangeExportData> {
    let (bridge, file) = (state.bridge.as_ref(), scope.file());
    let answer = bank::export_range::handle(bridge, &actor, file, &id, data).await?;
    Ok(Json(answer))
}

/// POST /bank-connections/{id}/reconnect
async fn reconnect(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    EntityId(id): EntityId,
    Body(data): Body<BankTokenData>,
) -> Reply<()> {
    let bridge = state.bridge.as_ref();
    let answer = bank::reconnect::handle(bridge, &actor, scope.file(), &id, data).await?;
    Ok(Json(answer))
}

/// DELETE /bank-connections/{id}
async fn delete(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    EntityId(id): EntityId,
) -> Reply<()> {
    let bridge = state.bridge.as_ref();
    Ok(Json(
        bank::delete::handle(bridge, &actor, scope.file(), &id).await?,
    ))
}

/// GET /bank-connections/{id}/accounts
async fn accounts(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    EntityId(id): EntityId,
) -> Reply<ProviderAccountsData> {
    let bridge = state.bridge.as_ref();
    Ok(Json(
        bank::accounts::handle(bridge, &actor, scope.file(), &id).await?,
    ))
}

/// GET /bank-connections/{id}/accounts/page?size=&after=
async fn accounts_page(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    EntityId(id): EntityId,
    Query(query): Query<ScopedPageQuery>,
) -> Reply<ProviderAccountsPageData> {
    let (bridge, file) = (state.bridge.as_ref(), scope.file());
    let answer =
        bank::accounts_page::handle(bridge, &actor, file, &id, &state.pages, query).await?;
    Ok(Json(answer))
}

/// PUT /bank-connections/{id}/links/{external_id}
async fn put_link(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    EntityId(id): EntityId,
    ExternalAccountId(external_id): ExternalAccountId,
    Body(data): Body<BankLinkPutData>,
) -> Reply<()> {
    let (bridge, file) = (state.bridge.as_ref(), scope.file());
    let answer =
        bank::put_link::handle(bridge, &actor, file, (id.as_str(), external_id), data).await?;
    Ok(Json(answer))
}

/// DELETE /bank-connections/{id}/links/{external_id}
async fn delete_link(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    EntityId(id): EntityId,
    ExternalAccountId(external_id): ExternalAccountId,
) -> Reply<()> {
    let (bridge, file) = (state.bridge.as_ref(), scope.file());
    let answer = bank::delete_link::handle(bridge, &actor, file, &id, &external_id).await?;
    Ok(Json(answer))
}
