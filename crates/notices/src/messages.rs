//! Every sentence a notice shows a person, in one place. The first sentence says what
//! happened and the rest what to do, in the words of the people who use the budget: no part
//! of the server is named, and a step only its operator can take says so.

const OPERATOR_LOG: &str = "For the person who runs the server: the server log says why.";
const OWN_HISTORY: &str = "Categories are still suggested from your own history. If this keeps \
                           coming back, the person who runs the server should check the model.";

pub const WORKER_PASS_FAILED: &str = "A routine background check of the budgets did not finish. \
                                      Nothing to do: it runs again by itself.";
pub const INBOX_REFRESH_FAILED: &str = "The inbox could not be brought up to date. It is tried \
                                        again by itself, and what is already in the inbox is \
                                        unaffected.";
pub const BANK_SYNC_FAILED: &str = "New transactions could not be fetched from a bank. It is \
                                    tried again by itself; if it keeps failing, reconnect the \
                                    bank in Accounts.";
pub const BANK_SEED_FAILED: &str = "The bank connection from the server's settings could not be \
                                    set up. Connect the bank yourself in Accounts.";
pub const LIVE_COPY_REBUILT: &str = "The server rebuilt its copy of this budget from its saved \
                                     history. Nothing to do.";
pub const RECORD_PRUNE_FAILED: &str = "Old answered inbox items could not be deleted. Nothing \
                                       to do: it is tried again tomorrow.";
pub const BACKUP_BUDGET_NOT_PACKED: &str = "A backup was saved without a ready-to-open copy of \
                                            this budget. Its data is in the backup all the \
                                            same, and the next backup tries again.";
pub const BANK_REQUEST_LIMIT: &str = "The bank was asked as often as it allows for today. \
                                      Nothing to do: syncing starts again by itself.";
pub const BANK_NEEDS_RECONNECT: &str = "A bank needs to be connected again. Reconnect it in \
                                        Accounts; nothing new is imported from it until then.";
pub const BANK_CONNECTION_FAILED: &str = "A bank connection stopped working. See which bank in \
                                          Accounts, then reconnect it.";
pub const BANK_REDIRECT_REFUSED: &str = "A bank connection was sent to an address it may not \
                                         use, and nothing was asked there. Connect the bank \
                                         again in Accounts with a new setup token, or ask the \
                                         person who runs the server to allow that address.";
pub const BANK_SETUP_TOKEN_REFUSED: &str = "The bank setup token in the server's settings was \
                                            refused. Connect the bank in Accounts with a new \
                                            setup token.";
pub const CATEGORIZER_OUT_OF_ROOM: &str = "The model that suggests categories ran out of room \
                                           before it answered. For the person who runs the \
                                           server: leave categorizer.thinking off, or raise \
                                           categorizer.max_tokens.";

/// The linked accounts a bank has stopped sending data for, by the bank's names for them.
pub fn bank_feed_behind(names: &[String]) -> String {
    let accounts = match names {
        [] => "an account".to_owned(),
        names => names.join(", "),
    };
    format!(
        "The bank's data for {accounts} has not been updated for days, so new transactions are \
         late. Nothing to do: they are imported once the data catches up, and nothing is \
         wrong with the budget."
    )
}

pub fn backup_failed() -> String {
    format!("A backup of the server's data could not be saved. {OPERATOR_LOG}")
}

pub fn declared_reconcile_failed() -> String {
    format!("The budget setup files on the server could not be applied. {OPERATOR_LOG}")
}

pub fn categorizer_silent() -> String {
    format!("The model that suggests categories is not answering. {OWN_HISTORY}")
}

pub fn categorizer_unusable() -> String {
    format!("The answers of the model that suggests categories could not be used. {OWN_HISTORY}")
}

/// How many rules the setup files break. Each file and field is in the notice's detail.
pub fn declared_invalid(broken: usize) -> String {
    let problems = match broken {
        1 => "1 problem".to_owned(),
        count => format!("{count} problems"),
    };
    format!(
        "The budget setup files on the server have {problems} and were not applied. For the \
         person who runs the server: Details lists each file and field; fix them and restart \
         the server."
    )
}

/// How many rows of the setup files a budget does not take. The rows are in the detail.
pub fn declared_rows_held(held: usize) -> String {
    let rows = match held {
        1 => "1 row of the budget setup files is".to_owned(),
        count => format!("{count} rows of the budget setup files are"),
    };
    format!(
        "{rows} not applied to this budget. A row someone deleted here stays deleted, and a \
         row whose name is already used or whose group is gone waits; everything else was \
         applied. Nothing to do if that is what you want: the person who runs the server can \
         bring a deleted row back, and Details lists the rows."
    )
}

pub const RESERVED_CATEGORY_NAME: &str = "A category or group in this budget is named \
                                          Uncategorized. It is a real one, made in another app, \
                                          and it is counted as it is. Rename it so nobody \
                                          mistakes it for the transactions that have no category.";

/// One of each, for the test that keeps them plain.
#[cfg(test)]
pub(crate) fn every() -> Vec<String> {
    let fixed = [
        WORKER_PASS_FAILED,
        INBOX_REFRESH_FAILED,
        BANK_SYNC_FAILED,
        BANK_SEED_FAILED,
        LIVE_COPY_REBUILT,
        RECORD_PRUNE_FAILED,
        BACKUP_BUDGET_NOT_PACKED,
        BANK_REQUEST_LIMIT,
        BANK_NEEDS_RECONNECT,
        BANK_CONNECTION_FAILED,
        BANK_REDIRECT_REFUSED,
        BANK_SETUP_TOKEN_REFUSED,
        CATEGORIZER_OUT_OF_ROOM,
        RECURRING_FOUND,
        RECURRING_PRICE_UP,
        RECURRING_CHARGED_TWICE,
        RECURRING_MISSED,
        RECURRING_CHECK_FAILED,
        MAIL_INTAKE_FAILED,
        MAIL_NO_BUDGET,
        RESERVED_CATEGORY_NAME,
    ];
    let mut all: Vec<String> = fixed.iter().map(|text| (*text).to_owned()).collect();
    all.extend([
        backup_failed(),
        bank_feed_behind(&["Everyday Checking".to_owned()]),
        declared_reconcile_failed(),
        categorizer_silent(),
        categorizer_unusable(),
        declared_invalid(1),
        declared_invalid(12),
        declared_rows_held(1),
        declared_rows_held(300),
    ]);
    all
}
pub const RECURRING_FOUND: &str = "Payments that look like subscriptions or bills were found. \
                                   Confirm or dismiss them in Recurring.";
pub const RECURRING_PRICE_UP: &str = "A recurring payment cost more than last time. See which \
                                      one in Recurring.";
pub const RECURRING_CHARGED_TWICE: &str = "A recurring payment was charged twice in a short \
                                           time. See which one in Recurring.";
pub const RECURRING_MISSED: &str = "A recurring payment was due and has not been seen. See \
                                    which one in Recurring.";
pub const RECURRING_CHECK_FAILED: &str = "Recurring payments could not be checked against the \
                                          latest transactions. Nothing to do: it is tried \
                                          again by itself.";
pub const MAIL_INTAKE_FAILED: &str = "Received mail could not be checked. Nothing to do: it is \
                                      tried again by itself.";
pub const MAIL_NO_BUDGET: &str = "Received mail is waiting: this server has more than one budget \
                                  and its settings do not say which one mail goes to. Set \
                                  budget_file in the [mail] settings to the budget that should \
                                  receive it.";
