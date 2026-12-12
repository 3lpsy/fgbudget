use std::collections::HashSet;
use std::sync::{Arc, Mutex, PoisonError};

use fgbudget_open_budgets::Registry;
use fgbudget_orm::{DbConnection, bank_connection};
use fgbudget_queries::find_bank_connection;
use fgbudget_simplefin::{AccessUrl, Client, Limits};

use crate::requests::AccountCache;
use crate::{BankSyncError, SealKey, Settings};

/// Bank sync for every budget file of one server. Cheap to share behind an `Arc`.
pub struct BankSync {
    pub(crate) db: DbConnection,
    pub(crate) budgets: Arc<Registry>,
    pub(crate) client: Client,
    pub(crate) key: SealKey,
    pub(crate) settings: Settings,
    /// The longest span of days one read may name: what the client splits into its windows.
    pub(crate) max_range_days: u32,
    syncing: Mutex<HashSet<String>>,
    pub(crate) offers: AccountCache,
    /// Held through a claim and its store: a token sent twice at once is claimed once.
    pub(crate) claiming: tokio::sync::Mutex<()>,
}

/// Marks a connection as syncing until dropped.
pub(crate) struct Syncing<'a> {
    service: &'a BankSync,
    id: String,
}

impl Drop for Syncing<'_> {
    fn drop(&mut self) {
        self.service.syncing_ids().remove(&self.id);
    }
}

impl BankSync {
    /// `http` is the client every request to the bridge goes through; the caller gives it
    /// its trust roots. `limits` bound one fetch. Shared from the start: a claim outlives
    /// the caller that asked for it.
    pub fn new(
        db: DbConnection,
        budgets: Arc<Registry>,
        http: reqwest::Client,
        limits: Limits,
        key: SealKey,
        settings: Settings,
    ) -> Result<Arc<Self>, BankSyncError> {
        settings.ensure_valid().map_err(BankSyncError::Invalid)?;
        // One sync is counted whole before it is sent, so its windows must fit in a day.
        if settings.max_daily_requests < limits.max_windows {
            return Err(BankSyncError::Invalid(
                "the daily request limit must be at least the SimpleFIN window count",
            ));
        }
        let max_range_days = limits.max_range_days.saturating_mul(limits.max_windows);
        let client = Client::new(http, limits)
            .map_err(|_| BankSyncError::Invalid("SimpleFIN limits are out of range"))?;
        Ok(Arc::new(Self {
            db,
            budgets,
            client,
            key,
            settings,
            max_range_days,
            syncing: Mutex::new(HashSet::new()),
            offers: AccountCache::default(),
            claiming: tokio::sync::Mutex::new(()),
        }))
    }

    fn syncing_ids(&self) -> std::sync::MutexGuard<'_, HashSet<String>> {
        self.syncing.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn is_syncing(&self, connection_id: &str) -> bool {
        self.syncing_ids().contains(connection_id)
    }

    pub(crate) fn begin_sync(&self, connection_id: &str) -> Result<Syncing<'_>, BankSyncError> {
        if !self.syncing_ids().insert(connection_id.to_owned()) {
            return Err(BankSyncError::Busy);
        }
        Ok(Syncing {
            service: self,
            id: connection_id.to_owned(),
        })
    }

    /// A connection of this file. Another file's connection is not found.
    pub(crate) async fn connection_of(
        &self,
        file_id: &str,
        connection_id: &str,
    ) -> Result<bank_connection::Model, BankSyncError> {
        find_bank_connection(&self.db, connection_id)
            .await?
            .filter(|row| row.file_id == file_id)
            .ok_or(BankSyncError::NotFound("bank connection"))
    }

    pub(crate) fn access_url(
        &self,
        connection: &bank_connection::Model,
    ) -> Result<AccessUrl, BankSyncError> {
        let url = self
            .key
            .open(&connection.id, &connection.access_url_sealed)?;
        AccessUrl::parse(&url).map_err(|_| crate::SealError::Open.into())
    }
}
