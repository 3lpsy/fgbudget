use chrono::Utc;
use fgbudget_extractors::OpenBudget;
use fgbudget_handlers::errors::merge_error;
use fgbudget_merge::split_apart;
use fgbudget_orm::DbConnection;
use fgbudget_wire::SplitApartData;
use fgbudget_wire_meta::{ApiError, ResponseData};

use crate::transactions::marked;

/// Splits the newest merge into a transaction apart: the absorbed transaction is back under
/// its id and the pair is remembered as not the same.
pub async fn handle(
    db: &DbConnection,
    budget: &mut OpenBudget<'_>,
    user_id: &str,
    id: &str,
) -> Result<ResponseData<SplitApartData>, ApiError> {
    let now = budget.now();
    let (lease, file) = budget.lease()?;
    let file = file.clone();
    let by = Some(user_id.to_owned());
    let apart = split_apart(db, lease, &file, now, Utc::now(), id, by).await;
    let apart = apart.map_err(merge_error)?;
    let kept = match apart.is_kept_live {
        true => Some(marked(db, budget, &apart.kept_id).await?),
        false => None,
    };
    Ok(ResponseData::from_data(SplitApartData {
        kept,
        restored: marked(db, budget, &apart.restored_id).await?,
    }))
}
