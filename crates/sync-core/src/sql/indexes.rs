use sea_orm::{ConnectionTrait, DbErr};

/// The indexes the server adds to its live copy, each for a query its own API runs on every
/// page. None is part of the file format: `drop_indexes` takes them out of a packed download.
const INDEXES: [(&str, &str); 5] = [
    // The list in the client's order, so a page reads its rows and stops.
    (
        "fgbudget_transactions_listed",
        "transactions (date DESC, IFNULL(starting_balance_flag, 0), \
         IFNULL(sort_order, 0) DESC, id)",
    ),
    // The same within one account.
    (
        "fgbudget_transactions_account_listed",
        "transactions (acct, date DESC, IFNULL(starting_balance_flag, 0), \
         IFNULL(sort_order, 0) DESC, id)",
    ),
    // A payee's transactions, newest first: its history and its use.
    (
        "fgbudget_transactions_payee",
        "transactions (description, date DESC)",
    ),
    // The payees merged into one, for the use of a page of payees.
    ("fgbudget_payee_mapping_target", "payee_mapping (targetId)"),
    // The transactions a schedule is linked to, newest first: a recurring item's charges.
    (
        "fgbudget_transactions_schedule",
        "transactions (schedule, date DESC)",
    ),
];

/// Creates the server's indexes where they are missing. The names and columns are constants.
pub(crate) async fn ensure_indexes<C: ConnectionTrait>(db: &C) -> Result<(), DbErr> {
    for (name, columns) in INDEXES {
        db.execute_unprepared(&format!("CREATE INDEX IF NOT EXISTS {name} ON {columns}"))
            .await?;
    }
    Ok(())
}

/// Removes the server's indexes: a client is handed the schema its own migrations make.
pub(crate) async fn drop_indexes<C: ConnectionTrait>(db: &C) -> Result<(), DbErr> {
    for (name, _) in INDEXES {
        db.execute_unprepared(&format!("DROP INDEX IF EXISTS {name}"))
            .await?;
    }
    Ok(())
}
