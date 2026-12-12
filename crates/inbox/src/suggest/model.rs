use std::collections::HashMap;

use fgbudget_categorizer::{
    Categorizer, CategorizerError, CategorySet, Choice, Example, LabeledLine, LineItem, Suggestion,
    Transaction,
};

use super::Facts;
use crate::payload::StoredSuggestion;

/// What a model's usable reply said about one transaction.
pub(crate) enum Answer {
    /// One of the categories it was offered, which the budget still names.
    Category(StoredSuggestion),
    /// Its own "none fits".
    Nothing,
    /// A category it was not offered. It is dropped, never trusted.
    Unknown,
}

impl Answer {
    pub(crate) fn into_suggestion(self) -> Option<StoredSuggestion> {
        match self {
            Self::Category(suggestion) => Some(suggestion),
            Self::Nothing | Self::Unknown => None,
        }
    }
}

/// What came of asking the model about one transaction.
pub(crate) enum Reply {
    /// It answered: a category, or that it has none to offer.
    Answered(Answer),
    /// Every reply, retries included, was not the requested JSON.
    Unusable,
    /// The model ran out of tokens before answering, with more room each time it was asked.
    Truncated,
}

/// Asks the model for one transaction's category, checked against the offered set and the
/// budget's names; anything else is no suggestion. A reply that is not the JSON asked for is
/// asked again `reply_retries` times. A reply cut at the token limit is final: the
/// categorizer already asked with more room.
pub(crate) async fn ask(
    categorizer: &Categorizer,
    offered: &CategorySet,
    names: &HashMap<String, String>,
    examples: &[Example],
    facts: Facts,
    reply_retries: u32,
) -> Result<Reply, CategorizerError> {
    let question = question(facts);
    let first = categorizer.categorize(offered, examples, &question).await;
    let asked = Asked {
        categorizer,
        offered,
        names,
        examples,
    };
    asked.settle(&question, first, reply_retries).await
}

/// Asks the model about several transactions, as few requests as its batch size allows: one
/// answer per `facts`, in order, each read as `ask` reads its own. A transaction whose
/// answer is not usable is asked about again alone, `reply_retries` times in all.
pub(crate) async fn ask_all(
    categorizer: &Categorizer,
    offered: &CategorySet,
    names: &HashMap<String, String>,
    examples: &[Example],
    facts: Vec<Facts>,
    reply_retries: u32,
) -> Vec<Result<Reply, CategorizerError>> {
    let questions: Vec<Transaction> = facts.into_iter().map(question).collect();
    let answers = categorizer
        .categorize_batch(offered, examples, &questions)
        .await;
    let asked = Asked {
        categorizer,
        offered,
        names,
        examples,
    };
    let mut replies = Vec::with_capacity(answers.len());
    for (question, answer) in questions.iter().zip(answers) {
        replies.push(asked.settle(question, answer, reply_retries).await);
    }
    replies
}

fn question(facts: Facts) -> Transaction {
    Transaction {
        payee: facts.payee,
        amount_minor: facts.amount,
        date: facts.date,
        account: facts.account,
        notes: facts.notes,
        line_items: Vec::new(),
        context: facts.context,
    }
}

/// What every question of one run shares.
struct Asked<'a> {
    categorizer: &'a Categorizer,
    offered: &'a CategorySet,
    names: &'a HashMap<String, String>,
    examples: &'a [Example],
}

impl Asked<'_> {
    /// Turns the first answer about one transaction into a reply, asking again alone while
    /// the answer is unusable and retries remain.
    async fn settle(
        &self,
        question: &Transaction,
        first: Result<Suggestion, CategorizerError>,
        reply_retries: u32,
    ) -> Result<Reply, CategorizerError> {
        let mut retries = 0;
        let mut answer = first;
        let suggestion = loop {
            match answer {
                Err(CategorizerError::MalformedReply(_)) if retries < reply_retries => {
                    retries += 1;
                    let (offered, examples) = (self.offered, self.examples);
                    answer = self
                        .categorizer
                        .categorize(offered, examples, question)
                        .await;
                }
                // At debug: the run that asked says how many, once, as a warning.
                Err(CategorizerError::MalformedReply(problem)) => {
                    tracing::debug!(
                        reason = "malformed",
                        problem,
                        retries,
                        "the categorizer gave no usable reply"
                    );
                    return Ok(Reply::Unusable);
                }
                Err(error @ CategorizerError::TruncatedReply { .. }) => {
                    tracing::debug!(
                        reason = "truncated",
                        problem = %error,
                        "the categorizer gave no usable reply"
                    );
                    return Ok(Reply::Truncated);
                }
                settled => break settled?,
            }
        };
        let id = match &suggestion.choice {
            Choice::Category(id) if self.offered.is_known(id) && self.names.contains_key(id) => {
                id.clone()
            }
            Choice::None => return Ok(Reply::Answered(Answer::Nothing)),
            Choice::Category(_) | Choice::Unrecognized => {
                return Ok(Reply::Answered(Answer::Unknown));
            }
        };
        Ok(Reply::Answered(Answer::Category(StoredSuggestion {
            category_id: id,
            confidence: suggestion.confidence.min(100),
            reason: suggestion.reason,
        })))
    }
}

/// Asks the model for a label per receipt line. A reply that is not the requested JSON is
/// asked for again `reply_retries` times; the last answer, good or bad, is returned.
pub(crate) async fn label_lines(
    categorizer: &Categorizer,
    offered: &CategorySet,
    lines: &[LineItem],
    reply_retries: u32,
) -> Result<Vec<LabeledLine>, CategorizerError> {
    let mut retries = 0;
    loop {
        match categorizer.split_receipt(offered, lines).await {
            Err(CategorizerError::MalformedReply(_)) if retries < reply_retries => retries += 1,
            answer => return answer,
        }
    }
}
