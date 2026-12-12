use fgbudget_text_fold::{FOLD_FUNCTION, fold};
use fgbudget_utils::is_row_id;
use sea_orm::Value;

use crate::{Date, QueryError};

const MAX_SEARCH_CHARS: usize = 200;

/// What to list. Every condition given must hold. Category, category group, payee, search
/// and uncategorized look at the parts of a split, and a split is listed whole when a part
/// matches, as the client's grouped view does; account, dates, flags and amounts look at the
/// transaction.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TransactionFilter {
    pub account: Option<String>,
    /// First day included.
    pub from: Option<Date>,
    /// Last day included.
    pub to: Option<Date>,
    pub category: Option<String>,
    /// Any live category of this live group.
    pub category_group: Option<String>,
    pub payee: Option<String>,
    /// Found, folded as an Actual client folds it (case and accents), in notes, imported
    /// payee, payee and category names, and the parent's notes. Taken literally.
    pub search: Option<String>,
    /// With `search`: a transaction whose amount is this, either sign, matches as well. For a
    /// search text that reads as an amount.
    pub search_amount: Option<i64>,
    pub cleared: Option<bool>,
    pub reconciled: Option<bool>,
    /// Only what the client's "uncategorized" page lists.
    pub uncategorized: bool,
    pub min_amount: Option<i64>,
    pub max_amount: Option<i64>,
}

/// An id as clients write them: UUIDs, and the default budget's fixed ids.
pub(crate) fn is_id(id: &str) -> bool {
    is_row_id(id)
}

pub(crate) fn ensure_id(id: &str) -> Result<(), QueryError> {
    if is_id(id) {
        Ok(())
    } else {
        Err(QueryError::Invalid(
            "id must be 1 to 128 printable characters",
        ))
    }
}

// A part's own row is `l`; the transaction listed for it is its parent, or itself.
const LEAVES: &str = "SELECT CASE WHEN l.is_child = 1 THEN l.parent_id ELSE l.id END \
     FROM v_transactions l LEFT JOIN payees lp ON lp.id = l.payee \
     LEFT JOIN accounts la ON la.id = l.account \
     LEFT JOIN accounts lt ON (lt.id = lp.transfer_acct AND lt.tombstone = 0) \
     LEFT JOIN categories lc ON lc.id = l.category \
     WHERE l.is_parent = 0 AND ";

/// The ids of the parts themselves, for a condition on `l` with the joins of `LEAVES`.
pub(crate) const PART_IDS: &str = "SELECT l.id \
     FROM v_transactions l LEFT JOIN payees lp ON lp.id = l.payee \
     LEFT JOIN accounts la ON la.id = l.account \
     LEFT JOIN accounts lt ON (lt.id = lp.transfer_acct AND lt.tombstone = 0) \
     WHERE l.is_parent = 0 AND ";

/// The categories the groups list for one group: live ones of a live group. Binds the group.
pub(crate) const IN_GROUP: &str = "(SELECT gc.id FROM categories gc \
     JOIN category_groups gg ON gg.id = gc.cat_group AND gg.tombstone = 0 \
     WHERE gc.cat_group = ? AND gc.tombstone = 0)";

/// The client's uncategorized test on a part `l` with the joins of `LEAVES`.
pub(crate) const UNCATEGORIZED: &str =
    "l.category IS NULL AND la.offbudget = 0 AND (lp.transfer_acct IS NULL OR lt.offbudget = 1)";

impl TransactionFilter {
    pub(crate) fn validate(&self) -> Result<(), QueryError> {
        let ids = [
            &self.account,
            &self.category,
            &self.category_group,
            &self.payee,
        ];
        for id in ids.into_iter().flatten() {
            ensure_id(id)?;
        }
        if let Some(search) = &self.search
            && (search.is_empty() || search.chars().count() > MAX_SEARCH_CHARS)
        {
            return Err(QueryError::Invalid("search must be 1 to 200 characters"));
        }
        if let (Some(from), Some(to)) = (self.from, self.to)
            && from > to
        {
            return Err(QueryError::Invalid("from must not be after to"));
        }
        if let (Some(min), Some(max)) = (self.min_amount, self.max_amount)
            && min > max
        {
            return Err(QueryError::Invalid("min_amount must not exceed max_amount"));
        }
        Ok(())
    }

    /// The `WHERE` conditions on the listed transaction `t`, each with its bound values.
    pub(crate) fn conditions(&self) -> (Vec<String>, Vec<Value>) {
        let mut sql = vec!["t.is_child = 0".to_owned()];
        let mut values: Vec<Value> = Vec::new();
        let mut add = |condition: &str, bound: Vec<Value>| {
            sql.push(condition.to_owned());
            values.extend(bound);
        };
        if let Some(account) = &self.account {
            add("t.account = ?", vec![account.clone().into()]);
        }
        if let Some(from) = self.from {
            add("t.date >= ?", vec![from.to_yyyymmdd().into()]);
        }
        if let Some(to) = self.to {
            add("t.date <= ?", vec![to.to_yyyymmdd().into()]);
        }
        if let Some(cleared) = self.cleared {
            add("IFNULL(t.cleared, 0) = ?", vec![i64::from(cleared).into()]);
        }
        if let Some(reconciled) = self.reconciled {
            add(
                "IFNULL(t.reconciled, 0) = ?",
                vec![i64::from(reconciled).into()],
            );
        }
        if let Some(min) = self.min_amount {
            add("t.amount >= ?", vec![min.into()]);
        }
        if let Some(max) = self.max_amount {
            add("t.amount <= ?", vec![max.into()]);
        }
        if let Some(category) = &self.category {
            add(&leaf("l.category = ?"), vec![category.clone().into()]);
        }
        if let Some(group) = &self.category_group {
            let condition = format!("l.category IN {IN_GROUP}");
            add(&leaf(&condition), vec![group.clone().into()]);
        }
        if let Some(payee) = &self.payee {
            add(&leaf("l.payee = ?"), vec![payee.clone().into()]);
        }
        if self.uncategorized {
            add(&leaf(UNCATEGORIZED), Vec::new());
        }
        if let Some(search) = &self.search {
            let wanted = fold(search).into_owned();
            let columns = [
                "l.notes",
                "l.imported_payee",
                "IFNULL(lt.name, lp.name)",
                "lc.name",
            ];
            let text: Vec<String> = columns.into_iter().map(holds).collect();
            // Numbered parameters do not mix with `?`, so the text is bound once per use.
            let mut bound: Vec<Value> = vec![wanted.into(); columns.len() + 1];
            let amount = match self.search_amount {
                Some(amount) => {
                    bound.push(amount.checked_abs().unwrap_or(i64::MAX).into());
                    " OR ABS(t.amount) = ?"
                }
                None => "",
            };
            let parts = format!("({})", text.join(" OR "));
            let condition = format!("({} OR {}{amount})", leaf(&parts), holds("t.notes"));
            add(&condition, bound);
        }
        (sql, values)
    }
}

fn leaf(condition: &str) -> String {
    format!("t.id IN ({LEAVES}{condition})")
}

/// Whether `column`, folded, holds the bound folded search text anywhere.
pub(crate) fn holds(column: &str) -> String {
    format!("instr({FOLD_FUNCTION}({column}), ?) > 0")
}
