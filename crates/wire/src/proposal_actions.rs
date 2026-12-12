use serde::{Deserialize, Deserializer, Serialize};
use validator::{Validate, ValidationErrors};

use crate::validate::{invalid, validate_id, validate_ids, validate_name};
use crate::{BULK_HARD_MAX, RuleStoreData, TransactionStoreData};

/// The most inbox items one proposal accepts, as `POST /inbox/accept` takes them.
const MAX_ACCEPTED: usize = 200;

// A field that must be sent, and may be sent as null.
fn nullable<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer)
}

/// What a proposal would do once approved: the body of a write the API already has, tagged
/// by `type`. The server applies it through that write's own handler.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum ProposalActionData {
    BudgetChange {
        change: crate::BudgetChangeData,
    },
    /// `POST /transactions/bulk` with `set_category`; null takes the category off.
    SetCategory {
        transaction_ids: Vec<String>,
        #[serde(deserialize_with = "nullable")]
        category_id: Option<String>,
    },
    CreateRule {
        rule: RuleStoreData,
    },
    UpdateRule {
        rule_id: String,
        rule: RuleStoreData,
    },
    DeleteRule {
        rule_id: String,
    },
    CreateCategory {
        group_id: String,
        name: String,
    },
    RenameCategory {
        category_id: String,
        name: String,
    },
    /// Into `group_id`, before `before_id` or last.
    MoveCategory {
        category_id: String,
        group_id: String,
        #[serde(default)]
        before_id: Option<String>,
    },
    /// `month` is `YYYY-MM`; `budgeted` is minor units.
    SetBudgeted {
        month: String,
        category_id: String,
        budgeted: i64,
    },
    /// Merges `other_id` into `transaction_id`, which keeps its id.
    MergeTransactions {
        transaction_id: String,
        other_id: String,
    },
    LinkTransfer {
        transaction_id: String,
        other_id: String,
    },
    /// Takes the sure suggestion of each named inbox item.
    AcceptInbox {
        item_ids: Vec<String>,
    },
    CreateTransaction {
        transaction: TransactionStoreData,
    },
}

impl ProposalActionData {
    /// The action's `type`, as it is stored and filtered by.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::BudgetChange { change } => change.kind(),
            Self::SetCategory { .. } => "set_category",
            Self::CreateRule { .. } => "create_rule",
            Self::UpdateRule { .. } => "update_rule",
            Self::DeleteRule { .. } => "delete_rule",
            Self::CreateCategory { .. } => "create_category",
            Self::RenameCategory { .. } => "rename_category",
            Self::MoveCategory { .. } => "move_category",
            Self::SetBudgeted { .. } => "set_budgeted",
            Self::MergeTransactions { .. } => "merge_transactions",
            Self::LinkTransfer { .. } => "link_transfer",
            Self::AcceptInbox { .. } => "accept_inbox",
            Self::CreateTransaction { .. } => "create_transaction",
        }
    }
}

fn check(errors: &mut ValidationErrors, field: &'static str, id: &str) {
    if let Err(error) = validate_id(id) {
        errors.add(field, error);
    }
}

fn check_many(errors: &mut ValidationErrors, field: &'static str, ids: &[String], max: usize) {
    if ids.is_empty() || ids.len() > max {
        errors.add(
            field,
            invalid("Name at least one, and not too many at a time"),
        );
    }
    if let Err(error) = validate_ids(ids) {
        errors.add(field, error);
    }
}

fn check_name(errors: &mut ValidationErrors, name: &str) {
    if let Err(error) = validate_name(name) {
        errors.add("name", error);
    }
}

impl Validate for ProposalActionData {
    fn validate(&self) -> Result<(), ValidationErrors> {
        let mut errors = ValidationErrors::new();
        match self {
            Self::BudgetChange { change } => change.validate()?,
            Self::SetCategory {
                transaction_ids,
                category_id,
            } => {
                check_many(
                    &mut errors,
                    "transaction_ids",
                    transaction_ids,
                    BULK_HARD_MAX,
                );
                if let Some(id) = category_id {
                    check(&mut errors, "category_id", id);
                }
            }
            Self::CreateRule { rule } => rule.validate()?,
            Self::UpdateRule { rule_id, rule } => {
                rule.validate()?;
                check(&mut errors, "rule_id", rule_id);
            }
            Self::DeleteRule { rule_id } => check(&mut errors, "rule_id", rule_id),
            Self::CreateCategory { group_id, name } => {
                check(&mut errors, "group_id", group_id);
                check_name(&mut errors, name);
            }
            Self::RenameCategory { category_id, name } => {
                check(&mut errors, "category_id", category_id);
                check_name(&mut errors, name);
            }
            Self::MoveCategory {
                category_id,
                group_id,
                before_id,
            } => {
                check(&mut errors, "category_id", category_id);
                check(&mut errors, "group_id", group_id);
                if let Some(id) = before_id {
                    check(&mut errors, "before_id", id);
                }
            }
            Self::SetBudgeted {
                category_id,
                budgeted,
                ..
            } => {
                check(&mut errors, "category_id", category_id);
                if *budgeted < 0 {
                    errors.add("budgeted", invalid("A budgeted amount is zero or more"));
                }
            }
            Self::MergeTransactions {
                transaction_id,
                other_id,
            }
            | Self::LinkTransfer {
                transaction_id,
                other_id,
            } => {
                check(&mut errors, "transaction_id", transaction_id);
                check(&mut errors, "other_id", other_id);
            }
            Self::AcceptInbox { item_ids } => {
                check_many(&mut errors, "item_ids", item_ids, MAX_ACCEPTED);
            }
            Self::CreateTransaction { transaction } => transaction.validate()?,
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}
