use fgbudget_webui_model::{Date, MailMessage, MailPatch};
use fgbudget_webui_money::{parse, plain};

/// A message's corrections as typed. The amount is typed without a sign; `is_money_in` says
/// it is a refund or a payment received, not a purchase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EditDraft {
    pub merchant: String,
    pub amount: String,
    pub is_money_in: bool,
    pub date: String,
    pub order_number: String,
    pub payee_id: String,
    pub category_id: String,
    pub account_id: String,
}

/// The text as sent when it differs from what the message holds; an empty text clears it.
fn changed(typed: &str, held: Option<&str>) -> Option<String> {
    let typed = typed.trim();
    (typed != held.unwrap_or_default()).then(|| typed.to_owned())
}

impl EditDraft {
    pub fn of_message(message: &MailMessage) -> Self {
        Self {
            merchant: message.merchant.clone().unwrap_or_default(),
            amount: message
                .amount
                .map(|minor| plain(minor.abs()))
                .unwrap_or_default(),
            is_money_in: message.amount.is_some_and(|minor| minor > 0),
            date: message
                .date
                .map(|date| date.to_string())
                .unwrap_or_default(),
            order_number: message.order_number.clone().unwrap_or_default(),
            payee_id: message.payee_id.clone().unwrap_or_default(),
            category_id: message.category_id.clone().unwrap_or_default(),
            account_id: message.account_id.clone().unwrap_or_default(),
        }
    }

    /// The signed amount, nothing while the field is empty, or why it is not one.
    fn signed(&self) -> Result<Option<i64>, &'static str> {
        if self.amount.trim().is_empty() {
            return Ok(None);
        }
        let minor = parse(&self.amount).map_err(|why| why.message())?.abs();
        match minor {
            0 => Err("An amount is not zero"),
            _ if self.is_money_in => Ok(Some(minor)),
            _ => Ok(Some(-minor)),
        }
    }

    /// Only what changed. An amount cannot be taken away, only corrected.
    pub fn patch(&self, message: &MailMessage) -> Result<MailPatch, &'static str> {
        let amount = self.signed()?;
        if amount.is_none() && message.amount.is_some() {
            return Err("Enter the amount");
        }
        let date = self.date.trim();
        if !date.is_empty() && date.parse::<Date>().is_err() {
            return Err("A day is written YYYY-MM-DD");
        }
        let held_date = message.date.map(|day| day.to_string());
        Ok(MailPatch {
            merchant: changed(&self.merchant, message.merchant.as_deref()),
            amount: amount.filter(|minor| Some(*minor) != message.amount),
            date: changed(date, held_date.as_deref()),
            order_number: changed(&self.order_number, message.order_number.as_deref()),
            payee_id: changed(&self.payee_id, message.payee_id.as_deref()),
            category_id: changed(&self.category_id, message.category_id.as_deref()),
            account_id: changed(&self.account_id, message.account_id.as_deref()),
        })
    }
}
