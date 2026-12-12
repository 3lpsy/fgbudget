use chrono::Utc;
use fgbudget_auth::Actor;
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_mail_intake::BulkAction;
use fgbudget_wire::{MailBulkAction, MailBulkData, MailBulkResultData, MailSkipData};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{ensure_enabled, ensure_person, intake_error};

fn action_of(action: MailBulkAction) -> BulkAction {
    match action {
        MailBulkAction::Ignore => BulkAction::Ignore,
        MailBulkAction::Restore => BulkAction::Restore,
        MailBulkAction::Reprocess => BulkAction::Reprocess,
        MailBulkAction::Delete => BulkAction::Delete,
    }
}

/// One action over many messages. Reading several again happens in the background; the
/// answer counts them as changed.
pub async fn handle(
    state: &AppState,
    actor: &Actor,
    scope: &BudgetScope,
    data: MailBulkData,
) -> Result<ResponseData<MailBulkResultData>, ApiError> {
    let mail = ensure_enabled(state)?;
    ensure_person(actor)?;
    if data.ids.len() > state.bulk_max_items as usize {
        return Err(ApiError::invalid("Too many messages at once"));
    }
    let action = action_of(data.action);
    let done = mail
        .bulk(&scope.file().id, &data.ids, action, Utc::now())
        .await;
    let done = done.map_err(intake_error)?;
    let skipped = done.skipped.into_iter().map(|skip| MailSkipData {
        id: skip.id,
        reason: skip.reason.to_owned(),
    });
    Ok(ResponseData::from_data(MailBulkResultData {
        changed: done.changed,
        skipped: skipped.collect(),
    }))
}
