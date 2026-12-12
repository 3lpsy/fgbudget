use async_trait::async_trait;

use super::Outcome;
use crate::{
    Category, CategoryGroup, CategoryInput, CategoryMove, CategoryPatch, CategoryUsage, Date,
    GroupInput, GroupMove, GroupPatch, Month, PlanPoint, TopPayee,
};

#[async_trait(?Send)]
pub trait CategoryApi {
    async fn category_groups(&self) -> Outcome<Vec<CategoryGroup>>;
    async fn create_category_group(&self, input: GroupInput) -> Outcome<CategoryGroup>;
    async fn update_category_group(&self, id: &str, patch: GroupPatch) -> Outcome;
    /// `move_to` is the category that takes the transactions of the group's categories.
    async fn delete_category_group(&self, id: &str, move_to: Option<&str>) -> Outcome;
    async fn create_category(&self, input: CategoryInput) -> Outcome<Category>;
    async fn update_category(&self, id: &str, patch: CategoryPatch) -> Outcome;
    /// `move_to` is the category that takes its transactions; without one they lose theirs.
    async fn delete_category(&self, id: &str, move_to: Option<&str>) -> Outcome;
    /// Into a group of its own kind, before another of its categories or last.
    async fn move_category(&self, id: &str, to: CategoryMove) -> Outcome;
    /// Among the expense groups; the income group keeps its place.
    async fn move_category_group(&self, id: &str, to: GroupMove) -> Outcome;
    /// Each category's transaction counts for `month` and in all, and what is declared.
    async fn category_usage(&self, month: Month) -> Outcome<CategoryUsage>;
    /// One category's budgeted and spent per month, both positive, oldest first.
    async fn category_history(&self, id: &str, from: Month, to: Month) -> Outcome<Vec<PlanPoint>>;
    /// A group's categories added up per month, in the shape of a category's history.
    async fn category_group_history(
        &self,
        id: &str,
        from: Month,
        to: Month,
    ) -> Outcome<Vec<PlanPoint>>;
    /// The payees most of a category's money went to in a period, at most ten.
    async fn category_top_payees(
        &self,
        id: &str,
        from: Option<Date>,
        to: Option<Date>,
    ) -> Outcome<Vec<TopPayee>>;
}
