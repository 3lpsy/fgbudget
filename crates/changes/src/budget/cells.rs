use std::collections::HashMap;

use fgbudget_actual_math::Month;
use fgbudget_actual_orm::zero_budget::{Column, Entity};
use fgbudget_actual_queries::{Date, budget_range, ensure_envelope_budget};
use fgbudget_sync_core::Change;
use fgbudget_sync_values::Value;
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder};

use crate::base::{ChangeError, Columns, insert, int, text, update};

const TABLE: &str = "zero_budgets";

/// The `zero_budgets` rows of some categories, by month and category.
pub(crate) struct Cells {
    rows: HashMap<(i64, String), (String, i64)>,
}

impl Cells {
    pub async fn load<C: ConnectionTrait>(
        db: &C,
        categories: &[&str],
    ) -> Result<Self, ChangeError> {
        // A tracking budget's client reads `reflect_budgets`: a row here would never show.
        ensure_envelope_budget(db).await?;
        let found = Entity::find()
            .filter(Column::Category.is_in(categories.iter().copied()))
            .order_by_asc(Column::Id)
            .all(db)
            .await?;
        let mut rows = HashMap::new();
        for row in found {
            if let (Some(month), Some(category)) = (row.month, row.category) {
                // Upstream reads the first row of a month and category; ids make that one.
                rows.entry((month, category))
                    .or_insert((row.id, row.amount.unwrap_or_default()));
            }
        }
        Ok(Self { rows })
    }

    /// The budgeted amount, zero without a row: upstream's `getBudget`.
    pub fn amount(&self, month: Month, category: &str) -> i64 {
        let key = (i64::from(month.to_yyyymm()), category.to_owned());
        self.rows.get(&key).map_or(0, |(_, amount)| *amount)
    }

    /// Writes columns of a month's row, inserting it as `YYYYMM-<category>` when there is
    /// none: upstream's `setBudget` and `setCarryover`. The month goes as given.
    pub fn write(
        &self,
        month: Month,
        category: &str,
        month_value: Value,
        columns: Columns,
    ) -> Change {
        let yyyymm = i64::from(month.to_yyyymm());
        match self.rows.get(&(yyyymm, category.to_owned())) {
            Some((id, _)) => update(TABLE, id, columns),
            None => {
                let mut all = vec![("month", month_value), ("category", text(category))];
                all.extend(columns);
                insert(TABLE, &format!("{yyyymm}-{category}"), all)
            }
        }
    }

    pub fn set_amount(&self, month: Month, category: &str, amount: i64) -> Change {
        let yyyymm = i64::from(month.to_yyyymm());
        self.write(month, category, int(yyyymm), vec![("amount", int(amount))])
    }
}

/// Upstream's `doTransfer`: in every month the client keeps, the target's budget becomes
/// its own plus the sources'. A row is written for every month, zero or not.
pub(crate) async fn transfer_budgets<C: ConnectionTrait>(
    db: &C,
    today: Date,
    sources: &[String],
    target: &str,
) -> Result<Vec<Change>, ChangeError> {
    let range = budget_range(db, today).await?;
    let mut categories: Vec<&str> = sources.iter().map(String::as_str).collect();
    categories.push(target);
    let cells = Cells::load(db, &categories).await?;
    let mut changes = Vec::new();
    for month in range.months() {
        let mut amount = cells.amount(month, target);
        for source in sources {
            amount = amount
                .checked_add(cells.amount(month, source))
                .ok_or(ChangeError::Invalid("budget out of range"))?;
        }
        changes.push(cells.set_amount(month, target, amount));
    }
    Ok(changes)
}
