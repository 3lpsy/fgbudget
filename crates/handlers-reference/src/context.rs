use chrono::Utc;
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_wire::{ReferenceContextData, ReferenceContextTestData, ReferencePassageData};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{day, ensure_enabled, reference_error};

/// The passages a question about such a transaction would carry today. Nothing is asked or
/// kept; none while `context_chars` is 0.
pub async fn handle(
    state: &AppState,
    scope: &BudgetScope,
    data: ReferenceContextTestData,
) -> Result<ResponseData<ReferenceContextData>, ApiError> {
    let jobs = ensure_enabled(state)?;
    let date = day(&data.date)?;
    let Some(source) = jobs.context_source() else {
        return Ok(ResponseData::from_data(ReferenceContextData::default()));
    };
    let at = Utc::now();
    let today = jobs.today(at);
    let request = fgbudget_reference::Lookup {
        payee: data.payee.trim().to_owned(),
        amount: Some(data.amount),
        date,
    };
    let picked = source
        .for_budget(&state.budgets, &scope.file().id, today, at, &[request])
        .await
        .map_err(reference_error)?;
    let passages = picked
        .into_iter()
        .flatten()
        .map(|picked| ReferencePassageData {
            document_id: picked.document_id,
            title: picked.title,
            text: picked.text,
        })
        .collect();
    Ok(ResponseData::from_data(ReferenceContextData { passages }))
}
