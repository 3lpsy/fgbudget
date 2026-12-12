use std::collections::HashMap;

use fgbudget_text_fold::{FOLD_FUNCTION, fold};
use sea_orm::{ConnectionTrait, Value};

use crate::statement::statement;
use crate::transactions::{MAX_PAGE, ensure_id, holds};
use crate::{Date, QueryError};

const MAX_SEARCH_CHARS: usize = 200;
const MAX_NAME_BYTES: usize = 2048;

/// A payee a person can pick: never one that stands for an account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PayeeRow {
    pub id: String,
    pub name: String,
}

/// How much a payee is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PayeeUse {
    /// Live transactions that resolve to the payee through `payee_mapping`, parts included.
    pub count: i64,
    /// The date of the newest of them.
    pub last_used: Option<Date>,
}

/// What narrows a page of payees and where it starts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PayeePage {
    /// Looked for in the name, folded as an Actual client folds it: case and accents.
    pub search: Option<String>,
    /// The name and id of the last payee of the page before.
    pub after: Option<(String, String)>,
    /// 1 to `MAX_PAGE`.
    pub limit: u32,
}

const NAME: &str = "IFNULL(p.name, '')";

/// One page of the payees a person can pick, by folded name and then by id, read one past
/// `limit` so the caller knows whether more follow. "École" sorts among the e's.
pub async fn payee_page<C: ConnectionTrait>(
    db: &C,
    page: &PayeePage,
) -> Result<Vec<PayeeRow>, QueryError> {
    if page.limit == 0 || page.limit > MAX_PAGE {
        return Err(QueryError::Invalid("limit must be 1 to 5000"));
    }
    let mut conditions = vec!["p.tombstone = 0 AND p.transfer_acct IS NULL".to_owned()];
    let mut values: Vec<Value> = Vec::new();
    if let Some(search) = &page.search {
        if search.is_empty() || search.chars().count() > MAX_SEARCH_CHARS {
            return Err(QueryError::Invalid("search must be 1 to 200 characters"));
        }
        conditions.push(holds(NAME));
        values.push(fold(search).into_owned().into());
    }
    let folded = format!("{FOLD_FUNCTION}({NAME})");
    if let Some((name, id)) = &page.after {
        ensure_id(id)?;
        if name.len() > MAX_NAME_BYTES {
            return Err(QueryError::Invalid("the cursor's name is too long"));
        }
        conditions.push(format!("({folded} > ? OR ({folded} = ? AND p.id > ?))"));
        let name = fold(name).into_owned();
        values.extend([name.clone().into(), name.into(), id.clone().into()]);
    }
    values.push((i64::from(page.limit) + 1).into());
    let sql = format!(
        "SELECT p.id, {NAME} FROM payees p WHERE {} ORDER BY {folded}, p.id LIMIT ?",
        conditions.join(" AND ")
    );
    let rows = db.query_all_raw(statement(sql, values)).await?;
    let mut payees = Vec::with_capacity(rows.len());
    for row in rows {
        payees.push(PayeeRow {
            id: row.try_get_by_index(0)?,
            name: row.try_get_by_index(1)?,
        });
    }
    Ok(payees)
}

/// The use of these payees, in one grouped statement. A payee without a transaction is absent.
pub async fn payee_usage<C: ConnectionTrait>(
    db: &C,
    ids: &[String],
) -> Result<HashMap<String, PayeeUse>, QueryError> {
    let mut found = HashMap::new();
    if ids.is_empty() {
        return Ok(found);
    }
    if ids.len() > MAX_PAGE as usize {
        return Err(QueryError::Invalid("at most 5000 payees at a time"));
    }
    ids.iter().try_for_each(|id| ensure_id(id))?;
    let marks = vec!["?"; ids.len()].join(", ");
    let sql = format!(
        "SELECT payee, COUNT(*), MAX(date) FROM v_transactions_internal_alive \
         WHERE payee IN ({marks}) GROUP BY payee"
    );
    let values = ids.iter().map(|id| id.clone().into()).collect();
    for row in db.query_all_raw(statement(sql, values)).await? {
        let payee: String = row.try_get_by_index(0)?;
        let newest: Option<i64> = row.try_get_by_index(2)?;
        let used = PayeeUse {
            count: row.try_get_by_index(1)?,
            last_used: newest.and_then(|date| Date::from_yyyymmdd(date).ok()),
        };
        found.insert(payee, used);
    }
    Ok(found)
}
