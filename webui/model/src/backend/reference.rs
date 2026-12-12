use async_trait::async_trait;

use super::Outcome;
use crate::{
    Page, PageRequest, ReferenceContext, ReferenceContextInput, ReferenceDetail, ReferenceDocument,
    ReferenceJob, ReferenceJobInput, ReferencePatch, ReferenceQuery, ReferenceStoreInput,
    ReferenceSummary,
};

/// Reference data: documents a household keeps, the passages a model's question carries and
/// the jobs whose decisions wait as proposals. While the server has it off the summary and
/// the page answer empty (`enabled` false) and everything else is a switched-off feature.
#[async_trait(?Send)]
pub trait ReferenceApi {
    async fn reference_summary(&self) -> Outcome<ReferenceSummary>;
    async fn reference_pdf_text(&self, _bytes: Vec<u8>) -> Outcome<String> {
        Err(crate::BackendError::FeatureDisabled)
    }
    /// Newest first, without the text.
    async fn reference_page(
        &self,
        query: ReferenceQuery,
        page: PageRequest,
    ) -> Outcome<Page<ReferenceDocument>>;
    async fn reference_document(&self, id: &str) -> Outcome<ReferenceDetail>;
    /// Needs a signed-in person, as every write here does.
    async fn add_reference(&self, input: ReferenceStoreInput) -> Outcome<ReferenceDetail>;
    async fn update_reference(&self, id: &str, patch: ReferencePatch) -> Outcome<ReferenceDetail>;
    async fn delete_reference(&self, id: &str) -> Outcome;
    /// Starts a job; it runs after the answer, which is the job still running.
    async fn start_reference_job(
        &self,
        id: &str,
        input: ReferenceJobInput,
    ) -> Outcome<ReferenceJob>;
    async fn reference_job(&self, id: &str) -> Outcome<ReferenceJob>;
    /// The passages a question about such a transaction would carry. Nothing is kept.
    async fn reference_context(&self, input: ReferenceContextInput) -> Outcome<ReferenceContext>;
}
