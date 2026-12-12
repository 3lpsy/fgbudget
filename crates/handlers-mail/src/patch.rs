use chrono::{NaiveDate, Utc};
use fgbudget_auth::Actor;
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_mail::Correction;
use fgbudget_wire::{MailDetailData, MailUpdateData};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{ensure_enabled, ensure_person, intake_error};
use super::detail::detail;

// A given text replaces; an empty one clears.
fn text(value: Option<String>) -> Option<Option<String>> {
    value.map(|value| Some(value.trim().to_owned()).filter(|value| !value.is_empty()))
}

fn day(value: Option<String>) -> Result<Option<Option<NaiveDate>>, ApiError> {
    let Some(value) = value else {
        return Ok(None);
    };
    if value.is_empty() {
        return Ok(Some(None));
    }
    let day = NaiveDate::parse_from_str(&value, "%Y-%m-%d")
        .map_err(|_| ApiError::invalid("A day is written YYYY-MM-DD"))?;
    Ok(Some(Some(day)))
}

/// A person's corrections to what was read and chosen; theirs from then on.
pub async fn handle(
    state: &AppState,
    actor: &Actor,
    scope: &BudgetScope,
    id: &str,
    data: MailUpdateData,
) -> Result<ResponseData<MailDetailData>, ApiError> {
    let mail = ensure_enabled(state)?;
    ensure_person(actor)?;
    let correction = Correction {
        merchant: text(data.merchant),
        amount: data.amount,
        date: day(data.date)?,
        order_number: text(data.order_number),
        payee_id: text(data.payee_id),
        category_id: text(data.category_id),
        account_id: text(data.account_id),
    };
    let file_id = &scope.file().id;
    let message = mail.correct(file_id, id, correction, Utc::now()).await;
    let message = message.map_err(intake_error)?;
    tracing::info!(budget_id = %file_id, mail_id = %id, "mail corrected");
    Ok(ResponseData::from_data(
        detail(state, scope, message).await?,
    ))
}
