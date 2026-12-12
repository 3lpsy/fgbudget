use std::cmp::Ordering;

use fgbudget_webui_model::{
    Backend, BackendError, Inbox, InboxItem, InboxKind, Proposal, ProposalWindow, proposal_window,
};

/// The most waiting proposals the inbox reads at once: one server page.
const PROPOSAL_WINDOW: u32 = 500;

#[derive(Clone, PartialEq)]
pub(crate) struct Feed {
    pub inbox: Inbox,
    /// The newest waiting proposals, at most `PROPOSAL_WINDOW`.
    pub proposals: Vec<Proposal>,
    /// How many proposals wait, those behind the window too.
    pub pending: usize,
    pub proposals_enabled: bool,
}

impl Feed {
    pub async fn load(backend: &dyn Backend) -> Result<Self, BackendError> {
        let inbox = backend.inbox().await?;
        let counts = backend.proposal_counts().await?;
        let window = match counts.enabled {
            true => proposal_window(backend, PROPOSAL_WINDOW).await?,
            false => ProposalWindow::default(),
        };
        let (proposals, has_more) = (window.proposals, window.has_more);
        // The count is read apart from the window, so it never says fewer than the window holds.
        let pending = match has_more {
            true => proposals.len().max(counts.pending as usize),
            false => proposals.len(),
        };
        Ok(Self {
            inbox,
            proposals,
            pending,
            proposals_enabled: counts.enabled,
        })
    }

    pub fn rows(&self, filter: Filter, sort: Sort, descending: bool) -> Vec<Row> {
        let mut rows: Vec<Row> = self
            .inbox
            .items
            .iter()
            .cloned()
            .map(Row::Item)
            .chain(self.proposals.iter().cloned().map(Row::Proposal))
            .filter(|row| filter.is_selected(row.kind()))
            .collect();
        rows.sort_by(|left, right| compare(left, right, sort, descending));
        rows
    }

    pub fn count(&self, kind: Kind) -> usize {
        match kind {
            Kind::Categorize => self.inbox.counts.categorize as usize,
            Kind::Receipts => self.inbox.counts.receipts as usize,
            Kind::Duplicates => self.inbox.counts.duplicates as usize,
            Kind::Proposals => self.pending,
        }
    }

    /// The proposals that wait behind the window, when `filter` shows proposals.
    pub fn behind(&self, filter: Filter) -> usize {
        match filter.is_selected(Kind::Proposals) {
            true => self.pending.saturating_sub(self.proposals.len()),
            false => 0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Categorize,
    Receipts,
    Duplicates,
    Proposals,
}

impl Kind {
    pub const ALL: [Self; 4] = [
        Self::Categorize,
        Self::Receipts,
        Self::Duplicates,
        Self::Proposals,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Categorize => "Categorize",
            Self::Receipts => "Receipts",
            Self::Duplicates => "Duplicates",
            Self::Proposals => "Proposals",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Filter(u8);

impl Default for Filter {
    fn default() -> Self {
        Self(15)
    }
}

impl Filter {
    pub fn none() -> Self {
        Self(0)
    }

    pub fn only(kind: Kind) -> Self {
        Self(1 << kind as u8)
    }

    pub fn is_selected(self, kind: Kind) -> bool {
        self.0 & (1 << kind as u8) != 0
    }

    pub fn is_all(self, proposals_enabled: bool) -> bool {
        let all = if proposals_enabled { 15 } else { 7 };
        self.0 & all == all
    }

    pub fn toggle(&mut self, kind: Kind) {
        self.0 ^= 1 << kind as u8;
    }

    pub fn label(self, proposals_enabled: bool) -> String {
        if self.is_all(proposals_enabled) {
            return "All".into();
        }
        let names: Vec<_> = Kind::ALL
            .into_iter()
            .filter(|kind| *kind != Kind::Proposals || proposals_enabled)
            .filter(|kind| self.is_selected(*kind))
            .map(Kind::label)
            .collect();
        match names.len() {
            0 => "None".into(),
            1 | 2 => names.join(", "),
            count => format!("{count} types"),
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Sort {
    #[default]
    Date,
    Amount,
    Name,
    Type,
}

impl Sort {
    pub const ALL: [Self; 4] = [Self::Date, Self::Amount, Self::Name, Self::Type];

    pub fn label(self) -> &'static str {
        match self {
            Self::Date => "Date",
            Self::Amount => "Amount",
            Self::Name => "Name",
            Self::Type => "Type",
        }
    }

    pub fn parse(value: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|sort| sort.label() == value)
            .unwrap_or_default()
    }
}

#[derive(Clone, PartialEq)]
pub(crate) enum Row {
    Item(InboxItem),
    Proposal(Proposal),
}

impl Row {
    pub fn id(&self) -> &str {
        match self {
            Self::Item(item) => &item.id,
            Self::Proposal(proposal) => &proposal.id,
        }
    }

    pub fn kind(&self) -> Kind {
        match self {
            Self::Item(item) => match item.kind {
                InboxKind::Categorize { .. } => Kind::Categorize,
                InboxKind::Receipt { .. } => Kind::Receipts,
                InboxKind::Duplicate { .. } => Kind::Duplicates,
            },
            Self::Proposal(_) => Kind::Proposals,
        }
    }

    fn date(&self) -> i64 {
        match self {
            Self::Item(item) => item.transaction.date.unix(),
            Self::Proposal(proposal) => proposal.created_at,
        }
    }

    fn amount(&self) -> Option<i64> {
        match self {
            Self::Item(item) => Some(item.transaction.amount),
            Self::Proposal(proposal) => match proposal.preview.rows.as_slice() {
                [row] if proposal.preview.more == 0 => row.amount,
                _ => None,
            },
        }
    }

    fn name(&self) -> &str {
        match self {
            Self::Item(item) => &item.transaction.payee_name,
            Self::Proposal(proposal) => &proposal.preview.summary,
        }
    }
}

fn compare(left: &Row, right: &Row, sort: Sort, descending: bool) -> Ordering {
    let compared = match sort {
        Sort::Date => left.date().cmp(&right.date()),
        Sort::Amount => match (left.amount(), right.amount()) {
            (Some(left), Some(right)) => left.cmp(&right),
            (None, Some(_)) => return Ordering::Greater,
            (Some(_), None) => return Ordering::Less,
            (None, None) => Ordering::Equal,
        },
        Sort::Name => left.name().to_lowercase().cmp(&right.name().to_lowercase()),
        Sort::Type => left.kind().label().cmp(right.kind().label()),
    };
    let compared = if descending {
        compared.reverse()
    } else {
        compared
    };
    compared
        .then_with(|| left.id().cmp(right.id()))
        .then_with(|| left.kind().label().cmp(right.kind().label()))
}
