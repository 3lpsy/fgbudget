use axum::Json;
use axum::extract::State;
use fgbudget_extractors::{Actor, Body, BudgetScope};
use fgbudget_handlers::AppState;
use fgbudget_handlers::settings;
use fgbudget_wire::api::{
    ABOUT, CATEGORIZER, LOCALE, MEMBERS, PROPOSAL_SETTINGS, RECEIPT_INBOX, RECURRING_SETTINGS,
    RUM_CONFIG, STATUS,
};
use fgbudget_wire::{
    AboutData, CategorizerData, LocaleData, MemberData, ProposalSettingsData, ReceiptInboxData,
    RumConfigData, StatusData,
};

use crate::reply::Reply;
use fgbudget_route_table::{Protocol, Route, Routes};

pub(crate) fn routes() -> Vec<Route> {
    Routes::new(Protocol::Api)
        .read(fgbudget_wire::api::SERVER_CONFIG, server_config)
        .patch(fgbudget_wire::api::SERVER_CONFIG, update_server_config)
        .read(MEMBERS, members)
        .read(RECEIPT_INBOX, receipt_inbox)
        .read(CATEGORIZER, categorizer)
        .read(PROPOSAL_SETTINGS, proposal_settings)
        .read(RECURRING_SETTINGS, recurring_settings)
        .public_get(ABOUT, about)
        .read(RUM_CONFIG, rum_config)
        .read(LOCALE, locale)
        .read(STATUS, status)
        .done()
}

/// GET /members. The file's row is enough: the budget itself is not opened.
async fn members(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
) -> Reply<Vec<MemberData>> {
    let answer = settings::members::handle(&state.db, &actor, scope.file()).await?;
    Ok(Json(answer))
}

/// GET /receipt-inbox
async fn receipt_inbox(
    State(state): State<AppState>,
    scope: BudgetScope,
) -> Reply<ReceiptInboxData> {
    let answer = settings::receipt_inbox::handle(&state.db, &scope.file().id).await?;
    Ok(Json(answer))
}

/// GET /categorizer. About the server, not a budget.
async fn categorizer(State(state): State<AppState>) -> Reply<CategorizerData> {
    Ok(Json(settings::categorizer::handle(&state)))
}

async fn proposal_settings(State(state): State<AppState>) -> Reply<ProposalSettingsData> {
    Ok(Json(settings::engines::proposals(&state)))
}

async fn recurring_settings(
    State(state): State<AppState>,
) -> Reply<fgbudget_wire::RecurringSettingsData> {
    Ok(Json(settings::engines::recurring(&state)))
}

/// GET /about. Public.
async fn about(State(state): State<AppState>) -> Reply<AboutData> {
    Ok(Json(settings::about::handle(&state)))
}

/// GET /rum-config. Any signed-in caller: the client token is public to every viewer, never
/// to an anonymous one.
async fn rum_config(State(state): State<AppState>, _actor: Actor) -> Reply<RumConfigData> {
    Ok(Json(settings::rum::handle(&state)))
}

/// GET /locale
async fn locale(scope: BudgetScope) -> Reply<LocaleData> {
    let mut budget = scope.read().await?;
    Ok(Json(settings::locale::handle(&mut budget).await?))
}

/// GET /status. Any signed-in actor: it says what is on, never how it is set up, and lists
/// the jobs of the budgets that actor may open.
async fn status(State(state): State<AppState>, actor: Actor) -> Reply<StatusData> {
    Ok(Json(settings::status::handle(&state, &actor).await?))
}

async fn server_config(
    State(state): State<AppState>,
    actor: Actor,
) -> Reply<fgbudget_wire::ServerConfigData> {
    Ok(Json(fgbudget_wire_meta::ResponseData::from_data(
        settings::config::read(&state, &actor).await?,
    )))
}
async fn update_server_config(
    State(state): State<AppState>,
    actor: Actor,
    Body(input): Body<fgbudget_wire::ServerConfigInput>,
) -> Reply<fgbudget_wire::ServerConfigData> {
    Ok(Json(fgbudget_wire_meta::ResponseData::from_data(
        settings::config::update(&state, &actor, input).await?,
    )))
}
