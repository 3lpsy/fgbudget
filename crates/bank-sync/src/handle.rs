use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};

use crate::{
    BankService, BankSync, BankSyncError, ConnectionView, LinkInput, ProviderAccount, RangeExport,
    RangeInput, RequestUsage,
};

/// Bank sync as the server hands it to the HTTP layer, behind `BankService`, so that layer
/// never builds against this crate.
#[derive(Clone)]
pub struct BankSyncHandle(pub Arc<BankSync>);

#[async_trait]
impl BankService for BankSyncHandle {
    async fn connections(&self, file_id: &str) -> Result<Vec<ConnectionView>, BankSyncError> {
        self.0.connections(file_id).await
    }

    async fn connect(
        &self,
        file_id: &str,
        setup_token: &str,
        at: DateTime<Utc>,
    ) -> Result<ConnectionView, BankSyncError> {
        self.0.connect(file_id, setup_token, at).await
    }

    async fn reconnect(
        &self,
        file_id: &str,
        connection_id: &str,
        setup_token: &str,
        at: DateTime<Utc>,
    ) -> Result<ConnectionView, BankSyncError> {
        self.0
            .reconnect(file_id, connection_id, setup_token, at)
            .await
    }

    async fn disconnect(&self, file_id: &str, connection_id: &str) -> Result<(), BankSyncError> {
        self.0.disconnect(file_id, connection_id).await
    }

    async fn provider_accounts(
        &self,
        file_id: &str,
        connection_id: &str,
        at: DateTime<Utc>,
    ) -> Result<Vec<ProviderAccount>, BankSyncError> {
        self.0.provider_accounts(file_id, connection_id, at).await
    }

    async fn link_account(
        &self,
        file_id: &str,
        connection_id: &str,
        input: LinkInput,
        at: DateTime<Utc>,
    ) -> Result<(), BankSyncError> {
        self.0.link_account(file_id, connection_id, input, at).await
    }

    async fn unlink_account(
        &self,
        file_id: &str,
        connection_id: &str,
        external_id: &str,
    ) -> Result<(), BankSyncError> {
        self.0
            .unlink_account(file_id, connection_id, external_id)
            .await
    }

    async fn export_range(
        &self,
        file_id: &str,
        connection_id: &str,
        input: RangeInput,
        include_pending: Option<bool>,
        at: DateTime<Utc>,
    ) -> Result<RangeExport, BankSyncError> {
        let export = self
            .0
            .export_range(file_id, connection_id, input, include_pending, at);
        export.await
    }

    async fn request_usage(
        &self,
        connection_id: &str,
        at: DateTime<Utc>,
    ) -> Result<RequestUsage, BankSyncError> {
        self.0.request_usage(connection_id, at).await
    }
}
