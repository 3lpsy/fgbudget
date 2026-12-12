use async_trait::async_trait;
use fgbudget_webui_model::{
    Month, Page, PageRequest, RecurringApi, RecurringCharge, RecurringCommitments,
    RecurringDecideInput, RecurringDecided, RecurringDetail, RecurringInput, RecurringItem,
    RecurringPatch, RecurringQuery, RecurringScan, RecurringStatus, RecurringSuggestion,
    RecurringSummary, RecurringUndo, RecurringUpcoming,
};

use crate::client::{HttpBackend, Outcome};
use crate::query::{Query, segment};
use crate::{Method, Transport};

/// The two pairs every paged list reads: how many, and where the page before ended.
fn paged(path: Query, page: &PageRequest) -> Query {
    path.with_some("size", page.size.map(|size| size.to_string()))
        .with_some("after", page.after.as_deref())
}

fn item_path(id: &str) -> String {
    format!("/recurring/items/{}", segment(id))
}

#[async_trait(?Send)]
impl<T: Transport> RecurringApi for HttpBackend<T> {
    async fn recurring_breakdown(&self) -> Outcome<fgbudget_webui_model::RecurringBreakdownData> {
        self.get(self.scoped("/recurring/breakdown")).await
    }
    async fn recurring_summary(&self) -> Outcome<RecurringSummary> {
        self.get(self.scoped("/recurring/summary")).await
    }

    async fn recurring_page(
        &self,
        query: RecurringQuery,
        page: PageRequest,
    ) -> Outcome<Page<RecurringItem>> {
        let search = Some(query.search.trim()).filter(|text| !text.is_empty());
        let path = self
            .scoped("/recurring/items/page")
            .with_some("status", query.status.map(RecurringStatus::as_str))
            .with_some("search", search);
        self.get(paged(path, &page)).await
    }

    async fn recurring_item(&self, id: &str) -> Outcome<RecurringDetail> {
        self.get(self.scoped(&item_path(id))).await
    }

    async fn recurring_charges_page(
        &self,
        id: &str,
        page: PageRequest,
    ) -> Outcome<Page<RecurringCharge>> {
        let path = format!("{}/charges/page", item_path(id));
        self.get(paged(self.scoped(&path), &page)).await
    }

    async fn recurring_upcoming(&self, days: u32) -> Outcome<RecurringUpcoming> {
        let path = self
            .scoped("/recurring/upcoming")
            .with("days", days.to_string());
        self.get(path).await
    }

    async fn recurring_commitments(&self, month: Month) -> Outcome<RecurringCommitments> {
        let path = format!("/recurring/commitments/{month}");
        self.get(self.scoped(&path)).await
    }

    async fn add_recurring(&self, input: RecurringInput) -> Outcome<RecurringDetail> {
        self.send(Method::Post, self.scoped("/recurring/items"), &input)
            .await
    }

    async fn update_recurring(&self, id: &str, patch: RecurringPatch) -> Outcome<RecurringDetail> {
        self.send(Method::Patch, self.scoped(&item_path(id)), &patch)
            .await
    }

    async fn delete_recurring(&self, id: &str) -> Outcome<()> {
        self.bare(Method::Delete, self.scoped(&item_path(id))).await
    }

    async fn recurring_suggestions_page(
        &self,
        page: PageRequest,
    ) -> Outcome<Page<RecurringSuggestion>> {
        let path = self.scoped("/recurring/suggestions/page");
        self.get(paged(path, &page)).await
    }

    async fn decide_recurring(&self, input: RecurringDecideInput) -> Outcome<RecurringDecided> {
        let path = self.scoped("/recurring/suggestions/decide");
        self.send(Method::Post, path, &input).await
    }

    async fn undo_recurring(&self, undo: RecurringUndo) -> Outcome<RecurringDecided> {
        let path = self.scoped("/recurring/suggestions/undo");
        self.send(Method::Post, path, &undo).await
    }

    async fn scan_recurring(&self) -> Outcome<RecurringScan> {
        self.ask(Method::Post, self.scoped("/recurring/scan")).await
    }
}
