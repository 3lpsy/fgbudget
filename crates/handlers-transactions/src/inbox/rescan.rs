use fgbudget_handlers::errors::inbox_error;

use super::data::{counts_data, inbox_of};
use crate::{transactions::suggest::SuggestRefusal, transactions::suggest::ask_error};
use chrono::Utc;
use fgbudget_inbox::RescanSkip;
use fgbudget_orm::file;
use fgbudget_wire::{
    InboxRescanData, InboxRescanResultData, InboxRescanSkipData, InboxRescanSkipReason,
};
use fgbudget_wire_meta::{ApiError, ResponseData};
use fgbudget_worker_api::WorkerControl;
use std::sync::Arc;

pub async fn handle(
    bridge: Option<&Arc<dyn WorkerControl>>,
    file: &file::Model,
    cap: u32,
    data: InboxRescanData,
) -> Result<ResponseData<InboxRescanResultData>, SuggestRefusal> {
    let inbox = inbox_of(bridge)?;
    let cap = cap.min(inbox.settings().suggest_cap());
    let distinct = data.ids.iter().collect::<std::collections::HashSet<_>>();
    if distinct.len() > cap as usize {
        return Err(ApiError::invalid(format!("Rescan at most {cap} items at a time")).into());
    }
    let done = inbox
        .rescan(&file.id, &data.ids, Utc::now())
        .await
        .map_err(ask_error)?;
    let counts = inbox.counts(&file.id).await.map_err(inbox_error)?;
    let skipped = done
        .skipped
        .into_iter()
        .map(|(id, reason)| InboxRescanSkipData {
            id,
            reason: match reason {
                RescanSkip::NotFound => InboxRescanSkipReason::NotFound,
                RescanSkip::WrongKind => InboxRescanSkipReason::WrongKind,
                RescanSkip::Changed => InboxRescanSkipReason::Changed,
                RescanSkip::NotApplicable => InboxRescanSkipReason::NotApplicable,
                RescanSkip::ModelFailed => InboxRescanSkipReason::ModelFailed,
            },
        })
        .collect();
    Ok(ResponseData::from_data(InboxRescanResultData {
        refreshed: done.refreshed,
        skipped,
        counts: counts_data(counts),
    }))
}
