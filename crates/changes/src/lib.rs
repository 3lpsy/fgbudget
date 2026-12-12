//! Builders for the changes fgbudget makes to a budget: each validates its input, reads the
//! budget where upstream's client would, and returns the `sync_core::Change`s an Actual client
//! would send for the same action. Nothing here writes; the caller emits the result.

mod accounts;
mod base;
mod budget;
mod categories;
mod groups;
mod other;
mod payees;
mod sort;
mod stored;
mod transactions;

pub use accounts::{
    CloseTransfer, NewAccount, NewStartingBalance, add_starting_balance, close_account,
    create_account, delete_account, rename_account, reopen_account, set_account_on_budget,
};
pub use base::{ChangeError, Now, new_id};
pub use budget::{
    MoveSource, budget_from_available, cover_overspending, ensure_month_kept, hold_for_next_month,
    move_budget, reset_hold, set_budget_amount, set_carryover, set_hold,
};
pub use categories::{
    create_category, delete_category, move_category, rename_category, set_category_hidden,
};
pub use groups::{
    create_category_group, delete_category_group, move_category_group, rename_category_group,
    set_category_group_hidden,
};
pub use other::{
    NewSchedule, RuleRow, advance_schedules, attach_schedule, create_rule, create_schedule,
    delete_rule, delete_schedule, delete_schedules, link_schedule, link_schedules,
    reconcile_account, rename_schedule, set_budget_name, set_schedule_completed,
    set_schedule_conditions, set_schedule_next_date, unlink_schedules, update_rule,
};
pub use payees::{create_payee, delete_payee, merge_payees, rename_payee};
pub use stored::{
    StoredTransaction, put_transaction, stored_between, stored_on_days, stored_parts,
    stored_transaction,
};
pub use transactions::{
    Imported, NewPart, NewTransaction, SplitPart, TRANSACTION_SORT_INCREMENT, TransactionEdit,
    add_transactions, delete_transaction, edit_transaction, edit_transactions, ensure_values,
    set_imported, split_transaction, unsplit_transaction,
};
