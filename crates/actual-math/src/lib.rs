//! Envelope budget arithmetic: the month figures an Actual client computes, from plain rows.

mod compute;
mod error;
mod input;
mod month;
mod output;

pub use compute::{MAX_AMOUNT, compute};
pub use error::{Figure, MathError};
pub use input::{BudgetInput, BudgetRow, Category, Group, HoldRow, SumRow};
pub use month::{InvalidMonth, Month};
pub use output::{
    ExpenseCategory, ExpenseGroup, GroupFigures, IncomeCategory, IncomeGroup, MonthBudget,
    MonthSummary,
};
