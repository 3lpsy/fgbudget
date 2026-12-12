use sea_orm::{ConnectionTrait, DatabaseConnection};
use serde_json::Value;

use super::statement::statement;
use crate::error::MigrateError;

/// 1722717601000: a report's `selected_categories` becomes a `category` condition, unless every
/// category was selected or the report already filters on category. The column is then cleared.
pub(super) async fn run(id: i64, db: &DatabaseConnection) -> Result<(), MigrateError> {
    let categories: Vec<String> = db
        .query_all_raw(statement(
            "SELECT id FROM categories WHERE tombstone = 0",
            [],
        ))
        .await?
        .iter()
        .map(|row| row.try_get_by_index(0))
        .collect::<Result<_, _>>()?;
    let reports = db
        .query_all_raw(statement(
            "SELECT id, selected_categories, conditions FROM custom_reports \
             WHERE tombstone = 0 AND selected_categories IS NOT NULL",
            [],
        ))
        .await?;

    for report in &reports {
        let report_id: String = report.try_get_by_index(0)?;
        let selected = list(id, report.try_get_by_index::<Option<String>>(1)?.as_deref())?;
        let stored: Option<String> = report.try_get_by_index(2)?;
        let conditions = list(id, stored.as_deref())?;

        // A selection entry without an id counts for nothing and is written as null.
        let selected: Vec<Value> = selected
            .iter()
            .map(|entry| entry.get("id").cloned().unwrap_or(Value::Null))
            .collect();
        let is_selected = |category: &String| {
            selected
                .iter()
                .any(|id| id.as_str() == Some(category.as_str()))
        };
        let has_category_filter = conditions
            .iter()
            .any(|condition| condition.get("field").and_then(Value::as_str) == Some("category"));
        if categories.iter().all(is_selected) || has_category_filter {
            continue;
        }

        let added = format!(
            r#"{{"field":"category","op":"oneOf","value":{},"type":"id"}}"#,
            Value::Array(selected)
        );
        db.execute_raw(statement(
            "UPDATE custom_reports SET conditions = ? WHERE id = ?",
            [
                append(stored.as_deref(), &conditions, &added).into(),
                report_id.into(),
            ],
        ))
        .await?;
    }

    db.execute_raw(statement(
        "UPDATE custom_reports SET selected_categories = NULL WHERE tombstone = 0",
        [],
    ))
    .await?;
    Ok(())
}

/// The stored list with one more element. The text the client wrote is kept as it is rather than
/// parsed and printed again, which would reorder its keys.
fn append(stored: Option<&str>, parsed: &[Value], added: &str) -> String {
    let open = stored
        .filter(|_| !parsed.is_empty())
        .and_then(|text| text.trim_end().strip_suffix(']'));
    match open {
        Some(open) => format!("{},{added}]", open.trim_end()),
        None => format!("[{added}]"),
    }
}

/// A column holding a JSON list; absent or empty text is the empty list.
fn list(id: i64, text: Option<&str>) -> Result<Vec<Value>, MigrateError> {
    match text {
        None | Some("") => Ok(Vec::new()),
        Some(text) => serde_json::from_str(text).map_err(|_| MigrateError::Legacy {
            migration: id,
            detail: "a custom report holds JSON that is not a list",
        }),
    }
}
