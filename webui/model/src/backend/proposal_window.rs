use super::{Backend, Outcome};
use crate::{Proposal, ProposalState, read_listing};

/// The proposals that wait, as the inbox shows them: the newest first, and whether more follow.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProposalWindow {
    pub proposals: Vec<Proposal>,
    pub has_more: bool,
}

/// Reads the first `wanted` waiting proposals, in requests no larger than a server's page.
pub async fn proposal_window(backend: &dyn Backend, wanted: u32) -> Outcome<ProposalWindow> {
    let pending = Some(ProposalState::Pending);
    let listing = read_listing(wanted, |page| backend.proposal_page(pending, page)).await?;
    Ok(ProposalWindow {
        proposals: listing.items,
        has_more: listing.has_more,
    })
}
