//! Changing a recurring item: only the fields given, and nothing when one is refused.
use crate::recurring_writes::{check_name, range_of};
use crate::state::{Outcome, State};
use fgbudget_webui_model::{
    BackendError, RecurringCadence, RecurringDetail, RecurringPatch, RecurringStatus,
};

const CLIENT_DATES: &str =
    "This item's dates were set in an Actual client; choose how often it recurs";

impl State {
    /// A new cadence or next date starts the recurrence again from that date. An empty name
    /// or category clears it.
    pub fn update_recurring(
        &mut self,
        id: &str,
        patch: RecurringPatch,
    ) -> Outcome<RecurringDetail> {
        check_name(patch.name.as_deref())?;
        if patch.cadence == Some(RecurringCadence::Other) {
            return Err(BackendError::invalid("Choose how often it recurs"));
        }
        if patch.status == Some(RecurringStatus::Ended) {
            return Err(BackendError::invalid(
                "An item is active, paused or cancelled",
            ));
        }
        let range = range_of(patch.amount, patch.amount_low, patch.amount_high)?;
        let at = self.recurring.iter().position(|row| row.id == id);
        let at = at.ok_or(BackendError::NotFound)?;
        let category = patch.category_id.as_deref().filter(|id| !id.is_empty());
        self.ensure_known(
            patch.payee_id.as_deref(),
            patch.account_id.as_deref().filter(|v| !v.is_empty()),
            category,
        )?;
        let name = patch.name.as_deref().map(str::trim);
        self.ensure_free_schedule_name(name.filter(|name| !name.is_empty()), id)?;
        let row = &self.recurring[at];
        let retimed = if patch.cadence.is_some() || patch.next_due.is_some() {
            let cadence = patch.cadence.unwrap_or(row.cadence);
            let anchor = patch.next_due.or(row.next_due);
            let anchor = anchor.filter(|_| cadence != RecurringCadence::Other);
            let anchor = anchor.ok_or_else(|| BackendError::Conflict(CLIENT_DATES.to_owned()))?;
            Some((cadence, anchor))
        } else {
            None
        };
        let row = &mut self.recurring[at];
        if let Some(payee) = patch.payee_id {
            row.payee_id = Some(payee);
        }
        if let Some(account) = patch.account_id {
            row.account_id = Some(account).filter(|v| !v.is_empty());
        }
        if let Some((low, high)) = range {
            (row.low, row.high) = (low, high);
        }
        if let Some((cadence, anchor)) = retimed {
            (row.cadence, row.anchor, row.next_due) = (cadence, anchor, Some(anchor));
        }
        if let Some(name) = name {
            row.name = Some(name.to_owned()).filter(|name| !name.is_empty());
        }
        if patch.category_id.is_some() {
            row.category_id = category.map(str::to_owned);
        }
        if let Some(any_date) = patch.any_date {
            row.any_date = any_date;
        }
        if let Some(set_aside) = patch.set_aside {
            row.set_aside = set_aside;
        }
        if let Some(status) = patch.status {
            row.status = status;
        }
        self.recurring_detail(id)
    }
}
