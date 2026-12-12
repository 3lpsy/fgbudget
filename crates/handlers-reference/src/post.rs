use chrono::Utc;
use fgbudget_activity_log::codes;
use fgbudget_auth::Actor;
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_reference::{
    NewDocument, clean_terms, clean_text, clean_title, clean_upload_name, insert_document,
};
use fgbudget_wire::{ReferenceDetailData, ReferenceStoreData};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{ensure_enabled, ensure_person, lifespan_of, log, reference_error, source_of};
use super::detail::{detail, numeric_dates};

/// Keeps reviewed text, cleaned and held to the server's document limit.
pub async fn handle(
    state: &AppState,
    actor: &Actor,
    scope: &BudgetScope,
    data: ReferenceStoreData,
) -> Result<ResponseData<ReferenceDetailData>, ApiError> {
    let jobs = ensure_enabled(state)?;
    ensure_person(actor)?;
    let settings = jobs.settings();
    let now = Utc::now();
    let file_name = data
        .file_name
        .as_deref()
        .map(|name| {
            clean_upload_name(
                name,
                settings.pdf_enabled && fgbudget_reference_pdf::SUPPORTED,
            )
        })
        .transpose();
    let new = NewDocument {
        title: clean_title(&data.title).map_err(reference_error)?,
        source: source_of(data.source),
        file_name: file_name.map_err(reference_error)?,
        text: clean_text(&data.text, settings.max_document_chars as usize)
            .map_err(reference_error)?,
        lifespan: lifespan_of(data.lifespan, data.until.as_deref(), jobs.today(now))?,
        context_terms: clean_terms(&data.context_terms).map_err(reference_error)?,
        created_by: Some(actor.user_id.clone()),
    };
    let dates = numeric_dates(scope).await?;
    let file_id = &scope.file().id;
    let kept = insert_document(&state.db, file_id, new, settings.max_documents, now).await;
    let document = kept.map_err(reference_error)?;
    log(
        state,
        actor,
        file_id,
        (codes::REFERENCE_ADDED, &document.id),
    )
    .await;
    tracing::info!(budget_id = %file_id, document_id = %document.id, chars = document.chars, "reference document added");
    Ok(ResponseData::from_data(
        detail(state, jobs, scope, document, dates).await?,
    ))
}
