use fgbudget_actual_orm::transaction;

/// One transaction row as the transfer rules read it: a plain transaction or a part.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Leg {
    pub id: String,
    pub account: String,
    pub amount: i64,
    pub date: i64,
    pub payee: Option<String>,
    pub notes: Option<String>,
    pub schedule: Option<String>,
    pub transfer_id: Option<String>,
}

impl Leg {
    pub fn of(row: &transaction::Model) -> Self {
        Self {
            id: row.id.clone(),
            account: row.acct.clone().unwrap_or_default(),
            amount: row.amount.unwrap_or_default(),
            date: row.date.unwrap_or_default(),
            payee: row.description.clone(),
            notes: row.notes.clone(),
            schedule: row.schedule.clone(),
            transfer_id: row.transferred_id.clone(),
        }
    }
}
