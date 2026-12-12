use async_trait::async_trait;

use super::Outcome;
use crate::{Month, SpendingReport};

#[async_trait(?Send)]
pub trait ReportApi {
    async fn spending_report(&self, from: Month, to: Month) -> Outcome<SpendingReport>;
}
