use std::collections::{HashMap, HashSet};

use chrono::Utc;
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_handlers::errors::inbox_error;
use fgbudget_handlers::lookup::Lookup;
use fgbudget_handlers_transactions::inbox::inbox_of;
use fgbudget_handlers_transactions::transactions::transaction_data;
use fgbudget_inbox::{Item, ItemKind};
use fgbudget_wire::{BulkSkipReason, ProposalActionData};
use fgbudget_wire_meta::ApiError;

use super::rows::{Preview, Rows, named_row, transaction_row};

/// Each named item with the category its sure suggestion would file it under. The inbox
/// holds the budget itself while it reads, so no budget may be open here.
pub(super) async fn accept(
    state: &AppState,
    scope: &BudgetScope,
    action: &ProposalActionData,
    ids: &[String],
) -> Result<Preview, ApiError> {
    let inbox = inbox_of(state.bridge.as_ref())?;
    let named = inbox.named(&scope.file().id, ids, Utc::now()).await;
    let named = named.map_err(inbox_error)?;
    let lookup = {
        let mut budget = scope.open().await?;
        Lookup::load(budget.db().await?).await?
    };
    let mut waiting: HashMap<String, Item> = HashMap::new();
    for item in named {
        waiting.insert(item.id.clone(), item);
    }
    let mut rows = Rows::default();
    let mut seen = HashSet::new();
    for id in ids.iter().filter(|id| seen.insert(id.as_str())) {
        let Some(item) = waiting.remove(id) else {
            rows.skip(named_row(id, ""), BulkSkipReason::NotFound);
            continue;
        };
        let mut row = transaction_row(&transaction_data(item.transaction, &lookup));
        row.id = item.id;
        match item.kind {
            ItemKind::Categorize {
                suggestion: Some(suggestion),
            } if suggestion.is_sure => {
                rows.change(row, "Category", (None, Some(suggestion.category_name)));
            }
            ItemKind::Categorize { .. } => rows.skip(row, BulkSkipReason::NoSuggestion),
            _ => rows.skip(row, BulkSkipReason::WrongKind),
        }
    }
    let many = rows.affected();
    let noun = if many == 1 {
        "suggestion"
    } else {
        "suggestions"
    };
    rows.finish(action, format!("Accept {many} inbox {noun}"))
}
