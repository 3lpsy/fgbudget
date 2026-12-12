//! Budgets declared in files and reconciled into the server: people, sharing, accounts,
//! category groups, categories and monthly amounts. Additive and idempotent.

mod apply;
mod declaration;
mod error;
mod ids;
mod planner;

pub use apply::{BudgetPlan, Plan, Target, apply, plan, restore};
pub use declaration::{
    AccountKind, Amount, Declaration, Declarations, DeclaredAccount, DeclaredBudget,
    DeclaredCategory, DeclaredGroup, DeclaredUser, PersonName, load,
};
pub use error::{DeclaredError, Problem};
pub use ids::file_id;
pub use planner::{Action, Held, Reason, Row};
