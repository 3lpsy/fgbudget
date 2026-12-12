use fgbudget_webui_component_kit::Tone;
use fgbudget_webui_model::{
    ReferenceCounts, ReferenceDocument, ReferenceJob, ReferenceJobState, ReferenceState,
};
use fgbudget_webui_money::grouped;

/// How a document's state reads as a tag.
pub(crate) fn state_tone(state: ReferenceState) -> Tone {
    match state {
        ReferenceState::Active => Tone::Accent,
        ReferenceState::Expiring => Tone::Warn,
        ReferenceState::Stale | ReferenceState::Done => Tone::Plain,
    }
}

pub(crate) fn job_tone(state: ReferenceJobState) -> Tone {
    match state {
        ReferenceJobState::Running => Tone::Accent,
        ReferenceJobState::Done => Tone::Plain,
        ReferenceJobState::Failed => Tone::Negative,
    }
}

/// A document's size and how long it is kept: `1,204 characters · For one job`.
pub(crate) fn document_line(document: &ReferenceDocument) -> String {
    let size = match document.chars {
        1 => "1 character".to_owned(),
        chars => format!("{} characters", grouped(u64::from(chars))),
    };
    format!("{size} · {}", document.lifespan_words())
}

/// The line under a list: how much it shows, or that more follow.
pub(crate) fn count_line(shown: usize, has_more: bool) -> String {
    match (shown, has_more) {
        (_, true) => format!("The first {shown}"),
        (1, false) => "1 document".to_owned(),
        _ => format!("{shown} documents"),
    }
}

/// What a job came to, in one line: what it tied and what waits as proposals.
pub(crate) fn outcome_line(counts: &ReferenceCounts) -> String {
    let proposed = match counts.proposed {
        1 => "1 change proposed".to_owned(),
        count => format!("{count} changes proposed"),
    };
    format!(
        "{} of {} lines tied · {proposed}",
        counts.tied, counts.entries
    )
}

/// A job as its row says it: its state, or its outcome once it ended well.
pub(crate) fn job_words(job: &ReferenceJob) -> String {
    match (job.state, job.failure) {
        (ReferenceJobState::Failed, Some(failure)) => failure.label().to_owned(),
        (ReferenceJobState::Done, _) => outcome_line(&job.counts),
        (state, _) => state.label().to_owned(),
    }
}

/// The days a job looked at: `2026-11-01 to 2026-11-16`.
pub(crate) fn range_words(job: &ReferenceJob) -> String {
    format!("{} to {}", job.scope.from, job.scope.to)
}

/// Whether a job can be started on this document from this page.
pub(crate) fn is_runnable(document: &ReferenceDocument, is_proposals_on: bool) -> bool {
    document.state.is_used() && is_proposals_on
}
