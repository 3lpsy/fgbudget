use chrono::Utc;
use fgbudget_auth::Actor;
use fgbudget_extractors::ScopeSettings;
use fgbudget_file_store::FileId;
use fgbudget_open_budgets::{FreshBudget, Registry, RegistryError};
use fgbudget_orm::DbConnection;
use fgbudget_queries::{list_visible_files, new_uuid};
use fgbudget_utils::error_chain;
use fgbudget_wire::{BudgetData, BudgetStoreData};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::budgets_of;

fn failed(error: &RegistryError) -> ApiError {
    tracing::error!(error = %error_chain(error), "a new budget could not be stored");
    ApiError::panic("Internal server error")
}

/// Makes a new, empty budget the actor owns, stored as a client's first upload is: an Actual
/// client finds it in its list and downloads it like any other.
pub async fn handle(
    db: &DbConnection,
    registry: &Registry,
    actor: &Actor,
    settings: &ScopeSettings,
    data: BudgetStoreData,
) -> Result<ResponseData<BudgetData>, ApiError> {
    let name = data.name.trim();
    // Their own and the ones shared with them: what an admin can merely open does not count.
    let theirs = list_visible_files(db, &actor.user_id, false).await?;
    let wanted = name.to_lowercase();
    if theirs
        .iter()
        .any(|file| file.name.trim().to_lowercase() == wanted)
    {
        return Err(ApiError::conflict("You already have a budget of that name"));
    }
    let id = new_uuid()?;
    let file_id = FileId::parse(&id).map_err(|_| ApiError::panic("Internal server error"))?;
    let now = u64::try_from(Utc::now().timestamp_millis()).unwrap_or_default();
    let mut lease = registry.lock(&file_id).await;
    let fresh = FreshBudget::build(registry.data_dir(), &id, name).await;
    let fresh = fresh.map_err(|error| failed(&error))?;
    let stored = lease.store_new(&fresh, name, &actor.user_id, now).await;
    stored.map_err(|error| failed(&error))?;
    drop(lease);
    let budgets = budgets_of(db, actor, settings).await?;
    let made = budgets.into_iter().find(|budget| budget.id == id);
    made.map(ResponseData::from_data)
        .ok_or_else(|| ApiError::panic("Internal server error"))
}
