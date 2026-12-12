use std::collections::HashSet;

use chrono::{DateTime, Utc};
use fgbudget_inbox::{ReferenceAnswer, ReferenceQuestion};
use fgbudget_reference::{DecidedBy, Document, Job, JobCounts, Shelf};

use crate::rules::rule_category;
use crate::{JobError, ReferenceJobs, entries, tie};

/// A category a job decided for a transaction that has another: what becomes a proposal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    pub transaction_id: String,
    /// The tied entry's line; none when the model decided from passages alone.
    pub entry: Option<String>,
    pub category_id: String,
    pub decided_by: DecidedBy,
}

/// What a run found. Nothing of the budget was changed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Outcome {
    pub counts: JobCounts,
    pub decisions: Vec<Decision>,
}

fn count(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

// A question waiting for the model: the transaction, the entry it was tied to, and it.
struct Waiting {
    candidate: usize,
    entry: Option<usize>,
    question: ReferenceQuestion,
}

impl ReferenceJobs {
    /// Runs a job's document over its scope: entries tie to transactions, rules decide, and
    /// with `use_model` the model decides what rules left, its tied entry or the document's
    /// passages as context. Untied transactions are asked about only when one of the
    /// document's terms is in their payee. A category the transaction has is unchanged.
    pub async fn run(
        &self,
        file_id: &str,
        job: &Job,
        document: &Document,
        at: DateTime<Utc>,
    ) -> Result<Outcome, JobError> {
        let (candidates, dates) = self.candidates(file_id, &job.scope, at).await?;
        let entries = entries(&document.text, dates);
        let tied = tie(&entries, &candidates, self.settings.job_match_days);
        let mut counts = JobCounts {
            in_scope: count(candidates.len()),
            entries: count(entries.len()),
            tied: count(tied.ties.len()),
            unclear: tied.unclear,
            ..JobCounts::default()
        };
        let use_model = job.scope.use_model && self.is_model_on();
        let mut decided: Vec<(usize, Option<usize>, String, DecidedBy)> = Vec::new();
        let mut waiting: Vec<Waiting> = Vec::new();
        for &(entry, candidate) in &tied.ties {
            let line = &entries[entry].line;
            match rule_category(&job.rules, line) {
                Some(category) => {
                    decided.push((candidate, Some(entry), category.to_owned(), DecidedBy::Rule));
                }
                None if use_model => waiting.push(Waiting {
                    candidate,
                    entry: Some(entry),
                    question: ReferenceQuestion {
                        transaction_id: candidates[candidate].id.clone(),
                        context: vec![line.clone()],
                    },
                }),
                None => {}
            }
        }
        if use_model {
            let is_tied: HashSet<usize> =
                tied.ties.iter().map(|(_, candidate)| *candidate).collect();
            let shelf = Shelf::single(document, self.settings.context_chars as usize, dates);
            for (index, candidate) in candidates.iter().enumerate() {
                if is_tied.contains(&index) {
                    continue;
                }
                let lines = shelf.lines_for(
                    &candidate.payee,
                    Some(candidate.amount_minor),
                    candidate.date,
                );
                if !lines.is_empty() {
                    waiting.push(Waiting {
                        candidate: index,
                        entry: None,
                        question: ReferenceQuestion {
                            transaction_id: candidate.id.clone(),
                            context: lines.into_iter().map(|picked| picked.text).collect(),
                        },
                    });
                }
            }
            let questions = waiting.iter().map(|wait| wait.question.clone()).collect();
            let answers = self
                .inbox
                .ask_with_reference(file_id, questions, at)
                .await?;
            let least = self.settings.job_min_confidence;
            for (wait, answer) in waiting.iter().zip(answers) {
                match answer {
                    ReferenceAnswer::Category {
                        category_id,
                        confidence,
                    } if confidence >= least => {
                        decided.push((wait.candidate, wait.entry, category_id, DecidedBy::Model));
                    }
                    ReferenceAnswer::Failed => counts.model_failed += 1,
                    _ => {}
                }
            }
        }
        let mut decisions = Vec::new();
        for (candidate, entry, category_id, decided_by) in decided {
            match decided_by {
                DecidedBy::Rule => counts.by_rule += 1,
                DecidedBy::Model => counts.by_model += 1,
            }
            let candidate = &candidates[candidate];
            if candidate.category_id.as_deref() == Some(category_id.as_str()) {
                counts.unchanged += 1;
                continue;
            }
            decisions.push(Decision {
                transaction_id: candidate.id.clone(),
                entry: entry.map(|entry| entries[entry].line.clone()),
                category_id,
                decided_by,
            });
        }
        Ok(Outcome { counts, decisions })
    }
}
