use async_trait::async_trait;
use fgbudget_webui_model::{Rule, RuleApi, RuleInput};

use crate::client::{HttpBackend, Outcome};
use crate::query::segment;
use crate::{Method, Transport};

#[async_trait(?Send)]
impl<T: Transport> RuleApi for HttpBackend<T> {
    async fn rules(&self) -> Outcome<Vec<Rule>> {
        self.get(self.scoped("/rules")).await
    }

    async fn create_rule(&self, input: RuleInput) -> Outcome<Rule> {
        self.send(Method::Post, self.scoped("/rules"), &input).await
    }

    async fn update_rule(&self, id: &str, input: RuleInput) -> Outcome {
        let path = format!("/rules/{}", segment(id));
        self.done(Method::Put, self.scoped(&path), &input).await
    }

    async fn delete_rule(&self, id: &str) -> Outcome {
        let path = format!("/rules/{}", segment(id));
        self.bare(Method::Delete, self.scoped(&path)).await
    }
}
