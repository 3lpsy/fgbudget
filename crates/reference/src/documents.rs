use chrono::{DateTime, NaiveDate, Utc};
use fgbudget_orm::reference_document::{ActiveModel, Column, Entity};
use fgbudget_orm::{DbConnection, begin_write};
use fgbudget_queries::{is_id, new_uuid};
use sea_orm::ActiveValue::Set;
use sea_orm::sea_query::Expr;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, Iterable, PaginatorTrait,
    QueryFilter, QuerySelect, Select,
};

use crate::{Document, DocumentEdit, DocumentState, Lifespan, NewDocument, ReferenceError};

/// How many of a budget's documents are in each state.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    pub active: u32,
    pub expiring: u32,
    pub stale: u32,
    pub done: u32,
}

pub(crate) fn ensure_ids(file_id: &str, id: &str) -> Result<(), ReferenceError> {
    if is_id(file_id) && is_id(id) {
        Ok(())
    } else {
        Err(ReferenceError::Invalid("an id is malformed"))
    }
}

fn json(terms: &[String]) -> Result<String, ReferenceError> {
    serde_json::to_string(terms).map_err(|_| ReferenceError::Stored("context terms"))
}

fn count(value: u32) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

/// Every column but the text, which reads as empty: what a list or a count reads.
pub(crate) fn without_text() -> Select<Entity> {
    let columns = Column::iter().filter(|column| !matches!(column, Column::Text));
    Entity::find()
        .select_only()
        .columns(columns)
        .column_as(Expr::value(""), "text")
}

/// Keeps a document, unless the budget already holds `max_documents`.
pub async fn insert_document(
    db: &DbConnection,
    file_id: &str,
    new: NewDocument,
    max_documents: u32,
    at: DateTime<Utc>,
) -> Result<Document, ReferenceError> {
    if !is_id(file_id) {
        return Err(ReferenceError::Invalid("an id is malformed"));
    }
    let write = begin_write(db).await?;
    let held = Entity::find()
        .filter(Column::FileId.eq(file_id))
        .count(&write)
        .await?;
    if held >= u64::from(max_documents) {
        return Err(ReferenceError::TooMany(max_documents));
    }
    let row = ActiveModel {
        id: Set(new_uuid()?),
        file_id: Set(file_id.to_owned()),
        title: Set(new.title),
        source: Set(new.source.as_str().to_owned()),
        file_name: Set(new.file_name),
        chars: Set(count(new.text.chars)),
        lines: Set(count(new.text.lines)),
        text: Set(new.text.text),
        lifespan: Set(new.lifespan.kind().to_owned()),
        keep_until: Set(new.lifespan.until().map(|day| day.to_string())),
        context_terms: Set(json(&new.context_terms)?),
        created_by: Set(new.created_by),
        created_at: Set(at),
        updated_at: Set(at),
        done_at: Set(None),
    };
    let row = row.insert(&write).await?;
    write.commit().await?;
    Document::from_row(row)
}

/// One document with its text.
pub async fn find_document<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    id: &str,
) -> Result<Option<Document>, ReferenceError> {
    ensure_ids(file_id, id)?;
    let row = Entity::find_by_id(id)
        .filter(Column::FileId.eq(file_id))
        .one(db)
        .await?;
    row.map(Document::from_row).transpose()
}

/// Applies an edit. A new lifespan clears `done`, so the document is used again.
pub async fn update_document(
    db: &DbConnection,
    file_id: &str,
    id: &str,
    edit: DocumentEdit,
    at: DateTime<Utc>,
) -> Result<Option<Document>, ReferenceError> {
    ensure_ids(file_id, id)?;
    let write = begin_write(db).await?;
    let Some(row) = Entity::find_by_id(id)
        .filter(Column::FileId.eq(file_id))
        .one(&write)
        .await?
    else {
        return Ok(None);
    };
    let mut row: ActiveModel = row.into();
    if let Some(title) = edit.title {
        row.title = Set(title);
    }
    if let Some(text) = edit.text {
        row.chars = Set(count(text.chars));
        row.lines = Set(count(text.lines));
        row.text = Set(text.text);
    }
    if let Some(lifespan) = edit.lifespan {
        row.lifespan = Set(lifespan.kind().to_owned());
        row.keep_until = Set(lifespan.until().map(|day| day.to_string()));
        row.done_at = Set(None);
    }
    if let Some(terms) = edit.context_terms {
        row.context_terms = Set(json(&terms)?);
    }
    row.updated_at = Set(at);
    let row = row.update(&write).await?;
    write.commit().await?;
    Document::from_row(row).map(Some)
}

/// Deletes a document and, with it, its jobs. False when there was none.
pub async fn delete_document(
    db: &DbConnection,
    file_id: &str,
    id: &str,
) -> Result<bool, ReferenceError> {
    ensure_ids(file_id, id)?;
    let gone = Entity::delete_many()
        .filter(Column::FileId.eq(file_id))
        .filter(Column::Id.eq(id))
        .exec(db)
        .await?;
    Ok(gone.rows_affected > 0)
}

/// A one-job document whose job finished is done; any other lifespan is left alone.
pub async fn mark_done<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    id: &str,
    at: DateTime<Utc>,
) -> Result<(), ReferenceError> {
    ensure_ids(file_id, id)?;
    Entity::update_many()
        .col_expr(Column::DoneAt, Expr::value(Some(at)))
        .filter(Column::FileId.eq(file_id))
        .filter(Column::Id.eq(id))
        .filter(Column::Lifespan.eq(Lifespan::Job.kind()))
        .exec(db)
        .await?;
    Ok(())
}

/// The counts by state on `today`.
pub async fn count_documents<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    today: NaiveDate,
    expiring_days: u32,
) -> Result<Counts, ReferenceError> {
    let rows = without_text()
        .filter(Column::FileId.eq(file_id))
        .all(db)
        .await?;
    let mut counts = Counts::default();
    for row in rows {
        let held = match Document::from_row(row)?.state(today, expiring_days) {
            DocumentState::Active => &mut counts.active,
            DocumentState::Expiring => &mut counts.expiring,
            DocumentState::Stale => &mut counts.stale,
            DocumentState::Done => &mut counts.done,
        };
        *held += 1;
    }
    Ok(counts)
}
