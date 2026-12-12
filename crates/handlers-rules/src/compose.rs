use fgbudget_actual_schedules::{When, unmoved};
use fgbudget_changes::new_id;
use fgbudget_handlers::lookup::Lookup;
use fgbudget_handlers_recurring::{data::cadence_of, terms::day};
use fgbudget_rules::{Item, RuleSpec, ScheduledDate};
use fgbudget_wire::{ActionField, ConditionField, ConditionOp, RuleRecurringData, RuleStoreData};
use fgbudget_wire_meta::ApiError;
use serde_json::{Value, json};

use super::{
    enter::entered_spec,
    schedules::{Schedule, Schedules, link_id},
};

pub(super) struct Link {
    pub id: String,
    pub name: Option<String>,
    pub config: Value,
    pub next: chrono::NaiveDate,
    pub owned: bool,
    pub retimed: bool,
    pub policy: ScheduledDate,
}

fn policy(data: &RuleStoreData) -> Result<ScheduledDate, ApiError> {
    let mut dates = data
        .conditions
        .iter()
        .filter(|c| c.field == ConditionField::ScheduledDate);
    let Some(date) = dates.next() else {
        if data.conditions.len() >= 50 {
            return Err(ApiError::invalid(
                "A rule has at most 50 conditions including its scheduled date",
            ));
        }
        return Ok(ScheduledDate::Near);
    };
    if dates.next().is_some() || date.op != ConditionOp::Is || date.value_to.is_some() {
        return Err(ApiError::invalid(
            "Use one scheduled date condition with Is",
        ));
    }
    let mode = ScheduledDate::read(&date.value)
        .ok_or_else(|| ApiError::invalid("Choose near or any for the scheduled date"))?;
    if mode == ScheduledDate::Any
        && data
            .conditions
            .iter()
            .all(|c| c.field == ConditionField::ScheduledDate)
    {
        return Err(ApiError::invalid(
            "Any posted date needs another matching condition",
        ));
    }
    Ok(mode)
}

impl Link {
    fn resolve(
        data: &RuleStoreData,
        target: &RuleRecurringData,
        owner: Option<&Schedule>,
        schedules: &Schedules,
    ) -> Result<Self, ApiError> {
        let policy = policy(data)?;
        if !schedules.enabled {
            return Err(ApiError::feature_disabled(
                "Recurring items are off on this server",
            ));
        }
        match target {
            RuleRecurringData::Existing { id } => {
                if owner.is_some() {
                    return Err(ApiError::conflict(
                        "Remove the owning recurring item before changing its link",
                    ));
                }
                let item = schedules
                    .target(id)
                    .ok_or_else(|| ApiError::not_found("Recurring item not found"))?;
                if !item.is_active() {
                    return Err(ApiError::conflict("The recurring item is inactive"));
                }
                let (config, _, next) = item
                    .date()
                    .ok_or_else(|| ApiError::invalid("Choose a recurring schedule"))?;
                Ok(Self {
                    id: id.clone(),
                    name: item.row.name.clone(),
                    config,
                    next,
                    policy,
                    retimed: false,
                    owned: false,
                })
            }
            RuleRecurringData::Schedule {
                name,
                cadence,
                next_due,
            } => {
                let next = day(next_due)?;
                let old = owner.and_then(Schedule::date);
                let mut retimed = true;
                let config = if let Some((config, recurs, old_due)) = old {
                    let same_cadence = fgbudget_handlers_recurring::data::cadence_data(
                        recurs.as_ref().and_then(fgbudget_recurring::cadence_of),
                    ) == *cadence;
                    if same_cadence && old_due == next {
                        retimed = false;
                        config
                    } else {
                        let cadence = cadence_of(*cadence).ok_or_else(|| {
                            ApiError::invalid("Choose a supported cadence to change dates")
                        })?;
                        let anchor = if next == old_due {
                            unmoved(&When::Recurs(config.clone()), next)
                        } else {
                            next
                        };
                        fgbudget_recurring::recurs_for(cadence, anchor).config_over(&config)
                    }
                } else {
                    let cadence = cadence_of(*cadence)
                        .ok_or_else(|| ApiError::invalid("Choose a supported cadence"))?;
                    fgbudget_recurring::recurs_for(cadence, next).config()
                };
                Ok(Self {
                    id: owner.map_or_else(new_id, |o| o.row.id.clone()),
                    name: name.as_ref().map(|n| n.trim().to_owned()),
                    config,
                    next,
                    retimed,
                    owned: true,
                    policy,
                })
            }
        }
    }
}

pub(super) fn compose(
    id: &str,
    data: &RuleStoreData,
    old: Option<&RuleSpec>,
    lookup: &Lookup,
    schedules: &Schedules,
) -> Result<(RuleSpec, Option<Link>), ApiError> {
    let owner = schedules.owners.get(id);
    let mut targets = data
        .actions
        .iter()
        .filter(|a| a.field == ActionField::LinkRecurring);
    let Some(action) = targets.next() else {
        if owner.is_some() {
            return Err(ApiError::conflict(
                "A recurring item's owning rule must keep its link",
            ));
        }
        if data
            .conditions
            .iter()
            .any(|c| c.field == ConditionField::ScheduledDate)
        {
            return Err(ApiError::invalid(
                "A scheduled date needs a recurring action",
            ));
        }
        return Ok((entered_spec(id, data, old, lookup)?, None));
    };
    if targets.next().is_some() {
        return Err(ApiError::invalid("Choose one recurring item per rule"));
    }
    let target = action
        .recurring
        .as_ref()
        .ok_or_else(|| ApiError::invalid("Choose a recurring item"))?;
    let link = Link::resolve(data, target, owner, schedules)?;
    let mut plain = data.clone();
    plain
        .conditions
        .retain(|c| c.field != ConditionField::ScheduledDate);
    plain
        .actions
        .retain(|a| a.field != ActionField::LinkRecurring);
    let mut spec = entered_spec(id, &plain, old, lookup)?;
    let date_at = data
        .conditions
        .iter()
        .position(|c| c.field == ConditionField::ScheduledDate)
        .unwrap_or(spec.conditions.len());
    let link_at = data
        .actions
        .iter()
        .position(|a| a.field == ActionField::LinkRecurring)
        .unwrap_or(spec.actions.len());
    let previous_date = old.and_then(|s| {
        s.conditions
            .iter()
            .find(|i| super::schedules::date_data(i, owner).is_some())
    });
    let mut date = previous_date
        .map(|i| i.json().clone())
        .unwrap_or_else(|| json!({"op":"isapprox","field":"date","type":"date"}));
    date["value"] = link.config.clone();
    link.policy.mark(&mut date);
    let invalid = |_| ApiError::invalid("Invalid schedule rule");
    spec.conditions
        .insert(date_at, Item::new(date).map_err(invalid)?);
    let previous_action = old.and_then(|s| s.actions.iter().find(|i| link_id(i).is_some()));
    let action = if let Some(item) =
        previous_action.filter(|item| link_id(item) == Some(link.id.as_str()))
    {
        item.clone()
    } else {
        let mut raw = previous_action
            .map(|item| item.json().clone())
            .unwrap_or_else(|| json!({"op":"link-schedule","field":null,"type":"id"}));
        raw["value"] = json!(link.id);
        Item::new(raw).map_err(invalid)?
    };
    spec.actions.insert(link_at, action);
    Ok((spec, Some(link)))
}
