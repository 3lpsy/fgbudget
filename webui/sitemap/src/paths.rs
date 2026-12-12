pub const BUDGET: &str = "/";
pub const TRANSACTIONS: &str = "/transactions";
pub const INBOX: &str = "/inbox";
pub const ACCOUNTS: &str = "/accounts";
pub const RECURRING: &str = "/recurring";
pub const MAIL: &str = "/mail";
pub const MAIL_RULES: &str = "/mail/rules";
pub const REFERENCE: &str = "/reference";
pub const ASSISTANT: &str = "/assistant";
/// The inbox with the proposals that wait for a person shown.
pub const PROPOSALS: &str = "/inbox?show=proposals";
pub const CATEGORIES: &str = "/categories";
pub const REPORTS: &str = "/reports";
pub const RULES: &str = "/rules";
pub const PAYEES: &str = "/payees";
pub const NOTIFICATIONS: &str = "/notifications";
pub const LOGS: &str = "/logs";
pub const SETTINGS: &str = "/settings";
/// What features did to the budget, for its admins.
pub const ACTIVITY: &str = "/settings/activity";
pub const MORE: &str = "/more";

/// One account's transactions.
pub fn account(id: &str) -> String {
    format!("{ACCOUNTS}/{id}")
}

/// One recurring item: its figures, price changes and linked charges.
pub fn recurring(id: &str) -> String {
    format!("{RECURRING}/{id}")
}

/// One received message: what was read of it and what became of it.
pub fn mail(id: &str) -> String {
    format!("{MAIL}/{id}")
}

/// One reference document: its text, what a job reads of it and the jobs run over it.
pub fn reference(id: &str) -> String {
    format!("{REFERENCE}/{id}")
}

/// One reference job: what it tied and the proposals it filed.
pub fn reference_job(id: &str) -> String {
    format!("{REFERENCE}/jobs/{id}")
}

/// One category: its figures, history and transactions.
pub fn category(id: &str) -> String {
    format!("{CATEGORIES}/{id}")
}

/// One category group: its month, its categories and their transactions.
pub fn category_group(id: &str) -> String {
    format!("{CATEGORIES}/groups/{id}")
}

/// What `needs` says in the transactions address for the rows without a category.
pub const NEEDS_CATEGORY: &str = "category";

/// The transactions list, narrowed to the rows that need a category in the months `from`
/// through `to`, `YYYY-MM` each: what the Uncategorized pseudo category adds up.
pub fn transactions_unfiled(from: &str, to: &str) -> String {
    format!("{TRANSACTIONS}?needs={NEEDS_CATEGORY}&from={from}&to={to}")
}

/// The transactions list, narrowed to one category.
pub fn transactions_in(category_id: &str) -> String {
    format!("{TRANSACTIONS}?category={category_id}")
}
