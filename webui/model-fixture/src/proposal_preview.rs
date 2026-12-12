//! What a new proposal would change, as the pretend server words it: one row per change.
use crate::state::{Outcome, State};
use fgbudget_webui_model::{BackendError, ProposalAction, ProposalPreview, ProposalRow};

fn named(
    id: &str,
    label: &str,
    field: &str,
    change: (Option<String>, Option<String>),
) -> ProposalRow {
    ProposalRow {
        id: id.to_owned(),
        label: label.to_owned(),
        field: field.to_owned(),
        before: change.0,
        after: change.1,
        ..ProposalRow::default()
    }
}

fn one(summary: impl Into<String>, row: ProposalRow) -> (String, Vec<ProposalRow>) {
    (summary.into(), vec![row])
}

impl State {
    fn category_rows(
        &self,
        ids: &[String],
        category_id: Option<&str>,
    ) -> Outcome<Vec<ProposalRow>> {
        let wanted = match category_id {
            Some(id) => Some(self.category_name(id).ok_or(BackendError::NotFound)?),
            None => None,
        };
        let rows = ids.iter().map(|id| {
            let Some(shown) = self.transaction_by_id(id) else {
                return ProposalRow {
                    id: id.clone(),
                    skipped: Some("not_found".to_owned()),
                    ..ProposalRow::default()
                };
            };
            let skipped = if shown.reconciled {
                Some("reconciled")
            } else if shown.is_transfer() {
                Some("transfer")
            } else if shown.is_split() {
                Some("split")
            } else {
                None
            };
            ProposalRow {
                id: shown.id,
                label: shown.payee_name,
                date: Some(shown.date.to_string()),
                account: Some(shown.account_name),
                amount: Some(shown.amount),
                field: if skipped.is_some() { "" } else { "Category" }.to_owned(),
                before: shown.category_name.filter(|_| skipped.is_none()),
                after: wanted.clone().filter(|_| skipped.is_none()),
                skipped: skipped.map(str::to_owned),
                ..ProposalRow::default()
            }
        });
        Ok(rows.collect())
    }

    /// The preview of `action` now. An action that names nothing here, or would change
    /// nothing, is refused as the server refuses it.
    pub fn preview_proposed(&self, action: &ProposalAction) -> Outcome<ProposalPreview> {
        use ProposalAction as Action;
        let name_of = |id: &str| self.category_name(id).ok_or(BackendError::NotFound);
        let (summary, rows) = match action {
            Action::BudgetChange { .. } => {
                return Err(BackendError::invalid(
                    "This change uses the server budget handlers",
                ));
            }
            Action::SetCategory {
                transaction_ids,
                category_id,
            } => {
                let rows = self.category_rows(transaction_ids, category_id.as_deref())?;
                let count = rows.iter().filter(|row| row.skipped.is_none()).count();
                let wanted = category_id.as_deref().map(name_of).transpose()?;
                let summary = match wanted {
                    Some(name) => format!("Set category to {name} on {count} transactions"),
                    None => format!("Remove the category from {count} transactions"),
                };
                (summary, rows)
            }
            Action::RenameCategory { category_id, name } => {
                let old = name_of(category_id)?;
                let change = (Some(old.clone()), Some(name.trim().to_owned()));
                one(
                    "Rename a category",
                    named(category_id, &old, "Name", change),
                )
            }
            Action::SetBudgeted {
                month,
                category_id,
                budgeted,
            } => {
                let label = name_of(category_id)?;
                let cell = self
                    .budgets
                    .iter()
                    .find(|cell| cell.month == *month && cell.category_id == *category_id);
                let row = ProposalRow {
                    date: Some(month.to_string()),
                    before_amount: Some(cell.map_or(0, |cell| cell.amount)),
                    after_amount: Some(*budgeted),
                    ..named(category_id, &label, "Budgeted", (None, None))
                };
                one(
                    format!("Change what {label} is budgeted in {}", month.title()),
                    row,
                )
            }
            Action::CreateCategory { name, .. } => {
                let row = named(
                    "",
                    name.trim(),
                    "New category",
                    (None, Some("Added".into())),
                );
                one("Add a category", row)
            }
            // The fixture words the rest by their kind: nothing in the UI proposes them.
            other => {
                let kind = other.kind().replace('_', " ");
                let row = named("", &kind, "Change", (None, Some("Proposed".into())));
                one(format!("Proposed: {kind}"), row)
            }
        };
        let count = |is_skipped: bool| {
            let rows = rows
                .iter()
                .filter(|row| row.skipped.is_some() == is_skipped);
            u32::try_from(rows.count()).unwrap_or(u32::MAX)
        };
        let (affected, skipped) = (count(false), count(true));
        if affected == 0 {
            return Err(BackendError::Conflict(
                "This would change nothing in the budget".into(),
            ));
        }
        Ok(ProposalPreview {
            summary,
            affected,
            skipped,
            rows,
            more: 0,
        })
    }
}
