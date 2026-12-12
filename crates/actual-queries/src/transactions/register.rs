use fgbudget_hlc::Timestamp;
use sea_orm::{ConnectionTrait, Value};

use super::activity::{ACTIVITY, attach_activity};
use super::row::{COLUMNS, PAYEE_JOIN, attach_parts};
use super::{MAX_PAGE, Page, Transaction, TransactionFilter, transactions};
use crate::QueryError;
use crate::statement::statement;

/// The default is Actual's native register order. All other orders break ties by id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegisterOrder {
    DateDesc,
    DateAsc,
    AmountDesc,
    AmountAsc,
    CategorizedDesc,
    CategorizedAsc,
}

impl RegisterOrder {
    fn tag(self) -> &'static str {
        match self {
            Self::DateDesc => "dd",
            Self::DateAsc => "da",
            Self::AmountDesc => "md",
            Self::AmountAsc => "ma",
            Self::CategorizedDesc => "cd",
            Self::CategorizedAsc => "ca",
        }
    }

    fn is_activity(self) -> bool {
        matches!(self, Self::CategorizedDesc | Self::CategorizedAsc)
    }

    fn is_ascending(self) -> bool {
        matches!(self, Self::DateAsc | Self::AmountAsc | Self::CategorizedAsc)
    }
}

#[derive(Debug, PartialEq)]
pub struct RegisterPage {
    pub transactions: Vec<Transaction>,
    pub next: Option<String>,
}

struct Position {
    id: String,
    value: Option<String>,
}

impl Position {
    fn encode(&self, order: RegisterOrder) -> String {
        format!(
            "{}~{}~{}",
            order.tag(),
            self.value.as_deref().unwrap_or(""),
            self.id
        )
    }

    fn parse(text: &str, order: RegisterOrder) -> Result<Self, QueryError> {
        let invalid = QueryError::Invalid("after must match the transaction order");
        let mut fields = text.splitn(3, '~');
        let (Some(tag), Some(key), Some(id)) = (fields.next(), fields.next(), fields.next()) else {
            return Err(invalid);
        };
        if tag != order.tag() || !super::filter::is_id(id) {
            return Err(invalid);
        }
        if order.is_activity() {
            if !key.is_empty() && key.parse::<Timestamp>().is_err() {
                return Err(invalid);
            }
        } else if key.parse::<i64>().is_err() {
            return Err(invalid);
        }
        Ok(Self {
            id: id.to_owned(),
            value: (!key.is_empty()).then(|| key.to_owned()),
        })
    }
}

fn after_position(
    pos: Position,
    order: RegisterOrder,
    bound: &mut Vec<Value>,
) -> Result<String, QueryError> {
    let Some(key) = pos.value else {
        bound.push(pos.id.into());
        return Ok("WHERE k IS NULL AND id > ?".to_owned());
    };
    let value: Value = if order.is_activity() {
        key.into()
    } else {
        key.parse::<i64>()
            .map_err(|_| QueryError::Invalid("invalid numeric cursor"))?
            .into()
    };
    bound.extend([value.clone(), value, pos.id.into()]);
    let op = if order.is_ascending() { ">" } else { "<" };
    Ok(format!("WHERE k {op} ? OR (k = ? AND id > ?) OR k IS NULL"))
}

/// A filter is applied before sorting or taking a page. Missing assignment times always come last.
pub async fn register_page<C: ConnectionTrait>(
    db: &C,
    filter: &TransactionFilter,
    order: RegisterOrder,
    limit: u32,
    after: Option<&str>,
) -> Result<RegisterPage, QueryError> {
    if order == RegisterOrder::DateDesc {
        let after = after
            .map(str::parse)
            .transpose()
            .map_err(|_| QueryError::Invalid("invalid date cursor"))?;
        let page = transactions(db, filter, &Page { limit, after }).await?;
        let mut rows = page.transactions;
        attach_activity(db, &mut rows).await?;
        return Ok(RegisterPage {
            transactions: rows,
            next: page.next.map(|v| v.to_string()),
        });
    }
    filter.validate()?;
    if !(1..=MAX_PAGE).contains(&limit) {
        return Err(QueryError::Invalid("limit must be 1 to 5000"));
    }
    let (conditions, mut bound) = filter.conditions();
    let where_ = conditions.join(" AND ");
    let source = if order.is_activity() {
        format!(
            "WITH targets(id) AS MATERIALIZED (SELECT t.id FROM v_transactions t WHERE {where_}),
             {ACTIVITY}, ranked AS (SELECT id, stamp AS k FROM targets LEFT JOIN activity ON owner = id)"
        )
    } else {
        let column = if order == RegisterOrder::DateAsc {
            "t.date"
        } else {
            "t.amount"
        };
        format!(
            "WITH ranked AS (SELECT t.id, COALESCE({column}, 0) AS k FROM v_transactions t WHERE {where_})"
        )
    };
    let cursor = after.map(|s| Position::parse(s, order)).transpose()?;
    let seek = cursor
        .map(|pos| after_position(pos, order, &mut bound))
        .transpose()?
        .unwrap_or_default();
    let direction = if order.is_ascending() { "ASC" } else { "DESC" };
    let sql = format!(
        "{source}, page AS MATERIALIZED (
            SELECT id, k FROM ranked {seek} ORDER BY k {direction} NULLS LAST, id LIMIT ?
         ) SELECT {COLUMNS}, CAST(page.k AS TEXT) AS order_key FROM page
         JOIN v_transactions t ON t.id = page.id {PAYEE_JOIN}
         ORDER BY page.k {direction} NULLS LAST, page.id"
    );
    bound.push((i64::from(limit) + 1).into());
    let mut rows = Vec::new();
    let mut last = None;
    let mut next = None;
    for result in db.query_all_raw(statement(sql, bound)).await? {
        if rows.len() == limit as usize {
            next = last.map(|pos: Position| pos.encode(order));
            break;
        }
        let mut tx = Transaction::read(&result)?;
        let value: Option<String> = result.try_get("", "order_key")?;
        if order.is_activity() {
            tx.categorized_at = value
                .as_deref()
                .and_then(|stamp| stamp.get(..24))
                .map(str::to_owned);
        }
        last = Some(Position {
            id: tx.id.clone(),
            value,
        });
        rows.push(tx);
    }
    attach_parts(db, &mut rows).await?;
    if !order.is_activity() {
        attach_activity(db, &mut rows).await?;
    }
    Ok(RegisterPage {
        transactions: rows,
        next,
    })
}
