use async_trait::async_trait;

use super::Outcome;
use crate::{MergePayeesInput, Payee, PayeeInput};

#[async_trait(?Send)]
pub trait PayeeApi {
    async fn payees(&self) -> Outcome<Vec<Payee>>;
    async fn create_payee(&self, input: PayeeInput) -> Outcome<Payee>;
    async fn update_payee(&self, id: &str, input: PayeeInput) -> Outcome;
    async fn delete_payee(&self, id: &str) -> Outcome;
    /// Folds the listed payees into `id`, which keeps its name.
    async fn merge_payees(&self, id: &str, input: MergePayeesInput) -> Outcome;
}
