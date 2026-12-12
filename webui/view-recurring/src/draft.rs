use fgbudget_webui_model::{
    Date, Id, RecurringCadence, RecurringInput, RecurringItem, RecurringPatch, RecurringSuggestion,
};
use fgbudget_webui_money::{parse, plain};

/// What the add and edit sheets hold, as typed. Amounts are typed without a sign; `sign`
/// gives them the one the item has, a payment unless it came in as money received.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Draft {
    pub name: String,
    pub payee_id: String,
    pub account_id: String,
    pub category_id: String,
    pub cadence: RecurringCadence,
    /// A bill whose amount moves between two ends.
    pub varies: bool,
    pub amount: String,
    pub low: String,
    pub high: String,
    /// The first day when adding, the next due date when editing.
    pub date: String,
    pub set_aside: bool,
    pub sign: i64,
}

/// What a draft's amounts say: one, or a range from the lower end to the higher.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Amounts {
    One(i64),
    Range(i64, i64),
}

fn sign_of(minor: i64) -> i64 {
    if minor > 0 { 1 } else { -1 }
}

/// A range's two ends as typed, the one nearer zero first.
fn ends(low: i64, high: i64) -> (String, String) {
    let (near, far) = if low.unsigned_abs() <= high.unsigned_abs() {
        (low, high)
    } else {
        (high, low)
    };
    (plain(near.abs()), plain(far.abs()))
}

fn chosen(text: &str) -> Option<String> {
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

impl Draft {
    pub fn blank(today: Date) -> Self {
        Self {
            name: String::new(),
            payee_id: String::new(),
            account_id: String::new(),
            category_id: String::new(),
            cadence: RecurringCadence::Monthly,
            varies: false,
            amount: String::new(),
            low: String::new(),
            high: String::new(),
            date: today.to_string(),
            set_aside: false,
            sign: -1,
        }
    }

    /// A suggestion as a new item, so a person can adjust it before confirming.
    pub fn of_suggestion(found: &RecurringSuggestion) -> Self {
        let (low, high) = ends(found.amount_low, found.amount_high);
        Self {
            name: found.payee.clone().unwrap_or_default(),
            payee_id: found.payee_id.clone(),
            account_id: found.account_id.clone(),
            category_id: String::new(),
            cadence: found.cadence,
            varies: found.amount_low != found.amount_high,
            amount: plain(found.amount.abs()),
            low,
            high,
            date: found.next_due.to_string(),
            set_aside: false,
            sign: sign_of(found.amount),
        }
    }

    pub fn of_item(item: &RecurringItem) -> Self {
        let (low, high) = ends(item.amount_low, item.amount_high);
        Self {
            name: item.name.clone(),
            payee_id: item.payee_id.clone().unwrap_or_default(),
            account_id: item.account_id.clone().unwrap_or_default(),
            category_id: item.category_id.clone().unwrap_or_default(),
            cadence: item.cadence,
            varies: item.is_range(),
            amount: plain(item.amount.abs()),
            low,
            high,
            date: item
                .next_due
                .map(|date| date.to_string())
                .unwrap_or_default(),
            set_aside: item.set_aside,
            sign: sign_of(item.amount),
        }
    }

    /// Turns the range on or off. Turned on, an empty end starts from the one amount.
    pub fn set_varies(&mut self, varies: bool) {
        if varies && self.low.trim().is_empty() {
            self.low = self.amount.clone();
        }
        if varies && self.high.trim().is_empty() {
            self.high = self.amount.clone();
        }
        self.varies = varies;
    }

    /// What was typed as signed minor units, or why it cannot be used.
    pub fn amounts(&self) -> Result<Amounts, String> {
        let typed = |text: &str| -> Result<i64, String> {
            let minor = parse(text).map_err(|error| error.message().to_owned())?;
            if minor == 0 {
                return Err("An amount cannot be zero".to_owned());
            }
            Ok(minor.abs() * self.sign)
        };
        if !self.varies {
            return typed(&self.amount).map(Amounts::One);
        }
        let (one, other) = (typed(&self.low)?, typed(&self.high)?);
        if one == other {
            return Err("A range needs two different ends".to_owned());
        }
        Ok(Amounts::Range(one.min(other), one.max(other)))
    }

    fn day(&self) -> Result<Date, String> {
        self.date
            .trim()
            .parse()
            .map_err(|_| "Choose a date".to_owned())
    }

    /// A new item. From a suggestion its transactions are linked and it is confirmed.
    pub fn input(&self, suggestion_id: Option<Id>) -> Result<RecurringInput, String> {
        if chosen(&self.payee_id).is_none() {
            return Err("Choose a payee".to_owned());
        }
        let (amount, amount_low, amount_high) = match self.amounts()? {
            Amounts::One(one) => (Some(one), None, None),
            Amounts::Range(low, high) => (None, Some(low), Some(high)),
        };
        Ok(RecurringInput {
            name: chosen(&self.name),
            transaction_id: None,
            suggestion_id,
            payee_id: chosen(&self.payee_id),
            account_id: chosen(&self.account_id),
            category_id: chosen(&self.category_id),
            cadence: Some(self.cadence),
            amount,
            amount_low,
            amount_high,
            start: Some(self.day()?),
            set_aside: Some(self.set_aside),
            any_date: None,
        })
    }

    /// Only what differs from `item`. An empty name or category clears it.
    pub fn patch(&self, item: &RecurringItem) -> Result<RecurringPatch, String> {
        let name = self.name.trim();
        if name.is_empty() && item.payee_id.is_none() {
            return Err("Give it a name".to_owned());
        }
        let mut patch = RecurringPatch::default();
        if name != item.name {
            patch.name = Some(name.to_owned());
        }
        if self.category_id.as_str() != item.category_id.as_deref().unwrap_or_default() {
            patch.category_id = Some(self.category_id.clone());
        }
        if self.cadence != item.cadence {
            patch.cadence = Some(self.cadence);
        }
        match self.amounts()? {
            Amounts::One(one) if item.is_range() || one != item.amount => patch.amount = Some(one),
            Amounts::Range(low, high)
                if low != item.amount_low || high != item.amount_high || !item.is_range() =>
            {
                patch.amount_low = Some(low);
                patch.amount_high = Some(high);
            }
            _ => {}
        }
        // An ended item may have no next date; left blank, it keeps none.
        if !(self.date.trim().is_empty() && item.next_due.is_none()) {
            let day = self.day()?;
            if Some(day) != item.next_due {
                patch.next_due = Some(day);
            }
        }
        if self.set_aside != item.set_aside {
            patch.set_aside = Some(self.set_aside);
        }
        Ok(patch)
    }
}
