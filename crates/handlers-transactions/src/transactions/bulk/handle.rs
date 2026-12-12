use fgbudget_actual_queries::category_groups;
use fgbudget_changes::{create_payee, edit_transactions, new_id};
use fgbudget_extractors::OpenBudget;
use fgbudget_handlers::AppState;
use fgbudget_handlers::errors::{change_error, read_error};
use fgbudget_handlers::lookup::Lookup;
use fgbudget_orm::DbConnection;
use fgbudget_wire::{
    BulkActionData, BulkPayeeData, BulkPreviousData, TransactionBulkData, TransactionBulkResultData,
};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::delete::plan_delete;
use super::load::{Loaded, load};
use super::plan::{plan, restore, set_category, set_cleared, set_payee};
use crate::transactions::filed::close_filed;

/// Refuses a category a person cannot see in the budget: deleted, hidden, or in a hidden
/// group. None, which takes the category off, always passes.
pub(super) async fn ensure_shown(
    live: &DbConnection,
    category: Option<&str>,
) -> Result<(), ApiError> {
    let Some(id) = category else {
        return Ok(());
    };
    let groups = category_groups(live).await.map_err(read_error)?;
    let mut shown = groups.iter().filter(|group| !group.hidden);
    let is_shown = shown.any(|group| {
        let mut categories = group.categories.iter();
        categories.any(|category| category.id == id && !category.hidden)
    });
    if is_shown {
        Ok(())
    } else {
        Err(ApiError::invalid(
            "category_id must name a category the budget shows",
        ))
    }
}

/// The one payee every applied row had, for the "always do this" a categorize offers.
fn common_payee(previous: &[BulkPreviousData], lookup: &Lookup) -> Option<BulkPayeeData> {
    let first = previous.first()?.payee_id.as_ref()?;
    if previous
        .iter()
        .any(|row| row.payee_id.as_ref() != Some(first))
    {
        return None;
    }
    Some(BulkPayeeData {
        id: first.clone(),
        name: lookup.payees.get(first)?.name.clone(),
    })
}

/// One action for many transactions, written as one change: every row is planned against
/// the budget as it is, then all of it is emitted together, so clients sync one batch. A
/// row the action may not touch is skipped with its reason; an input that names nothing
/// usable (a category, a payee name) refuses the call before anything is written.
pub async fn handle(
    state: &AppState,
    budget: &mut OpenBudget<'_>,
    data: TransactionBulkData,
) -> Result<ResponseData<TransactionBulkResultData>, ApiError> {
    let loaded = load(state, budget, &data).await?;
    if let BulkActionData::SetCategory { category_id } = &data.action {
        ensure_shown(budget.db().await?, category_id.as_deref()).await?;
    }
    write(state, budget, data, loaded).await
}

/// Plans and writes `data` over rows already read for it. The caller read them, and checked
/// the category of a `set_category`, in this same hold of the budget.
pub async fn write(
    state: &AppState,
    budget: &mut OpenBudget<'_>,
    data: TransactionBulkData,
    loaded: Loaded,
) -> Result<ResponseData<TransactionBulkResultData>, ApiError> {
    let now = budget.now();
    let file_id = budget.file().id.clone();
    let live = budget.db().await?;
    let (mut planned, made) = plan_action(live, &loaded, &data.action).await?;
    let edits = edit_transactions(live, now, &planned.edits, made.as_deref()).await;
    planned.changes.extend(edits.map_err(change_error)?);
    budget.emit(&planned.changes).await?;
    // A transaction filed or deleted here is no longer the inbox's question, in this same request.
    close_filed(state, &file_id, &planned.filed).await?;
    let is_categorize = matches!(data.action, BulkActionData::SetCategory { .. });
    let is_restore = matches!(data.action, BulkActionData::Restore { .. });
    Ok(ResponseData::from_data(TransactionBulkResultData {
        applied: planned.applied,
        skipped: planned.skipped,
        common_payee: common_payee(&planned.previous, &loaded.lookup).filter(|_| is_categorize),
        previous: if is_restore {
            Vec::new()
        } else {
            planned.previous
        },
    }))
}

pub(super) async fn plan_action(
    live: &DbConnection,
    loaded: &Loaded,
    action: &BulkActionData,
) -> Result<(super::plan::Planned, Option<String>), ApiError> {
    let Loaded { lookup, targets } = loaded;
    let mut made = None;
    let planned = match action {
        BulkActionData::SetCategory { category_id } => {
            plan(targets, lookup, set_category(category_id.as_deref()))
        }
        BulkActionData::SetPayee { payee_name } => {
            // The single edit's rule: a payee of that name, case aside, or a new one.
            let name = payee_name.trim();
            let known = lookup.payee_named(name).map(|payee| payee.id.clone());
            let (payee, new_payee) = match known {
                _ if name.is_empty() => (None, Vec::new()),
                Some(id) => (Some(id), Vec::new()),
                None => {
                    let id = new_id();
                    let new_payee = create_payee(&id, name).map_err(change_error)?;
                    (Some(id), new_payee)
                }
            };
            let mut planned = plan(targets, lookup, set_payee(payee.as_deref()));
            // A payee no row takes is not made.
            if planned.applied > 0 && !new_payee.is_empty() {
                planned.changes = new_payee;
                made = payee;
            }
            planned
        }
        BulkActionData::SetCleared { cleared } => plan(targets, lookup, set_cleared(*cleared)),
        BulkActionData::Delete => plan_delete(live, targets, lookup).await?,
        BulkActionData::Restore { rows } => plan(targets, lookup, restore(rows, lookup)),
    };
    Ok((planned, made))
}
