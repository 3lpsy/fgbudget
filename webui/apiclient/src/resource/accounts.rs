use async_trait::async_trait;
use fgbudget_webui_model::{
    Account, AccountApi, AccountInput, AccountPatch, BankConnection, BankConnections,
    BankLinkInput, BankRangeExport, BankRangeExportInput, BankRangeInput, BankRangeSync,
    BankTokenInput, CloseAccountInput, ProviderAccounts, ReconcileInput, Reconciliation,
    SyncRequest,
};

use crate::client::{HttpBackend, Outcome};
use crate::query::segment;
use crate::{Method, Transport};

/// One bank account's link under its connection.
fn link_path(connection_id: &str, external_id: &str) -> String {
    format!(
        "/bank-connections/{}/links/{}",
        segment(connection_id),
        segment(external_id)
    )
}

#[async_trait(?Send)]
impl<T: Transport> AccountApi for HttpBackend<T> {
    async fn accounts(&self) -> Outcome<Vec<Account>> {
        self.get(self.scoped("/accounts")).await
    }

    async fn create_account(&self, input: AccountInput) -> Outcome<Account> {
        self.send(Method::Post, self.scoped("/accounts"), &input)
            .await
    }

    async fn update_account(&self, id: &str, patch: AccountPatch) -> Outcome {
        let path = format!("/accounts/{}", segment(id));
        self.done(Method::Patch, self.scoped(&path), &patch).await
    }

    async fn close_account(&self, id: &str, input: CloseAccountInput) -> Outcome {
        let path = format!("/accounts/{}/close", segment(id));
        self.done(Method::Post, self.scoped(&path), &input).await
    }

    async fn reopen_account(&self, id: &str) -> Outcome {
        let path = format!("/accounts/{}/reopen", segment(id));
        self.bare(Method::Post, self.scoped(&path)).await
    }

    async fn reconcile_account(&self, id: &str, input: ReconcileInput) -> Outcome<Reconciliation> {
        let path = format!("/accounts/{}/reconciliations", segment(id));
        self.send(Method::Post, self.scoped(&path), &input).await
    }

    async fn bank_connections(&self) -> Outcome<BankConnections> {
        self.get(self.scoped("/bank-connections")).await
    }

    async fn connect_bank(&self, input: BankTokenInput) -> Outcome<BankConnection> {
        self.send(
            Method::Post,
            self.scoped("/bank-connections").long(),
            &input,
        )
        .await
    }

    async fn reconnect_bank(&self, connection_id: &str, input: BankTokenInput) -> Outcome {
        let path = format!("/bank-connections/{}/reconnect", segment(connection_id));
        self.done(Method::Post, self.scoped(&path).long(), &input)
            .await
    }

    async fn disconnect_bank(&self, connection_id: &str) -> Outcome {
        let path = format!("/bank-connections/{}", segment(connection_id));
        self.bare(Method::Delete, self.scoped(&path)).await
    }

    async fn bank_accounts(&self, connection_id: &str) -> Outcome<ProviderAccounts> {
        let path = format!("/bank-connections/{}/accounts", segment(connection_id));
        self.get(self.scoped(&path).long()).await
    }

    async fn link_bank_account(
        &self,
        connection_id: &str,
        external_id: &str,
        input: BankLinkInput,
    ) -> Outcome {
        let path = link_path(connection_id, external_id);
        self.done(Method::Put, self.scoped(&path), &input).await
    }

    async fn unlink_bank_account(&self, connection_id: &str, external_id: &str) -> Outcome {
        let path = link_path(connection_id, external_id);
        self.bare(Method::Delete, self.scoped(&path)).await
    }

    async fn sync_bank(&self) -> Outcome<SyncRequest> {
        self.ask(Method::Post, self.scoped("/bank-connections/sync"))
            .await
    }

    async fn sync_bank_range(
        &self,
        connection_id: &str,
        input: BankRangeInput,
    ) -> Outcome<BankRangeSync> {
        let path = format!("/bank-connections/{}/sync-range", segment(connection_id));
        self.send(Method::Post, self.scoped(&path).long(), &input)
            .await
    }

    async fn export_bank_range(
        &self,
        connection_id: &str,
        input: BankRangeExportInput,
    ) -> Outcome<BankRangeExport> {
        let path = format!("/bank-connections/{}/export-range", segment(connection_id));
        self.send(Method::Post, self.scoped(&path).long(), &input)
            .await
    }
}
