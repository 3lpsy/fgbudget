use std::collections::HashSet;
use std::sync::Arc;

use chrono::Utc;
use fgbudget_handlers::errors::inbox_error;
use fgbudget_inbox::{BulkAnswer, BulkSkip, RuleChanges};
use fgbudget_orm::file;
use fgbudget_wire::{
    BulkSkipData, BulkSkipReason, InboxBulkActionData, InboxBulkData, InboxBulkResultData,
    InboxMovedRuleData, InboxRulesData,
};
use fgbudget_wire_meta::{ApiError, ResponseData};
use fgbudget_worker_api::WorkerControl;

use super::data::{counts_data, inbox_of};

fn answer(action: InboxBulkActionData) -> BulkAnswer {
    match action {
        InboxBulkActionData::Accept { always } => BulkAnswer::Accept { always },
        InboxBulkActionData::Categorize {
            category_id,
            always,
        } => BulkAnswer::Categorize {
            category_id,
            always,
        },
        InboxBulkActionData::KeepBoth => BulkAnswer::KeepBoth,
        InboxBulkActionData::Dismiss => BulkAnswer::Dismiss,
    }
}

fn rules_data(rules: RuleChanges) -> InboxRulesData {
    let moved = rules.moved.into_iter().map(|rule| InboxMovedRuleData {
        id: rule.id,
        category_id: rule.category_id,
    });
    InboxRulesData {
        made: rules.made,
        moved: moved.collect(),
    }
}

fn reason(skip: BulkSkip) -> BulkSkipReason {
    match skip {
        BulkSkip::NotFound => BulkSkipReason::NotFound,
        BulkSkip::WrongKind => BulkSkipReason::WrongKind,
        BulkSkip::NoSuggestion => BulkSkipReason::NoSuggestion,
    }
}

/// Answers many items the same way, the budget written once, and answers the counts after.
/// `cap` is the most distinct items one request names.
pub async fn handle(
    bridge: Option<&Arc<dyn WorkerControl>>,
    file: &file::Model,
    cap: u32,
    data: InboxBulkData,
) -> Result<ResponseData<InboxBulkResultData>, ApiError> {
    let inbox = inbox_of(bridge)?;
    let distinct: HashSet<&str> = data.ids.iter().map(String::as_str).collect();
    if distinct.len() > cap as usize {
        return Err(ApiError::invalid(format!(
            "A bulk answer takes at most {cap} items"
        )));
    }
    let answer = answer(data.action);
    let done = inbox.resolve_many(&file.id, &data.ids, &answer, Utc::now());
    let done = done.await.map_err(inbox_error)?;
    let counts = inbox.counts(&file.id).await.map_err(inbox_error)?;
    let skipped = done.skipped.into_iter().map(|(id, skip)| BulkSkipData {
        id,
        reason: reason(skip),
    });
    Ok(ResponseData::from_data(InboxBulkResultData {
        applied: done.applied,
        skipped: skipped.collect(),
        rules: rules_data(done.rules),
        counts: counts_data(counts),
    }))
}
