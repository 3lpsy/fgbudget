use super::{Backend, Outcome};
use crate::{BulkAction, BulkInput, CategoryMove, CategoryPatch, MonthCategoryPatch, ProposalUndo};

/// Takes an applied proposal back: the one ordinary call its `undo` stands for.
pub async fn take_back(backend: &dyn Backend, undo: ProposalUndo) -> Outcome {
    match undo {
        ProposalUndo::RestoreTransactions { rows } => {
            let input = BulkInput {
                ids: Vec::new(),
                filter: None,
                action: BulkAction::Restore { rows },
            };
            backend.bulk_transactions(input).await.map(drop)
        }
        ProposalUndo::SplitApart { transaction_id } => {
            backend.split_apart(&transaction_id).await.map(drop)
        }
        ProposalUndo::DeleteTransaction { transaction_id } => {
            backend.delete_transaction(&transaction_id).await
        }
        ProposalUndo::DeleteRule { rule_id } => backend.delete_rule(&rule_id).await,
        ProposalUndo::RestoreRule { rule_id, rule } => backend.update_rule(&rule_id, rule).await,
        ProposalUndo::CreateRule { rule } => backend.create_rule(rule).await.map(drop),
        ProposalUndo::DeleteCategory { category_id } => {
            backend.delete_category(&category_id, None).await
        }
        ProposalUndo::RenameCategory { category_id, name } => {
            let patch = CategoryPatch {
                name: Some(name),
                hidden: None,
            };
            backend.update_category(&category_id, patch).await
        }
        ProposalUndo::MoveCategory {
            category_id,
            group_id,
            before_id,
        } => {
            let to = CategoryMove {
                group_id,
                before_id,
            };
            backend.move_category(&category_id, to).await
        }
        ProposalUndo::SetBudgeted {
            month,
            category_id,
            budgeted,
        } => {
            let patch = MonthCategoryPatch {
                budgeted: Some(budgeted),
                carryover: None,
            };
            backend
                .update_month_category(month, &category_id, patch)
                .await
        }
    }
}
