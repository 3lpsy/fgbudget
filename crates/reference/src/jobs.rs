use chrono::{DateTime, Utc};
use fgbudget_orm::reference_job::{ActiveModel, Column, Entity};
use fgbudget_orm::{DbConnection, begin_write};
use fgbudget_queries::new_uuid;
use sea_orm::ActiveValue::Set;
use sea_orm::sea_query::Expr;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, PaginatorTrait, QueryFilter,
    QueryOrder, QuerySelect,
};

use crate::documents::{ensure_ids, mark_done};
use crate::job::json;
use crate::{
    Finished, Job, JobCounts, JobFailure, JobRule, JobScope, JobState, MAX_ENTRY_CHARS,
    MAX_RESULTS, ReferenceError,
};

/// The most jobs a document's page lists.
pub const MAX_LISTED_JOBS: u64 = 20;

/// A job to start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewJob {
    pub document_id: String,
    pub scope: JobScope,
    pub rules: Vec<JobRule>,
    pub created_by: Option<String>,
}

/// Records a job as running, unless one of the budget's jobs already is: one at a time.
/// None when another runs.
pub async fn insert_job(
    db: &DbConnection,
    file_id: &str,
    new: NewJob,
    at: DateTime<Utc>,
) -> Result<Option<Job>, ReferenceError> {
    ensure_ids(file_id, &new.document_id)?;
    let write = begin_write(db).await?;
    let running = Entity::find()
        .filter(Column::FileId.eq(file_id))
        .filter(Column::State.eq(JobState::Running.as_str()))
        .count(&write)
        .await?;
    if running > 0 {
        return Ok(None);
    }
    let row = ActiveModel {
        id: Set(new_uuid()?),
        file_id: Set(file_id.to_owned()),
        document_id: Set(new.document_id),
        state: Set(JobState::Running.as_str().to_owned()),
        failure: Set(None),
        scope: Set(json(&new.scope, "job scope")?),
        rules: Set(json(&new.rules, "job rules")?),
        counts: Set(json(&JobCounts::default(), "job counts")?),
        proposal_ids: Set("[]".to_owned()),
        results: Set("[]".to_owned()),
        created_by: Set(new.created_by),
        started_at: Set(at),
        finished_at: Set(None),
    };
    let row = row.insert(&write).await?;
    write.commit().await?;
    Job::from_row(row).map(Some)
}

pub async fn find_job<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    id: &str,
) -> Result<Option<Job>, ReferenceError> {
    ensure_ids(file_id, id)?;
    let row = Entity::find_by_id(id)
        .filter(Column::FileId.eq(file_id))
        .one(db)
        .await?;
    row.map(Job::from_row).transpose()
}

/// A document's latest jobs, newest first.
pub async fn document_jobs<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    document_id: &str,
) -> Result<Vec<Job>, ReferenceError> {
    ensure_ids(file_id, document_id)?;
    let rows = Entity::find()
        .filter(Column::FileId.eq(file_id))
        .filter(Column::DocumentId.eq(document_id))
        .order_by_desc(Column::StartedAt)
        .order_by_asc(Column::Id)
        .limit(MAX_LISTED_JOBS)
        .all(db)
        .await?;
    rows.into_iter().map(Job::from_row).collect()
}

/// A job that ran to its end, and its document done when it was for one job. Results past
/// `MAX_RESULTS` are dropped and each entry is cut, so a row stays small.
pub async fn finish_job(
    db: &DbConnection,
    file_id: &str,
    id: &str,
    mut finished: Finished,
    at: DateTime<Utc>,
) -> Result<(), ReferenceError> {
    ensure_ids(file_id, id)?;
    finished.results.truncate(MAX_RESULTS);
    for result in &mut finished.results {
        if let Some(entry) = &mut result.entry
            && let Some((cut, _)) = entry.char_indices().nth(MAX_ENTRY_CHARS)
        {
            entry.truncate(cut);
        }
    }
    let write = begin_write(db).await?;
    let Some(row) = Entity::find_by_id(id)
        .filter(Column::FileId.eq(file_id))
        .one(&write)
        .await?
    else {
        return Ok(());
    };
    let document_id = row.document_id.clone();
    let mut row: ActiveModel = row.into();
    row.state = Set(JobState::Done.as_str().to_owned());
    row.counts = Set(json(&finished.counts, "job counts")?);
    row.proposal_ids = Set(json(&finished.proposal_ids, "job proposals")?);
    row.results = Set(json(&finished.results, "job results")?);
    row.finished_at = Set(Some(at));
    row.update(&write).await?;
    mark_done(&write, file_id, &document_id, at).await?;
    write.commit().await?;
    Ok(())
}

/// A job that stopped, with what it had counted.
pub async fn fail_job(
    db: &DbConnection,
    file_id: &str,
    id: &str,
    failure: JobFailure,
    counts: JobCounts,
    at: DateTime<Utc>,
) -> Result<(), ReferenceError> {
    ensure_ids(file_id, id)?;
    Entity::update_many()
        .col_expr(Column::State, Expr::value(JobState::Failed.as_str()))
        .col_expr(Column::Failure, Expr::value(Some(failure.as_str())))
        .col_expr(Column::Counts, Expr::value(json(&counts, "job counts")?))
        .col_expr(Column::FinishedAt, Expr::value(Some(at)))
        .filter(Column::FileId.eq(file_id))
        .filter(Column::Id.eq(id))
        .exec(db)
        .await?;
    Ok(())
}

// The jobs still running, marked failed as interrupted at `at`.
fn interrupted(at: DateTime<Utc>) -> sea_orm::UpdateMany<Entity> {
    Entity::update_many()
        .col_expr(Column::State, Expr::value(JobState::Failed.as_str()))
        .col_expr(
            Column::Failure,
            Expr::value(Some(JobFailure::Interrupted.as_str())),
        )
        .col_expr(Column::FinishedAt, Expr::value(Some(at)))
        .filter(Column::State.eq(JobState::Running.as_str()))
}

/// Marks every job still running as interrupted: at start, none can be. Returns how many.
pub async fn interrupt_running(
    db: &DbConnection,
    at: DateTime<Utc>,
) -> Result<u64, ReferenceError> {
    Ok(interrupted(at).exec(db).await?.rows_affected)
}

/// Marks one job interrupted when it still runs: its run ended without recording how. True
/// when it was running.
pub async fn interrupt_job(
    db: &DbConnection,
    file_id: &str,
    id: &str,
    at: DateTime<Utc>,
) -> Result<bool, ReferenceError> {
    ensure_ids(file_id, id)?;
    let done = interrupted(at)
        .filter(Column::FileId.eq(file_id))
        .filter(Column::Id.eq(id))
        .exec(db)
        .await?;
    Ok(done.rows_affected == 1)
}
