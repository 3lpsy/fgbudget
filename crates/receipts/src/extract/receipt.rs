use chrono::NaiveDate;

/// A receipt as matching weighs it. Amounts are integer minor units of `currency`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Receipt {
    pub merchant: String,
    pub purchased_on: Option<NaiveDate>,
    /// ISO 4217, upper case.
    pub currency: String,
    pub total_minor: i64,
    pub tax_minor: Option<i64>,
    pub tip_minor: Option<i64>,
    pub payment_last4: Option<String>,
    pub order_id: Option<String>,
    pub lines: Vec<ReceiptLine>,
}

/// One purchased line. A discount is a line with a negative amount.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceiptLine {
    pub text: String,
    pub quantity: Option<u32>,
    /// For the whole line, not per unit.
    pub amount_minor: i64,
}
