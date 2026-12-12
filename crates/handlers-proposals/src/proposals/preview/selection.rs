use fgbudget_handlers::AppState;
use fgbudget_handlers_mail as mail;
use fgbudget_handlers_transactions::inbox;

use super::rows::{Preview, Rows, named_row, transaction_row};
use fgbudget_extractors::BudgetScope;
use fgbudget_proposals::Basis;
use fgbudget_wire::{BudgetChangeData as C, BulkSkipReason, ProposalActionData};
use fgbudget_wire_meta::ApiError;
use serde_json::json;
use std::collections::BTreeMap;

pub(super) async fn preview(
    state: &AppState,
    scope: &BudgetScope,
    action: &ProposalActionData,
    change: &C,
    revision: &str,
) -> Result<Option<Preview>, ApiError> {
    let file = &scope.file().id;
    let mut rows = Rows::default();
    let mut basis = Basis::new();
    basis.add(revision);
    let title = change.kind().replace('_', " ");
    match change {
        C::ProcessMailMessages { data } => {
            let found = fgbudget_mail::find_messages(&state.db, file, &data.ids)
                .await
                .map_err(mail::data::mail_error)?;
            let lookup: BTreeMap<_, _> =
                found.into_iter().map(|msg| (msg.id.clone(), msg)).collect();
            for id in &data.ids {
                let Some(msg) = lookup.get(id) else {
                    rows.skip(named_row(id, "Message"), BulkSkipReason::NotFound);
                    continue;
                };
                basis.add(&msg.updated_at.to_rfc3339());
                rows.change(
                    named_row(id, &msg.subject),
                    "Message",
                    (
                        Some(msg.state.as_str().into()),
                        Some(json!(data.action).to_string()),
                    ),
                );
            }
        }
        C::ResolveInboxItems { .. } | C::ResolveInboxItem { .. } => {
            let (ids, decision) = match change {
                C::ResolveInboxItems { data } => (data.ids.as_slice(), json!(data.action)),
                C::ResolveInboxItem { id, data } => (std::slice::from_ref(id), json!(data)),
                _ => unreachable!(),
            };
            let waiting = inbox::get::handle(state.bridge.as_ref(), scope)
                .await?
                .data
                .ok_or_else(|| ApiError::panic("Missing inbox"))?;
            let lookup: BTreeMap<_, _> = waiting
                .items
                .into_iter()
                .map(|item| (item.id.clone(), item))
                .collect();
            for id in ids {
                let Some(item) = lookup.get(id) else {
                    rows.skip(named_row(id, "Inbox item"), BulkSkipReason::NotFound);
                    continue;
                };
                basis.add(&json!(item).to_string());
                let mut row = transaction_row(&item.transaction);
                row.id = id.clone();
                rows.change(row, "Decision", (None, Some(decision.to_string())));
            }
        }
        C::DecideRecurringSuggestions { .. } | C::UndoRecurringDecision { .. } => {
            let (ids, decision, from, items) = match change {
                C::DecideRecurringSuggestions { data } => {
                    (&data.ids, json!(data.action), "open", &[][..])
                }
                C::UndoRecurringDecision { data } => (
                    &data.suggestion_ids,
                    json!(data.action),
                    if data.action == Some(fgbudget_wire::RecurringDecision::Dismiss) {
                        "dismissed"
                    } else {
                        "confirmed"
                    },
                    data.item_ids.as_slice(),
                ),
                _ => unreachable!(),
            };
            let found =
                fgbudget_queries::recurring_suggestions_in_state(&state.db, file, ids, from)
                    .await?;
            let lookup: BTreeMap<_, _> = found.into_iter().map(|s| (s.id.clone(), s)).collect();
            for id in ids {
                let Some(s) = lookup.get(id) else {
                    rows.skip(named_row(id, "Suggestion"), BulkSkipReason::NotFound);
                    continue;
                };
                basis.add(&s.payload);
                rows.change(
                    named_row(id, &s.fingerprint),
                    "Decision",
                    (Some(from.into()), Some(decision.to_string())),
                );
            }
            if !items.is_empty() {
                let stored = fgbudget_queries::recurring_items(&state.db, file).await?;
                let selected: std::collections::HashSet<_> = items.iter().collect();
                let mut kept: Vec<_> = stored
                    .into_iter()
                    .filter(|s| selected.contains(&s.schedule_id) && s.origin == "detected")
                    .collect();
                kept.sort_by(|a, b| a.schedule_id.cmp(&b.schedule_id));
                for schedule in kept {
                    basis.add(&schedule.updated_at.to_rfc3339());
                    rows.change(
                        named_row(&schedule.schedule_id, "Detected recurring item"),
                        "Remove item",
                        (Some(schedule.status), None),
                    );
                }
            }
        }
        _ => return Ok(None),
    }
    let summary = format!("{title} ({} records)", rows.affected());
    let result = super::command::revision_of(rows.finish(action, summary)?, &basis.finish());
    Ok(Some(result))
}
