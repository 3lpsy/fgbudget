use std::sync::Arc;

use chrono::Utc;
use fgbudget_actual_queries::{Date, Payee};
use fgbudget_changes::ensure_values;
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::errors::change_error;
use fgbudget_handlers::lookup::Lookup;
use fgbudget_inbox::{Draft, Question};
use fgbudget_wire::{SuggestedData, SuggestionDraftData};
use fgbudget_wire_meta::{ApiError, ResponseData};
use fgbudget_worker_api::WorkerControl;

use super::data::{SuggestRefusal, ask_error, asked, only, suggested};

/// Checks a draft as `POST /transactions` checks an entry, and names its account.
fn checked(data: SuggestionDraftData, lookup: &Lookup) -> Result<Draft, ApiError> {
    let date = data.date.parse::<Date>();
    let date = date.map_err(|_| ApiError::invalid("A date is written YYYY-MM-DD"))?;
    let account = lookup.account_name(&data.account_id);
    let account = account.ok_or_else(|| ApiError::not_found("Account not found"))?;
    ensure_values(date, &[data.amount], &[Some(data.notes.as_str())]).map_err(change_error)?;
    if data.payee_name.trim().is_empty() {
        return Err(ApiError::invalid(
            "A payee is needed before a category can be suggested",
        ));
    }
    Ok(Draft {
        payee: data.payee_name.trim().to_owned(),
        amount: data.amount,
        date,
        account,
        notes: Some(data.notes).filter(|notes| !notes.is_empty()),
    })
}

/// Asks the model for the category of a transaction that is not saved yet. Nothing is
/// stored anywhere. `payee_id` and `payee_name` name the budget's payee of the typed name.
pub async fn handle(
    bridge: Option<&Arc<dyn WorkerControl>>,
    scope: &BudgetScope,
    data: SuggestionDraftData,
) -> Result<ResponseData<SuggestedData>, SuggestRefusal> {
    let inbox = asked(bridge)?;
    // The inbox takes the budget itself, so this request lets go of it before asking.
    let (draft, payee): (Draft, Option<Payee>) = {
        let mut budget = scope.read().await?;
        let lookup = Lookup::load(budget.db().await?).await?;
        let payee = lookup.payee_named(&data.payee_name).cloned();
        (checked(data, &lookup)?, payee)
    };
    let questions = vec![Question::Draft(draft)];
    let answers = inbox.suggest(&scope.file().id, questions, false, Utc::now());
    let proposal = only(answers.await.map_err(ask_error)?)?;
    Ok(ResponseData::from_data(suggested(proposal, payee.as_ref())))
}
