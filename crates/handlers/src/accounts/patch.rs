use fgbudget_changes::{rename_account, set_account_on_budget};
use fgbudget_extractors::OpenBudget;
use fgbudget_orm::DbConnection;
use fgbudget_queries::set_account_kind;
use fgbudget_wire::AccountUpdateData;
use fgbudget_wire_meta::{ApiError, ResponseData};

use crate::errors::change_error;
use crate::lookup::Lookup;

/// Renames an account, moves it on or off budget, or notes its kind. The kind is fgbudget's
/// own note beside the file, written after the change it comes with.
pub async fn handle(
    db: &DbConnection,
    budget: &mut OpenBudget<'_>,
    id: &str,
    data: AccountUpdateData,
) -> Result<ResponseData<()>, ApiError> {
    let live = budget.db().await?;
    let lookup = Lookup::load(live).await?;
    if !lookup.accounts.contains_key(id) {
        return Err(ApiError::not_found("Account not found"));
    }
    let mut changes = Vec::new();
    if let Some(name) = &data.name {
        let name = name.trim();
        let wanted = name.to_lowercase();
        let mut others = lookup
            .accounts
            .iter()
            .filter(|(other, _)| other.as_str() != id);
        if others.any(|(_, other)| other.name.trim().to_lowercase() == wanted) {
            return Err(ApiError::conflict("Another account has that name"));
        }
        let renamed = rename_account(live, id, name).await;
        changes.extend(renamed.map_err(change_error)?);
    }
    if let Some(on_budget) = data.on_budget {
        let moved = set_account_on_budget(live, id, on_budget).await;
        changes.extend(moved.map_err(change_error)?);
    }
    budget.emit(&changes).await?;
    if let Some(kind) = data.kind {
        set_account_kind(db, &budget.file().id, id, kind.as_str()).await?;
    }
    Ok(ResponseData::from_data(()))
}
