use chrono::Utc;
use fgbudget_extractors::OpenBudget;
use fgbudget_handlers::errors::merge_error;
use fgbudget_merge::{MergedBy, merge_transactions};
use fgbudget_orm::DbConnection;
use fgbudget_wire::{MergeStoreData, TransactionData};
use fgbudget_wire_meta::{ApiError, ResponseData};

use crate::transactions::marked;

/// Merges the transaction named in the body into the one in the path, which keeps its id.
/// Across accounts the kept row is the one in the account the merge was made in.
pub async fn handle(
    db: &DbConnection,
    budget: &mut OpenBudget<'_>,
    user_id: &str,
    id: &str,
    data: MergeStoreData,
) -> Result<ResponseData<TransactionData>, ApiError> {
    let now = budget.now();
    let by = MergedBy::User(user_id.to_owned());
    let (lease, file) = budget.lease()?;
    let file = file.clone();
    let pair = (id, data.other_id.as_str());
    let merged = merge_transactions(lease, &file, now, Utc::now(), pair, &by).await;
    merged.map_err(merge_error)?;
    Ok(ResponseData::from_data(marked(db, budget, id).await?))
}
