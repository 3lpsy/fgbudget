use fgbudget_actual_queries::{entered_elsewhere, transaction};
use fgbudget_extractors::ReadBudget;
use fgbudget_handlers::errors::merge_error;
use fgbudget_handlers::errors::read_error;
use fgbudget_handlers::lookup::Lookup;
use fgbudget_merge::{Limits, Offer, candidates};
use fgbudget_orm::DbConnection;
use fgbudget_wire::{MergeCandidateData, MergeCandidatesData, MergeSource};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::kind_data;
use crate::transactions::transaction_data;

/// The transactions that may be the same purchase as this one, or the other half of one
/// transfer with it, likeliest first.
pub async fn handle(
    db: &DbConnection,
    budget: &mut ReadBudget<'_>,
    limits: &Limits,
    id: &str,
    transfers_only: bool,
) -> Result<ResponseData<MergeCandidatesData>, ApiError> {
    let file_id = budget.file().id.clone();
    let live = budget.db().await?;
    let offers: Vec<Offer> = if transfers_only {
        fgbudget_merge::transfer_candidates(db, live, &file_id, id, limits.window_days, None).await
    } else {
        candidates(db, live, &file_id, id, limits).await
    }
    .map_err(merge_error)?;
    let ids: Vec<String> = offers.iter().map(|offer| offer.id.clone()).collect();
    let phones = entered_elsewhere(live, &ids).await.map_err(read_error)?;
    let lookup = Lookup::load(live).await?;
    let mut items = Vec::new();
    for offer in offers {
        let Some(row) = transaction(live, &offer.id).await.map_err(read_error)? else {
            continue;
        };
        let source = match (row.imported_id.is_some(), phones.contains(&row.id)) {
            (true, _) => MergeSource::Bank,
            (false, true) => MergeSource::Phone,
            (false, false) => MergeSource::Manual,
        };
        items.push(MergeCandidateData {
            transaction: transaction_data(row, &lookup),
            source,
            score: offer.score,
            amount_off: i64::try_from(offer.amount_off).unwrap_or(i64::MAX),
            days_apart: offer.days_apart,
            counterpart: offer.is_counterpart,
            link: kind_data(offer.link),
        });
    }
    Ok(ResponseData::from_data(MergeCandidatesData { items }))
}
