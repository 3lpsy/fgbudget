use fgbudget_actual_orm::schedule;
use fgbudget_sync_core::Change;
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter};

use super::row::{NEXT, TABLE, live_schedule, next_value};
use crate::base::{
    ChangeError, Now, ensure_id, ensure_name, flag, insert, int, opt_text, text, update,
};
use crate::other::rules::RuleRow;

/// A schedule to create, with the rule that drives it. The caller made the three ids.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSchedule {
    pub id: String,
    pub rule_id: String,
    pub next_id: String,
    pub name: Option<String>,
    /// The rule: stored conditions and its one `link-schedule` action.
    pub rule: RuleRow,
    /// The next date as `20261117`, or none when the recurrence has no date left.
    pub next_date: Option<i64>,
}

/// Upstream refuses two schedules of one name.
async fn ensure_name_free<C: ConnectionTrait>(
    db: &C,
    name: &str,
    own: Option<&str>,
) -> Result<(), ChangeError> {
    ensure_name(name)?;
    let same = schedule::Entity::find()
        .filter(schedule::Column::Name.eq(name))
        .filter(schedule::Column::Tombstone.eq(0))
        .all(db)
        .await?;
    if same.iter().any(|row| Some(row.id.as_str()) != own) {
        return Err(ChangeError::Refused("a schedule has this name"));
    }
    Ok(())
}

/// Upstream's `createSchedule`: the rule, the next date, then the schedule that names the rule.
pub async fn create_schedule<C: ConnectionTrait>(
    db: &C,
    new: &NewSchedule,
    now: Now,
) -> Result<Vec<Change>, ChangeError> {
    let changes = crate::other::rules::create_rule(&new.rule_id, &new.rule)?;
    with_schedule(db, new, now, changes).await
}

/// Adds the schedule to a rule already in the budget, preserving the rule identity.
pub async fn attach_schedule<C: ConnectionTrait>(
    db: &C,
    new: &NewSchedule,
    now: Now,
) -> Result<Vec<Change>, ChangeError> {
    let changes = crate::other::rules::update_rule(db, &new.rule_id, &new.rule).await?;
    with_schedule(db, new, now, changes).await
}

async fn with_schedule<C: ConnectionTrait>(
    db: &C,
    new: &NewSchedule,
    now: Now,
    mut changes: Vec<Change>,
) -> Result<Vec<Change>, ChangeError> {
    for id in [&new.id, &new.rule_id, &new.next_id] {
        ensure_id(id)?;
    }
    if let Some(name) = &new.name {
        ensure_name_free(db, name, None).await?;
    }
    let stamp = int(now.millis as i64);
    changes.push(insert(
        NEXT,
        &new.next_id,
        vec![
            ("schedule_id", text(new.id.as_str())),
            ("local_next_date", next_value(new.next_date)),
            ("local_next_date_ts", stamp.clone()),
            ("base_next_date", next_value(new.next_date)),
            ("base_next_date_ts", stamp),
        ],
    ));
    changes.push(insert(
        TABLE,
        &new.id,
        vec![
            ("rule", text(new.rule_id.as_str())),
            ("name", opt_text(new.name.as_deref())),
            ("completed", flag(false)),
            ("posts_transaction", flag(false)),
        ],
    ));
    Ok(changes)
}

/// Renames a schedule, or takes its name away.
pub async fn rename_schedule<C: ConnectionTrait>(
    db: &C,
    id: &str,
    name: Option<&str>,
) -> Result<Vec<Change>, ChangeError> {
    live_schedule(db, id).await?;
    if let Some(name) = name {
        ensure_name_free(db, name, Some(id)).await?;
    }
    Ok(vec![update(TABLE, id, vec![("name", opt_text(name))])])
}

/// Marks a schedule completed, or takes the mark off.
pub async fn set_schedule_completed<C: ConnectionTrait>(
    db: &C,
    id: &str,
    is_completed: bool,
) -> Result<Vec<Change>, ChangeError> {
    live_schedule(db, id).await?;
    let columns = vec![("completed", flag(is_completed))];
    Ok(vec![update(TABLE, id, columns)])
}

/// Replaces the conditions of a schedule's rule; its `link-schedule` action stays.
pub async fn set_schedule_conditions<C: ConnectionTrait>(
    db: &C,
    id: &str,
    conditions: &str,
) -> Result<Vec<Change>, ChangeError> {
    let row = live_schedule(db, id).await?;
    let rule_id = row.rule.ok_or(ChangeError::NotFound("rule"))?;
    let rule = fgbudget_actual_orm::rule::Entity::find_by_id(&rule_id)
        .one(db)
        .await?
        .ok_or(ChangeError::NotFound("rule"))?;
    let rule = RuleRow {
        stage: rule.stage,
        conditions_op: rule.conditions_op.unwrap_or_else(|| "and".to_owned()),
        conditions: conditions.to_owned(),
        actions: rule.actions.unwrap_or_else(|| "[]".to_owned()),
    };
    crate::other::rules::update_rule(db, &rule_id, &rule).await
}
