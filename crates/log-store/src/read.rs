use fgbudget_logging::{LogEntry, LogOrder, LogQuery};
use sea_orm::sqlx::sqlite::Sqlite;
use sea_orm::sqlx::{QueryBuilder, Row};

use crate::row::{entry, level_number};
use crate::text::{is_indexed, pattern, phrase, spellings, wanted};
use crate::{LogStore, StoreError};

const COLUMNS: &str =
    "record.id, record.at_ms, record.level, record.target, record.message, record.fields";

/// The column the rows are ordered and paged by. With an indexed search the index leads, in
/// its own row order, so a page stops reading once it is full.
fn order_column(query: &LogQuery) -> &'static str {
    if is_indexed(query) {
        "record_search.rowid"
    } else {
        "record.id"
    }
}

/// `SELECT <what> FROM ... WHERE` everything `query` narrows by.
fn narrowed(what: &str, query: &LogQuery) -> QueryBuilder<Sqlite> {
    let mut sql = QueryBuilder::new(format!("SELECT {what} FROM "));
    match wanted(query) {
        Some(text) if is_indexed(query) => {
            // CROSS JOIN keeps the index as the outer loop whatever the planner would pick.
            sql.push("record_search CROSS JOIN record ON record.id = record_search.rowid");
            sql.push(" WHERE record_search MATCH ")
                .push_bind(phrase(text));
        }
        Some(text) => {
            sql.push("record WHERE (0 = 1");
            for spelling in spellings(text) {
                let like = pattern(&spelling);
                sql.push(" OR record.target LIKE ")
                    .push_bind(like.clone())
                    .push(" ESCAPE '\\'");
                sql.push(" OR record.message LIKE ")
                    .push_bind(like.clone())
                    .push(" ESCAPE '\\'");
                sql.push(" OR record.fields LIKE ")
                    .push_bind(like)
                    .push(" ESCAPE '\\'");
            }
            sql.push(")");
        }
        None => {
            sql.push("record WHERE 1 = 1");
        }
    }
    if let Some(level) = query.level {
        sql.push(" AND record.level >= ")
            .push_bind(level_number(level));
    }
    if let Some(prefix) = query.target_prefix.as_deref() {
        sql.push(" AND substr(record.target, 1, length(");
        sql.push_bind(prefix.to_owned());
        sql.push(")) = ").push_bind(prefix.to_owned());
    }
    if let Some(id) = query.request_id.as_deref() {
        sql.push(" AND record.request_id = ")
            .push_bind(id.to_owned());
    }
    // Rows are in arrival order, not strictly in time order: the time is checked on each
    // row, and the id bound from the time index only spares reading the rows outside it.
    if let Some(since) = query.since_ms {
        sql.push(" AND record.at_ms >= ").push_bind(since);
        sql.push(" AND record.id >= (SELECT min(id) FROM record WHERE at_ms >= ");
        sql.push_bind(since).push(")");
    }
    if let Some(until) = query.until_ms {
        sql.push(" AND record.at_ms <= ").push_bind(until);
        sql.push(" AND record.id <= (SELECT max(id) FROM record WHERE at_ms <= ");
        sql.push_bind(until).push(")");
    }
    sql
}

fn direction(order: LogOrder) -> &'static str {
    match order {
        LogOrder::NewestFirst => " DESC",
        LogOrder::OldestFirst => " ASC",
    }
}

impl LogStore {
    /// The matching records after `cursor` (the `seq` the page before ended on) in `order`,
    /// read one past `limit` so the caller knows whether more follow.
    pub async fn page(
        &self,
        query: &LogQuery,
        order: LogOrder,
        cursor: Option<u64>,
        limit: u32,
    ) -> Result<Vec<LogEntry>, StoreError> {
        let column = order_column(query);
        let mut sql = narrowed(COLUMNS, query);
        if let Some(cursor) = cursor {
            let place = i64::try_from(cursor).unwrap_or(i64::MAX);
            let side = match order {
                LogOrder::NewestFirst => " < ",
                LogOrder::OldestFirst => " > ",
            };
            sql.push(" AND ").push(column).push(side).push_bind(place);
        }
        sql.push(" ORDER BY ").push(column).push(direction(order));
        sql.push(" LIMIT ").push_bind(i64::from(limit) + 1);
        let rows = sql.build().fetch_all(&self.pool).await?;
        Ok(rows.iter().map(entry).collect())
    }

    /// One numbered page of the matching records in `order`, and how many match in all.
    pub async fn search(
        &self,
        query: &LogQuery,
        order: LogOrder,
        page: u32,
        size: u32,
    ) -> Result<(Vec<LogEntry>, u64), StoreError> {
        let column = order_column(query);
        let mut sql = narrowed(COLUMNS, query);
        sql.push(" ORDER BY ").push(column).push(direction(order));
        sql.push(" LIMIT ").push_bind(i64::from(size));
        sql.push(" OFFSET ")
            .push_bind(i64::from(page) * i64::from(size));
        let rows = sql.build().fetch_all(&self.pool).await?;
        let mut count = narrowed("count(*) AS total", query);
        let total: i64 = count
            .build()
            .fetch_one(&self.pool)
            .await?
            .try_get("total")?;
        let entries = rows.iter().map(entry).collect();
        Ok((entries, u64::try_from(total).unwrap_or_default()))
    }
}
