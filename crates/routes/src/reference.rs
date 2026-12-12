use axum::Json;
use axum::extract::State;
use fgbudget_extractors::{Actor, Body, BudgetScope, EntityId, Query};
use fgbudget_handlers::AppState;
use fgbudget_handlers_reference as reference;
use fgbudget_route_table::{Protocol, Route, Routes};
use fgbudget_wire::api::{
    REFERENCE, REFERENCE_CONTEXT, REFERENCE_DOCUMENT, REFERENCE_JOB, REFERENCE_JOBS,
    REFERENCE_PAGE, REFERENCE_PDF_TEXT, REFERENCE_SUMMARY,
};
use fgbudget_wire::{
    ReferenceContextData, ReferenceContextTestData, ReferenceDetailData, ReferenceDocumentData,
    ReferenceJobData, ReferenceJobStoreData, ReferencePageQuery, ReferenceStoreData,
    ReferenceSummaryData, ReferenceUpdateData,
};
use fgbudget_wire_meta::CursorPage;

use crate::reply::{Created, Reply, created};

pub(crate) fn routes() -> Vec<Route> {
    Routes::new(Protocol::Api)
        .read(REFERENCE_SUMMARY, summary)
        .read(REFERENCE_PAGE, page)
        .post(REFERENCE, post)
        .post(REFERENCE_PDF_TEXT, pdf_text)
        .up_to(fgbudget_reference_pdf::MAX_BYTES)
        .ask(REFERENCE_CONTEXT, context)
        .read(REFERENCE_DOCUMENT, get)
        .patch(REFERENCE_DOCUMENT, patch)
        .delete(REFERENCE_DOCUMENT, delete)
        .post(REFERENCE_JOBS, start)
        .read(REFERENCE_JOB, job)
        .done()
}

/// GET /reference/summary
async fn summary(State(state): State<AppState>, scope: BudgetScope) -> Reply<ReferenceSummaryData> {
    Ok(Json(reference::summary::handle(&state, &scope).await?))
}

/// GET /reference/page?state=&search=&size=&after=
async fn page(
    State(state): State<AppState>,
    scope: BudgetScope,
    Query(query): Query<ReferencePageQuery>,
) -> Reply<CursorPage<ReferenceDocumentData>> {
    Ok(Json(reference::page::handle(&state, &scope, query).await?))
}

/// POST /reference
async fn post(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    Body(data): Body<ReferenceStoreData>,
) -> Created<ReferenceDetailData> {
    created(reference::post::handle(&state, &actor, &scope, data).await?)
}

/// POST /reference/context: the passages a question about a transaction would carry.
async fn context(
    State(state): State<AppState>,
    scope: BudgetScope,
    Body(data): Body<ReferenceContextTestData>,
) -> Reply<ReferenceContextData> {
    Ok(Json(
        reference::context::handle(&state, &scope, data).await?,
    ))
}

/// GET /reference/documents/{id}
async fn get(
    State(state): State<AppState>,
    scope: BudgetScope,
    EntityId(id): EntityId,
) -> Reply<ReferenceDetailData> {
    Ok(Json(reference::get::handle(&state, &scope, &id).await?))
}

/// PATCH /reference/documents/{id}
async fn patch(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    EntityId(id): EntityId,
    Body(data): Body<ReferenceUpdateData>,
) -> Reply<ReferenceDetailData> {
    Ok(Json(
        reference::patch::handle(&state, &actor, &scope, &id, data).await?,
    ))
}

/// DELETE /reference/documents/{id}
async fn delete(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    EntityId(id): EntityId,
) -> Reply<()> {
    Ok(Json(
        reference::delete::handle(&state, &actor, &scope, &id).await?,
    ))
}

/// POST /reference/documents/{id}/jobs: starts a job; it runs on after the reply.
async fn start(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    EntityId(id): EntityId,
    Body(data): Body<ReferenceJobStoreData>,
) -> Created<ReferenceJobData> {
    created(reference::start::handle(&state, &actor, &scope, &id, data).await?)
}

/// GET /reference/jobs/{id}
async fn job(
    State(state): State<AppState>,
    scope: BudgetScope,
    EntityId(id): EntityId,
) -> Reply<ReferenceJobData> {
    Ok(Json(reference::job::handle(&state, &scope, &id).await?))
}

/// POST /reference/pdf-text: the same session and budget guards as adding a document.
async fn pdf_text(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    request: axum::extract::Request,
) -> Reply<fgbudget_wire::ReferencePdfText> {
    let (permit, limit) = reference::pdf::admit(&state, &actor, &scope)?;
    if !request
        .headers()
        .get(axum::http::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.eq_ignore_ascii_case("application/pdf"))
    {
        return Err(fgbudget_wire_meta::ApiError::invalid(
            "Send the file as application/pdf",
        ));
    }
    let bytes = axum::body::to_bytes(request.into_body(), fgbudget_reference_pdf::MAX_BYTES)
        .await
        .map_err(|_| {
            fgbudget_wire_meta::ApiError::invalid(
                "The PDF could not be read within the 4 MiB limit",
            )
        })?;
    Ok(Json(
        reference::pdf::extract(permit, bytes.to_vec(), limit).await?,
    ))
}
