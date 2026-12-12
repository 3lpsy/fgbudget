use chrono::{DateTime, Days, NaiveDate, Utc};
use fgbudget_orm::reference_document::Column;
use fgbudget_queries::is_id;
use sea_orm::sea_query::LikeExpr;
use sea_orm::{ColumnTrait, Condition, ConnectionTrait, QueryFilter, QueryOrder, QuerySelect};

use crate::documents::without_text;
use crate::{Document, DocumentState, Lifespan, ReferenceError};

// The API's ceiling on any page.
const MAX_LIMIT: u32 = 5_000;
const MAX_SEARCH_CHARS: usize = 200;

/// One page of a budget's documents, newest first and then by id, without their text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentPage {
    pub state: Option<DocumentState>,
    /// Looked for, without regard to case, in the titles.
    pub search: Option<String>,
    /// The last document of the page before: when it was made and its id.
    pub after: Option<(DateTime<Utc>, String)>,
    pub limit: u32,
    pub today: NaiveDate,
    pub expiring_days: u32,
}

// `%` and `_` in a search are text, not wildcards. SQLite's LIKE ignores the case of ASCII.
fn like(search: &str) -> String {
    let escaped = search
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{escaped}%")
}

/// The state as SQL over the stored lifespan; days compare as `YYYY-MM-DD` text.
fn in_state(state: DocumentState, today: NaiveDate, expiring_days: u32) -> Condition {
    let edge = today
        .checked_add_days(Days::new(u64::from(expiring_days)))
        .unwrap_or(today)
        .to_string();
    let today = today.to_string();
    let is = |lifespan: Lifespan| Column::Lifespan.eq(lifespan.kind());
    let until = || Condition::all().add(Column::Lifespan.eq("until"));
    match state {
        DocumentState::Active => Condition::any()
            .add(is(Lifespan::Forever))
            .add(
                Condition::all()
                    .add(is(Lifespan::Job))
                    .add(Column::DoneAt.is_null()),
            )
            .add(until().add(Column::KeepUntil.gt(edge))),
        DocumentState::Expiring => until()
            .add(Column::KeepUntil.gte(today))
            .add(Column::KeepUntil.lte(edge)),
        DocumentState::Stale => until().add(Column::KeepUntil.lt(today)),
        DocumentState::Done => Condition::all()
            .add(is(Lifespan::Job))
            .add(Column::DoneAt.is_not_null()),
    }
}

/// Reads one past `limit`, so the caller knows whether more follow.
pub async fn page_documents<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    page: &DocumentPage,
) -> Result<Vec<Document>, ReferenceError> {
    if !is_id(file_id) || !(1..=MAX_LIMIT).contains(&page.limit) {
        return Err(ReferenceError::Invalid("file id or page size is malformed"));
    }
    let mut wanted = Condition::all().add(Column::FileId.eq(file_id));
    if let Some(state) = page.state {
        wanted = wanted.add(in_state(state, page.today, page.expiring_days));
    }
    if let Some(search) = page
        .search
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
    {
        if search.chars().count() > MAX_SEARCH_CHARS {
            return Err(ReferenceError::Invalid(
                "a search is at most 200 characters",
            ));
        }
        let pattern = like(search);
        wanted = wanted.add(Column::Title.like(LikeExpr::new(pattern.as_str()).escape('\\')));
    }
    if let Some((made, id)) = &page.after {
        let same_moment = Condition::all()
            .add(Column::CreatedAt.eq(*made))
            .add(Column::Id.gt(id.as_str()));
        wanted = wanted.add(
            Condition::any()
                .add(Column::CreatedAt.lt(*made))
                .add(same_moment),
        );
    }
    let rows = without_text()
        .filter(wanted)
        .order_by_desc(Column::CreatedAt)
        .order_by_asc(Column::Id)
        .limit(u64::from(page.limit) + 1)
        .all(db)
        .await?;
    rows.into_iter().map(Document::from_row).collect()
}
