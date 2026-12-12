use chrono::Utc;
use fgbudget_activity_log::codes;
use fgbudget_auth::Actor;
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_reference::{DocumentEdit, clean_terms, clean_text, clean_title, update_document};
use fgbudget_wire::{ReferenceDetailData, ReferenceUpdateData};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{ensure_enabled, ensure_person, lifespan_of, log, reference_error};
use super::detail::{detail, numeric_dates};

/// A person's edit: what is given replaces. A new lifespan uses a done document again.
pub async fn handle(
    state: &AppState,
    actor: &Actor,
    scope: &BudgetScope,
    id: &str,
    data: ReferenceUpdateData,
) -> Result<ResponseData<ReferenceDetailData>, ApiError> {
    let jobs = ensure_enabled(state)?;
    ensure_person(actor)?;
    let now = Utc::now();
    let max_chars = jobs.settings().max_document_chars as usize;
    let today = jobs.today(now);
    let until = data.until.as_deref();
    let edit = DocumentEdit {
        title: data
            .title
            .as_deref()
            .map(clean_title)
            .transpose()
            .map_err(reference_error)?,
        text: (data.text.as_deref())
            .map(|text| clean_text(text, max_chars))
            .transpose()
            .map_err(reference_error)?,
        lifespan: (data.lifespan)
            .map(|kind| lifespan_of(kind, until, today))
            .transpose()?,
        context_terms: (data.context_terms.as_deref())
            .map(clean_terms)
            .transpose()
            .map_err(reference_error)?,
    };
    if edit.is_empty() {
        return Err(ApiError::invalid(
            "Give a title, text, lifespan or terms to change",
        ));
    }
    let dates = numeric_dates(scope).await?;
    let file_id = &scope.file().id;
    let changed = update_document(&state.db, file_id, id, edit, now).await;
    let document = changed.map_err(reference_error)?;
    let document = document.ok_or_else(|| ApiError::not_found("Document not found"))?;
    log(state, actor, file_id, (codes::REFERENCE_CHANGED, id)).await;
    tracing::info!(budget_id = %file_id, document_id = %id, chars = document.chars, "reference document changed");
    Ok(ResponseData::from_data(
        detail(state, jobs, scope, document, dates).await?,
    ))
}
