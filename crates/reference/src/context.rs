use chrono::{DateTime, NaiveDate, Utc};
use fgbudget_open_budgets::Registry;
use fgbudget_orm::DbConnection;
use fgbudget_orm::reference_document::{Column, Entity};
use fgbudget_queries::is_id;
use fgbudget_writes::{live_file, millis_of};
use sea_orm::{
    ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder, QuerySelect,
    TransactionTrait,
};

use crate::documents::without_text;
use crate::passages::{Passage, Query, best, passages};
use crate::ranking::Ranking;
use crate::{Document, NumericDates, ReferenceError};

/// How much reference text one question may carry, and when a document is expiring.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContextSettings {
    pub context_chars: u32,
    pub expiring_days: u32,
    pub dates: NumericDates,
}

/// Where a model's questions find their reference lines. Built only while context is on.
#[derive(Debug, Clone)]
pub struct ContextSource {
    db: DbConnection,
    settings: ContextSettings,
}

/// One passage a question carries, and the document it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picked {
    pub document_id: String,
    pub title: String,
    pub text: String,
}

/// The facts used to find passages for one transaction.
#[derive(Clone)]
pub struct Lookup {
    pub payee: String,
    pub amount: Option<i64>,
    pub date: NaiveDate,
}

impl ContextSource {
    pub fn new(db: DbConnection, settings: ContextSettings) -> Option<Self> {
        (settings.context_chars > 0).then_some(Self { db, settings })
    }

    /// Returns one bounded list per input, in input order. The budget lease is released
    /// before reading document text and before a caller can contact the model.
    pub async fn for_budget(
        &self,
        budgets: &Registry,
        file_id: &str,
        today: NaiveDate,
        at: DateTime<Utc>,
        requests: &[Lookup],
    ) -> Result<Vec<Vec<Picked>>, ReferenceError> {
        if !is_id(file_id) {
            return Err(ReferenceError::Invalid("an id is malformed"));
        }
        if requests.is_empty() {
            return Ok(Vec::new());
        }
        // A budget without applicable documents does not need to open its Actual database.
        if self
            .matching(&self.db, file_id, today, requests)
            .await?
            .is_empty()
        {
            return Ok(vec![Vec::new(); requests.len()]);
        }
        let (file, id) = live_file(&self.db, file_id).await?;
        let dates = {
            let mut lease = budgets.read(&id).await;
            let budget = lease.budget(&file, millis_of(at)).await?;
            self.settings.dates.for_live(budget.db()).await?
        };
        self.select(file_id, today, dates, requests).await
    }

    pub(crate) async fn select(
        &self,
        file_id: &str,
        today: NaiveDate,
        dates: NumericDates,
        requests: &[Lookup],
    ) -> Result<Vec<Vec<Picked>>, ReferenceError> {
        let read = self.db.begin().await?;
        let active = self.matching(&read, file_id, today, requests).await?;
        let mut results = Vec::with_capacity(requests.len());
        for batch in requests.chunks(4) {
            let ranks = self
                .rank_batch(&read, file_id, &active, dates, batch)
                .await?;
            results.extend(ranks.into_iter().map(|r| r.finish(&active)));
        }
        read.commit().await?;
        Ok(results)
    }

    async fn matching(
        &self,
        db: &impl ConnectionTrait,
        file_id: &str,
        today: NaiveDate,
        requests: &[Lookup],
    ) -> Result<Vec<Document>, ReferenceError> {
        let payees: std::collections::HashSet<_> =
            requests.iter().map(|r| r.payee.to_lowercase()).collect();
        // The sorted IDs also break ties across documents; terms and text use one snapshot.
        let rows = without_text()
            .filter(Column::FileId.eq(file_id))
            .order_by_asc(Column::Id)
            .all(db)
            .await?;
        let mut active = Vec::new();
        for row in rows {
            let doc = Document::from_row(row)?;
            if doc
                .context_terms
                .iter()
                .any(|term| payees.iter().any(|p| p.contains(term)))
                && doc.state(today, self.settings.expiring_days).is_used()
            {
                active.push(doc);
            }
        }
        Ok(active)
    }

    async fn rank_batch(
        &self,
        db: &impl ConnectionTrait,
        file_id: &str,
        active: &[Document],
        dates: NumericDates,
        batch: &[Lookup],
    ) -> Result<Vec<Ranking>, ReferenceError> {
        let budget = self.settings.context_chars as usize;
        let queries: Vec<_> = batch
            .iter()
            .map(|r| {
                (
                    r.payee.to_lowercase(),
                    Query::new(&r.payee, r.amount, r.date, dates),
                )
            })
            .collect();
        let mut ranks: Vec<_> = batch.iter().map(|_| Ranking::new(budget)).collect();
        for (index, doc) in active.iter().enumerate() {
            let matches: Vec<usize> = queries
                .iter()
                .enumerate()
                .filter(|(_, (payee, _))| doc.context_terms.iter().any(|term| payee.contains(term)))
                .map(|(index, _)| index)
                .collect();
            if matches.is_empty() {
                continue;
            }
            let text = Entity::find_by_id(doc.id.as_str())
                .select_only()
                .column(Column::Text)
                .filter(Column::FileId.eq(file_id))
                .into_tuple::<String>()
                .one(db)
                .await?;
            let Some(text) = text else {
                continue;
            };
            let lines: Vec<Passage> = passages(&text)
                .into_iter()
                .map(|line| Passage::new(line, dates))
                .collect();
            for i in matches {
                let query = &queries[i].1;
                ranks[i].add_document(index, &lines, query);
            }
        }
        Ok(ranks)
    }
}

/// A job repeatedly asks about a single bounded document already in memory.
pub struct Shelf {
    id: String,
    title: String,
    terms: Vec<String>,
    // Split once: a job scores every passage for each transaction it asks about.
    passages: Vec<Passage>,
    budget: usize,
    dates: NumericDates,
}

impl Shelf {
    pub fn single(document: &Document, budget: usize, dates: NumericDates) -> Self {
        Self {
            id: document.id.clone(),
            title: document.title.clone(),
            terms: document.context_terms.clone(),
            passages: passages(&document.text)
                .into_iter()
                .map(|text| Passage::new(text, dates))
                .collect(),
            budget,
            dates,
        }
    }

    pub fn lines_for(&self, payee: &str, amount: Option<i64>, date: NaiveDate) -> Vec<Picked> {
        let lower = payee.to_lowercase();
        if !self.terms.iter().any(|term| lower.contains(term)) {
            return Vec::new();
        }
        let query = Query::new(payee, amount, date, self.dates);
        best(&self.passages, &query, self.budget)
            .into_iter()
            .map(|s| Picked {
                document_id: self.id.clone(),
                title: self.title.clone(),
                text: s.to_owned(),
            })
            .collect()
    }
}
