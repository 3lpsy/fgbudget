use fgbudget_actual_queries::Date;

/// The moment a change is built: wall time in milliseconds, as upstream's `Date.now()` gives
/// it for sort orders and stamps, and the day it is in the budget's zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Now {
    pub millis: u64,
    pub today: Date,
}

impl Now {
    /// The sort order upstream gives a new transaction: the time itself.
    pub fn sort_order(self) -> f64 {
        self.millis as f64
    }
}

/// A random UUID (version 4): the id upstream gives every new row.
pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}
