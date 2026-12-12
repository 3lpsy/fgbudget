//! What the pretend server keeps of reference data: each document with its text, the jobs
//! run over them, and the reads and checks a real server makes of them.
use crate::mail_rows::stamp;
use crate::seed::clock;
use crate::state::{Outcome, State};
use fgbudget_webui_model::{
    BackendError, Date, ReferenceDetail, ReferenceDocument, ReferenceJob, ReferenceLifespan,
    ReferenceQuery, ReferenceState, ReferenceSummary,
};

pub(super) const MAX_DOCUMENTS: u32 = 50;
pub(super) const MAX_CHARS: u32 = 100_000;
pub(super) const CONTEXT_CHARS: u32 = 1_500;
const EXPIRING_DAYS: i64 = 3;
const MAX_DAYS_AHEAD: i64 = 3_650;

pub(super) struct DocumentRow {
    pub document: ReferenceDocument,
    pub text: String,
}

#[derive(Default)]
pub(super) struct ReferenceBook {
    /// Newest first.
    pub documents: Vec<DocumentRow>,
    /// Newest first.
    pub jobs: Vec<ReferenceJob>,
}

/// A document's state on the fixture's today, as the server works it out.
pub(super) fn state_of(document: &ReferenceDocument) -> ReferenceState {
    let today = clock().today.days();
    match (document.lifespan, document.until) {
        (ReferenceLifespan::Job, _) if document.done_at.is_some() => ReferenceState::Done,
        (ReferenceLifespan::Until, Some(day)) if day.days() < today => ReferenceState::Stale,
        (ReferenceLifespan::Until, Some(day)) if day.days() <= today + EXPIRING_DAYS => {
            ReferenceState::Expiring
        }
        _ => ReferenceState::Active,
    }
}

/// A lifespan as asked for: `until` needs a day from today to ten years ahead.
pub(super) fn check_lifespan(lifespan: ReferenceLifespan, until: Option<Date>) -> Outcome {
    let today = clock().today.days();
    match (lifespan, until) {
        (ReferenceLifespan::Until, Some(day))
            if (today..=today + MAX_DAYS_AHEAD).contains(&day.days()) =>
        {
            Ok(())
        }
        (ReferenceLifespan::Until, _) => Err(BackendError::invalid(
            "keep it until a day from today to ten years ahead",
        )),
        (_, Some(_)) => Err(BackendError::invalid("only until takes a day")),
        (_, None) => Ok(()),
    }
}

/// Text as the server keeps it: one kind of line break, no control characters, trimmed.
pub(super) fn cleaned_text(raw: &str) -> Outcome<String> {
    let unified = raw.replace("\r\n", "\n").replace('\r', "\n");
    let kept: String = unified
        .chars()
        .filter(|c| matches!(c, '\n' | '\t') || !c.is_control())
        .collect();
    let text = kept.trim().to_owned();
    match text.chars().count() {
        0 => Err(BackendError::invalid("the text is empty")),
        count if count > MAX_CHARS as usize => Err(BackendError::invalid(format!(
            "A document holds at most {MAX_CHARS} characters"
        ))),
        _ => Ok(text),
    }
}

/// Terms lower-cased and each once; 2 to 60 characters, at most 10.
pub(super) fn cleaned_terms(raw: &[String]) -> Outcome<Vec<String>> {
    if raw.len() > 10 {
        return Err(BackendError::invalid(
            "a document has at most 10 context terms",
        ));
    }
    let mut terms: Vec<String> = Vec::new();
    for term in raw {
        let term = term
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        if !(2..=60).contains(&term.chars().count()) {
            return Err(BackendError::invalid(
                "a context term is 2 to 60 characters",
            ));
        }
        if !terms.contains(&term) {
            terms.push(term);
        }
    }
    Ok(terms)
}

/// Passages: lines grouped between blank ones, as the server splits a document.
pub(super) fn passages(text: &str) -> Vec<String> {
    text.split("\n\n")
        .map(str::trim)
        .filter(|passage| !passage.is_empty())
        .map(str::to_owned)
        .collect()
}

pub(super) fn now() -> String {
    stamp(clock().now)
}

impl State {
    pub fn reference_row(&self, id: &str) -> Outcome<&DocumentRow> {
        let found = self
            .reference
            .documents
            .iter()
            .find(|row| row.document.id == id);
        found.ok_or(BackendError::NotFound)
    }

    pub fn reference_summary(&self) -> ReferenceSummary {
        let mut summary = ReferenceSummary {
            enabled: true,
            is_model_on: true,
            is_proposals_on: true,
            max_documents: MAX_DOCUMENTS,
            max_document_chars: MAX_CHARS,
            context_chars: CONTEXT_CHARS,
            ..ReferenceSummary::default()
        };
        for row in &self.reference.documents {
            match state_of(&row.document) {
                ReferenceState::Active => summary.active += 1,
                ReferenceState::Expiring => summary.expiring += 1,
                ReferenceState::Stale => summary.stale += 1,
                ReferenceState::Done => summary.done += 1,
            }
        }
        summary
    }

    pub fn reference_listed(&self, query: &ReferenceQuery) -> Vec<ReferenceDocument> {
        let needle = query.search.trim().to_lowercase();
        self.reference
            .documents
            .iter()
            .map(|row| {
                let mut document = row.document.clone();
                document.state = state_of(&document);
                document
            })
            .filter(|document| query.state.is_none_or(|state| document.state == state))
            .filter(|document| document.title.to_lowercase().contains(&needle))
            .collect()
    }

    pub fn reference_detail(&self, id: &str, format: &str) -> Outcome<ReferenceDetail> {
        let row = self.reference_row(id)?;
        let mut document = row.document.clone();
        document.state = state_of(&document);
        let jobs = self
            .reference
            .jobs
            .iter()
            .filter(|job| job.document_id == id);
        Ok(ReferenceDetail {
            entries: u32::try_from(crate::reference_entries::entries(&row.text, format).len())
                .unwrap_or(0),
            passages: u32::try_from(passages(&row.text).len()).unwrap_or(0),
            text: row.text.clone(),
            jobs: jobs.take(20).cloned().collect(),
            document,
        })
    }
}
