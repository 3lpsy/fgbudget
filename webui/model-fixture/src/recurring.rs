//! Recurring items on the pretend server: read with their figures, changed as the server
//! changes them, and empty or refused as switched off on a server without the feature.
use async_trait::async_trait;

use crate::backend::FixtureBackend;
use crate::pages::{cut, nothing};
use crate::recurring_rows::SuggestionState;
use crate::seed::clock;
use crate::state::{Outcome, State};
use fgbudget_webui_model::{
    BackendError, Date, Month, Page, PageRequest, RecurringApi, RecurringCharge,
    RecurringCommitments, RecurringDecideInput, RecurringDecided, RecurringDetail, RecurringInput,
    RecurringItem, RecurringPatch, RecurringQuery, RecurringScan, RecurringStatus,
    RecurringSuggestion, RecurringSummary, RecurringUndo, RecurringUpcoming,
};

const MOST_DAYS: u32 = 90;
const MOST_SEARCH: usize = 200;

/// Where an item sorts: what still costs money first, then by next date, the undated last.
fn place(item: &RecurringItem) -> (u8, bool, Option<Date>, &str) {
    let rank = match item.status {
        RecurringStatus::Active => 0,
        RecurringStatus::Paused => 1,
        RecurringStatus::Cancelled | RecurringStatus::Ended => 2,
    };
    (rank, item.next_due.is_none(), item.next_due, &item.id)
}

/// The items a page lists from, in the list's order.
fn listed(state: &State, query: &RecurringQuery) -> Outcome<Vec<RecurringItem>> {
    if query.search.chars().count() > MOST_SEARCH {
        return Err(BackendError::invalid("A search is at most 200 characters"));
    }
    let wanted = query.search.trim().to_lowercase();
    let is_found = |item: &RecurringItem| {
        let payee = item.payee.as_deref().unwrap_or_default().to_lowercase();
        wanted.is_empty() || item.name.to_lowercase().contains(&wanted) || payee.contains(&wanted)
    };
    let all = state.recurring.iter().map(|row| state.recurring_item(row));
    let mut items: Vec<RecurringItem> = all
        .filter(|item| query.status.is_none_or(|status| item.status == status))
        .filter(|item| is_found(item))
        .collect();
    items.sort_by(|a, b| place(a).cmp(&place(b)));
    Ok(items)
}

impl State {
    pub(super) fn recurring_breakdown(&self) -> fgbudget_wire::RecurringBreakdownData {
        let rows = self
            .recurring
            .iter()
            .filter(|r| r.status == RecurringStatus::Active)
            .map(|r| {
                let rate = crate::recurring_rows::per_year(r.cadence)
                    .and_then(|c| u16::try_from(c).ok())
                    .map(|c| (c, 1));
                (
                    fgbudget_wire::RecurringRateRow {
                        id: r.id.clone(),
                        name: self.recurring_name(r),
                        averages: None,
                        is_expense: false,
                        is_transfer: false,
                        is_estimate: r.low != r.high,
                        cadence: r.cadence.label().to_owned(),
                        amount_low: Some(r.low),
                        amount_high: Some(r.high),
                    },
                    rate,
                )
            });
        fgbudget_wire::RecurringBreakdownData::from_rows(rows)
    }
}

#[async_trait(?Send)]
impl RecurringApi for FixtureBackend {
    async fn recurring_breakdown(&self) -> Outcome<fgbudget_wire::RecurringBreakdownData> {
        self.read(|state| {
            if !self.has_features {
                return Ok(fgbudget_wire::RecurringBreakdownData::default());
            }
            Ok(state.recurring_breakdown())
        })
    }
    async fn recurring_summary(&self) -> Outcome<RecurringSummary> {
        let is_on = self.has_features;
        self.read(|state| match is_on {
            true => state.recurring_summary(),
            false => Ok(RecurringSummary::default()),
        })
    }

    async fn recurring_page(
        &self,
        query: RecurringQuery,
        page: PageRequest,
    ) -> Outcome<Page<RecurringItem>> {
        let is_on = self.has_features;
        self.read(|state| {
            let items = listed(state, &query)?;
            match is_on {
                true => cut(items, &page, |row| row.id.clone()),
                false => nothing(&page),
            }
        })
    }

    async fn recurring_item(&self, id: &str) -> Outcome<RecurringDetail> {
        self.read(|state| {
            self.ensure_feature()?;
            state.recurring_detail(id)
        })
    }

    async fn recurring_charges_page(
        &self,
        id: &str,
        page: PageRequest,
    ) -> Outcome<Page<RecurringCharge>> {
        let is_on = self.has_features;
        self.read(|state| {
            if !is_on {
                return nothing(&page);
            }
            let row = state.recurring.iter().find(|row| row.id == id);
            let mut charges = state.recurring_charges(row.ok_or(BackendError::NotFound)?);
            charges.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| a.id.cmp(&b.id)));
            cut(charges, &page, |row| row.id.clone())
        })
    }

    async fn recurring_upcoming(&self, days: u32) -> Outcome<RecurringUpcoming> {
        let is_on = self.has_features;
        self.read(|state| {
            if !(1..=MOST_DAYS).contains(&days) {
                return Err(BackendError::invalid("days is 1 to 90"));
            }
            Ok(RecurringUpcoming {
                enabled: is_on,
                days,
                due: match is_on {
                    true => state.recurring_due(clock().today, days),
                    false => Vec::new(),
                },
            })
        })
    }

    async fn recurring_commitments(&self, month: Month) -> Outcome<RecurringCommitments> {
        let is_on = self.has_features;
        self.read(|state| {
            Ok(RecurringCommitments {
                enabled: is_on,
                month,
                categories: match is_on {
                    true => state.recurring_commitments(month),
                    false => Vec::new(),
                },
            })
        })
    }

    async fn add_recurring(&self, input: RecurringInput) -> Outcome<RecurringDetail> {
        self.act(|state| state.add_recurring(input))
    }

    async fn update_recurring(&self, id: &str, patch: RecurringPatch) -> Outcome<RecurringDetail> {
        self.act(|state| state.update_recurring(id, patch))
    }

    async fn delete_recurring(&self, id: &str) -> Outcome<()> {
        self.act(|state| state.delete_recurring(id))
    }

    async fn recurring_suggestions_page(
        &self,
        page: PageRequest,
    ) -> Outcome<Page<RecurringSuggestion>> {
        let is_on = self.has_features;
        self.read(|state| {
            if !is_on {
                return nothing(&page);
            }
            let all = state.recurring_suggestions.iter();
            let open = all.filter(|row| row.state == SuggestionState::Open);
            let mut open: Vec<RecurringSuggestion> =
                open.map(|row| row.suggestion.clone()).collect();
            open.sort_by(|a, b| {
                b.confidence
                    .cmp(&a.confidence)
                    .then_with(|| a.id.cmp(&b.id))
            });
            cut(open, &page, |row| row.id.clone())
        })
    }

    async fn decide_recurring(&self, input: RecurringDecideInput) -> Outcome<RecurringDecided> {
        self.act(|state| state.decide_recurring(input))
    }

    async fn undo_recurring(&self, undo: RecurringUndo) -> Outcome<RecurringDecided> {
        self.act(|state| state.undo_recurring(undo))
    }

    async fn scan_recurring(&self) -> Outcome<RecurringScan> {
        self.act(|state| Ok(state.scan_recurring()))
    }
}
