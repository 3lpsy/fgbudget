use fgbudget_actual_orm::schedule::{Column, Entity};
use fgbudget_sync_core::Change;
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, PaginatorTrait, QueryFilter};

use crate::base::{ChangeError, Columns, ensure_id, insert, opt_text, text, tombstone, update};

const TABLE: &str = "rules";
const MAX_JSON_BYTES: usize = 256 * 1024;

/// A rule row as stored. `conditions` and `actions` are JSON arrays already serialized by
/// the rules crate, in upstream's stored field names (`imported_description`, not
/// `imported_payee`); this crate checks only that they are arrays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleRow {
    /// None, `pre` or `post`.
    pub stage: Option<String>,
    /// `and` or `or`.
    pub conditions_op: String,
    pub conditions: String,
    pub actions: String,
}

impl RuleRow {
    fn columns(&self) -> Result<Columns, ChangeError> {
        if !matches!(self.stage.as_deref(), None | Some("pre" | "post")) {
            return Err(ChangeError::Invalid("stage must be none, pre or post"));
        }
        if !matches!(self.conditions_op.as_str(), "and" | "or") {
            return Err(ChangeError::Invalid("conditions_op must be and or or"));
        }
        ensure_array(&self.conditions)?;
        ensure_array(&self.actions)?;
        Ok(vec![
            ("stage", opt_text(self.stage.as_deref())),
            ("conditions_op", text(self.conditions_op.as_str())),
            ("conditions", text(self.conditions.as_str())),
            ("actions", text(self.actions.as_str())),
        ])
    }
}

fn ensure_array(json: &str) -> Result<(), ChangeError> {
    let invalid = ChangeError::Invalid("conditions and actions must be JSON arrays");
    if json.len() > MAX_JSON_BYTES {
        return Err(invalid);
    }
    match serde_json::from_str::<serde_json::Value>(json) {
        Ok(serde_json::Value::Array(_)) => Ok(()),
        _ => Err(invalid),
    }
}

/// Upstream's `insertRule`. Rows: `stage`, `conditions_op`, `conditions`, `actions`.
pub fn create_rule(id: &str, rule: &RuleRow) -> Result<Vec<Change>, ChangeError> {
    ensure_id(id)?;
    Ok(vec![insert(TABLE, id, rule.columns()?)])
}

/// Upstream's `updateRule`: the same four columns.
pub async fn update_rule<C: ConnectionTrait>(
    db: &C,
    id: &str,
    rule: &RuleRow,
) -> Result<Vec<Change>, ChangeError> {
    live_rule(db, id).await?;
    Ok(vec![update(TABLE, id, rule.columns()?)])
}

/// Upstream's `deleteRule`: refused while a schedule uses the rule.
pub async fn delete_rule<C: ConnectionTrait>(db: &C, id: &str) -> Result<Vec<Change>, ChangeError> {
    live_rule(db, id).await?;
    let schedules = Entity::find()
        .filter(Column::Rule.eq(id))
        .filter(Column::Tombstone.eq(0))
        .count(db)
        .await?;
    if schedules > 0 {
        return Err(ChangeError::Refused("a schedule uses this rule"));
    }
    Ok(vec![tombstone(TABLE, id)])
}

async fn live_rule<C: ConnectionTrait>(db: &C, id: &str) -> Result<(), ChangeError> {
    use fgbudget_actual_orm::rule;
    ensure_id(id)?;
    let row = rule::Entity::find_by_id(id).one(db).await?;
    match row {
        Some(row) if row.tombstone == Some(0) => Ok(()),
        _ => Err(ChangeError::NotFound("rule")),
    }
}
