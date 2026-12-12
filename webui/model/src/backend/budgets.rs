use async_trait::async_trait;

use super::Outcome;
use crate::{BudgetInput, BudgetRef};

#[async_trait(?Send)]
pub trait BudgetApi {
    /// Every budget the person may open.
    async fn budgets(&self) -> Outcome<Vec<BudgetRef>>;
    async fn create_budget(&self, input: BudgetInput) -> Outcome<BudgetRef>;
    /// Not an endpoint: the budget every later call names, remembered for the next visit.
    fn open_budget(&self, id: &str);
}
