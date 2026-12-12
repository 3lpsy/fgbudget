//! The period a page's list of transactions covers, ending with a month, and its total line.
use fgbudget_webui_model::{Date, Month, TransactionSummary};
use fgbudget_webui_money::amount;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Period {
    #[default]
    Month,
    Year,
    All,
}

impl Period {
    pub const ALL: [Self; 3] = [Self::Month, Self::Year, Self::All];

    pub fn key(self) -> &'static str {
        match self {
            Self::Month => "month",
            Self::Year => "year",
            Self::All => "all",
        }
    }

    pub fn from_key(key: &str) -> Self {
        let found = Self::ALL.into_iter().find(|period| period.key() == key);
        found.unwrap_or_default()
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Month => "Month",
            Self::Year => "12 months",
            Self::All => "All",
        }
    }

    /// The first and last day, both counted in. The year is the twelve months that end with
    /// `month`, as the chart shows them.
    pub fn range(self, month: Month) -> (Option<Date>, Option<Date>) {
        let first = |of: Month| Date::new(of.year(), of.month(), 1).ok();
        let last = first(month.next()).map(|next| Date::from_days(next.days() - 1));
        match self {
            Self::Month => (first(month), last),
            Self::Year => (first(month.plus(-11)), last),
            Self::All => (None, None),
        }
    }
}

/// `12 transactions, −870.00`.
pub fn total_line(summary: TransactionSummary) -> String {
    let counted = if summary.count == 1 {
        "1 transaction".to_owned()
    } else {
        format!("{} transactions", summary.count)
    };
    format!("{counted}, {}", amount(summary.amount))
}

/// The line under a list of transactions that pages: `240 transactions` when all are shown,
/// `The newest 50` when the list goes on.
pub fn count_line(shown: usize, has_more: bool) -> String {
    match (shown, has_more) {
        (_, true) => format!("The newest {shown}"),
        (1, false) => "1 transaction".to_owned(),
        _ => format!("{shown} transactions"),
    }
}
