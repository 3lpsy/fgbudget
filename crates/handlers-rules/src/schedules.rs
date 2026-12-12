use std::collections::HashMap;

use chrono::NaiveDate;
use fgbudget_actual_queries::{StoredSchedule, stored_schedules};
use fgbudget_actual_schedules::{Recurs, Terms, When, from_repr};
use fgbudget_orm::{DbConnection, recurring_item};
use fgbudget_rules::{Item, ScheduledDate};
use fgbudget_wire::{
    ActionData, ActionField, ConditionData, ConditionField, ConditionOp, RuleRecurringData,
};
use fgbudget_wire_meta::ApiError;

use fgbudget_handlers::{AppState, errors::read_error};
use fgbudget_handlers_recurring::data::cadence_data;

pub struct Schedule {
    pub row: StoredSchedule,
    pub meta: Option<recurring_item::Model>,
}

impl Schedule {
    pub fn date(&self) -> Option<(serde_json::Value, Option<Recurs>, NaiveDate)> {
        let When::Recurs(config) = Terms::read(&self.row.conditions).ok()?.when? else {
            return None;
        };
        let recurs = Recurs::of(&config);
        let due = self
            .row
            .next_date
            .and_then(from_repr)
            .or_else(|| recurs.as_ref().map(|r| r.start))?;
        Some((config, recurs, due))
    }

    pub fn action(&self) -> Option<RuleRecurringData> {
        let (_, recurs, due) = self.date()?;
        Some(RuleRecurringData::Schedule {
            name: self.row.name.clone(),
            cadence: cadence_data(recurs.as_ref().and_then(fgbudget_recurring::cadence_of)),
            next_due: due.to_string(),
        })
    }

    pub fn is_active(&self) -> bool {
        !self.row.is_completed && self.meta.as_ref().is_none_or(|v| v.status == "active")
    }
}

pub struct Schedules {
    pub enabled: bool,
    pub owners: HashMap<String, Schedule>,
}

impl Schedules {
    pub async fn load(state: &AppState, file: &str, live: &DbConnection) -> Result<Self, ApiError> {
        let metadata = fgbudget_queries::recurring_items(&state.db, file).await?;
        let mut metadata: HashMap<_, _> = metadata
            .into_iter()
            .map(|r| (r.schedule_id.clone(), r))
            .collect();
        let rows = stored_schedules(live).await.map_err(read_error)?;
        Ok(Self {
            enabled: state.recurring.settings.enabled,
            owners: rows
                .into_iter()
                .map(|row| {
                    let meta = metadata.remove(&row.id);
                    (row.rule_id.clone(), Schedule { row, meta })
                })
                .collect(),
        })
    }

    pub fn target(&self, id: &str) -> Option<&Schedule> {
        self.owners.values().find(|s| s.row.id == id)
    }
}

pub(super) fn link_id(raw: &Item) -> Option<&str> {
    let j = raw.json();
    if j["op"] != "link-schedule" || !j["field"].is_null() {
        return None;
    }
    if let Some(opts) = j.get("options").filter(|opts| !opts.is_null())
        && !opts
            .as_object()?
            .iter()
            .all(|(k, v)| k == "splitIndex" && v.as_u64() == Some(0))
    {
        return None;
    }
    j["value"].as_str().filter(|s| !s.is_empty())
}

pub(super) fn link_data(raw: &Item, owner: Option<&Schedule>) -> Option<ActionData> {
    let id = link_id(raw)?;
    let target = if let Some(owner) = owner {
        if owner.row.id != id {
            return None;
        }
        owner.action()?
    } else {
        RuleRecurringData::Existing { id: id.to_owned() }
    };
    Some(ActionData {
        field: ActionField::LinkRecurring,
        value: String::new(),
        recurring: Some(target),
    })
}

pub(super) fn date_data(raw: &Item, owner: Option<&Schedule>) -> Option<ConditionData> {
    let j = raw.json();
    if j["field"] != "date"
        || j["op"] != "isapprox"
        || !j["value"].is_object()
        || !j["options"].is_null()
    {
        return None;
    }
    let policy = if let Some(owner) = owner {
        if owner.meta.as_ref().is_some_and(|row| row.any_date) {
            ScheduledDate::Any
        } else {
            ScheduledDate::Near
        }
    } else {
        ScheduledDate::of(j)?
    };
    Some(ConditionData {
        field: ConditionField::ScheduledDate,
        op: ConditionOp::Is,
        value: policy.as_str().to_owned(),
        value_to: None,
    })
}
