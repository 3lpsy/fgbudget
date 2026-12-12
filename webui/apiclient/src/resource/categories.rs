use async_trait::async_trait;
use fgbudget_webui_model::{
    Category, CategoryApi, CategoryGroup, CategoryInput, CategoryMove, CategoryPatch,
    CategoryUsage, Date, GroupInput, GroupMove, GroupPatch, Month, PlanPoint, TopPayee,
};

use crate::client::{HttpBackend, Outcome};
use crate::query::segment;
use crate::{Method, Transport};

#[async_trait(?Send)]
impl<T: Transport> CategoryApi for HttpBackend<T> {
    async fn category_groups(&self) -> Outcome<Vec<CategoryGroup>> {
        self.get(self.scoped("/category-groups")).await
    }

    async fn create_category_group(&self, input: GroupInput) -> Outcome<CategoryGroup> {
        self.send(Method::Post, self.scoped("/category-groups"), &input)
            .await
    }

    async fn update_category_group(&self, id: &str, patch: GroupPatch) -> Outcome {
        let path = format!("/category-groups/{}", segment(id));
        self.done(Method::Patch, self.scoped(&path), &patch).await
    }

    async fn delete_category_group(&self, id: &str, move_to: Option<&str>) -> Outcome {
        let path = format!("/category-groups/{}", segment(id));
        let path = self.scoped(&path).with_some("move_to", move_to);
        self.bare(Method::Delete, path).await
    }

    async fn create_category(&self, input: CategoryInput) -> Outcome<Category> {
        self.send(Method::Post, self.scoped("/categories"), &input)
            .await
    }

    async fn update_category(&self, id: &str, patch: CategoryPatch) -> Outcome {
        let path = format!("/categories/{}", segment(id));
        self.done(Method::Patch, self.scoped(&path), &patch).await
    }

    async fn delete_category(&self, id: &str, move_to: Option<&str>) -> Outcome {
        let path = format!("/categories/{}", segment(id));
        let path = self.scoped(&path).with_some("move_to", move_to);
        self.bare(Method::Delete, path).await
    }

    async fn move_category(&self, id: &str, to: CategoryMove) -> Outcome {
        let path = format!("/categories/{}/move", segment(id));
        self.done(Method::Post, self.scoped(&path), &to).await
    }

    async fn move_category_group(&self, id: &str, to: GroupMove) -> Outcome {
        let path = format!("/category-groups/{}/move", segment(id));
        self.done(Method::Post, self.scoped(&path), &to).await
    }

    async fn category_usage(&self, month: Month) -> Outcome<CategoryUsage> {
        let path = self.scoped("/category-usage");
        self.get(path.with("month", month.to_string())).await
    }

    async fn category_history(&self, id: &str, from: Month, to: Month) -> Outcome<Vec<PlanPoint>> {
        let path = format!("/categories/{}/history", segment(id));
        let path = self.scoped(&path);
        let path = path.with("from", from.to_string());
        self.get(path.with("to", to.to_string())).await
    }

    async fn category_group_history(
        &self,
        id: &str,
        from: Month,
        to: Month,
    ) -> Outcome<Vec<PlanPoint>> {
        let path = format!("/category-groups/{}/history", segment(id));
        let path = self.scoped(&path);
        let path = path.with("from", from.to_string());
        self.get(path.with("to", to.to_string())).await
    }

    async fn category_top_payees(
        &self,
        id: &str,
        from: Option<Date>,
        to: Option<Date>,
    ) -> Outcome<Vec<TopPayee>> {
        let path = format!("/categories/{}/top-payees", segment(id));
        let path = self.scoped(&path);
        let path = path.with_some("from", from.map(|date| date.to_string()));
        self.get(path.with_some("to", to.map(|date| date.to_string())))
            .await
    }
}
