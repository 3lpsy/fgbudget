//! A reference job on the pretend server, run to its end at once: lines with a day and an
//! amount tie to transactions, rules then a stand-in model decide, proposals are filed.
use crate::reference_entries::entries;
use crate::reference_rows::{now, state_of};
use crate::state::{Outcome, State, TxRow};
use fgbudget_webui_model::{
    BackendError, Date, Id, ProposalAction, ProposalInput, ProposalOrigin, ReferenceCounts,
    ReferenceDecidedBy, ReferenceJob, ReferenceJobInput, ReferenceJobState, ReferenceLifespan,
    ReferenceResult, ReferenceScope,
};

const MATCH_DAYS: i64 = 7;
const MAX_TRANSACTIONS: usize = 500;
const MAX_RANGE_DAYS: i64 = 366;

// Whether a payee's name shares a word of three letters or more with the line.
fn is_named(payee: &str, line: &str) -> bool {
    let line = line.to_lowercase();
    payee
        .to_lowercase()
        .split_whitespace()
        .any(|word| word.len() >= 3 && line.contains(word))
}

impl State {
    fn in_scope(&self, input: &ReferenceJobInput) -> Outcome<Vec<&TxRow>> {
        let (from, to) = (input.from.days(), input.to.days());
        if to < from || to - from > MAX_RANGE_DAYS {
            return Err(BackendError::invalid(
                "a range runs forward over at most 366 days",
            ));
        }
        if let Some(account) = &input.account_id {
            let found = self.accounts.iter().find(|row| &row.id == account);
            if !found.is_some_and(|row| row.on_budget) {
                return Err(BackendError::invalid(
                    "the account is not one of the budget's",
                ));
            }
        }
        for rule in &input.rules {
            self.ensure_category(&rule.category_id)?;
        }
        let found: Vec<&TxRow> = self
            .transactions
            .iter()
            .filter(|row| (from..=to).contains(&row.date.days()))
            .filter(|row| {
                input
                    .account_id
                    .as_ref()
                    .is_none_or(|id| &row.account_id == id)
            })
            .filter(|row| input.include_categorized || row.category_id.is_none())
            .filter(|row| row.transfer_account_id.is_none() && row.splits.is_empty())
            .collect();
        if found.len() > MAX_TRANSACTIONS {
            return Err(BackendError::invalid(format!(
                "the range holds {} transactions and a job looks at {MAX_TRANSACTIONS} at most; narrow it",
                found.len()
            )));
        }
        Ok(found)
    }

    // The stand-in for the model: a category whose name the line holds.
    fn category_named(&self, line: &str) -> Option<Id> {
        let line = line.to_lowercase();
        let found = self
            .categories
            .iter()
            .find(|row| line.contains(&row.name.to_lowercase()));
        found.map(|row| row.id.clone())
    }

