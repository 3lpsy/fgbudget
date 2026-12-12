use chrono::NaiveDate;
use fgbudget_actual_schedules::{Amount, When};
use fgbudget_recurring_detect::Cadence;

/// Where an item stands. `Ended` is the schedule's own `completed`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemStatus {
    Active,
    Paused,
    Cancelled,
    Ended,
}

impl ItemStatus {
    pub const ALL: [Self; 4] = [Self::Active, Self::Paused, Self::Cancelled, Self::Ended];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Paused => "paused",
            Self::Cancelled => "cancelled",
            Self::Ended => "ended",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|status| status.as_str() == value)
    }
}

/// One linked transaction, as far as the figures need it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Charge {
    pub id: String,
    pub date: NaiveDate,
    pub amount: i64,
    pub category: Option<String>,
}

/// The amount moved from one level to another on a day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PriceChange {
    pub date: NaiveDate,
    pub from: i64,
    pub to: i64,
}

/// What a person should look at.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Flags {
    /// Confirmed or added in the last 30 days.
    pub is_new: bool,
    /// The last charge cost more than the one before it, beyond the tolerance.
    pub is_price_up: bool,
    /// Two charges inside half a cycle.
    pub is_charged_twice: bool,
    /// The next date passed with no charge.
    pub is_missed: bool,
    /// Three cycles with no charge.
    pub is_not_seen: bool,
}

/// A schedule read as a subscription or bill. Amounts are signed minor units: a payment is
/// negative.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub id: String,
    pub name: Option<String>,
    pub payee: Option<String>,
    pub account: Option<String>,
    pub category: Option<String>,
    /// None for a recurrence an Actual client wrote that is none of the seven.
    pub cadence: Option<Cadence>,
    pub amount: Option<Amount>,
    pub when: When,
    /// The next date as the item stands: the stored one, or the one after it once a linked
    /// charge paid it, as a client moves it.
    pub next_due: Option<NaiveDate>,
    /// The next date as the schedule stores it.
    pub stored_next: Option<NaiveDate>,
    pub status: ItemStatus,
    pub is_set_aside: bool,
    pub any_date: bool,
    /// `detected` or `manual`; `client` for a schedule made in an Actual client.
    pub origin: String,
    /// A schedule an Actual client posts transactions for; the server leaves its dates alone.
    pub posts_transaction: bool,
    /// Its account is named and open: upstream moves the dates of no other schedule.
    pub is_account_open: bool,
    /// The day its row was first stored here.
    pub made: Option<NaiveDate>,
    /// Linked charges inside the history window, oldest first.
    pub charges: Vec<Charge>,
    pub price_changes: Vec<PriceChange>,
    pub flags: Flags,
}

impl Item {
    /// The one figure a charge is expected to be: the schedule's, else the last charge's.
    pub fn typical(&self) -> i64 {
        let expected = self.amount.map(Amount::typical);
        let last = self.charges.last().map(|charge| charge.amount);
        expected.or(last).unwrap_or(0)
    }

    pub fn range(&self) -> (i64, i64) {
        self.amount
            .map_or((self.typical(), self.typical()), Amount::range)
    }

    pub fn last_charge(&self) -> Option<&Charge> {
        self.charges.last()
    }

    /// What a year costs, when the cadence is known.
    pub fn annual(&self) -> Option<i64> {
        self.cadence.map(|cadence| cadence.annual(self.typical()))
    }

    /// What a month costs on average, when the cadence is known.
    pub fn monthly(&self) -> Option<i64> {
        let cadence = self.cadence?;
        Some(cadence.monthly_equivalent(self.typical()))
    }

    /// Whether it still costs money: active, and not ended.
    pub fn is_running(&self) -> bool {
        self.status == ItemStatus::Active
    }
}
