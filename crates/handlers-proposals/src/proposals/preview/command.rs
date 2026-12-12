use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_handlers_mail as mail;
use fgbudget_handlers_recurring as recurring;
use fgbudget_handlers_reference as reference;
use fgbudget_handlers_transactions::transactions;
use fgbudget_proposals::Basis;
use fgbudget_wire::{BudgetChangeData as C, ProposalActionData};
use fgbudget_wire_meta::ApiError;
use serde_json::{Value, json};
use validator::Validate;

use super::rows::{Preview, Rows, named_row, transaction_row};
use fgbudget_extractors::OpenBudget;

/// The sync revision also changes when an Actual client changes the ledger outside Budget.
pub(super) async fn ledger_revision(
    state: &AppState,
    group: Option<&str>,
) -> Result<String, ApiError> {
    let group = group.ok_or_else(|| ApiError::conflict("The budget is not available"))?;
    let root = fgbudget_queries::sync_log_root(&state.db, group).await?;
    Ok(format!("{group}/{root}"))
}

pub(super) async fn ledger(
    state: &AppState,
    budget: &mut OpenBudget<'_>,
    action: &ProposalActionData,
    change: &C,
) -> Result<Preview, ApiError> {
    let revision = ledger_revision(state, budget.file().group_id.as_deref()).await?;
    if let C::EditTransactions { data } = change {
        let (selection, skipped) = transactions::bulk::selection(state, budget, data).await?;
        let skipped: std::collections::HashMap<_, _> =
            skipped.into_iter().map(|s| (s.id, s.reason)).collect();
        let mut rows = Rows::default();
        let wanted = json!(data.action);
        let label = wanted["type"]
            .as_str()
            .or(wanted["kind"].as_str())
            .unwrap_or("edit transactions")
            .replace('_', " ");
        for target in selection.targets {
            let row = match target.row {
                Some(tx) => transaction_row(&transactions::transaction_data(tx, &selection.lookup)),
                None => named_row(&target.id, "Missing transaction"),
            };
            if let Some(reason) = skipped.get(&target.id) {
                rows.skip(row, *reason);
            } else {
                let after = match &data.action {
                    fgbudget_wire::BulkActionData::Restore { rows } => rows
                        .iter()
                        .find(|target| target.id == row.id)
                        .map(|old| json!(old).to_string()),
                    _ => Some(wanted.to_string()),
                };
                rows.change(row, &label, (None, after));
            }
        }
        let count = rows.affected();
        return Ok(revision_of(
            rows.finish(action, format!("{label} on {count} transactions"))?,
            &revision,
        ));
    }
    if let C::RecordTransaction { data, .. } = change {
        let shown = super::transactions::create_transaction(budget, action, data).await?;
        return Ok(revision_of(shown, &revision));
    }
    let mut basis = Basis::new();
    basis.add(&revision);
    let row = match change {
        C::DeleteTransaction { id }
        | C::IgnoreTransaction { id }
        | C::UpdateTransaction { id, .. }
        | C::ConfirmCreditPayment { id, .. }
        | C::SplitApartTransactions { id } => {
            let lookup = fgbudget_handlers::lookup::Lookup::load(budget.db().await?).await?;
            let tx = fgbudget_actual_queries::transaction(budget.db().await?, id)
                .await
                .map_err(fgbudget_handlers::errors::read_error)?
                .ok_or_else(|| ApiError::not_found("Transaction not found"))?;
            Some(transaction_row(&transactions::transaction_data(
                tx, &lookup,
            )))
        }
        C::RestoreIgnoredTransaction { id } => {
            let file = budget.file();
            let group = file
                .group_id
                .as_deref()
                .ok_or_else(|| ApiError::conflict("Budget unavailable"))?;
            let current = fgbudget_queries::ignored_transaction(&state.db, &file.id, group, id)
                .await?
                .ok_or_else(|| ApiError::not_found("Ignored transaction not found"))?;
            basis.add(&current.members);
            let mut row = named_row(id, &current.payee_name);
            row.date = Some(current.date);
            row.account = Some(current.account_name);
            row.amount = Some(current.amount);
            Some(row)
        }
        C::SetSavingsGoal { .. } => {
            if let Some(goal) =
                fgbudget_queries::find_savings_goal(&state.db, &budget.file().id).await?
            {
                basis.add(&goal.group_id);
                basis.add(&goal.target.to_string());
            }
            None
        }
        _ => None,
    };
    reviewed(action, change, &basis.finish(), row)
}

