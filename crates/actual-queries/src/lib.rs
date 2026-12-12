//! Read-only queries over a budget database in Actual's schema: what fgbudget's UI, API and
//! worker show, computed as an Actual client computes it.

mod accounts;
mod budget;
mod categories;
mod date;
mod error;
mod payees;
mod raw;
mod rule_context;
mod schedules;
mod statement;
mod transactions;

pub use accounts::{
    Account, AccountActivity, AccountBalance, AccountRow, account_activity, account_balances,
    account_rows, accounts, categorized_transfers, cleared_balance, closing_balance,
    live_row_count, starting_balance_category, starting_balance_payee, unreconciled_cleared,
};
pub use budget::{
    BudgetRange, TRACKING_UNSUPPORTED, UncategorizedMonth, budget_input, budget_month,
    budget_months, budget_range, category_month_sums, ensure_envelope_budget, shift_month,
    uncategorized_month_sums,
};
pub use categories::{Category, CategoryGroup, category_groups};
pub use date::{Date, InvalidDate};
pub use error::QueryError;
/// A rule row as stored, as `rules` and `rule_page` answer it.
pub use fgbudget_actual_orm::rule::Model as StoredRule;
pub use payees::{
    Payee, PayeePage, PayeeRow, PayeeUse, payee_last_used, payee_names, payee_page, payee_usage,
    payees,
};
pub use raw::{preferences, rule_page, rules, schedules};
pub use rule_context::{ContextPayee, RuleContext, rule_context};
pub use schedules::{
    ChargeRow, MAX_CHARGE_HISTORY, SeriesNames, StoredSchedule, charge_history, linked_charges,
    schedule_charge_page, series_names, stored_schedule, stored_schedules,
};
pub use transactions::{
    AccountStanding, CategoryUsage, Cursor, ImportRow, InvalidCursor, MATCH_WINDOW_DAYS,
    MAX_HISTORY, MAX_PAGE, MAX_TOP_PAYEES, Page, PayeeTotal, RegisterOrder, RegisterPage,
    Transaction, TransactionFilter, TransactionPage, TransactionSummary, account_standing,
    by_imported_id, categorized_examples, category_top_payees, category_usage, entered_elsewhere,
    import_rows, is_transaction_id_used, match_candidates, payee_category_history, register_page,
    transaction, transaction_count, transaction_summary, transactions, transactions_by_ids,
    uncategorized_count, uncategorized_top_payees,
};

mod ignore_versions;
pub use ignore_versions::{
    are_transactions_live, has_external_transaction_links, transaction_versions,
};
