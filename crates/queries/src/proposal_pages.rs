use chrono::{DateTime, Utc};
use fgbudget_orm::proposal::{self, Column, Entity, State};
use sea_orm::{
    ColumnTrait, Condition, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder, QuerySelect,
};

use crate::QueryError;
use crate::validate::{ensure, ensure_page_limit, is_id};

/// Which proposals a page holds and where it starts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProposalPage {
    /// Only proposals in this state.
    pub state: Option<State>,
    /// The last proposal of the page before: when it was made and its id.
    pub after: Option<(DateTime<Utc>, String)>,
    pub limit: u32,
    /// The moment that decides which pending ones are past their time: those read as expired.
    pub now: DateTime<Utc>,
}

/// One page of a file's proposals, newest first and then by id, read one past `limit` so the
/// caller knows whether more follow.
pub async fn page_proposals<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    page: &ProposalPage,
) -> Result<Vec<proposal::Model>, QueryError> {
    ensure(is_id(file_id), "file id is malformed")?;
    ensure_page_limit(page.limit)?;
    let mut wanted = Condition::all().add(Column::FileId.eq(file_id));
    let pending = || Column::State.eq(State::Pending.as_str());
    match page.state {
        Some(State::Pending) => {
            wanted = wanted.add(pending()).add(Column::ExpiresAt.gt(page.now));
        }
        Some(State::Expired) => {
            let past = Condition::all()
                .add(pending())
                .add(Column::ExpiresAt.lte(page.now));
            let expired = Column::State.eq(State::Expired.as_str());
            wanted = wanted.add(Condition::any().add(expired).add(past));
        }
        Some(state) => wanted = wanted.add(Column::State.eq(state.as_str())),
        None => {}
    }
    if let Some((made, id)) = &page.after {
        ensure(is_id(id), "the cursor's id is malformed")?;
        let same_moment = Condition::all()
            .add(Column::CreatedAt.eq(*made))
            .add(Column::Id.gt(id.as_str()));
        wanted = wanted.add(
            Condition::any()
                .add(Column::CreatedAt.lt(*made))
                .add(same_moment),
        );
    }
    Ok(Entity::find()
        .filter(wanted)
        .order_by_desc(Column::CreatedAt)
        .order_by_asc(Column::Id)
        .limit(u64::from(page.limit) + 1)
        .all(db)
        .await?)
}