    /// Runs a job over a used document and files what it decided, by category.
    pub fn run_reference_job(
        &mut self,
        document_id: &str,
        input: ReferenceJobInput,
        use_model: bool,
        by: &str,
        format: &str,
    ) -> Outcome<ReferenceJob> {
        let row = self.reference_row(document_id)?;
        if !state_of(&row.document).is_used() {
            return Err(BackendError::Conflict(
                "The document is no longer used; give it a new lifespan".into(),
            ));
        }
        let (title, lifespan) = (row.document.title.clone(), row.document.lifespan);
        let found = entries(&row.text, format);
        let candidates: Vec<(Id, Date, i64, String, Option<Id>)> = self
            .in_scope(&input)?
            .into_iter()
            .map(|tx| {
                let payee = tx.payee_id.as_deref().and_then(|id| self.payee_name(id));
                (
                    tx.id.clone(),
                    tx.date,
                    tx.amount,
                    payee.unwrap_or_default(),
                    tx.category_id.clone(),
                )
            })
            .collect();
        let mut counts = ReferenceCounts {
            in_scope: u32::try_from(candidates.len()).unwrap_or(0),
            entries: u32::try_from(found.len()).unwrap_or(0),
            ..ReferenceCounts::default()
        };
        let mut taken: Vec<usize> = Vec::new();
        let mut results: Vec<ReferenceResult> = Vec::new();
        for entry in &found {
            let near: Vec<usize> = (0..candidates.len())
                .filter(|at| !taken.contains(at))
                .filter(|at| candidates[*at].2.abs() == entry.amount)
                .filter(|at| (candidates[*at].1.days() - entry.date.days()).abs() <= MATCH_DAYS)
                .collect();
            let named: Vec<usize> = near
                .iter()
                .copied()
                .filter(|at| is_named(&candidates[*at].3, &entry.line))
                .collect();
            let tied = match (near.as_slice(), named.as_slice()) {
                ([only], _) | (_, [only]) => *only,
                ([], _) => continue,
                _ => {
                    counts.unclear += 1;
                    continue;
                }
            };
            taken.push(tied);
            counts.tied += 1;
            let lower = entry.line.to_lowercase();
            let by_rule = input
                .rules
                .iter()
                .find(|rule| lower.contains(&rule.contains.to_lowercase()));
            let decided = match by_rule {
                Some(rule) => Some((rule.category_id.clone(), ReferenceDecidedBy::Rule)),
                None if use_model => self
                    .category_named(&entry.line)
                    .map(|id| (id, ReferenceDecidedBy::Model)),
                None => None,
            };
            let Some((category_id, decided_by)) = decided else {
                continue;
            };
            match decided_by {
                ReferenceDecidedBy::Rule => counts.by_rule += 1,
                ReferenceDecidedBy::Model => counts.by_model += 1,
            }
            if candidates[tied].4.as_deref() == Some(category_id.as_str()) {
                counts.unchanged += 1;
                continue;
            }
            results.push(ReferenceResult {
                transaction_id: candidates[tied].0.clone(),
                entry: Some(entry.line.chars().take(200).collect()),
                category_id,
                decided_by,
                is_proposed: false,
            });
        }
        let job_id = self.new_id("refjob");
        let proposal_ids = self.file_reference_proposals(&job_id, &title, &mut results, by);
        counts.proposed =
            u32::try_from(results.iter().filter(|result| result.is_proposed).count()).unwrap_or(0);
        counts.not_proposed = u32::try_from(results.len()).unwrap_or(0) - counts.proposed;
        let at = now();
        let job = ReferenceJob {
            id: job_id,
            document_id: document_id.to_owned(),
            state: ReferenceJobState::Done,
            failure: None,
            scope: ReferenceScope {
                from: input.from,
                to: input.to,
                account_id: input.account_id,
                include_categorized: input.include_categorized,
                use_model: input.use_model,
            },
            rules: input.rules,
            counts,
            proposal_ids,
            results,
            started_at: at.clone(),
            finished_at: Some(at.clone()),
        };
        self.reference.jobs.insert(0, job.clone());
        if lifespan == ReferenceLifespan::Job
            && let Some(row) = self
                .reference
                .documents
                .iter_mut()
                .find(|row| row.document.id == document_id)
        {
            row.document.done_at = Some(at);
        }
        Ok(job)
    }

    // One proposal per category; a refusal, such as a full queue, leaves its rows unproposed.
    fn file_reference_proposals(
        &mut self,
        job_id: &str,
        title: &str,
        results: &mut [ReferenceResult],
        by: &str,
    ) -> Vec<Id> {
        let mut categories: Vec<Id> = results
            .iter()
            .map(|result| result.category_id.clone())
            .collect();
        categories.sort();
        categories.dedup();
        let mut filed = Vec::new();
        for category in categories {
            let ids: Vec<Id> = results
                .iter()
                .filter(|result| result.category_id == category)
                .map(|result| result.transaction_id.clone())
                .collect();
            let input = ProposalInput {
                action: ProposalAction::SetCategory {
                    transaction_ids: ids,
                    category_id: Some(category.clone()),
                },
                note: format!("From reference data: {title}"),
            };
            let Ok(proposal) = self.propose(input, by) else {
                continue;
            };
            if let Some(stored) = self.proposals.first_mut() {
                stored.proposal.origin = ProposalOrigin::Reference;
                stored.proposal.origin_ref = Some(job_id.to_owned());
            }
            for result in results
                .iter_mut()
                .filter(|result| result.category_id == category)
            {
                result.is_proposed = true;
            }
            filed.push(proposal.id);
        }
        filed
    }
}
