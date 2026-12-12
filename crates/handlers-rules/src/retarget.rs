use fgbudget_changes::{ChangeError, delete_rule, update_rule};
use fgbudget_handlers::errors::change_error;
use fgbudget_orm::DbConnection;
use fgbudget_rules::Item;
use fgbudget_sync_core::Change;
use fgbudget_wire::ActionField;
use fgbudget_wire_meta::ApiError;
use serde_json::json;

use super::convert::action_data;
use super::data::{change_row, internal, stored_rules};

/// The changes that take the rules off categories being deleted, for the same emit: an
/// action that sets one of `gone` sets `move_to` instead or, without one, is taken out, and a
/// rule left with nothing to do is deleted unless a schedule runs on it. A rule this API
/// cannot read is left as it is.
pub async fn retargeted(
    live: &DbConnection,
    gone: &[String],
    move_to: Option<&str>,
) -> Result<Vec<Change>, ApiError> {
    let sets_gone = |item: &Item| {
        let action = action_data(item);
        action.is_some_and(|a| a.field == ActionField::Category && gone.contains(&a.value))
    };
    let mut changes = Vec::new();
    for (mut spec, readable) in stored_rules(live).await? {
        if !readable || !spec.actions.iter().any(sets_gone) {
            continue;
        }
        let mut kept = Vec::new();
        for item in std::mem::take(&mut spec.actions) {
            match (sets_gone(&item), move_to) {
                (false, _) => kept.push(item),
                (true, None) => {}
                (true, Some(target)) => {
                    let mut action = item.json().clone();
                    action["value"] = json!(target);
                    kept.push(Item::new(action).map_err(internal)?);
                }
            }
        }
        spec.actions = kept;
        if spec.actions.is_empty() {
            match delete_rule(live, &spec.id).await {
                Ok(deleted) => {
                    changes.extend(deleted);
                    continue;
                }
                // A schedule's rule stays, with nothing left to set.
                Err(ChangeError::Refused(_)) => {}
                Err(error) => return Err(change_error(error)),
            }
        }
        let row = change_row(&spec)?;
        let updated = update_rule(live, &spec.id, &row).await;
        changes.extend(updated.map_err(change_error)?);
    }
    Ok(changes)
}
