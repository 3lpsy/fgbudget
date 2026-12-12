use chrono::NaiveDate;

/// Which reader found a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Source {
    Rule,
    Pattern,
    Model,
    Person,
}

impl Source {
    pub const ALL: [Self; 4] = [Self::Rule, Self::Pattern, Self::Model, Self::Person];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Rule => "rule",
            Self::Pattern => "pattern",
            Self::Model => "model",
            Self::Person => "person",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|source| source.as_str() == value)
    }
}

/// A value and the reader that found it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found<T> {
    pub value: T,
    pub by: Source,
}

impl<T> Found<T> {
    pub fn new(value: T, by: Source) -> Self {
        Self { value, by }
    }
}

/// One line of what was bought.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    /// Positive minor units; a discount is negative.
    pub amount: i64,
}

/// What a message is about, as far as it was read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reading {
    pub merchant: Option<Found<String>>,
    /// Signed as the budget signs it: a purchase is negative.
    pub amount: Option<Found<i64>>,
    pub date: Option<Found<NaiveDate>>,
    pub order_number: Option<Found<String>>,
    pub lines: Vec<Line>,
    /// What the amount holds beyond the lines, as the message lists it: tax, shipping, a tip,
    /// fees. `None` when nothing was read, or one of them could not be.
    pub extra: Option<i64>,
}

impl Reading {
    /// The merchant and amount needed to match a payment are known.
    pub fn is_complete(&self) -> bool {
        self.merchant.is_some() && self.amount.is_some()
    }

    /// A priced line below the total may split a payment whose merchant and total are already known.
    pub fn is_model_needed(&self, text: &str) -> bool {
        if !self.is_complete() {
            return true;
        }
        let total = self
            .amount
            .as_ref()
            .and_then(|amount| amount.value.checked_abs());
        total.is_some_and(|total| {
            text.lines().any(|line| {
                line.chars().any(char::is_alphabetic)
                    && fgbudget_receipts::extract::last_amount(line)
                        .is_some_and(|price| price > 0 && price < total)
            })
        })
    }

    /// The lines and the charges beyond them add up to the amount, by Rust's own sum: a
    /// receipt that can split the transaction it is about.
    pub fn is_itemized(&self) -> bool {
        let (Some(amount), Some(extra)) = (&self.amount, self.extra) else {
            return false;
        };
        let sum = self
            .lines
            .iter()
            .map(|line| line.amount)
            .try_fold(extra, i64::checked_add);
        !self.lines.is_empty() && sum.is_some_and(|sum| Some(sum) == amount.value.checked_abs())
    }

    /// A message that names no day of its own is about the day it arrived.
    pub fn settle_date(&mut self, received: NaiveDate) {
        if self.date.is_none() {
            self.date = Some(Found::new(received, Source::Pattern));
        }
    }

    /// Takes what `other` found where this reading found nothing.
    pub fn fill(&mut self, other: Reading) {
        self.merchant = self.merchant.take().or(other.merchant);
        self.amount = self.amount.take().or(other.amount);
        self.date = self.date.take().or(other.date);
        self.order_number = self.order_number.take().or(other.order_number);
        if self.lines.is_empty() {
            self.lines = other.lines;
            self.extra = other.extra;
        }
    }
}

/// One message as the readers see it. Every field is untrusted.
#[derive(Debug, Clone, Copy)]
pub struct Input<'a> {
    pub subject: &'a str,
    pub sender: Option<&'a str>,
    pub sender_name: Option<&'a str>,
    pub text: &'a str,
    /// The day it arrived, in the budget's zone.
    pub received: NaiveDate,
}
