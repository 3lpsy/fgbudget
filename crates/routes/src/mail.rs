use axum::Json;
use axum::extract::State;
use axum::response::Response;
use fgbudget_extractors::{Actor, AttachmentIndex, Body, BudgetScope, EntityId, Query};
use fgbudget_handlers::AppState;
use fgbudget_handlers_mail as mail;
use fgbudget_route_table::{Protocol, Route, Routes};
use fgbudget_wire::api::{
    MAIL, MAIL_ASSIGN, MAIL_ATTACHMENT, MAIL_BULK, MAIL_CREATE, MAIL_MESSAGE, MAIL_PAGE,
    MAIL_SETTINGS, MAIL_SUMMARY, MAIL_UNDO,
};
use fgbudget_wire::{
    MailAssignData, MailBulkData, MailBulkResultData, MailDetailData, MailMessageData,
    MailPageQuery, MailSettingsData, MailStoreData, MailSummaryData, MailUpdateData,
};
use fgbudget_wire_meta::{ApiError, CursorPage};

use crate::reply::{Created, Reply, created};

pub(crate) fn routes() -> Vec<Route> {
    Routes::new(Protocol::Api)
        .read(MAIL_SUMMARY, summary)
        .read(MAIL_PAGE, page)
        // A pasted message, or one read again, waits on the mail model.
        .post(MAIL, post)
        .long()
        .post(MAIL_BULK, bulk)
        .long()
        .put(MAIL_SETTINGS, settings)
        .read(MAIL_MESSAGE, get)
        .patch(MAIL_MESSAGE, patch)
        .delete(MAIL_MESSAGE, delete)
        .read(MAIL_ATTACHMENT, attachment)
        .post(MAIL_ASSIGN, assign)
        .post(MAIL_CREATE, create)
        .post(MAIL_UNDO, undo)
        .done()
}

/// GET /mail/summary
async fn summary(State(state): State<AppState>, scope: BudgetScope) -> Reply<MailSummaryData> {
    Ok(Json(mail::summary::handle(&state, &scope).await?))
}

/// GET /mail/page?state=&search=&size=&after=
async fn page(
    State(state): State<AppState>,
    scope: BudgetScope,
    Query(query): Query<MailPageQuery>,
) -> Reply<CursorPage<MailMessageData>> {
    Ok(Json(mail::page::handle(&state, &scope, query).await?))
}

/// POST /mail
async fn post(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    Body(data): Body<MailStoreData>,
) -> Created<MailDetailData> {
    created(mail::post::handle(&state, &actor, &scope, data).await?)
}

/// POST /mail/bulk
async fn bulk(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    Body(data): Body<MailBulkData>,
) -> Reply<MailBulkResultData> {
    Ok(Json(
        mail::bulk::handle(&state, &actor, &scope, data).await?,
    ))
}

/// PUT /mail/settings
async fn settings(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    Body(data): Body<MailSettingsData>,
) -> Reply<()> {
    Ok(Json(
        mail::settings::handle(&state, &actor, &scope, data).await?,
    ))
}

/// GET /mail/messages/{id}
async fn get(
    State(state): State<AppState>,
    scope: BudgetScope,
    EntityId(id): EntityId,
) -> Reply<MailDetailData> {
    Ok(Json(mail::get::handle(&state, &scope, &id).await?))
}

/// PATCH /mail/messages/{id}
async fn patch(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    EntityId(id): EntityId,
    Body(data): Body<MailUpdateData>,
) -> Reply<MailDetailData> {
    Ok(Json(
        mail::patch::handle(&state, &actor, &scope, &id, data).await?,
    ))
}

/// DELETE /mail/messages/{id}
async fn delete(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    EntityId(id): EntityId,
) -> Reply<()> {
    Ok(Json(
        mail::delete::handle(&state, &actor, &scope, &id).await?,
    ))
}

/// GET /mail/messages/{id}/attachments/{index}: the file, as a download.
async fn attachment(
    State(state): State<AppState>,
    scope: BudgetScope,
    EntityId(id): EntityId,
    AttachmentIndex(index): AttachmentIndex,
) -> Result<Response, ApiError> {
    mail::attachment::handle(&state, &scope, &id, index).await
}

/// POST /mail/messages/{id}/assign
async fn assign(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    EntityId(id): EntityId,
    Body(data): Body<MailAssignData>,
) -> Reply<MailDetailData> {
    Ok(Json(
        mail::assign::handle(&state, &actor, &scope, &id, data).await?,
    ))
}

/// POST /mail/messages/{id}/create
async fn create(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    EntityId(id): EntityId,
) -> Reply<MailDetailData> {
    Ok(Json(
        mail::create::handle(&state, &actor, &scope, &id).await?,
    ))
}

/// POST /mail/messages/{id}/undo
async fn undo(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    EntityId(id): EntityId,
) -> Reply<MailDetailData> {
    Ok(Json(mail::undo::handle(&state, &actor, &scope, &id).await?))
}
