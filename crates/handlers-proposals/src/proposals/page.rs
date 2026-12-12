use fgbudget_handlers::AppState;
use fgbudget_handlers::filing::{names, proposal_error};
use fgbudget_handlers::paging::{Paging, key_moment, moment_key};
use fgbudget_orm::file;
use fgbudget_proposals::{ProposalPage, State};
use fgbudget_wire::{ProposalData, ProposalPageQuery, ProposalState};
use fgbudget_wire_meta::{ApiError, Cursor, CursorPage, ResponseData};

use super::data::{people, proposal_data};

fn stored(state: ProposalState) -> State {
    match state {
        ProposalState::Pending => State::Pending,
        ProposalState::Approved => State::Approved,
        ProposalState::Applied => State::Applied,
        ProposalState::Rejected => State::Rejected,
        ProposalState::Expired => State::Expired,
        ProposalState::Failed => State::Failed,
    }
}

/// One page of a budget's proposals by cursor, newest first. Empty while the feature is
/// off. No count is taken: the page after says whether there is one.
pub async fn handle(
    state: &AppState,
    file: &file::Model,
    query: ProposalPageQuery,
) -> Result<ResponseData<CursorPage<ProposalData>>, ApiError> {
    let paging = Paging::of(&state.pages, query.size, query.after.as_deref())?;
    if !state.proposals.settings().enabled {
        return Ok(ResponseData::from_data(CursorPage {
            items: Vec::new(),
            next: None,
        }));
    }
    let after = match &paging.after {
        Some(cursor) => Some((key_moment(cursor)?, cursor.id.clone())),
        None => None,
    };
    let page = ProposalPage {
        state: query.state.map(stored),
        after,
        limit: paging.size,
        now: chrono::Utc::now(),
    };
    let found = state.proposals.page(&file.id, &page).await;
    let mut found = found.map_err(proposal_error)?;
    let has_more = found.len() > paging.size as usize;
    found.truncate(paging.size as usize);
    let names = names(&state.db, found.iter().flat_map(people)).await?;
    let next = found
        .last()
        .filter(|_| has_more)
        .map(|last| Cursor::new(moment_key(last.created_at), last.id.clone()).encode());
    let items = found
        .into_iter()
        .map(|proposal| proposal_data(proposal, &names));
    Ok(ResponseData::from_data(CursorPage {
        items: items.collect::<Result<_, _>>()?,
        next,
    }))
}
