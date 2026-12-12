use fgbudget_orm::DbConnection;
use fgbudget_orm::declared_row::Kind;
use fgbudget_queries::{delete_declared_row, list_declared_rows};

use crate::{Declarations, DeclaredError, file_id};

fn refused(reason: String) -> DeclaredError {
    DeclaredError::Refused(reason)
}

/// Forgets that a person deleted the rows of these keys in a declared budget, so the next
/// apply makes them again, or adopts a row that has the declared name by then. A group takes
/// the deleted categories declared under it along. Only `server.db` is written, and nothing
/// when a key names no deleted row. Returns what was restored.
pub async fn restore(
    db: &DbConnection,
    declarations: &Declarations,
    budget: &str,
    keys: &[String],
) -> Result<Vec<(Kind, String)>, DeclaredError> {
    let mut declared = declarations.budgets.iter();
    let declared = declared.find(|declared| declared.declaration.key == budget);
    let declared = declared.ok_or_else(|| refused(format!("no declared budget is {budget:?}")))?;
    let file_id = file_id(budget);
    let stored = list_declared_rows(db, &file_id).await?;
    let is_removed = |kind: Kind, key: &str| {
        let mut removed = stored.iter().filter(|row| row.removed);
        removed.any(|row| row.kind == kind && row.key == key)
    };
    let mut restored: Vec<(Kind, String)> = Vec::new();
    for key in keys {
        let kinds = [Kind::Account, Kind::Group, Kind::Category];
        let mut found: Vec<(Kind, String)> = kinds
            .into_iter()
            .filter(|kind| is_removed(*kind, key.as_str()))
            .map(|kind| (kind, key.clone()))
            .collect();
        if found.is_empty() {
            // A delete is known from the apply after it: every start and once a day.
            return Err(refused(format!(
                "budget {budget}: no deleted declared row has the key {key:?}"
            )));
        }
        if is_removed(Kind::Group, key.as_str()) {
            let groups = declared.declaration.category_groups.iter();
            let under = groups.filter(|group| group.key == *key);
            let under = under.flat_map(|group| &group.categories);
            let gone = under.filter(|category| is_removed(Kind::Category, category.key.as_str()));
            found.extend(gone.map(|category| (Kind::Category, category.key.clone())));
        }
        for row in found {
            if !restored.contains(&row) {
                restored.push(row);
            }
        }
    }
    for (kind, key) in &restored {
        delete_declared_row(db, &file_id, *kind, key).await?;
    }
    Ok(restored)
}
