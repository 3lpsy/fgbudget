use async_trait::async_trait;
use fgbudget_webui_model::{
    Page, PageRequest, ReferenceApi, ReferenceContext, ReferenceContextInput, ReferenceDetail,
    ReferenceDocument, ReferenceJob, ReferenceJobInput, ReferencePatch, ReferenceQuery,
    ReferenceState, ReferenceStoreInput, ReferenceSummary,
};

use crate::client::{HttpBackend, Outcome};
use crate::query::segment;
use crate::{Method, Transport};

fn document_path(id: &str) -> String {
    format!("/reference/documents/{}", segment(id))
}

#[async_trait(?Send)]
impl<T: Transport> ReferenceApi for HttpBackend<T> {
    async fn reference_summary(&self) -> Outcome<ReferenceSummary> {
        self.get(self.scoped("/reference/summary")).await
    }

    async fn reference_pdf_text(&self, bytes: Vec<u8>) -> Outcome<String> {
        #[derive(serde::Deserialize)]
        struct Extracted {
            text: String,
        }
        let request = crate::ApiRequest {
            method: Method::Post,
            is_long: false,
            path: self.scoped("/reference/pdf-text").finish(),
            token: self.token.borrow().clone(),
            body: None,
        };
        let response = self.transport.send_pdf(request, bytes).await;
        let extracted: Extracted = Self::required(self.answer(response, false)?)?;
        Ok(extracted.text)
    }

    async fn reference_page(
        &self,
        query: ReferenceQuery,
        page: PageRequest,
    ) -> Outcome<Page<ReferenceDocument>> {
        let search = Some(query.search.trim()).filter(|text| !text.is_empty());
        let path = self
            .scoped("/reference/page")
            .with_some("state", query.state.map(ReferenceState::as_str))
            .with_some("search", search)
            .with_some("size", page.size.map(|size| size.to_string()))
            .with_some("after", page.after.as_deref());
        self.get(path).await
    }

    async fn reference_document(&self, id: &str) -> Outcome<ReferenceDetail> {
        self.get(self.scoped(&document_path(id))).await
    }

    async fn add_reference(&self, input: ReferenceStoreInput) -> Outcome<ReferenceDetail> {
        self.send(Method::Post, self.scoped("/reference"), &input)
            .await
    }

    async fn update_reference(&self, id: &str, patch: ReferencePatch) -> Outcome<ReferenceDetail> {
        self.send(Method::Patch, self.scoped(&document_path(id)), &patch)
            .await
    }

    async fn delete_reference(&self, id: &str) -> Outcome {
        self.bare(Method::Delete, self.scoped(&document_path(id)))
            .await
    }

    async fn start_reference_job(
        &self,
        id: &str,
        input: ReferenceJobInput,
    ) -> Outcome<ReferenceJob> {
        let path = format!("{}/jobs", document_path(id));
        self.send(Method::Post, self.scoped(&path), &input).await
    }

    async fn reference_job(&self, id: &str) -> Outcome<ReferenceJob> {
        let path = format!("/reference/jobs/{}", segment(id));
        self.get(self.scoped(&path)).await
    }

    async fn reference_context(&self, input: ReferenceContextInput) -> Outcome<ReferenceContext> {
        self.send(Method::Post, self.scoped("/reference/context"), &input)
            .await
    }
}
