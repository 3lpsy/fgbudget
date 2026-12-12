use async_trait::async_trait;
use chrono::{DateTime, Utc};

use crate::{
    BankSyncError, ConnectionView, LinkInput, ProviderAccount, RangeExport, RangeInput,
    RequestUsage,
};

/// The bank sync calls a handler makes. Authorization is the caller's: every call names the
/// budget file it acts for, and a connection of another file is not found.
#[async_trait]
pub trait BankService: Send + Sync {
    /// The file's connections, oldest first.
    async fn connections(&self, file_id: &str) -> Result<Vec<ConnectionView>, BankSyncError>;

    /// Claims a setup token for the file; the same token again answers with its connection.
    async fn connect(
        &self,
        file_id: &str,
        setup_token: &str,
        at: DateTime<Utc>,
    ) -> Result<ConnectionView, BankSyncError>;

    /// Replaces a connection's access with a new setup token's.
    async fn reconnect(
        &self,
        file_id: &str,
        connection_id: &str,
        setup_token: &str,
        at: DateTime<Utc>,
    ) -> Result<ConnectionView, BankSyncError>;

    async fn disconnect(&self, file_id: &str, connection_id: &str) -> Result<(), BankSyncError>;

    /// The accounts the bank reports for a connection.
    async fn provider_accounts(
        &self,
        file_id: &str,
        connection_id: &str,
        at: DateTime<Utc>,
    ) -> Result<Vec<ProviderAccount>, BankSyncError>;

    async fn link_account(
        &self,
        file_id: &str,
        connection_id: &str,
        input: LinkInput,
        at: DateTime<Utc>,
    ) -> Result<(), BankSyncError>;

    async fn unlink_account(
        &self,
        file_id: &str,
        connection_id: &str,
        external_id: &str,
    ) -> Result<(), BankSyncError>;

    /// What the bridge returns for a named range, as a CSV; nothing reaches the budget.
    async fn export_range(
        &self,
        file_id: &str,
        connection_id: &str,
        input: RangeInput,
        include_pending: Option<bool>,
        at: DateTime<Utc>,
    ) -> Result<RangeExport, BankSyncError>;

    /// The connection's requests to the bridge in the last 24 hours.
    async fn request_usage(
        &self,
        connection_id: &str,
        at: DateTime<Utc>,
    ) -> Result<RequestUsage, BankSyncError>;
}
