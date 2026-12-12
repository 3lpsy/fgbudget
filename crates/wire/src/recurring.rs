use fgbudget_wire_meta::ResponsableData;
use serde::{Deserialize, Serialize};

/// How often an item recurs. `other` is a recurrence an Actual client wrote that is none of
/// the seven; it is read, never written.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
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

/// Where an item stands. `ended` is the schedule completed in an Actual client.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecurringStatus {
    Active,
    Paused,
    Cancelled,
    Ended,
}

/// What a person should look at.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurringFlagsData {
    pub new: bool,
    pub price_up: bool,
    pub charged_twice: bool,
    pub missed: bool,
    pub not_seen: bool,
}

/// A subscription or bill. Amounts are signed minor units: a payment is negative.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurringItemData {
    /// The id of the budget's schedule.
    pub id: String,
    /// Its own name, else its payee's.
    pub name: String,
    pub payee_id: Option<String>,
    pub payee: Option<String>,
    pub account_id: Option<String>,
    pub account: Option<String>,
    pub category_id: Option<String>,
    pub category: Option<String>,
    pub cadence: RecurringCadence,
    /// What one charge is expected to be; the middle of a range.
    pub amount: i64,
    /// The range's ends, equal to `amount` for a fixed price.
    pub amount_low: i64,
    pub amount_high: i64,
    pub next_due: Option<String>,
    pub last_charge_date: Option<String>,
    pub last_charge_amount: Option<i64>,
    pub status: RecurringStatus,
    /// What a year and an average month cost; null for the cadence `other`.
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
    pub flags: RecurringFlagsData,
}

impl ResponsableData for RecurringItemData {}

/// The amount moved from one level to another on a day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurringPriceChangeData {
    pub date: String,
    pub from: i64,
    pub to: i64,
}

/// One item with its price changes, oldest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurringItemDetailData {
    pub item: RecurringItemData,
    pub price_changes: Vec<RecurringPriceChangeData>,
}

impl ResponsableData for RecurringItemDetailData {}

/// One transaction linked to an item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurringChargeData {
    pub id: String,
    pub date: String,
    pub amount: i64,
    pub category_id: Option<String>,
}

impl ResponsableData for RecurringChargeData {}

/// The totals of a budget's recurring items. All zero while the feature is off.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurringSummaryData {
    pub enabled: bool,
    /// What the active items cost in an average month and in a year, signed.
    pub monthly: i64,
    pub annual: i64,
    pub active: u32,
    pub paused: u32,
    pub cancelled: u32,
    pub ended: u32,
    /// Active items with a price increase, a double charge or a missed date.
    pub flagged: u32,
    pub due_7_count: u32,
    pub due_7_amount: i64,
    pub due_30_count: u32,
    pub due_30_amount: i64,
    /// Suggestions waiting for a person.
    pub suggestions: u32,
}

impl ResponsableData for RecurringSummaryData {}

/// One occurrence that falls due.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurringDueData {
    pub item_id: String,
    pub name: String,
    pub date: String,
    pub amount: i64,
    pub category_id: Option<String>,
    /// Its item's flags, so a late date can say why without reading the item.
    #[serde(default)]
    pub flags: RecurringFlagsData,
}

/// What falls due in a window, soonest first. `enabled` is false, with nothing due, while
/// recurring items are off.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurringUpcomingData {
    pub enabled: bool,
    pub days: u32,
    pub due: Vec<RecurringDueData>,
}

impl ResponsableData for RecurringUpcomingData {}

/// A series found in the history, waiting for a person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurringSuggestionData {
    pub id: String,
    pub payee_id: String,
    pub payee: Option<String>,
    pub account_id: String,
    pub account: Option<String>,
    pub cadence: RecurringCadence,
    pub amount: i64,
    pub amount_low: i64,
    pub amount_high: i64,
    pub first: String,
    pub last: String,
    pub next_due: String,
    /// 0 to 100: how well the dates fit.
    pub confidence: u8,
    pub missed_cycles: u32,
    pub price_steps: u32,
    pub annual: i64,
    pub monthly: i64,
    /// The transactions it rests on, oldest first.
    pub transaction_ids: Vec<String>,
}

impl ResponsableData for RecurringSuggestionData {}

/// What one category has committed to recurring items in a month.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurringCommitmentData {
    pub category_id: String,
    /// Signed minor units.
    pub committed: i64,
    /// What is still due in the month, soonest first.
    pub due: Vec<RecurringDueData>,
}

/// A month's commitments by category. Empty while the feature is off.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurringCommitmentsData {
    pub enabled: bool,
    pub month: String,
    pub categories: Vec<RecurringCommitmentData>,
}

impl ResponsableData for RecurringCommitmentsData {}

/// What a scan did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurringScanData {
    /// Series the pass suggests: none an item covers or a person decided, at most the limit.
    pub found: u32,
    /// Of those, the ones not suggested before.
    pub new: u32,
    /// Suggestions now waiting.
    pub suggestions: u32,
}

impl ResponsableData for RecurringScanData {}
