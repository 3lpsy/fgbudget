use std::collections::HashMap;

use fgbudget_actual_schedules::{Terms, When};
use fgbudget_rules::{Item, Mappings, RuleRow, RuleSet, RuleSpec, ScheduleLinks, ScheduledDate};

use super::load::Loaded;

pub(super) fn rules(loaded: &Loaded, mappings: &Mappings, today: &str) -> RuleSet {
    let targets: HashMap<_, _> = loaded
        .schedules
        .iter()
        .filter(|s| !s.is_completed && !loaded.inactive.contains(&s.id))
        .map(|s| (s.id.as_str(), s))
        .collect();
    let mut links = ScheduleLinks::for_import(today);
    let rows: Vec<_> = loaded
        .rules
        .iter()
        .filter_map(|row| {
            let Ok(mut spec) = RuleSpec::parse(row) else {
                return Some(row.clone());
            };
            let mut actions = spec.actions.iter().filter(|a| {
                a.json()["op"] == "link-schedule"
                    && a.json()["options"]["splitIndex"].as_u64().unwrap_or(0) == 0
            });
            let Some(action) = actions.next() else {
                return Some(row.clone());
            };
            let Some(id) = action.json()["value"].as_str() else {
                return Some(row.clone());
            };
            if actions.next().is_some() {
                return Some(row.clone());
            }
            let target = targets.get(id)?;
            let managed = spec
                .conditions
                .iter()
                .position(|i| ScheduledDate::of(i.json()).is_some());
            let mut date = None;
            if let Some(position) = managed {
                let old = spec.conditions[position].json();
                let mut mode = ScheduledDate::of(old)?;
                let when = Terms::read(&target.conditions).ok()?.when?;
                let When::Recurs(config) = when else {
                    return None;
                };
                let mut updated = old.clone();
                updated["value"] = config;
                if target.rule_id == row.id {
                    mode = if loaded.any_date.contains(id) {
                        ScheduledDate::Any
                    } else {
                        ScheduledDate::Near
                    };
                }
                date = Some((position, mode));
                spec.conditions[position] = Item::new(updated).ok()?;
            } else if target.rule_id == row.id && loaded.any_date.contains(id) {
                let terms = Terms::read(&target.conditions).ok()?;
                if terms.payee.is_some()
                    && terms.amount.is_some()
                    && row.conditions_op.as_deref() == Some("and")
                {
                    date = spec
                        .conditions
                        .iter()
                        .position(|i| i.json()["field"] == "date" && i.json()["value"].is_object())
                        .map(|p| (p, ScheduledDate::Any));
                }
            }
            links.register(&row.id, id, date);
            if managed.is_some() {
                spec.to_row().ok()
            } else {
                Some(row.clone())
            }
        })
        .collect::<Vec<RuleRow>>();
    RuleSet::from_rows(&rows, mappings).with_schedule_links(links)
}
