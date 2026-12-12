use chrono::{Days, NaiveDate};

use crate::ReferenceError;

/// The furthest a document may be kept ahead: ten years.
const MAX_DAYS_AHEAD: u64 = 3650;

/// How long a document is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lifespan {
    /// One job, then done.
    Job,
    /// Through this day, in the budget's zone.
    Until(NaiveDate),
    Forever,
}

impl Lifespan {
    pub fn kind(self) -> &'static str {
        match self {
            Self::Job => "job",
            Self::Until(_) => "until",
            Self::Forever => "forever",
        }
    }

    pub fn until(self) -> Option<NaiveDate> {
        match self {
            Self::Until(day) => Some(day),
            Self::Job | Self::Forever => None,
        }
    }

    /// A lifespan as asked for: `until` needs a day from today to ten years ahead.
    pub fn parse(
        kind: &str,
        until: Option<NaiveDate>,
        today: NaiveDate,
    ) -> Result<Self, ReferenceError> {
        match (kind, until) {
            ("job", None) => Ok(Self::Job),
            ("forever", None) => Ok(Self::Forever),
            ("until", Some(day)) => {
                let last = today.checked_add_days(Days::new(MAX_DAYS_AHEAD));
                if day < today || last.is_none_or(|last| day > last) {
                    return Err(ReferenceError::Invalid(
                        "keep it until a day from today to ten years ahead",
                    ));
                }
                Ok(Self::Until(day))
            }
            ("until", None) => Err(ReferenceError::Invalid("until needs a day")),
            ("job" | "forever", Some(_)) => Err(ReferenceError::Invalid("only until takes a day")),
            _ => Err(ReferenceError::Invalid(
                "a lifespan is job, until or forever",
            )),
        }
    }

    /// The lifespan as stored, whatever today is: a passed day is stale, not malformed.
    pub(crate) fn stored(kind: &str, until: Option<&str>) -> Result<Self, ReferenceError> {
        let day = until.map(|day| day.parse::<NaiveDate>());
        match (kind, day) {
            ("job", None) => Ok(Self::Job),
            ("forever", None) => Ok(Self::Forever),
            ("until", Some(Ok(day))) => Ok(Self::Until(day)),
            _ => Err(ReferenceError::Stored("lifespan")),
        }
    }
}

/// Where a document is in its lifespan, worked out on every read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DocumentState {
    Active,
    /// `until` is at most the expiring days away; still used.
    Expiring,
    /// `until` has passed.
    Stale,
    /// A one-job document whose job finished.
    Done,
}

impl DocumentState {
    pub const ALL: [Self; 4] = [Self::Active, Self::Expiring, Self::Stale, Self::Done];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Expiring => "expiring",
            Self::Stale => "stale",
            Self::Done => "done",
        }
    }

    /// Whether the document is used, as context and for jobs.
    pub fn is_used(self) -> bool {
        matches!(self, Self::Active | Self::Expiring)
    }

    pub fn of(lifespan: Lifespan, is_done: bool, today: NaiveDate, expiring_days: u32) -> Self {
        match lifespan {
            Lifespan::Job if is_done => Self::Done,
            Lifespan::Job | Lifespan::Forever => Self::Active,
            Lifespan::Until(day) if day < today => Self::Stale,
            Lifespan::Until(day) => {
                let edge = today.checked_add_days(Days::new(u64::from(expiring_days)));
                if edge.is_some_and(|edge| day <= edge) {
                    Self::Expiring
                } else {
                    Self::Active
                }
            }
        }
    }
}
