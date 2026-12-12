use async_trait::async_trait;

use super::Outcome;
use crate::{
    Account, AccountInput, AccountPatch, BankConnection, BankConnections, BankLinkInput,
    BankRangeExport, BankRangeExportInput, BankRangeInput, BankRangeSync, BankTokenInput,
    CloseAccountInput, ProviderAccounts, ReconcileInput, Reconciliation, SyncRequest,
};

/// Accounts and their bank links. Connecting, reconnecting, disconnecting, listing a bank's
/// accounts, linking and reading a range again are for the budget's owner or an admin:
/// anyone else is `Forbidden`.
#[async_trait(?Send)]
pub trait AccountApi {
    async fn accounts(&self) -> Outcome<Vec<Account>>;
    async fn create_account(&self, input: AccountInput) -> Outcome<Account>;
    async fn update_account(&self, id: &str, patch: AccountPatch) -> Outcome;
    async fn close_account(&self, id: &str, input: CloseAccountInput) -> Outcome;
    async fn reopen_account(&self, id: &str) -> Outcome;
    async fn reconcile_account(&self, id: &str, input: ReconcileInput) -> Outcome<Reconciliation>;
    async fn bank_connections(&self) -> Outcome<BankConnections>;
    /// Claims a setup token: a new connection with no links yet.
    async fn connect_bank(&self, input: BankTokenInput) -> Outcome<BankConnection>;
    async fn reconnect_bank(&self, connection_id: &str, input: BankTokenInput) -> Outcome;
    /// Forgets the connection and its links; what it imported stays.
    async fn disconnect_bank(&self, connection_id: &str) -> Outcome;
    /// The accounts the bank offers. It asks the bridge, so it is for linking, not polling.
    async fn bank_accounts(&self, connection_id: &str) -> Outcome<ProviderAccounts>;
    async fn link_bank_account(
        &self,
        connection_id: &str,
        external_id: &str,
        input: BankLinkInput,
    ) -> Outcome;
    async fn unlink_bank_account(&self, connection_id: &str, external_id: &str) -> Outcome;
    async fn sync_bank(&self) -> Outcome<SyncRequest>;
    /// Asks one connection's bank for a span of days again and imports it as a sync does.
    /// It waits for the answer and spends the connection's requests of the day.
    async fn sync_bank_range(
        &self,
        connection_id: &str,
        input: BankRangeInput,
    ) -> Outcome<BankRangeSync>;
    /// What the bank returns for a span of days, as a CSV. Nothing is imported.
    async fn export_bank_range(
        &self,
        connection_id: &str,
        input: BankRangeExportInput,
    ) -> Outcome<BankRangeExport>;
}
