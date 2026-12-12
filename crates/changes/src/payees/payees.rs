use std::collections::HashSet;

use fgbudget_actual_orm::payee_mapping::{Column, Entity};
use fgbudget_sync_core::Change;
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter};

use crate::base::{
    ChangeError, ensure_id, ensure_name, insert, live_payee, text, tombstone, update,
};

const MAX_MERGE: usize = 500;

/// Upstream's `insertPayee`. Rows: the payee's `name` and its `payee_mapping` to itself.
pub fn create_payee(id: &str, name: &str) -> Result<Vec<Change>, ChangeError> {
    ensure_id(id)?;
    ensure_name(name)?;
    Ok(vec![
        insert("payees", id, vec![("name", text(name))]),
        insert("payee_mapping", id, vec![("targetId", text(id))]),
    ])
}

/// Rows: the payee's `name`. A transfer payee is named by its account and cannot be renamed.
pub async fn rename_payee<C: ConnectionTrait>(
    db: &C,
    id: &str,
    name: &str,
) -> Result<Vec<Change>, ChangeError> {
    ensure_name(name)?;
    if live_payee(db, id).await?.transfer_acct.is_some() {
        return Err(ChangeError::Refused(
            "a transfer payee is named by its account",
        ));
    }
    Ok(vec![update("payees", id, vec![("name", text(name))])])
}

/// Upstream's `deletePayee`: the payee tombstoned, its mapping left. A transfer payee is
/// left alone and the result is empty, as upstream ignores it.
pub async fn delete_payee<C: ConnectionTrait>(
    db: &C,
    id: &str,
) -> Result<Vec<Change>, ChangeError> {
    if live_payee(db, id).await?.transfer_acct.is_some() {
        return Ok(Vec::new());
    }
    Ok(vec![tombstone("payees", id)])
}

/// Upstream's `mergePayees`: every mapping that leads to a source, the source's own
/// included, now leads to `target`, and each source is tombstoned, so its transactions
/// show the target without being rewritten. Transfer payees are left out on either side;
/// a transfer target makes the result empty.
pub async fn merge_payees<C: ConnectionTrait>(
    db: &C,
    target: &str,
    sources: &[String],
) -> Result<Vec<Change>, ChangeError> {
    if sources.is_empty() || sources.len() > MAX_MERGE {
        return Err(ChangeError::Invalid("merge 1 to 500 payees at a time"));
    }
    if live_payee(db, target).await?.transfer_acct.is_some() {
        return Ok(Vec::new());
    }
    let mut seen = HashSet::new();
    let mut changes = Vec::new();
    for source in sources {
        if source == target || !seen.insert(source.as_str()) {
            return Err(ChangeError::Invalid(
                "each source must be another payee, once",
            ));
        }
        if live_payee(db, source).await?.transfer_acct.is_some() {
            continue;
        }
        let mappings = Entity::find()
            .filter(Column::TargetId.eq(source.as_str()))
            .all(db)
            .await?;
        let mut own = false;
        for mapping in mappings {
            own |= mapping.id == *source;
            changes.push(update(
                "payee_mapping",
                &mapping.id,
                vec![("targetId", text(target))],
            ));
        }
        if !own {
            changes.push(repoint_own(db, source, target).await?);
        }
        changes.push(tombstone("payees", source));
    }
    Ok(changes)
}

// A payee whose own mapping was moved by an earlier merge still gets its mapping rewritten.
async fn repoint_own<C: ConnectionTrait>(
    db: &C,
    source: &str,
    target: &str,
) -> Result<Change, ChangeError> {
    let column = vec![("targetId", text(target))];
    Ok(match Entity::find_by_id(source).one(db).await? {
        Some(_) => update("payee_mapping", source, column),
        None => insert("payee_mapping", source, column),
    })
}
