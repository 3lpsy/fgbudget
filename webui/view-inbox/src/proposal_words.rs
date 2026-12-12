use fgbudget_webui_model::{Proposal, ProposalBulkAction, ProposalSkip, ProposalSkipReason};

/// The button that decides `count` proposals: what it does and to how many.
pub(crate) fn decide_words(action: ProposalBulkAction, count: usize) -> String {
    match action {
        ProposalBulkAction::Approve => format!("Approve {count}"),
        ProposalBulkAction::Reject => format!("Reject {count}"),
    }
}

fn skip_words(reason: ProposalSkipReason) -> &'static str {
    match reason {
        ProposalSkipReason::Stale => "changed since",
        ProposalSkipReason::Failed => "could not be applied",
        ProposalSkipReason::NotPending => "already decided",
        ProposalSkipReason::NotFound => "no longer there",
    }
}

/// A bulk decision's toast: `Approved 3`, or `Approved 2, skipped 2 (1 changed since, 1
/// already decided)`.
pub(crate) fn decided_words(
    action: ProposalBulkAction,
    applied: u32,
    skipped: &[ProposalSkip],
) -> String {
    let verb = match action {
        ProposalBulkAction::Approve => "Approved",
        ProposalBulkAction::Reject => "Rejected",
    };
    if skipped.is_empty() {
        return format!("{verb} {applied}");
    }
    let mut counts: Vec<(ProposalSkipReason, usize)> = Vec::new();
    for row in skipped {
        match counts.iter_mut().find(|(reason, _)| *reason == row.reason) {
            Some((_, count)) => *count += 1,
            None => counts.push((row.reason, 1)),
        }
    }
    let why = counts
        .into_iter()
        .map(|(reason, count)| format!("{count} {}", skip_words(reason)));
    let why = why.collect::<Vec<_>>().join(", ");
    format!("{verb} {applied}, skipped {} ({why})", skipped.len())
}

/// The cards the list shows: what waits, with the failed ones kept where they stood. Newest
/// first, as the server lists them.
pub(crate) fn merged(waiting: &[Proposal], failed: &[Proposal]) -> Vec<Proposal> {
    let mut all = waiting.to_vec();
    for kept in failed {
        if !all.iter().any(|proposal| proposal.id == kept.id) {
            all.push(kept.clone());
        }
    }
    all.sort_by(|a, b| (b.created_at, &b.id).cmp(&(a.created_at, &a.id)));
    all
}

/// How much one proposal would change, beside its name in the confirmation.
pub(crate) fn changes_words(affected: u32) -> String {
    match affected {
        1 => "1 change".to_owned(),
        count => format!("{count} changes"),
    }
}
