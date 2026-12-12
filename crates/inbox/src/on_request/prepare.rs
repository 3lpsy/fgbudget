use chrono::{DateTime, Utc};
use fgbudget_actual_queries::{
    QueryError as ReadError, Transaction, categorized_examples, transaction,
};
use fgbudget_categorizer::Example;
use fgbudget_file_store::FileId;
use fgbudget_orm::file;
use fgbudget_writes::{millis_of, naive_day};

use super::{Draft, Question, Unanswered};
use crate::suggest::{Categories, Facts, Names};
use crate::{Inbox, InboxError};

const TRANSFER: &str = "A transfer has no category to suggest";
const SPLIT: &str = "A split is categorized by its parts";
const PART: &str = "A part of a split is categorized in its split";
const NO_PAYEE: &str = "A transaction without a payee has nothing to suggest from";
const NO_CATEGORIES: &str = "The budget has no categories to choose from";

/// One question as it is asked: what the model is told, or why it is not asked.
pub(super) struct Row {
    /// The budget's transaction, for a saved one.
    pub transaction: Option<String>,
    pub amount: i64,
    pub facts: Result<Facts, Unanswered>,
}

/// What a request reads under the lease, before any model is asked.
pub(super) struct Prepared {
    pub categories: Categories,
    pub examples: Vec<Example>,
    pub rows: Vec<Row>,
}

pub(super) fn saved(found: &Transaction, names: &Names) -> Result<Facts, Unanswered> {
    let why = if found.transfer_id.is_some() || found.transfer_account.is_some() {
        TRANSFER
    } else if found.is_parent {
        SPLIT
    } else if found.is_child {
        PART
    } else {
        return names
            .facts(found)
            .ok_or(Unanswered::NotApplicable(NO_PAYEE));
    };
    Err(Unanswered::NotApplicable(why))
}

fn drafted(draft: Draft) -> Result<Facts, Unanswered> {
    let date = naive_day(draft.date).filter(|_| !draft.payee.trim().is_empty());
    let date = date.ok_or(Unanswered::NotApplicable(NO_PAYEE))?;
    Ok(Facts {
        payee: draft.payee,
        amount: draft.amount,
        date,
        account: draft.account,
        notes: draft.notes,
        context: Vec::new(),
    })
}

impl Inbox {
    /// Reads what the questions need while the file is leased: each row, the categories a
    /// model may choose and the budget's examples. A row that cannot be asked says why.
    pub(super) async fn prepare(
        &self,
        file: &file::Model,
        id: &FileId,
        questions: Vec<Question>,
        at: DateTime<Utc>,
    ) -> Result<Prepared, InboxError> {
        let mut lease = self.budgets.read(id).await;
        let budget = lease.budget(file, millis_of(at)).await?;
        let db = budget.db();
        let categories = Categories::load(db).await?;
        let names = Names::load(db).await?;
        let mut rows = Vec::with_capacity(questions.len());
        for question in questions {
            let row = match question {
                Question::Draft(draft) => Row {
                    transaction: None,
                    amount: draft.amount,
                    facts: drafted(draft),
                },
                Question::Saved(about) => {
                    let found = match transaction(db, &about).await {
                        Ok(found) => found,
                        // An id no budget row can have names nothing.
                        Err(ReadError::Invalid(_)) => None,
                        Err(error) => return Err(error.into()),
                    };
                    Row {
                        amount: found.as_ref().map_or(0, |found| found.amount),
                        facts: match &found {
                            Some(found) => saved(found, &names),
                            None => Err(Unanswered::NotFound),
                        },
                        transaction: Some(about),
                    }
                }
            };
            rows.push(row);
        }
        let is_asking = rows.iter().any(|row| row.facts.is_ok());
        let examples = if is_asking && categories.offered.is_some() {
            let found = categorized_examples(db, u64::from(self.settings.examples)).await?;
            let examples = found.into_iter();
            examples
                .map(|(payee, category_id)| Example { payee, category_id })
                .collect()
        } else {
            for row in &mut rows {
                if row.facts.is_ok() {
                    row.facts = Err(Unanswered::NotApplicable(NO_CATEGORIES));
                }
            }
            Vec::new()
        };
        Ok(Prepared {
            categories,
            examples,
            rows,
        })
    }
}
