use chrono::NaiveDate;

/// One bank transaction that might be the receipt's payment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub id: String,
    pub date: NaiveDate,
    /// Signed as the budget stores it: money leaving the account is negative.
    pub amount_minor: i64,
    /// The payee's name; empty when the transaction has none.
    pub payee: String,
    /// The bank's own text for the transaction; empty when it came with none.
    pub imported_payee: String,
}

/// How far a bank transaction may be from the receipt and still be offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MatchSettings {
    window_days: u32,
    tip_percent: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum MatchSettingsError {
    #[error("the date window is not 0 to 60 days")]
    WindowDays,
    #[error("the tip tolerance is not 0 to 100 percent")]
    TipPercent,
}

impl Default for MatchSettings {
    // A card payment posts within a few days; a tip is rarely above 30 percent.
    fn default() -> Self {
        Self {
            window_days: 5,
            tip_percent: 30,
        }
    }
}

impl MatchSettings {
    /// `window_days` either side of the purchase date; `tip_percent` of the receipt's total
    /// that the bank's amount may exceed it by when the receipt shows no tip.
    pub fn new(window_days: u32, tip_percent: u32) -> Result<Self, MatchSettingsError> {
        if window_days > 60 {
            return Err(MatchSettingsError::WindowDays);
        }
        if tip_percent > 100 {
            return Err(MatchSettingsError::TipPercent);
        }
        Ok(Self {
            window_days,
            tip_percent,
        })
    }

    pub(crate) fn window_days(self) -> i64 {
        i64::from(self.window_days)
    }

    pub(crate) fn tip_percent(self) -> u128 {
        u128::from(self.tip_percent)
    }
}

/// How the bank's amount relates to the receipt's total. Declared best first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AmountMatch {
    Exact,
    /// The bank charged this much more, within the tip tolerance, and the receipt shows no tip.
    WithinTip {
        extra_minor: i64,
    },
}

/// One candidate with the reasons for its place. A suggestion: nothing here links anything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ranked {
    pub id: String,
    pub amount: AmountMatch,
    /// Bank date minus purchase date; `None` when the receipt has no date.
    pub days_apart: Option<i64>,
    /// 0 to 100, merchant name against the payee name or the bank's text, whichever is closer.
    pub payee_similarity: u8,
}
