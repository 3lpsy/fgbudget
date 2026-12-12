use sea_orm::{
    ConnectionTrait, DatabaseConnection, DatabaseTransaction, DbErr, TransactionTrait, Value,
};

use super::statement::statement;
use crate::error::MigrateError;
use crate::js::parse_int;

const TABLES: &str = "
CREATE TABLE zero_budget_months
  (id TEXT PRIMARY KEY,
   buffered INTEGER DEFAULT 0);

CREATE TABLE zero_budgets
  (id TEXT PRIMARY KEY,
   month INTEGER,
   category TEXT,
   amount INTEGER DEFAULT 0,
   carryover INTEGER DEFAULT 0);

CREATE TABLE reflect_budgets
  (id TEXT PRIMARY KEY,
   month INTEGER,
   category TEXT,
   amount INTEGER DEFAULT 0,
   carryover INTEGER DEFAULT 0);

CREATE TABLE notes
  (id TEXT PRIMARY KEY,
   note TEXT);

CREATE TABLE kvcache (key TEXT PRIMARY KEY, value TEXT);
CREATE TABLE kvcache_key (id INTEGER PRIMARY KEY, key REAL);
";

// VACUUM cannot run in a transaction, so these run bare, as the client runs them.
const DROP_CELLS: &str = "
    DROP TABLE spreadsheet_cells;
    ANALYZE;
    VACUUM;
  ";

/// A cell's value as the client reads it: the expression when there is one, else the cached value.
const CELLS_LIKE: &str = "SELECT name, CAST(COALESCE(expr, cachedValue) AS TEXT) FROM spreadsheet_cells \
                          WHERE name LIKE ?";
const CELL_NAMED: &str = "SELECT name, CAST(COALESCE(expr, cachedValue) AS TEXT) FROM spreadsheet_cells \
                          WHERE name = ?";

/// 1632571489012: budget tables replace the spreadsheet cell store. Budgeted amounts, carryover
/// flags, held amounts and notes are carried out of `spreadsheet_cells` before it is dropped.
pub(super) async fn run(id: i64, db: &DatabaseConnection) -> Result<(), MigrateError> {
    db.execute_unprepared(TABLES).await?;
    let txn = db.begin().await?;
    for (name, value) in cells(&txn, CELLS_LIKE, "budget%!budget-%").await? {
        let Some(cell) = BudgetCell::parse(&name) else {
            continue;
        };
        let month = cell
            .digits
            .parse::<i64>()
            .map_err(|_| MigrateError::Legacy {
                migration: id,
                detail: "a budget month is too long to be a number",
            })?;
        let flag = format!("{}!carryover-{}", cell.sheet, cell.category);
        let carryover = cells(&txn, CELL_NAMED, &flag)
            .await?
            .first()
            .is_some_and(|(_, value)| value.as_deref() == Some("true"));
        let table = if cell.is_report {
            "reflect_budgets"
        } else {
            "zero_budgets"
        };
        txn.execute_raw(statement(
            &format!(
                "INSERT INTO {table} (id, month, category, amount, carryover) VALUES (?, ?, ?, ?, ?)"
            ),
            [
                format!("{}-{}", dashed(cell.digits), cell.category).into(),
                month.into(),
                cell.category.into(),
                amount(value.as_deref()).into(),
                i64::from(carryover).into(),
            ],
        ))
        .await?;
    }
    for (name, value) in cells(&txn, CELLS_LIKE, "budget%!buffered").await? {
        let digits = name
            .strip_prefix("budget")
            .and_then(|rest| rest.strip_suffix("!buffered"))
            .filter(|digits| is_digits(digits));
        if let Some(digits) = digits {
            txn.execute_raw(statement(
                "INSERT INTO zero_budget_months (id, buffered) VALUES (?, ?)",
                [dashed(digits).into(), amount(value.as_deref()).into()],
            ))
            .await?;
        }
    }
    for (name, value) in cells(&txn, CELLS_LIKE, "notes!%").await? {
        let Some(note) = note(id, value.as_deref())? else {
            continue;
        };
        let target = name.split('!').nth(1).unwrap_or_default();
        txn.execute_raw(statement(
            "INSERT INTO notes (id, note) VALUES (?, ?)",
            [target.into(), note],
        ))
        .await?;
    }
    txn.commit().await?;
    db.execute_unprepared(DROP_CELLS).await?;
    Ok(())
}

async fn cells(
    txn: &DatabaseTransaction,
    sql: &str,
    name: &str,
) -> Result<Vec<(String, Option<String>)>, DbErr> {
    txn.query_all_raw(statement(sql, [name.into()]))
        .await?
        .iter()
        .map(|row| Ok((row.try_get_by_index(0)?, row.try_get_by_index(1)?)))
        .collect()
}

/// A cell named `budget<YYYYMM>!budget-<category>`, or `budget-report<YYYYMM>!…` for tracking.
struct BudgetCell<'a> {
    sheet: &'a str,
    is_report: bool,
    digits: &'a str,
    category: &'a str,
}

impl<'a> BudgetCell<'a> {
    fn parse(name: &'a str) -> Option<Self> {
        let (sheet, category) = name.split_once("!budget-")?;
        let (is_report, digits) = match sheet.strip_prefix("budget-report") {
            Some(digits) => (true, digits),
            None => (false, sheet.strip_prefix("budget")?),
        };
        let is_line_end = |c: char| matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}');
        (is_digits(digits) && !category.is_empty() && !category.contains(is_line_end)).then_some(
            Self {
                sheet,
                is_report,
                digits,
                category,
            },
        )
    }
}

fn is_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// `202601` as `2026-01`, the month part of the new tables' ids.
fn dashed(digits: &str) -> String {
    let split = digits.len().min(4);
    format!("{}-{}", &digits[..split], &digits[split..])
}

fn amount(value: Option<&str>) -> i64 {
    value.and_then(parse_int).unwrap_or(0)
}

/// A note cell holds JSON. Only a non-empty string or a non-zero number is kept; a value the
/// client could not bind (true, a list, an object) fails here as it does there.
fn note(id: i64, value: Option<&str>) -> Result<Option<Value>, MigrateError> {
    let parsed = value.and_then(|text| serde_json::from_str::<serde_json::Value>(text).ok());
    match parsed {
        Some(serde_json::Value::String(text)) if !text.is_empty() => Ok(Some(text.into())),
        Some(serde_json::Value::Number(number)) => Ok(match (number.as_i64(), number.as_f64()) {
            (Some(0), _) => None,
            (Some(whole), _) => Some(whole.into()),
            (None, Some(float)) if float != 0.0 => Some(float.into()),
            _ => None,
        }),
        Some(serde_json::Value::Bool(true) | serde_json::Value::Array(_))
        | Some(serde_json::Value::Object(_)) => Err(MigrateError::Legacy {
            migration: id,
            detail: "a note is neither text nor a number",
        }),
        _ => Ok(None),
    }
}
