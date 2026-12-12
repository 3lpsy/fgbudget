use sea_orm::{ConnectionTrait, QueryResult, Value};

use crate::statement::statement;
use crate::{Date, QueryError};

/// A transaction as a client lists it: through the payee and category mappings, with ids of
/// deleted payees, categories and accounts read as none.
#[derive(Debug, Clone, PartialEq)]
pub struct Transaction {
    pub id: String,
    pub is_parent: bool,
    pub is_child: bool,
    pub parent_id: Option<String>,
    pub account: Option<String>,
    /// Always none on a split parent: its parts carry the categories.
    pub category: Option<String>,
    /// When the current category was assigned, if the register can establish it.
    pub categorized_at: Option<String>,
    pub amount: i64,
    pub payee: Option<String>,
    pub notes: Option<String>,
    pub date: Date,
    pub imported_id: Option<String>,
    pub imported_payee: Option<String>,
    /// A split whose parts do not add up carries upstream's error object, as JSON text.
    pub error: Option<String>,
    pub starting_balance_flag: bool,
    /// The other half of a transfer.
    pub transfer_id: Option<String>,
    /// The account the payee stands for, when this is a transfer.
    pub transfer_account: Option<String>,
    pub sort_order: f64,
    pub cleared: bool,
    pub reconciled: bool,
    pub schedule: Option<String>,
    /// A split parent's live parts, highest `sort_order` first. Empty otherwise.
    pub subtransactions: Vec<Transaction>,
}

/// The columns `Transaction::read` takes, from a transactions view aliased `t`.
pub(crate) const COLUMNS: &str = "t.id, t.is_parent, t.is_child, t.parent_id, t.account, \
     t.category, t.amount, t.payee, t.notes, t.date, t.imported_id, t.imported_payee, t.error, \
     t.starting_balance_flag, t.transfer_id, p.transfer_acct, t.sort_order, t.cleared, \
     t.reconciled, t.schedule";
pub(crate) const PAYEE_JOIN: &str = "LEFT JOIN payees p ON p.id = t.payee";
/// The client's order: newest first, a starting balance after the rest of its day.
pub(crate) const ORDER: &str = "ORDER BY t.date DESC, IFNULL(t.starting_balance_flag, 0), \
     IFNULL(t.sort_order, 0) DESC, t.id";

impl Transaction {
    pub(crate) fn read(row: &QueryResult) -> Result<Self, QueryError> {
        let flag = |index: usize| -> Result<bool, QueryError> {
            Ok(row.try_get_by_index::<Option<i64>>(index)? == Some(1))
        };
        Ok(Self {
            id: row.try_get_by_index(0)?,
            is_parent: flag(1)?,
            is_child: flag(2)?,
            parent_id: row.try_get_by_index(3)?,
            account: row.try_get_by_index(4)?,
            category: row.try_get_by_index(5)?,
            categorized_at: None,
            amount: row.try_get_by_index::<Option<i64>>(6)?.unwrap_or_default(),
            payee: row.try_get_by_index(7)?,
            notes: row.try_get_by_index(8)?,
            date: Date::from_stored(row.try_get_by_index(9)?),
            imported_id: row.try_get_by_index(10)?,
            imported_payee: row.try_get_by_index(11)?,
            error: row.try_get_by_index(12)?,
            starting_balance_flag: flag(13)?,
            transfer_id: row.try_get_by_index(14)?,
            transfer_account: row.try_get_by_index(15)?,
            sort_order: row.try_get_by_index::<Option<f64>>(16)?.unwrap_or_default(),
            cleared: flag(17)?,
            reconciled: flag(18)?,
            schedule: row.try_get_by_index(19)?,
            subtransactions: Vec::new(),
        })
    }
}

/// Rows of one statement, read as transactions.
pub(crate) async fn read_all<C: ConnectionTrait>(
    db: &C,
    sql: &str,
    values: Vec<Value>,
) -> Result<Vec<Transaction>, QueryError> {
    let rows = db.query_all_raw(statement(sql, values)).await?;
    rows.iter().map(Transaction::read).collect()
}

/// Attaches each parent's live parts, read in one statement per page. The parts are found
/// through the table's own index on `parent_id`, which the view's column hides.
pub(crate) async fn attach_parts<C: ConnectionTrait>(
    db: &C,
    transactions: &mut [Transaction],
) -> Result<(), QueryError> {
    let parents: Vec<Value> = transactions
        .iter()
        .filter(|t| t.is_parent)
        .map(|t| t.id.clone().into())
        .collect();
    if parents.is_empty() {
        return Ok(());
    }
    let marks = vec!["?"; parents.len()].join(", ");
    let sql = format!(
        "SELECT {COLUMNS} FROM v_transactions t {PAYEE_JOIN} WHERE t.is_child = 1 \
         AND t.id IN (SELECT id FROM transactions WHERE parent_id IN ({marks})) \
         ORDER BY IFNULL(t.sort_order, 0) DESC, t.id"
    );
    let parts = read_all(db, &sql, parents).await?;
    for transaction in transactions.iter_mut().filter(|t| t.is_parent) {
        let own = parts
            .iter()
            .filter(|part| part.parent_id.as_deref() == Some(transaction.id.as_str()));
        transaction.subtransactions = own.cloned().collect();
    }
    Ok(())
}
