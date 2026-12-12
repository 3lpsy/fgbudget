use fgbudget_recurring_rates::{Rate, Sum};
use fgbudget_wire_meta::ResponsableData;
use serde::{Deserialize, Serialize};

pub use fgbudget_recurring_rates::Averages;

/// One active schedule. A missing average marks an unknown amount or recurrence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurringRateRow {
    pub id: String,
    pub name: String,
    pub averages: Option<Averages>,
    pub is_estimate: bool,
    pub is_expense: bool,
    pub is_transfer: bool,
    pub cadence: String,
    pub amount_low: Option<i64>,
    pub amount_high: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurringBreakdownData {
    pub enabled: bool,
    pub net: Option<Averages>,
    pub expenses: Option<Averages>,
    pub income: Option<Averages>,
    pub rows: Vec<RecurringRateRow>,
}

impl ResponsableData for RecurringBreakdownData {}

impl RecurringBreakdownData {
    pub fn from_rows(
        rows: impl IntoIterator<Item = (RecurringRateRow, Option<(u16, u32)>)>,
    ) -> Self {
        let mut net = Sum::default();
        let (mut expenses, mut income) = (Sum::default(), Sum::default());
        let rows = rows
            .into_iter()
            .map(|(mut row, cycle)| {
                let rate = cycle.and_then(|(cycles, every)| {
                    Rate::new(row.amount_low?, row.amount_high?, cycles, every)
                });
                if let Some(rate) = rate {
                    row.is_expense = rate.is_expense();
                    row.averages = rate.averages();
                    if row.is_transfer {
                        return row;
                    }
                    net.add(rate);
                    if rate.is_expense() {
                        expenses.add(rate)
                    } else {
                        income.add(rate)
                    }
                }
                row
            })
            .collect();
        Self {
            enabled: true,
            net: net.averages(),
            expenses: expenses.averages(),
            income: income.averages(),
            rows,
        }
    }
}
