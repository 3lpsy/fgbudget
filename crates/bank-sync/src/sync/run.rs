use chrono::{DateTime, Utc};
use fgbudget_orm::bank_connection;
use fgbudget_queries::{
    BankSyncRecord, find_bank_connection, list_bank_account_links, record_bank_sync,
};
use fgbudget_simplefin::SimplefinError;

use super::each::Watched;
use super::fetch::{failure, range};
use super::fresh::feeds_behind;
use super::renumbered::{IDS_CHANGED, is_every_account_renamed};
use super::said::{Read, log_read};
use super::summary::{SyncState, SyncSummary};
use crate::requests::AskError;
use crate::{BankSync, BankSyncError, institution};

const MAX_NOTICES: usize = 50;
const SERVER_ERROR: &str = "The sync stopped on a server error. The server's log has the details.";

impl BankSync {
    /// Asks the bank for what is new on one connection and imports it. A bank or bridge that
    /// fails is recorded on the connection and returned as the summary's state; an error is
    /// returned only when the server itself could not do its part.
    pub async fn sync_connection(
        &self,
        connection_id: &str,
        at: DateTime<Utc>,
    ) -> Result<SyncSummary, BankSyncError> {
        let connection = find_bank_connection(&self.db, connection_id)
            .await?
            .ok_or(BankSyncError::NotFound("bank connection"))?;
        let _syncing = self.begin_sync(&connection.id)?;
        let mut summary = SyncSummary::new(&connection.id, &connection.file_id);
        let links = list_bank_account_links(&self.db, std::slice::from_ref(&connection.id)).await?;
        if links.is_empty() {
            return Ok(summary);
        }
        let links = self.open_links(links, &mut summary, at).await?;
        if links.is_empty() {
            return Ok(summary);
        }
        let Ok(access) = self.access_url(&connection) else {
            let message = crate::SealError::Open.to_string();
            return self
                .finish(
                    connection,
                    summary,
                    SyncState::Failed,
                    Some(message),
                    None,
                    at,
                )
                .await;
        };
        let behind = self.behind(&connection.file_id, &links, at).await?;
        let holds = self.oldest_holds(&connection.file_id, &links, at).await?;
        let Some(range) = range(&links, (&behind, &holds), &self.settings, at) else {
            return Err(BankSyncError::Invalid(
                "the sync range is outside the calendar",
            ));
        };
        let fetched = self.fetch(&connection.id, &access, &links, range, at).await;
        let set = match fetched {
            Ok(set) => set,
            // Nothing was sent: the connection keeps its status and its last attempt.
            Err(AskError::Server(error)) => return Err(*error),
            Err(AskError::Bridge(error)) => {
                let (state, message) = failure(&error);
                if let SimplefinError::RedirectElsewhere(host) = &error {
                    summary.refused_host = Some(host.clone());
                }
                return self
                    .finish(connection, summary, state, Some(message), None, at)
                    .await;
            }
        };
        if let Ok(query) = self.sync_query(&links, range) {
            log_read(Read::Sync, &connection.id, &query, &links, &set);
        }
        let notices = set.notices();
        summary.upstream_codes = set.codes().into_iter().map(str::to_owned).collect();
        // The bridge's words reach the person, cleaned; a misuse of its API is ours to read.
        let misuse = notices
            .iter()
            .filter(|notice| notice.is_for_developers())
            .count();
        if misuse > 0 {
            tracing::warn!(connection_id = %connection.id, upstream_code = "gen.api", notices = misuse, "the bank bridge reported a misuse of its API");
        }
        let shown = notices.iter().filter(|notice| !notice.is_for_developers());
        let provider = shown.map(|notice| notice.message.clone());
        summary.notices.extend(provider);
        let auth = notices.iter().find(|notice| notice.is_auth());
        // Not one linked account among those reported: the ids changed, and nothing is read.
        if is_every_account_renamed(&links, &set.accounts) {
            let message = Some(IDS_CHANGED.to_owned());
            return self
                .finish(connection, summary, SyncState::Failed, message, None, at)
                .await;
        }
        // Only an answer without errors is trusted to say that a hold is gone.
        let asked = DateTime::from_timestamp(range.start(), 0).map(|from| from.date_naive());
        let watched = Watched {
            from: asked.filter(|_| notices.is_empty()),
            accounts: holds.into_keys().collect(),
        };
        let imported = self
            .import_all(&connection, &links, (&set, &watched), &mut summary, at)
            .await;
        let held_back = match imported {
            Ok(held_back) => held_back,
            Err(error) => {
                // The caller logs the error it is handed; the connection is only marked here.
                let failed = Some(SERVER_ERROR.to_owned());
                self.record(connection, summary, SyncState::Failed, failed, None, at)
                    .await?;
                return Err(error);
            }
        };
        summary.feeds_behind = feeds_behind(&links, &set, &self.settings, at);
        // The import is done: a balance that cannot be read again costs only the notice.
        let noted = self.note_still_behind(&links, &set, &behind, &mut summary, at);
        if let Err(error) = noted.await {
            tracing::warn!(connection_id = %summary.connection_id, %error, "an account's balance could not be compared after the sync");
        }
        let (state, message) = match auth {
            Some(notice) => (SyncState::NeedsReconnect, Some(notice.message.clone())),
            None if held_back => (SyncState::Failed, Some(IDS_CHANGED.to_owned())),
            None => (SyncState::Working, None),
        };
        // Named after every institution its links now have, not after the first one reported.
        let stored =
            list_bank_account_links(&self.db, std::slice::from_ref(&connection.id)).await?;
        let label = institution::label(&institution::counted(&stored));
        self.finish(connection, summary, state, message, Some(label), at)
            .await
    }

    /// Records how the sync ended on the connection and leaves its one log line.
    async fn finish(
        &self,
        connection: bank_connection::Model,
        summary: SyncSummary,
        state: SyncState,
        message: Option<String>,
        reached: Option<Option<String>>,
        at: DateTime<Utc>,
    ) -> Result<SyncSummary, BankSyncError> {
        let summary = self
            .record(connection, summary, state, message, reached, at)
            .await?;
        summary.log();
        Ok(summary)
    }

    async fn record(
        &self,
        connection: bank_connection::Model,
        mut summary: SyncSummary,
        state: SyncState,
        message: Option<String>,
        reached: Option<Option<String>>,
        at: DateTime<Utc>,
    ) -> Result<SyncSummary, BankSyncError> {
        summary.notices.truncate(MAX_NOTICES);
        let notices = serde_json::to_string(&summary.notices).unwrap_or_else(|_| "[]".to_owned());
        let record = BankSyncRecord {
            status: state,
            message: message.clone(),
            notices: reached.is_some().then_some(notices),
            institution: reached.clone().flatten(),
            is_reached: reached.is_some(),
        };
        record_bank_sync(&self.db, connection, record, at).await?;
        summary.state = state;
        summary.message = message;
        Ok(summary)
    }
}
