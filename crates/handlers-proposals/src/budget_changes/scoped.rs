use fgbudget_handlers::{AppState, bank};
use fgbudget_handlers_mail as mail;
use fgbudget_handlers_recurring as recurring;
use fgbudget_handlers_reference as reference;
use fgbudget_handlers_transactions::{inbox, transactions};

use super::execute::answer;
use fgbudget_auth::Actor;
use fgbudget_extractors::BudgetScope;
use fgbudget_wire::BudgetChangeData as C;
use fgbudget_wire_meta::ApiError;
use serde_json::Value as Json;

pub(crate) async fn apply(
    state: &AppState,
    actor: &Actor,
    scope: &BudgetScope,
    change: C,
) -> Result<Json, ApiError> {
    match change {
        C::LinkBankAccount {
            id,
            external_id,
            data,
        } => answer(
            fgbudget_handlers::bank::put_link::handle(
                state.bridge.as_ref(),
                actor,
                scope.file(),
                (&id, external_id),
                data,
            )
            .await?,
        ),
        C::UnlinkBankAccount { id, external_id } => answer(
            fgbudget_handlers::bank::delete_link::handle(
                state.bridge.as_ref(),
                actor,
                scope.file(),
                &id,
                &external_id,
            )
            .await?,
        ),
        C::DisconnectBank { id } => answer(
            fgbudget_handlers::bank::delete::handle(
                state.bridge.as_ref(),
                actor,
                scope.file(),
                &id,
            )
            .await?,
        ),
        C::DismissNotice { id } => {
            answer(fgbudget_handlers::notices::budget::mark(state, scope, &id, true).await?)
        }
        C::MarkNoticeRead { id } => {
            answer(fgbudget_handlers::notices::budget::mark(state, scope, &id, false).await?)
        }
        C::SyncBankAccounts {} => {
            answer(bank::sync::handle(state.bridge.as_ref(), scope.file()).await?)
        }
        C::SetTransactionDetails { id, data } => {
            answer(transactions::details::put(state, actor, scope, &id, data).await?)
        }
        C::ResolveInboxItem { id, data } => {
            answer(inbox::resolve::handle(state.bridge.as_ref(), scope.file(), &id, data).await?)
        }
        C::ResolveInboxItems { data } => answer(
            inbox::bulk::handle(
                state.bridge.as_ref(),
                scope.file(),
                state.bulk_max_items,
                data,
            )
            .await?,
        ),
        C::AcceptInbox { data } => {
            answer(inbox::accept::handle(state.bridge.as_ref(), scope.file(), data).await?)
        }
        C::CreateRecurringItem { data } => {
            answer(recurring::post::handle(state, actor, scope, data).await?)
        }
        C::UpdateRecurringItem { id, data } => {
            answer(recurring::patch::handle(state, actor, scope, &id, data).await?)
        }
        C::DeleteRecurringItem { id } => {
            answer(recurring::delete::handle(state, actor, scope, &id).await?)
        }
        C::DecideRecurringSuggestions { data } => {
            answer(recurring::decide::handle(state, actor, scope, data).await?)
        }
        C::UndoRecurringDecision { data } => {
            answer(recurring::undo::handle(state, actor, scope, data).await?)
        }
        C::ScanRecurring {} => answer(recurring::scan::handle(state, scope).await?),
        C::CreateReferenceDocument { data } => {
            answer(reference::post::handle(state, actor, scope, data).await?)
        }
        C::UpdateReferenceDocument { id, data } => {
            answer(reference::patch::handle(state, actor, scope, &id, data).await?)
        }
        C::DeleteReferenceDocument { id } => {
            answer(reference::delete::handle(state, actor, scope, &id).await?)
        }
        C::StartReferenceJob { id, data } => {
            answer(reference::start::handle(state, actor, scope, &id, data).await?)
        }
        C::ReceiveMail { data } => answer(mail::post::handle(state, actor, scope, data).await?),
        C::UpdateMailMessage { id, data } => {
            answer(mail::patch::handle(state, actor, scope, &id, data).await?)
        }
        C::AssignMailMessage { id, data } => {
            answer(mail::assign::handle(state, actor, scope, &id, data).await?)
        }
        C::RecordMailTransaction { id } => {
            answer(mail::create::handle(state, actor, scope, &id).await?)
        }
        C::UndoMailMatch { id } => answer(mail::undo::handle(state, actor, scope, &id).await?),
        C::DeleteMailMessage { id } => {
            answer(mail::delete::handle(state, actor, scope, &id).await?)
        }
        C::ProcessMailMessages { data } => {
            answer(mail::bulk::handle(state, actor, scope, data).await?)
        }
        C::SetMailSettings { data } => {
            answer(mail::settings::handle(state, actor, scope, data).await?)
        }
        C::CreateMailRule { data } => {
            answer(mail::rules::post::handle(state, actor, scope, data).await?)
        }
        C::UpdateMailRule { id, data } => {
            answer(mail::rules::patch::handle(state, actor, scope, &id, data).await?)
        }
        C::DeleteMailRule { id } => {
            answer(mail::rules::delete::handle(state, actor, scope, &id).await?)
        }
        C::MoveMailRule { id, data } => {
            answer(mail::rules::moved::handle(state, actor, scope, &id, data).await?)
        }
        _ => Err(ApiError::panic("Unexpected budget operation")),
    }
}
