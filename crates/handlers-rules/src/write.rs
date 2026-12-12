use fgbudget_actual_schedules::{When, next_date, to_repr};
use fgbudget_changes::{
    NewSchedule, attach_schedule, create_rule, create_schedule, new_id, rename_schedule,
    set_schedule_next_date, update_rule,
};
use fgbudget_extractors::OpenBudget;
use fgbudget_handlers::{AppState, errors::change_error, lookup::Lookup};
use fgbudget_orm::recurring_item::Status;
use fgbudget_queries::{RecurringItemSet, RecurringRecord};
use fgbudget_sync_core::Change;
use fgbudget_wire::{ActionField, RuleData, RuleStoreData};
use fgbudget_wire_meta::ApiError;
use validator::Validate;

use super::{
    compose::compose,
    data::{change_row, listed_rule, stored_rules},
    schedules::Schedules,
    words::action_words,
};

pub struct Edit {
    pub after: RuleData,
    pub before: Option<RuleData>,
    changes: Vec<Change>,
    metadata: Option<RecurringRecord>,
}

impl Edit {
    pub async fn apply(self, budget: &mut OpenBudget<'_>) -> Result<RuleData, ApiError> {
        if let Some(record) = self.metadata {
            budget.emit_recurring(&self.changes, record).await?
        } else {
            budget.emit(&self.changes).await?
        }
        Ok(self.after)
    }
}

pub async fn prepare(
    state: &AppState,
    budget: &mut OpenBudget<'_>,
    id: Option<&str>,
    data: &RuleStoreData,
) -> Result<Edit, ApiError> {
    data.validate()
        .map_err(|_| ApiError::invalid("Invalid rule conditions or actions"))?;
    let locale = budget.locale().await?;
    let file = budget.file().id.clone();
    let now = budget.now();
    let live = budget.db().await?;
    let lookup = Lookup::load(live).await?;
    let schedules = Schedules::load(state, &file, live).await?;
    let generated = new_id();
    let key = id.unwrap_or(&generated);
    let stored = stored_rules(live).await?;
    super::problems::ensure_category(data, &lookup)?;
    super::problems::ensure_no_conflict(key, data, &stored, &lookup)?;
    let owner = schedules.owners.get(key);
    let mut previous = None;
    let mut before = None;
    if id.is_some() {
        let (original, readable) = stored
            .into_iter()
            .find(|(s, _)| s.id == key)
            .ok_or_else(|| ApiError::not_found("Rule not found"))?;
        let view = listed_rule(&original, readable, &lookup, &locale, &schedules);
        if !schedules.enabled
            && view
                .actions
                .iter()
                .any(|a| a.field == ActionField::LinkRecurring)
        {
            return Err(ApiError::feature_disabled(
                "Recurring items are off on this server",
            ));
        }
        if !view.editable {
            return Err(ApiError::conflict(
                "This rule contains conditions or actions only an Actual client can edit",
            ));
        }
        before = Some(view);
        previous = Some(original);
    }
    let (spec, link) = compose(key, data, previous.as_ref(), &lookup, &schedules)?;
    let row = change_row(&spec)?;
    let mut after = super::data::worded_rule(&spec, true, &lookup, &locale, &schedules, None);
    let mut metadata = None;
    let mut changes = Vec::new();
    if let Some(link) = link.as_ref().filter(|link| link.owned) {
        after.recurring_id = Some(link.id.clone());
        after.actions.clone_from(&data.actions);
        after.outcome = after
            .actions
            .iter()
            .map(|a| action_words(a, &lookup, &schedules))
            .collect::<Vec<_>>()
            .join(", ");
        let next = next_date(&When::Recurs(link.config.clone()), link.next).map(to_repr);
        if let Some(o) = owner {
            changes.extend(update_rule(live, key, &row).await.map_err(change_error)?);
            if link.name != o.row.name {
                changes.extend(
                    rename_schedule(live, &link.id, link.name.as_deref())
                        .await
                        .map_err(change_error)?,
                );
            }
            if link.retimed {
                changes.extend(
                    set_schedule_next_date(live, &link.id, next, true, now)
                        .await
                        .map_err(change_error)?,
                );
            }
        } else {
            let new = NewSchedule {
                id: link.id.clone(),
                rule_id: key.to_owned(),
                next_id: new_id(),
                name: link.name.clone(),
                rule: row,
                next_date: next,
            };
            changes = if id.is_some() {
                attach_schedule(live, &new, now).await
            } else {
                create_schedule(live, &new, now).await
            }
            .map_err(change_error)?;
        }
        let old = owner.and_then(|o| o.meta.as_ref());
        let set = RecurringItemSet {
            status: old
                .and_then(|m| Status::parse(&m.status))
                .unwrap_or(Status::Active),
            origin: old.map(|m| m.origin.clone()).unwrap_or_else(|| {
                if owner.is_some() {
                    "client".into()
                } else {
                    "manual".into()
                }
            }),
            category_id: old.and_then(|m| m.category_id.clone()),
            is_set_aside: old.is_some_and(|m| m.set_aside),
            any_date: link.policy == fgbudget_rules::ScheduledDate::Any,
        };
        metadata = Some(RecurringRecord::Set(link.id.clone(), set));
    } else {
        changes = if id.is_some() {
            update_rule(live, key, &row).await
        } else {
            create_rule(key, &row)
        }
        .map_err(change_error)?;
    }
    Ok(Edit {
        before,
        after,
        changes,
        metadata,
    })
}
