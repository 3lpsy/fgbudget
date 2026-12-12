use std::fmt;
use std::path::Path;

use fgbudget_open_budgets::Registry;
use fgbudget_orm::DbConnection;

use crate::{Action, Held};

/// The server declarations are reconciled into. `budgets` must be the one registry of the
/// process: a budget has one writer.
#[derive(Clone, Copy)]
pub struct Target<'a> {
    pub db: &'a DbConnection,
    pub budgets: &'a Registry,
    /// Where `budgets/` lives; a new budget file is built in a temporary directory inside.
    pub data_dir: &'a Path,
}

/// The steps of one declared budget, in the order they are applied.
#[derive(Debug, Clone, PartialEq)]
pub struct BudgetPlan {
    pub key: String,
    pub file_id: String,
    pub actions: Vec<Action>,
    /// Declared rows the run leaves alone: a person deleted them, or a name or group is
    /// taken or gone. They are no steps and do not make a plan non-empty.
    pub held: Vec<Held>,
}

/// What a run would do, or did. Empty when the server matches every declaration.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Plan {
    pub budgets: Vec<BudgetPlan>,
}

impl Plan {
    pub fn is_empty(&self) -> bool {
        self.budgets.iter().all(|budget| budget.actions.is_empty())
    }

    /// Every step with the key of its budget.
    pub fn steps(&self) -> impl Iterator<Item = (&str, &Action)> {
        self.budgets.iter().flat_map(|budget| {
            let key = budget.key.as_str();
            budget.actions.iter().map(move |action| (key, action))
        })
    }

    /// Every declared row left alone, with the key of its budget.
    pub fn held(&self) -> impl Iterator<Item = (&str, &Held)> {
        self.budgets.iter().flat_map(|budget| {
            let key = budget.key.as_str();
            budget.held.iter().map(move |held| (key, held))
        })
    }
}

// One line per step, `<budget key>: <step>`. No amount is written.
impl fmt::Display for Plan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (key, action) in self.steps() {
            writeln!(f, "{key}: {action}")?;
        }
        Ok(())
    }
}
