use std::collections::HashSet;

use fgbudget_proposals::Basis;
use fgbudget_wire::{
    BulkSkipReason, ProposalActionData, ProposalPreviewData, ProposalRowData, TransactionData,
};
use fgbudget_wire_meta::ApiError;

use super::super::data::json;

/// The rows a stored preview keeps; the rest are counted.
const MAX_ROWS: usize = 200;

/// A preview with the digest of everything it rests on.
pub(crate) struct Preview {
    pub data: ProposalPreviewData,
    pub basis: String,
}

/// A row about a transaction: what a person knows it by.
pub(super) fn transaction_row(shown: &TransactionData) -> ProposalRowData {
    ProposalRowData {
        id: shown.id.clone(),
        label: shown.payee_name.clone(),
        date: Some(shown.date.clone()),
        account: Some(shown.account_name.clone()),
        amount: Some(shown.amount),
        ..ProposalRowData::default()
    }
}

/// A row about anything else, known by its name.
pub(super) fn named_row(id: &str, label: &str) -> ProposalRowData {
    ProposalRowData {
        id: id.to_owned(),
        label: label.to_owned(),
        ..ProposalRowData::default()
    }
}

/// The rows of a preview as they are found, in the action's order.
#[derive(Default)]
pub(super) struct Rows(Vec<ProposalRowData>);

impl Rows {
    /// A change of one field, in words.
    pub fn change(
        &mut self,
        mut row: ProposalRowData,
        field: &str,
        change: (Option<String>, Option<String>),
    ) {
        row.field = field.to_owned();
        (row.before, row.after) = change;
        self.0.push(row);
    }

    /// A change of a field that is money.
    pub fn amount(&mut self, mut row: ProposalRowData, field: &str, (before, after): (i64, i64)) {
        row.field = field.to_owned();
        (row.before_amount, row.after_amount) = (Some(before), Some(after));
        self.0.push(row);
    }

    pub fn skip(&mut self, mut row: ProposalRowData, reason: BulkSkipReason) {
        row.skipped = Some(reason);
        self.0.push(row);
    }

    /// How many things the rows change: several fields of one thing count once.
    pub fn affected(&self) -> u32 {
        let changed = self.0.iter().filter(|row| row.skipped.is_none());
        let ids: HashSet<&str> = changed.map(|row| row.id.as_str()).collect();
        u32::try_from(ids.len()).unwrap_or(u32::MAX)
    }

    /// The preview and its basis. An action that would change nothing is refused: there
    /// is nothing for a person to approve.
    pub fn finish(self, action: &ProposalActionData, summary: String) -> Result<Preview, ApiError> {
        let affected = self.affected();
        if affected == 0 {
            return Err(ApiError::conflict(
                "This would change nothing in the budget",
            ));
        }
        let skipped = self.0.iter().filter(|row| row.skipped.is_some()).count();
        let mut basis = Basis::new();
        basis.add(&json(action)?);
        basis.add(&summary);
        for row in &self.0 {
            basis.add(&json(row)?);
        }
        let more = self.0.len().saturating_sub(MAX_ROWS);
        let mut rows = self.0;
        rows.truncate(MAX_ROWS);
        Ok(Preview {
            data: ProposalPreviewData {
                summary,
                affected,
                skipped: u32::try_from(skipped).unwrap_or(u32::MAX),
                rows,
                more: u32::try_from(more).unwrap_or(u32::MAX),
            },
            basis: basis.finish(),
        })
    }
}
