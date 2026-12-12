use chrono::Utc;
use fgbudget_actual_queries::accounts;
use fgbudget_auth::Actor;
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_handlers::errors::read_error;
use fgbudget_mail::set_mail_account;
use fgbudget_wire::MailSettingsData;
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{ensure_enabled, ensure_person, mail_error};

/// The account a transaction made from mail goes in, unless a rule names one. It must be an
/// open account of the budget.
pub async fn handle(
    state: &AppState,
    actor: &Actor,
    scope: &BudgetScope,
    data: MailSettingsData,
) -> Result<ResponseData<()>, ApiError> {
    ensure_enabled(state)?;
    ensure_person(actor)?;
    let account = data.account_id.filter(|id| !id.is_empty());
    if let Some(id) = &account {
        let mut budget = scope.open().await?;
        let live = budget.db().await?;
        let found = accounts(live).await.map_err(read_error)?;
        if !found.iter().any(|row| &row.id == id && !row.closed) {
            return Err(ApiError::not_found("Account not found or closed"));
        }
    }
    let file_id = &scope.file().id;
    set_mail_account(&state.db, file_id, account, Utc::now())
        .await
        .map_err(mail_error)?;
    tracing::info!(budget_id = %file_id, "mail account set");
    Ok(ResponseData::from_data(()))
}
