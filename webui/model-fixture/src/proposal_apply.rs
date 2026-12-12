//! Applying a proposal: the same change the write it stands for makes, and what takes it back.
use crate::state::{Outcome, State};
use fgbudget_webui_model::{
    BackendError, BulkAction, BulkInput, CategoryInput, CategoryMove, CategoryPatch,
    MonthCategoryPatch, ProposalAction, ProposalUndo,
};

impl State {
    /// The category after `id` in its group: where a move back puts it before.
    fn category_follower(&self, id: &str, group_id: &str) -> Option<String> {
        let mut members = self
            .categories
            .iter()
            .filter(|row| row.group_id == group_id)
            .skip_while(|row| row.id != id);
        members.nth(1).map(|next| next.id.clone())
    }

    pub fn apply_proposed(&mut self, action: ProposalAction) -> Outcome<Option<ProposalUndo>> {
        use ProposalAction as Action;
        use ProposalUndo as Undo;
        Ok(match action {
            Action::BudgetChange { .. } => {
                return Err(BackendError::invalid(
                    "This change uses the server budget handlers",
                ));
            }
            Action::SetCategory {
                transaction_ids,
                category_id,
            } => {
                let input = BulkInput {
                    ids: transaction_ids,
                    filter: None,
                    action: BulkAction::SetCategory { category_id },
                };
                let rows = self.bulk_transactions(input)?.previous;
                Some(Undo::RestoreTransactions { rows })
            }
            Action::CreateRule { rule } => {
                let rule_id = self.create_rule(rule)?.id;
                Some(Undo::DeleteRule { rule_id })
            }
            Action::UpdateRule { rule_id, rule } => {
                let old = self.rules.iter().find(|row| row.id == rule_id);
                let old = old.ok_or(BackendError::NotFound)?.rule.clone();
                self.update_rule(&rule_id, rule)?;
                Some(Undo::RestoreRule { rule_id, rule: old })
            }
            Action::DeleteRule { rule_id } => {
                let old = self.rules.iter().find(|row| row.id == rule_id);
                let rule = old.ok_or(BackendError::NotFound)?.rule.clone();
                self.delete_rule(&rule_id)?;
                Some(Undo::CreateRule { rule })
            }
            Action::CreateCategory { group_id, name } => {
                let category_id = self.create_category(CategoryInput { group_id, name })?.id;
                Some(Undo::DeleteCategory { category_id })
            }
            Action::RenameCategory { category_id, name } => {
                let old = self.category_name(&category_id);
                let old = old.ok_or(BackendError::NotFound)?;
                let patch = CategoryPatch {
                    name: Some(name),
                    hidden: None,
                };
                self.update_category(&category_id, patch)?;
                Some(Undo::RenameCategory {
                    category_id,
                    name: old,
                })
            }
            Action::MoveCategory {
                category_id,
                group_id,
                before_id,
            } => {
                let row = self.categories.iter().find(|row| row.id == category_id);
                let from = row.ok_or(BackendError::NotFound)?.group_id.clone();
                let follower = self.category_follower(&category_id, &from);
                let to = CategoryMove {
                    group_id,
                    before_id,
                };
                self.move_category(&category_id, &to)?;
                Some(Undo::MoveCategory {
                    category_id,
                    group_id: from,
                    before_id: follower,
                })
            }
            Action::SetBudgeted {
                month,
                category_id,
                budgeted,
            } => {
                let cell = self
                    .budgets
                    .iter()
                    .find(|cell| cell.month == month && cell.category_id == category_id);
                let before = cell.map_or(0, |cell| cell.amount);
                let patch = MonthCategoryPatch {
                    budgeted: Some(budgeted),
                    carryover: None,
                };
                self.update_month_category(month, &category_id, patch)?;
                Some(Undo::SetBudgeted {
                    month,
                    category_id,
                    budgeted: before,
                })
            }
            Action::MergeTransactions {
                transaction_id,
                other_id,
            } => {
                let transaction_id = self.merge_transactions(&transaction_id, &other_id)?.id;
                Some(Undo::SplitApart { transaction_id })
            }
            Action::LinkTransfer {
                transaction_id,
                other_id,
            } => {
                self.link_transfer(&transaction_id, &other_id)?;
                Some(Undo::SplitApart { transaction_id })
            }
            // Nothing takes a batch of accepted suggestions back as one call.
            Action::AcceptInbox { item_ids } => {
                self.accept_suggestions(&item_ids);
                None
            }
            Action::CreateTransaction { transaction } => {
                let transaction_id = self.create_transaction(transaction)?.id;
                Some(Undo::DeleteTransaction { transaction_id })
            }
        })
    }
}
