use chrono::{DateTime, Utc};
use fgbudget_mail_rules::{Actions, Rule, StoredCondition};
use fgbudget_orm::mail_rule::{ActiveModel, Column, Entity, Model};
use fgbudget_orm::{DbConnection, begin_write};
use fgbudget_queries::{is_id, new_uuid};
use sea_orm::ActiveValue::Set;
use sea_orm::sea_query::Expr;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder,
};

use crate::MailError;

/// The most mail rules one budget keeps.
pub const MAX_RULES: usize = 200;

/// A rule as kept, its JSON read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredRule {
    pub id: String,
    pub name: String,
    pub position: u32,
    pub conditions: Vec<StoredCondition>,
    pub actions: Actions,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewRule {
    pub name: String,
    pub conditions: Vec<StoredCondition>,
    pub actions: Actions,
    /// Where it goes, from 0; none or past the end puts it last.
    pub position: Option<u32>,
}

/// What an edit replaces; `None` keeps.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuleEdit {
    pub name: Option<String>,
    pub conditions: Option<Vec<StoredCondition>>,
    pub actions: Option<Actions>,
}

fn stored(row: Model) -> Result<StoredRule, MailError> {
    Ok(StoredRule {
        conditions: serde_json::from_str(&row.conditions)
            .map_err(|_| MailError::Stored("conditions"))?,
        actions: serde_json::from_str(&row.actions).map_err(|_| MailError::Stored("actions"))?,
        position: u32::try_from(row.position).unwrap_or_default(),
        id: row.id,
        name: row.name,
        created_at: row.created_at,
        updated_at: row.updated_at,
    })
}

fn json<T: serde::Serialize>(value: &T, what: &'static str) -> Result<String, MailError> {
    serde_json::to_string(value).map_err(|_| MailError::Stored(what))
}

/// A budget's rules in their order.
pub async fn list_rules<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
) -> Result<Vec<StoredRule>, MailError> {
    if !is_id(file_id) {
        return Err(MailError::Invalid("file id is malformed"));
    }
    let rows = Entity::find()
        .filter(Column::FileId.eq(file_id))
        .order_by_asc(Column::Position)
        .order_by_asc(Column::Id)
        .all(db)
        .await?;
    rows.into_iter().map(stored).collect()
}

/// The rules ready to apply, in order. One that no longer compiles is left out whole.
pub async fn compiled_rules<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
) -> Result<Vec<Rule>, MailError> {
    let rules = list_rules(db, file_id).await?;
    Ok(rules
        .into_iter()
        .filter_map(|rule| Rule::new(&rule.id, &rule.name, &rule.conditions, rule.actions).ok())
        .collect())
}

pub async fn find_rule<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    id: &str,
) -> Result<Option<StoredRule>, MailError> {
    let row = Entity::find_by_id(id.to_owned())
        .filter(Column::FileId.eq(file_id))
        .one(db)
        .await?;
    row.map(stored).transpose()
}

// Writes positions 0, 1, 2, ... in the order given.
async fn renumber<C: ConnectionTrait>(
    db: &C,
    ids: &[String],
    at: DateTime<Utc>,
) -> Result<(), MailError> {
    for (position, id) in ids.iter().enumerate() {
        Entity::update_many()
            .col_expr(
                Column::Position,
                Expr::value(i32::try_from(position).unwrap_or(i32::MAX)),
            )
            .col_expr(Column::UpdatedAt, Expr::value(at))
            .filter(Column::Id.eq(id.as_str()))
            .filter(Column::Position.ne(i32::try_from(position).unwrap_or(i32::MAX)))
            .exec(db)
            .await?;
    }
    Ok(())
}

fn placed(mut ids: Vec<String>, id: String, position: Option<u32>) -> Vec<String> {
    let at = position.map_or(ids.len(), |position| (position as usize).min(ids.len()));
    ids.insert(at, id);
    ids
}

pub async fn create_rule(
    db: &DbConnection,
    file_id: &str,
    new: NewRule,
    at: DateTime<Utc>,
) -> Result<StoredRule, MailError> {
    Rule::new("new", &new.name, &new.conditions, new.actions.clone())?;
    let write = begin_write(db).await?;
    let ids: Vec<String> = list_rules(&write, file_id)
        .await?
        .into_iter()
        .map(|rule| rule.id)
        .collect();
    if ids.len() >= MAX_RULES {
        return Err(MailError::TooManyRules(MAX_RULES));
    }
    let id = new_uuid()?;
    let row = ActiveModel {
        id: Set(id.clone()),
        file_id: Set(file_id.to_owned()),
        name: Set(new.name.trim().to_owned()),
        position: Set(i32::try_from(ids.len()).unwrap_or(i32::MAX)),
        conditions: Set(json(&new.conditions, "conditions")?),
        actions: Set(json(&new.actions, "actions")?),
        created_at: Set(at),
        updated_at: Set(at),
    };
    row.insert(&write).await?;
    renumber(&write, &placed(ids, id.clone(), new.position), at).await?;
    let made = find_rule(&write, file_id, &id).await?;
    write.commit().await?;
    made.ok_or(MailError::Stored("the new rule"))
}

pub async fn update_rule(
    db: &DbConnection,
    file_id: &str,
    id: &str,
    edit: RuleEdit,
    at: DateTime<Utc>,
) -> Result<Option<StoredRule>, MailError> {
    let Some(rule) = find_rule(db, file_id, id).await? else {
        return Ok(None);
    };
    let name = edit
        .name
        .map(|name| name.trim().to_owned())
        .unwrap_or(rule.name);
    let conditions = edit.conditions.unwrap_or(rule.conditions);
    let actions = edit.actions.unwrap_or(rule.actions);
    Rule::new(id, &name, &conditions, actions.clone())?;
    Entity::update_many()
        .col_expr(Column::Name, Expr::value(name))
        .col_expr(
            Column::Conditions,
            Expr::value(json(&conditions, "conditions")?),
        )
        .col_expr(Column::Actions, Expr::value(json(&actions, "actions")?))
        .col_expr(Column::UpdatedAt, Expr::value(at))
        .filter(Column::FileId.eq(file_id))
        .filter(Column::Id.eq(id))
        .exec(db)
        .await?;
    find_rule(db, file_id, id).await
}

pub async fn delete_rule(
    db: &DbConnection,
    file_id: &str,
    id: &str,
    at: DateTime<Utc>,
) -> Result<bool, MailError> {
    let write = begin_write(db).await?;
    let gone = Entity::delete_many()
        .filter(Column::FileId.eq(file_id))
        .filter(Column::Id.eq(id))
        .exec(&write)
        .await?;
    let ids: Vec<String> = list_rules(&write, file_id)
        .await?
        .into_iter()
        .map(|rule| rule.id)
        .collect();
    renumber(&write, &ids, at).await?;
    write.commit().await?;
    Ok(gone.rows_affected == 1)
}

/// Moves a rule to a position, from 0; past the end is last.
pub async fn move_rule(
    db: &DbConnection,
    file_id: &str,
    id: &str,
    position: u32,
    at: DateTime<Utc>,
) -> Result<Option<StoredRule>, MailError> {
    let write = begin_write(db).await?;
    let mut ids: Vec<String> = list_rules(&write, file_id)
        .await?
        .into_iter()
        .map(|rule| rule.id)
        .collect();
    let Some(from) = ids.iter().position(|known| known == id) else {
        return Ok(None);
    };
    let moved = ids.remove(from);
    renumber(&write, &placed(ids, moved, Some(position)), at).await?;
    let found = find_rule(&write, file_id, id).await?;
    write.commit().await?;
    Ok(found)
}
