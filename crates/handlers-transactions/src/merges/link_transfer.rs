use chrono::Utc;
use fgbudget_extractors::OpenBudget;
use fgbudget_handlers::errors::merge_error;
use fgbudget_merge::{Limits, MergedBy, link_transfer};
use fgbudget_orm::DbConnection;
use fgbudget_wire::{MergeStoreData, TransactionData};
use fgbudget_wire_meta::{ApiError, ResponseData};

use crate::transactions::marked;

/// Links the transaction named in the body with the one in the path as the two halves of
/// one transfer. Both stay; the answer is the one in the path.
pub async fn handle(
    db: &DbConnection,
    budget: &mut OpenBudget<'_>,
    (user_id, limits): (&str, &Limits),
    id: &str,
    data: MergeStoreData,
) -> Result<ResponseData<TransactionData>, ApiError> {
    let now = budget.now();
    let by = MergedBy::User(user_id.to_owned());
    let (lease, file) = budget.lease()?;
    let file = file.clone();
    let pair = (id, data.other_id.as_str());
    let when = (now, Utc::now());
    let linked = link_transfer(lease, &file, when, pair, &by, limits).await;
    linked.map_err(merge_error)?;
    Ok(ResponseData::from_data(marked(db, budget, id).await?))
}

pub async fn confirm(
    state: &fgbudget_handlers::AppState,
    budget: &mut OpenBudget<'_>,
    (user_id, limits): (&str, &Limits),
    id: &str,
    data: fgbudget_wire::ConfirmTransferData,
) -> Result<ResponseData<TransactionData>, ApiError> {
    let now = budget.now();
    let (lease, file) = budget.lease()?;
    let file = file.clone();
    let choice = fgbudget_merge::TransferChoice {
        account: &data.account_id,
        other: data.other_id.as_deref(),
        category: data.category_id.as_deref(),
    };
    fgbudget_merge::confirm_transfer(
        &state.db,
        lease,
        &file,
        (now, Utc::now()),
        (id, choice),
        &MergedBy::User(user_id.to_owned()),
        limits.window_days,
    )
    .await
    .map_err(merge_error)?;
    let source = marked(&state.db, budget, id).await?;
    let ids = std::iter::once(source.id.clone())
        .chain(source.transfer_transaction_id.clone())
        .collect::<Vec<_>>();
    crate::transactions::close_filed(state, &file.id, &ids).await?;
    Ok(ResponseData::from_data(source))
}
