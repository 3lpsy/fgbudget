use serde::{Deserialize, Serialize};

use super::Id;
use crate::Date;

/// How often an item recurs. `Other` is a recurrence an Actual client wrote that is none of
/// the seven; it is shown, never chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecurringCadence {
    Weekly,
    EveryTwoWeeks,
    EveryFourWeeks,
    Monthly,
    Quarterly,
    TwiceAYear,
    Yearly,
    Other,
}

impl RecurringCadence {
    /// The seven a person can choose, shortest first.
    pub const CHOICES: [Self; 7] = [
        Self::Weekly,
        Self::EveryTwoWeeks,
        Self::EveryFourWeeks,
        Self::Monthly,
        Self::Quarterly,
        Self::TwiceAYear,
        Self::Yearly,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Weekly => "weekly",
            Self::EveryTwoWeeks => "every_two_weeks",
            Self::EveryFourWeeks => "every_four_weeks",
            Self::Monthly => "monthly",
            Self::Quarterly => "quarterly",
            Self::TwiceAYear => "twice_a_year",
            Self::Yearly => "yearly",
            Self::Other => "other",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Weekly => "Weekly",
            Self::EveryTwoWeeks => "Every 2 weeks",
            Self::EveryFourWeeks => "Every 4 weeks",
            Self::Monthly => "Monthly",
            Self::Quarterly => "Quarterly",
            Self::TwiceAYear => "Twice a year",
            Self::Yearly => "Yearly",
            Self::Other => "Custom",
        }
    }

    /// Whether it recurs at least monthly, so its cost already lands in every month.
    pub fn is_monthly_or_more(self) -> bool {
        matches!(
            self,
            Self::Weekly | Self::EveryTwoWeeks | Self::EveryFourWeeks | Self::Monthly
        )
    }
}

/// Where an item stands. `Ended` is the schedule completed in an Actual client.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecurringStatus {
    Active,
    Paused,
    Cancelled,
    Ended,
}

impl RecurringStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Paused => "paused",
            Self::Cancelled => "cancelled",
            Self::Ended => "ended",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Active => "Active",
            Self::Paused => "Paused",
            Self::Cancelled => "Cancelled",
            Self::Ended => "Ended",
        }
    }
}

/// What a person should look at.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurringFlags {
    pub new: bool,
    pub price_up: bool,
    pub charged_twice: bool,
    pub missed: bool,
    pub not_seen: bool,
}

impl RecurringFlags {
    /// Each flag that is up, as a tag reads it, the ones that need a look first.
    pub fn words(self) -> Vec<&'static str> {
        let all = [
            (self.missed, "Missed"),
            (self.charged_twice, "Charged twice"),
            (self.price_up, "Price up"),
            (self.not_seen, "Not seen"),
            (self.new, "New"),
        ];
        all.into_iter()
            .filter(|(on, _)| *on)
            .map(|(_, word)| word)
            .collect()
    }

    /// Any flag but `new`.
    pub fn is_look_needed(self) -> bool {
        self.price_up || self.charged_twice || self.missed || self.not_seen
    }
}

/// A subscription or bill. Amounts are signed minor units: a payment is negative.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurringItem {
    /// The id of the budget's schedule.
    pub id: Id,
    /// Its own name, else its payee's.
    pub name: String,
    pub payee_id: Option<Id>,
    pub payee: Option<String>,
    pub account_id: Option<Id>,
    pub account: Option<String>,
    pub category_id: Option<Id>,
    pub category: Option<String>,
    pub cadence: RecurringCadence,
    /// What one charge is expected to be; the middle of a range.
    pub amount: i64,
    /// The range's ends, equal to `amount` for a fixed price.
    pub amount_low: i64,
    pub amount_high: i64,
    pub next_due: Option<Date>,
    pub last_charge_date: Option<Date>,
    pub last_charge_amount: Option<i64>,
    pub status: RecurringStatus,
    /// What a year and an average month cost; none for the cadence `Other`.
    pub annual: Option<i64>,
    pub monthly: Option<i64>,
    /// Whether its monthly equivalent is budgeted every month.
    pub set_aside: bool,
    #[serde(default)]
    pub any_date: bool,
    /// `detected`, `manual`, or `client` for a schedule made in an Actual client.
    pub origin: String,
    /// How many linked charges the history holds.
    pub charges: u32,
    pub flags: RecurringFlags,
}

impl RecurringItem {
    pub fn is_range(&self) -> bool {
        self.amount_low != self.amount_high
    }

    pub fn is_running(&self) -> bool {
        self.status == RecurringStatus::Active
    }
}

/// The amount moved from one level to another on a day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurringPriceChange {
    pub date: Date,
    pub from: i64,
    pub to: i64,
}

/// One item with its price changes, oldest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurringDetail {
    pub item: RecurringItem,
    pub price_changes: Vec<RecurringPriceChange>,
}

/// One transaction linked to an item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurringCharge {
    pub id: Id,
    pub date: Date,
    pub amount: i64,
    pub category_id: Option<Id>,
}
