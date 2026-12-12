use fgbudget_auth::Actor;
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_reference_pdf::{Error, PdfPermit};
use fgbudget_wire::ReferencePdfText;
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{ensure_enabled, ensure_person, reference_error};

fn error(error: Error) -> ApiError {
    match error {
        Error::Busy => ApiError::busy(error.to_string()),
        Error::Unavailable => ApiError::unavailable(error.to_string()),
        _ => ApiError::invalid(error.to_string()),
    }
}

pub const MAX_PDF_BYTES: usize = fgbudget_reference_pdf::MAX_BYTES;

pub fn is_enabled(state: &AppState) -> bool {
    fgbudget_reference_pdf::SUPPORTED
        && super::data::service(state).is_some_and(|jobs| jobs.settings().pdf_enabled)
}

/// The route resolves its authorized budget before admitting any parser or reading the upload.
pub fn admit(
    state: &AppState,
    actor: &Actor,
    _scope: &BudgetScope,
) -> Result<(PdfPermit, usize), ApiError> {
    ensure_person(actor)?;
    let settings = ensure_enabled(state)?.settings();
    if !settings.pdf_enabled || !fgbudget_reference_pdf::SUPPORTED {
        return Err(ApiError::feature_disabled(
            "PDF import is off on this server",
        ));
    }
    Ok((
        fgbudget_reference_pdf::reserve().map_err(error)?,
        settings.max_document_chars as usize,
    ))
}

pub async fn extract(
    permit: PdfPermit,
    bytes: Vec<u8>,
    chars: usize,
) -> Result<ResponseData<ReferencePdfText>, ApiError> {
    let exe = std::env::current_exe().map_err(|_| error(Error::Unavailable))?;
    let text = fgbudget_reference_pdf::extract(permit, &exe, bytes, chars)
        .await
        .map_err(error)?;
    let cleaned = fgbudget_reference::clean_text(&text, chars).map_err(reference_error)?;
    Ok(ResponseData::from_data(ReferencePdfText {
        text: cleaned.text,
    }))
}
