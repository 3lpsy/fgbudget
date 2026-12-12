use async_trait::async_trait;
use fgbudget_webui_model::{BudgetApi, BudgetInput, BudgetRef};

use crate::client::{HttpBackend, Outcome};
use crate::{Method, Transport};

#[async_trait(?Send)]
impl<T: Transport> BudgetApi for HttpBackend<T> {
    async fn budgets(&self) -> Outcome<Vec<BudgetRef>> {
        self.get(self.plain("/budgets")).await
    }

    async fn create_budget(&self, input: BudgetInput) -> Outcome<BudgetRef> {
        self.send(Method::Post, self.plain("/budgets"), &input)
            .await
    }

    fn open_budget(&self, id: &str) {
        self.choose_budget(Some(id.to_owned()));
    }
}
