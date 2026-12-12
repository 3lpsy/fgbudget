use std::sync::Arc;

use chrono::Utc;
use fgbudget_handlers::errors::inbox_error;
use fgbudget_inbox::{Resolution, SplitInput};
use fgbudget_orm::file;
use fgbudget_wire::{InboxCountsData, ResolutionData};
use fgbudget_wire_meta::{ApiError, ResponseData};
use fgbudget_worker_api::WorkerControl;

use super::data::{counts_data, inbox_of};

fn resolution(data: ResolutionData) -> Resolution {
    match data {
        ResolutionData::Categorize {
            category_id,
            always,
        } => Resolution::Categorize {
            category_id,
            always,
        },
        ResolutionData::SplitByReceipt { splits } => Resolution::SplitByReceipt {
            splits: splits
                .into_iter()
                .map(|split| SplitInput {
                    category_id: split.category_id,
                    amount: split.amount,
                    notes: Some(split.notes).filter(|notes| !notes.trim().is_empty()),
                })
                .collect(),
        },
        ResolutionData::KeepWhole { category_id } => Resolution::KeepWhole { category_id },
        ResolutionData::RejectReceipt => Resolution::RejectReceipt,
        ResolutionData::Merge => Resolution::Merge,
        ResolutionData::KeepBoth => Resolution::KeepBoth,
    }
}

/// Applies a person's answer to one item and answers the counts after it.
pub async fn handle(
    bridge: Option<&Arc<dyn WorkerControl>>,
    file: &file::Model,
    id: &str,
    data: ResolutionData,
) -> Result<ResponseData<InboxCountsData>, ApiError> {
    let inbox = inbox_of(bridge)?;
    let answered = inbox.resolve(&file.id, id, resolution(data), Utc::now());
    answered.await.map_err(inbox_error)?;
    let counts = inbox.counts(&file.id).await.map_err(inbox_error)?;
    Ok(ResponseData::from_data(counts_data(counts)))
}
