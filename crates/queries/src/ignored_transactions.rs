use chrono::{DateTime, Utc};
use fgbudget_orm::{ignored_transaction as ignored, inbox_item};
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, Condition, ConnectionTrait, EntityTrait,
    QueryFilter, QueryOrder, QuerySelect, Select, sea_query::Expr,
};

use crate::QueryError;
use crate::validate::{ensure, ensure_page_limit, is_id};

/// One whole transaction and the rows hidden alongside it.
#[derive(Debug)]
pub struct IgnoreSummary {
    pub root_id: String,
    pub date: String,
    pub account_name: String,
    pub payee_name: String,
    pub amount: i64,
    pub at: DateTime<Utc>,
}

pub enum IgnoreRecord {
    Add(IgnoreSummary),
    Remove(i64),
}

fn in_group(file: &str, group: &str) -> Result<Select<ignored::Entity>, QueryError> {
    ensure(is_id(file) && is_id(group), "invalid budget identity")?;
    Ok(ignored::Entity::find()
        .filter(ignored::Column::FileId.eq(file))
        .filter(ignored::Column::GroupId.eq(group)))
}

pub async fn ignored_transaction<C: ConnectionTrait>(
    db: &C,
    file: &str,
    group: &str,
    root: &str,
) -> Result<Option<ignored::Model>, QueryError> {
    Ok(in_group(file, group)?
        .filter(ignored::Column::RootId.eq(root))
        .one(db)
        .await?)
}

/// A register page excludes the per-member recovery map, which is read only for a write.
#[derive(sea_orm::DerivePartialModel)]
#[sea_orm(entity = "ignored::Entity")]
pub struct IgnoredPageRow {
    pub id: i64,
    pub root_id: String,
    pub date: String,
    pub account_name: String,
    pub payee_name: String,
    pub amount: i64,
    pub ignored_at: i64,
    pub member_count: i32,
}

pub async fn ignored_page<C: ConnectionTrait>(
    db: &C,
    file: &str,
    group: &str,
    after: Option<i64>,
    limit: u32,
) -> Result<Vec<IgnoredPageRow>, QueryError> {
    ensure_page_limit(limit)?;
    let mut rows = in_group(file, group)?;
    if let Some(id) = after {
        rows = rows.filter(ignored::Column::Id.lt(id));
    }
    Ok(rows
        .order_by_desc(ignored::Column::Id)
        .limit(u64::from(limit) + 1)
        .into_partial_model::<IgnoredPageRow>()
        .all(db)
        .await?)
}

/// Closes findings involving either ignored transaction, including the other side of a duplicate.
async fn close_questions<C: ConnectionTrait>(
    db: &C,
    file: &str,
    ids: &[&str],
    at: DateTime<Utc>,
) -> Result<(), QueryError> {
    use inbox_item::{Column, Entity, Kind, STATE_OPEN, STATE_RESOLVED};
    for ids in ids.chunks(400) {
        let affected = Condition::any()
            .add(Column::TransactionId.is_in(ids.iter().copied()))
            .add(
                Condition::all()
                    .add(Column::Kind.eq(Kind::Duplicate.as_str()))
                    .add(Column::OtherId.is_in(ids.iter().copied())),
            );
        Entity::update_many()
            .filter(Column::FileId.eq(file))
            .filter(Column::State.eq(STATE_OPEN))
            .filter(affected)
            .col_expr(Column::State, Expr::value(STATE_RESOLVED))
            .col_expr(Column::Resolution, Expr::value("stale"))
            .col_expr(Column::ResolvedAt, Expr::value(at))
            .exec(db)
            .await?;
    }
    Ok(())
}

pub async fn save_ignore_record<C: ConnectionTrait>(
    db: &C,
    file: &str,
    group: &str,
    record: IgnoreRecord,
    ids: &[&str],
    versions: String,
) -> Result<(), QueryError> {
    ensure(is_id(file) && is_id(group), "invalid budget identity")?;
    match record {
        IgnoreRecord::Add(data) => {
            ensure(
                !ids.is_empty()
                    && ids.len() <= crate::MAX_IDS
                    && ids.contains(&data.root_id.as_str()),
                "invalid ignore group",
            )?;
            ignored::ActiveModel {
                file_id: Set(file.into()),
                group_id: Set(group.into()),
                root_id: Set(data.root_id),
                members: Set(versions),
                date: Set(data.date),
                account_name: Set(data.account_name),
                payee_name: Set(data.payee_name),
                amount: Set(data.amount),
                ignored_at: Set(data.at.timestamp()),
                member_count: Set(ids.len() as i32),
                ..Default::default()
            }
            .insert(db)
            .await?;
            close_questions(db, file, ids, data.at).await?;
        }
        IgnoreRecord::Remove(id) => {
            remove_ignore_record(db, file, group, id).await?;
        }
    }
    Ok(())
}

/// Undoing a merge can affect a previously deleted row. An ignored group must first be restored.
pub async fn has_ignored_members<C: ConnectionTrait>(
    db: &C,
    file: &str,
    group: &str,
    ids: &[&str],
) -> Result<bool, QueryError> {
    ensure(is_id(file) && is_id(group), "invalid budget identity")?;
    for chunk in ids.chunks(400) {
        let params = std::iter::repeat_n("?", chunk.len())
            .collect::<Vec<_>>()
            .join(",");
        let sql = format!(
            "SELECT 1 FROM ignored_transactions i, json_each(i.members) m WHERE i.file_id=? AND i.group_id=? AND m.key IN ({params}) LIMIT 1"
        );
        let values = [file, group]
            .into_iter()
            .chain(chunk.iter().copied())
            .map(sea_orm::Value::from);
        let statement =
            sea_orm::Statement::from_sql_and_values(sea_orm::DbBackend::Sqlite, sql, values);
        if db.query_one_raw(statement).await?.is_some() {
            return Ok(true);
        }
    }
    Ok(false)
}

pub async fn remove_ignore_record<C: ConnectionTrait>(
    db: &C,
    file: &str,
    group: &str,
    id: i64,
) -> Result<(), QueryError> {
    let removed = ignored::Entity::delete_by_id(id)
        .filter(ignored::Column::FileId.eq(file))
        .filter(ignored::Column::GroupId.eq(group))
        .exec(db)
        .await?;
    ensure(removed.rows_affected == 1, "ignore group changed")
}
