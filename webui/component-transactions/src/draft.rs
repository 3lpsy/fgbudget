use fgbudget_webui_model::{Date, SplitInput, Transaction, TransactionInput};
use fgbudget_webui_money::{Keypad, is_balanced, parse, plain};

/// Which way the money goes. It carries the sign, so the pad only ever holds a magnitude.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Flow {
    Expense,
    Income,
    Transfer,
}

impl Flow {
    pub fn key(self) -> &'static str {
        match self {
            Self::Expense => "expense",
            Self::Income => "income",
            Self::Transfer => "transfer",
        }
    }

    pub fn from_key(key: &str) -> Self {
        match key {
            "income" => Self::Income,
            "transfer" => Self::Transfer,
            _ => Self::Expense,
        }
    }

    /// The sign a split part typed as positive gets: the way the whole goes.
    fn sign(self) -> i64 {
        if self == Self::Income { 1 } else { -1 }
    }
}

/// One part of a split as it is typed: a category and an amount the way the whole goes, so a
/// paycheck's deduction or a purchase's return is a negative part.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SplitDraft {
    pub category_id: String,
    pub amount: String,
}

/// The sheet's form. Text stays as typed; `to_input` is where it becomes a transaction or
/// a reason it cannot be one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Draft {
    /// Set when editing.
    pub id: Option<String>,
    pub flow: Flow,
    pub pad: Keypad,
    pub payee: String,
    pub category_id: String,
    pub account_id: String,
    pub to_account_id: String,
    /// Editing the half of a transfer that money comes into: it stays money in.
    pub is_receiving: bool,
    pub date: String,
    pub notes: String,
    pub cleared: bool,
    /// Empty unless the transaction is split.
    pub splits: Vec<SplitDraft>,
}

fn none_if_empty(id: &str) -> Option<String> {
    (!id.is_empty()).then(|| id.to_owned())
}

impl Draft {
    pub fn new(today: Date, account_id: Option<String>) -> Self {
        Self {
            id: None,
            flow: Flow::Expense,
            pad: Keypad::default(),
            payee: String::new(),
            category_id: String::new(),
            account_id: account_id.unwrap_or_default(),
            to_account_id: String::new(),
            is_receiving: false,
            date: today.to_string(),
            notes: String::new(),
            cleared: false,
            splits: Vec::new(),
        }
    }

    pub fn from_transaction(transaction: &Transaction) -> Self {
        let flow = if transaction.is_transfer() {
            Flow::Transfer
        } else if transaction.amount > 0 {
            Flow::Income
        } else {
            Flow::Expense
        };
        Self {
            id: Some(transaction.id.clone()),
            flow,
            pad: Keypad::from_minor(transaction.amount),
            payee: if transaction.is_transfer() {
                String::new()
            } else {
                transaction.payee_name.clone()
            },
            category_id: transaction.category_id.clone().unwrap_or_default(),
            account_id: transaction.account_id.clone(),
            to_account_id: transaction.transfer_account_id.clone().unwrap_or_default(),
            is_receiving: transaction.is_transfer() && transaction.amount > 0,
            date: transaction.date.to_string(),
            notes: transaction.notes.clone(),
            cleared: transaction.cleared,
            splits: transaction
                .splits
                .iter()
                .map(|split| SplitDraft {
                    category_id: split.category_id.clone().unwrap_or_default(),
                    amount: plain(flow.sign() * split.amount),
                })
                .collect(),
        }
    }

    pub fn is_split(&self) -> bool {
        !self.splits.is_empty()
    }

    /// The pad's magnitude with the flow's sign. A transfer leaves its account unless the
    /// row edited is the side it arrives on.
    pub fn amount(&self) -> i64 {
        let arrives = self.flow == Flow::Transfer && self.is_receiving;
        if self.flow == Flow::Income || arrives {
            self.pad.minor()
        } else {
            -self.pad.minor()
        }
    }

    /// Starts a split with the chosen category holding everything, and an empty second part.
    pub fn start_split(&mut self) {
        if self.flow == Flow::Transfer || self.is_split() {
            return;
        }
        let whole = SplitDraft {
            category_id: std::mem::take(&mut self.category_id),
            amount: plain(self.pad.minor()),
        };
        self.splits = vec![whole, SplitDraft::default()];
    }

    /// Goes back to one category: the first part's.
    pub fn end_split(&mut self) {
        if let Some(first) = self.splits.first() {
            self.category_id = first.category_id.clone();
        }
        self.splits.clear();
    }

    /// What the parts still have to cover, the way the whole goes; negative when they cover
    /// too much. `None` while a part is not an amount.
    pub fn split_left(&self) -> Option<i64> {
        let mut left = self.pad.minor();
        for split in self
            .splits
            .iter()
            .filter(|split| !split.amount.trim().is_empty())
        {
            left = left.checked_sub(parse(&split.amount).ok()?)?;
        }
        Some(left)
    }

    /// The transaction to send, or what is missing, in words for the form.
    pub fn to_input(
        &self,
        default_account: Option<&str>,
    ) -> Result<TransactionInput, &'static str> {
        // Only a new row needs an amount: Actual keeps zero rows, such as a card check.
        if self.pad.is_zero() && self.id.is_none() {
            return Err("Enter an amount");
        }
        let date: Date = self.date.parse().map_err(|_| "Choose a date")?;
        let account_id = none_if_empty(&self.account_id)
            .or(default_account.map(str::to_owned))
            .ok_or("Choose an account")?;
        let is_transfer = self.flow == Flow::Transfer;
        if is_transfer && (self.to_account_id.is_empty() || self.to_account_id == account_id) {
            return Err("Choose the account it goes to");
        }
        let mut splits = Vec::new();
        if !is_transfer {
            for split in self
                .splits
                .iter()
                .filter(|split| !split.amount.trim().is_empty())
            {
                // Any sign and zero are allowed, as in Actual: only the sum must match.
                let value = parse(&split.amount).map_err(|_| "A split amount is not an amount")?;
                splits.push(SplitInput {
                    category_id: none_if_empty(&split.category_id),
                    amount: self.flow.sign() * value,
                    notes: String::new(),
                });
            }
            let parts: Vec<i64> = splits.iter().map(|split| split.amount).collect();
            if self.is_split() && (splits.len() < 2 || !is_balanced(self.amount(), &parts)) {
                return Err("The split does not add up");
            }
        }
        Ok(TransactionInput {
            date,
            account_id,
            payee_name: if is_transfer {
                String::new()
            } else {
                self.payee.trim().to_owned()
            },
            category_id: if !splits.is_empty() {
                None
            } else if is_transfer {
                // An edited transfer keeps the category it has: one that leaves the budget
                // is spending, and the server drops it from any other.
                self.id
                    .as_ref()
                    .and_then(|_| none_if_empty(&self.category_id))
            } else {
                none_if_empty(&self.category_id)
            },
            amount: self.amount(),
            notes: self.notes.trim().to_owned(),
            cleared: self.cleared,
            transfer_account_id: is_transfer.then(|| self.to_account_id.clone()),
            splits,
        })
    }
}
