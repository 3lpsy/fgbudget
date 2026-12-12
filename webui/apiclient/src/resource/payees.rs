use async_trait::async_trait;
use fgbudget_webui_model::{MergePayeesInput, Payee, PayeeApi, PayeeInput};

use crate::client::{HttpBackend, Outcome};
use crate::query::segment;
use crate::{Method, Transport};

#[async_trait(?Send)]
impl<T: Transport> PayeeApi for HttpBackend<T> {
    async fn payees(&self) -> Outcome<Vec<Payee>> {
        self.get(self.scoped("/payees")).await
    }

    async fn create_payee(&self, input: PayeeInput) -> Outcome<Payee> {
        self.send(Method::Post, self.scoped("/payees"), &input)
            .await
    }

    async fn update_payee(&self, id: &str, input: PayeeInput) -> Outcome {
        let path = format!("/payees/{}", segment(id));
        self.done(Method::Put, self.scoped(&path), &input).await
    }

    async fn delete_payee(&self, id: &str) -> Outcome {
        let path = format!("/payees/{}", segment(id));
        self.bare(Method::Delete, self.scoped(&path)).await
    }

    async fn merge_payees(&self, id: &str, input: MergePayeesInput) -> Outcome {
        let path = format!("/payees/{}/merge", segment(id));
        self.done(Method::Post, self.scoped(&path), &input).await
    }
}
