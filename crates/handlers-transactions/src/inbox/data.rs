use std::sync::Arc;

use fgbudget_handlers::lookup::Lookup;
use fgbudget_inbox::{Counts, Inbox, Item, ItemKind, ReceiptView, SuggestionView};
use fgbudget_wire::{
    Confidence, InboxCountsData, InboxItemData, InboxKindData, ReceiptData, ReceiptLineData,
    SuggestionData,
};
use fgbudget_wire_meta::ApiError;
use fgbudget_worker_api::WorkerControl;

use crate::transactions::transaction_data;

/// The inbox, or the refusal an answer gets on a server built without one.
pub fn inbox_of(bridge: Option<&Arc<dyn WorkerControl>>) -> Result<&Arc<Inbox>, ApiError> {
    let worker =
        bridge.ok_or_else(|| ApiError::feature_disabled("The inbox is off on this server"))?;
    Ok(worker.inbox())
}

pub(crate) fn counts_data(counts: Counts) -> InboxCountsData {
    InboxCountsData {
        total: counts.total,
        categorize: counts.categorize,
        receipts: counts.receipts,
        duplicates: counts.duplicates,
    }
}

fn suggestion_data(view: SuggestionView) -> SuggestionData {
    SuggestionData {
        category_id: view.category_id,
        category_name: view.category_name,
        confidence: if view.is_sure {
            Confidence::High
        } else {
            Confidence::Low
        },
        reason: view.reason,
    }
}

fn receipt_data(view: ReceiptView) -> ReceiptData {
    let lines = view.lines.into_iter().map(|line| ReceiptLineData {
        description: line.description,
        amount: line.amount,
        category_id: line.category_id,
        category_name: line.category_name,
    });
    ReceiptData {
        merchant: view.merchant,
        reference: view.reference,
        lines: lines.collect(),
        extra: view.extra,
        total: view.total,
    }
}

/// One waiting item as the API lists it, its transactions with their names.
pub(crate) fn item_data(item: Item, lookup: &Lookup) -> InboxItemData {
    let kind = match item.kind {
        ItemKind::Categorize { suggestion } => InboxKindData::Categorize {
            suggestion: suggestion.map(suggestion_data),
        },
        ItemKind::Receipt { receipt } => InboxKindData::Receipt {
            receipt: receipt_data(receipt),
        },
        ItemKind::Duplicate {
            other,
            entered_by,
            link,
        } => InboxKindData::Duplicate {
            other: Box::new(transaction_data(*other, lookup)),
            entered_by,
            link: crate::merges::kind_data(link),
        },
    };
    InboxItemData {
        id: item.id,
        transaction: transaction_data(item.transaction, lookup),
        kind,
    }
}
