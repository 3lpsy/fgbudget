use async_trait::async_trait;
use fgbudget_webui_model::{
    BudgetMonth, HoldInput, Month, MonthApi, MonthCategoryPatch, MoveMoney, SavingsGoalInput,
};

use crate::client::{HttpBackend, Outcome};
use crate::query::segment;
use crate::{Method, Transport};

#[async_trait(?Send)]
impl<T: Transport> MonthApi for HttpBackend<T> {
    async fn budget_month(&self, month: Month) -> Outcome<BudgetMonth> {
        self.get(self.scoped(&format!("/months/{month}"))).await
    }

    async fn update_month_category(
        &self,
        month: Month,
        category_id: &str,
        patch: MonthCategoryPatch,
    ) -> Outcome {
        let path = format!("/months/{month}/categories/{}", segment(category_id));
        self.done(Method::Patch, self.scoped(&path), &patch).await
    }

    async fn move_money(&self, month: Month, transfer: MoveMoney) -> Outcome {
        let path = format!("/months/{month}/moves");
        self.done(Method::Post, self.scoped(&path), &transfer).await
    }

    async fn hold_for_next_month(&self, month: Month, hold: HoldInput) -> Outcome {
        let path = format!("/months/{month}/hold");
        self.done(Method::Put, self.scoped(&path), &hold).await
    }

    async fn reset_hold(&self, month: Month) -> Outcome {
        let path = format!("/months/{month}/hold");
        self.bare(Method::Delete, self.scoped(&path)).await
    }

    async fn set_savings_goal(&self, goal: Option<SavingsGoalInput>) -> Outcome {
        self.done(Method::Put, self.scoped("/savings-goal"), &goal)
            .await
    }
}
