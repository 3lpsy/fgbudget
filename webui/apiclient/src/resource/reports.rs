use async_trait::async_trait;
use fgbudget_webui_model::{Month, ReportApi, SpendingReport};

use crate::Transport;
use crate::client::{HttpBackend, Outcome};

#[async_trait(?Send)]
impl<T: Transport> ReportApi for HttpBackend<T> {
    async fn spending_report(&self, from: Month, to: Month) -> Outcome<SpendingReport> {
        let path = self
            .scoped("/reports/spending")
            .with("from", from.to_string())
            .with("to", to.to_string());
        self.get(path).await
    }
}