pub(super) fn revision_of(mut preview: Preview, revision: &str) -> Preview {
    let mut basis = Basis::new();
    basis.add(&preview.basis);
    basis.add(revision);
    preview.basis = basis.finish();
    preview
}

fn reviewed(
    action: &ProposalActionData,
    change: &C,
    revision: &str,
    row: Option<fgbudget_wire::ProposalRowData>,
) -> Result<Preview, ApiError> {
    change.validate()?;
    let title = change.kind().replace('_', " ");
    let value =
        serde_json::to_value(change).map_err(|_| ApiError::panic("Cannot preview change"))?;
    let id = value["id"]
        .as_str()
        .or(value["month"].as_str())
        .unwrap_or("budget");
    let row = row.unwrap_or_else(|| named_row(id, &title));
    let mut rows = Rows::default();
    let mut push = |field: &str, value: &Value| {
        let after = match value {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        };
        let mut excerpt = after.chars();
        let mut shown: String = excerpt.by_ref().take(1000).collect();
        if excerpt.next().is_some() {
            shown.push('…');
        }
        rows.change(row.clone(), &field.replace('_', " "), (None, Some(shown)));
    };
    if let Some(id) = value.get("id") {
        push("Record", id);
    }
    if let Some(month) = value.get("month") {
        push("Month", month);
    }
    match value.get("data") {
        Some(Value::Object(body)) => {
            for (key, v) in body {
                push(key, v);
            }
        }
        Some(data) => push("Value", data),
        None if value.get("id").is_none() && value.get("month").is_none() => {
            push("Action", &Value::String(title.clone()))
        }
        None => {}
    }
    Ok(revision_of(rows.finish(action, title)?, revision))
}

pub(super) async fn scoped(
    state: &AppState,
    scope: &BudgetScope,
    action: &ProposalActionData,
    change: &C,
) -> Result<Preview, ApiError> {
    let revision = ledger_revision(state, scope.file().group_id.as_deref()).await?;
    if let Some(preview) =
        super::selection::preview(state, scope, action, change, &revision).await?
    {
        return Ok(preview);
    }
    let current = match change {
        C::LinkBankAccount { id, .. }
        | C::UnlinkBankAccount { id, .. }
        | C::DisconnectBank { id } => {
            let found = fgbudget_handlers::bank::list::handle(state.bridge.as_ref(), scope.file())
                .await?
                .data
                .and_then(|list| list.connections.into_iter().find(|c| c.id == *id))
                .ok_or_else(|| ApiError::not_found("Bank connection not found"))?;
            json!({"id":id,"name":found.institution,"accounts":found.account_ids})
        }
        C::UpdateReferenceDocument { id, .. }
        | C::DeleteReferenceDocument { id }
        | C::StartReferenceJob { id, .. } => {
            json!(reference::get::handle(state, scope, id).await?.data)
        }
        C::UpdateMailMessage { id, .. }
        | C::AssignMailMessage { id, .. }
        | C::RecordMailTransaction { id }
        | C::UndoMailMatch { id }
        | C::DeleteMailMessage { id } => json!(mail::get::handle(state, scope, id).await?.data),
        C::UpdateMailRule { id, .. } | C::DeleteMailRule { id } | C::MoveMailRule { id, .. } => {
            json!(mail::rules::get::handle(state, scope, id).await?.data)
        }
        C::UpdateRecurringItem { id, .. } | C::DeleteRecurringItem { id } => {
            json!(recurring::get::handle(state, scope, id).await?.data)
        }
        C::SetTransactionDetails { id, .. } => {
            json!(transactions::details::get(state, scope, id).await?.data)
        }
        C::SetMailSettings { .. } => json!(mail::summary::handle(state, scope).await?.data),
        _ => Value::Null,
    };
    let mut basis = Basis::new();
    basis.add(&revision);
    basis.add(&current.to_string());
    let record = current
        .pointer("/document/title")
        .or(current.pointer("/message/subject"))
        .or(current.pointer("/item/name"))
        .or(current.get("name"))
        .and_then(Value::as_str);
    let args = json!(change);
    let row = record.and_then(|name| args["id"].as_str().map(|id| named_row(id, name)));
    reviewed(action, change, &basis.finish(), row)
}
