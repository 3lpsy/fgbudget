use std::sync::Arc;

use chrono::{DateTime, Utc};
use fgbudget_queries::{delete_bank_connection, list_bank_account_links, list_bank_connections};

use crate::view::connection_view;
use crate::{BankSync, BankSyncError, ConnectionView};

impl BankSync {
    /// A file's connections, oldest first, each with its linked accounts.
    pub async fn connections(&self, file_id: &str) -> Result<Vec<ConnectionView>, BankSyncError> {
        let rows = list_bank_connections(&self.db, file_id).await?;
        let ids: Vec<String> = rows.iter().map(|row| row.id.clone()).collect();
        let links = list_bank_account_links(&self.db, &ids).await?;
        Ok(rows
            .into_iter()
            .map(|row| {
                let is_syncing = self.is_syncing(&row.id);
                connection_view(row, &links, is_syncing, &self.settings)
            })
            .collect())
    }

    /// Links a SimpleFIN setup token to a budget file. A token is claimed once, so the claim
    /// and the store of the sealed access URL end together even when the caller is gone,
    /// and the same token sent again answers with the connection it made: a dropped request
    /// is repeated, not lost. The claim is the new connection's first request of its day.
    pub async fn connect(
        self: &Arc<Self>,
        file_id: &str,
        setup_token: &str,
        at: DateTime<Utc>,
    ) -> Result<ConnectionView, BankSyncError> {
        let (file_id, token) = (file_id.to_owned(), setup_token.to_owned());
        let linked = self.unparted(|bank| async move {
            let row = bank.connect_here(&file_id, &token, at).await?;
            let links = list_bank_account_links(&bank.db, std::slice::from_ref(&row.id)).await?;
            Ok(connection_view(row, &links, false, &bank.settings))
        });
        linked.await
    }

    /// Gives a connection a new access URL from a new setup token; its links stay. Safe
    /// against a caller that goes away and a token sent twice, as `connect` is.
    pub async fn reconnect(
        self: &Arc<Self>,
        file_id: &str,
        connection_id: &str,
        setup_token: &str,
        at: DateTime<Utc>,
    ) -> Result<ConnectionView, BankSyncError> {
        let (file_id, id) = (file_id.to_owned(), connection_id.to_owned());
        let token = setup_token.to_owned();
        let linked = self.unparted(|bank| async move {
            let row = bank.reconnect_here(&file_id, &id, &token, at).await?;
            let links = list_bank_account_links(&bank.db, std::slice::from_ref(&row.id)).await?;
            Ok(connection_view(row, &links, false, &bank.settings))
        });
        linked.await
    }

    /// Forgets a connection, its access URL and its links. Imported transactions stay.
    pub async fn disconnect(
        &self,
        file_id: &str,
        connection_id: &str,
    ) -> Result<(), BankSyncError> {
        let row = self.connection_of(file_id, connection_id).await?;
        delete_bank_connection(&self.db, &row.id).await?;
        self.offers.forget(&row.id);
        tracing::info!(connection_id = %row.id, "bank connection removed");
        Ok(())
    }
}
