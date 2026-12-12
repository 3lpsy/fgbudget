use serde::{Deserialize, Serialize};

/// How often a series charges. Declared shortest first, which is also its sort order.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Cadence {
    Weekly,
    EveryTwoWeeks,
    EveryFourWeeks,
    Monthly,
    Quarterly,
    TwiceAYear,
    Yearly,
}

impl Cadence {
    pub const ALL: [Self; 7] = [
        Self::Weekly,
        Self::EveryTwoWeeks,
        Self::EveryFourWeeks,
        Self::Monthly,
        Self::Quarterly,
        Self::TwiceAYear,
        Self::Yearly,
    ];

    /// The stored and serialized name.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Weekly => "weekly",
            Self::EveryTwoWeeks => "every_two_weeks",
            Self::EveryFourWeeks => "every_four_weeks",
            Self::Monthly => "monthly",
            Self::Quarterly => "quarterly",
            Self::TwiceAYear => "twice_a_year",
            Self::Yearly => "yearly",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|cadence| cadence.as_str() == text)
    }

    fn per_year(self) -> i64 {
        match self {
            Self::Weekly => 52,
            Self::EveryTwoWeeks => 26,
            Self::EveryFourWeeks => 13,
            Self::Monthly => 12,
            Self::Quarterly => 4,
            Self::TwiceAYear => 2,
            Self::Yearly => 1,
        }
    }

    /// What one charge of `amount` costs per month, rounded half away from zero.
    pub fn monthly_equivalent(self, amount: i64) -> i64 {
        let scaled = i128::from(amount) * i128::from(self.per_year());
        let rounded = (scaled.abs() * 2 + 12) / 24 * scaled.signum();
        i64::try_from(rounded).unwrap_or(if rounded < 0 { i64::MIN } else { i64::MAX })
    }

    /// What one charge of `amount` costs per year.
    pub fn annual(self, amount: i64) -> i64 {
        amount.saturating_mul(self.per_year())
    }

    /// The usual number of days between two charges.
    pub fn typical_days(self) -> u32 {
        match self {
            Self::Weekly => 7,
            Self::EveryTwoWeeks => 14,
            Self::EveryFourWeeks => 28,
            Self::Monthly => 30,
            Self::Quarterly => 91,
            Self::TwiceAYear => 182,
            Self::Yearly => 365,
        }
    }
}
