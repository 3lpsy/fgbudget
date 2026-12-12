use fgbudget_actual_orm::category::Model;
use fgbudget_sync_core::Change;
use fgbudget_sync_values::Value;
use sea_orm::ConnectionTrait;

use super::create::{ensure_unique, group_categories, ordered};
use crate::base::{
    ChangeError, Columns, ensure_free_name, ensure_name, flag, live_category, live_group, number,
    text, update,
};
use crate::sort::shove;

/// Upstream writes a category back through its schema, which re-serializes
/// `template_settings`: the same JSON without the whitespace the default row carries.
fn template_settings(category: &Model) -> Option<(&'static str, Value)> {
    let settings = category.template_settings.as_deref()?;
    Some(("template_settings", text(compact_json(settings))))
}

/// JSON text without whitespace outside strings; keys and values keep their order.
pub(super) fn compact_json(json: &str) -> String {
    let mut out = String::with_capacity(json.len());
    let (mut in_string, mut escaped) = (false, false);
    for c in json.chars() {
        if in_string {
            out.push(c);
            match (escaped, c) {
                (true, _) => escaped = false,
                (false, '\\') => escaped = true,
                (false, '"') => in_string = false,
                _ => {}
            }
        } else if c == '"' {
            in_string = true;
            out.push(c);
        } else if !c.is_whitespace() {
            out.push(c);
        }
    }
    out
}

fn with_settings(category: &Model, mut columns: Columns) -> Columns {
    columns.extend(template_settings(category));
    columns
}

/// Rows: the category's trimmed `name`, and `template_settings` as upstream rewrites it.
pub async fn rename_category<C: ConnectionTrait>(
    db: &C,
    id: &str,
    name: &str,
) -> Result<Vec<Change>, ChangeError> {
    let name = name.trim();
    ensure_name(name)?;
    let category = live_category(db, id).await?;
    ensure_free_name(name, category.name.as_deref())?;
    let group = category.cat_group.clone().unwrap_or_default();
    ensure_unique(db, &group, name, Some(id)).await?;
    let columns = with_settings(&category, vec![("name", text(name))]);
    Ok(vec![update("categories", id, columns)])
}

/// Rows: the category's `hidden`, and `template_settings` as upstream rewrites it.
pub async fn set_category_hidden<C: ConnectionTrait>(
    db: &C,
    id: &str,
    hidden: bool,
) -> Result<Vec<Change>, ChangeError> {
    let category = live_category(db, id).await?;
    let columns = with_settings(&category, vec![("hidden", flag(hidden))]);
    Ok(vec![update("categories", id, columns)])
}

/// Upstream's `moveCategory`: into `group`, before `before` or last when none. Rows: the
/// categories shoved to make room, then the category's `sort_order` and `cat_group`.
pub async fn move_category<C: ConnectionTrait>(
    db: &C,
    id: &str,
    group: &str,
    before: Option<&str>,
) -> Result<Vec<Change>, ChangeError> {
    let category = live_category(db, id).await?;
    let target = live_group(db, group).await?;
    if target.is_income != category.is_income {
        return Err(ChangeError::Refused(
            "cannot move between income and expense",
        ));
    }
    let siblings = ordered(group_categories(db, group).await?);
    if let Some(before) = before
        && (before == id || !siblings.iter().any(|c| c.id == before))
    {
        return Err(ChangeError::Invalid(
            "before must be another category of the group",
        ));
    }
    let place = shove(&siblings, before);
    let mut changes: Vec<Change> = place
        .updates
        .into_iter()
        .map(|(id, order)| update("categories", &id, vec![("sort_order", number(order))]))
        .collect();
    let columns = vec![
        ("sort_order", number(place.sort_order)),
        ("cat_group", text(group)),
    ];
    changes.push(update("categories", id, columns));
    Ok(changes)
}
