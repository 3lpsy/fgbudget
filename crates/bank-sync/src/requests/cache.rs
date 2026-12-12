use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use chrono::{DateTime, Utc};

use crate::ProviderAccount;

type Listed = (DateTime<Utc>, Vec<ProviderAccount>);

/// The account list each connection's bank last offered. Memory only, one entry a connection.
#[derive(Default)]
pub(crate) struct AccountCache(Mutex<HashMap<String, Listed>>);

impl AccountCache {
    fn entries(&self) -> MutexGuard<'_, HashMap<String, Listed>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The list offered less than `ttl_secs` ago, if any. With 0 nothing is ever served again.
    pub(crate) fn get(
        &self,
        connection_id: &str,
        ttl_secs: u32,
        at: DateTime<Utc>,
    ) -> Option<Vec<ProviderAccount>> {
        let entries = self.entries();
        let (listed_at, accounts) = entries.get(connection_id)?;
        let age = (at - *listed_at).num_seconds();
        (0..i64::from(ttl_secs))
            .contains(&age)
            .then(|| accounts.clone())
    }

    pub(crate) fn put(
        &self,
        connection_id: &str,
        at: DateTime<Utc>,
        accounts: Vec<ProviderAccount>,
    ) {
        self.entries()
            .insert(connection_id.to_owned(), (at, accounts));
    }

    /// A connection that was linked again or removed may offer other accounts, or none.
    pub(crate) fn forget(&self, connection_id: &str) {
        self.entries().remove(connection_id);
    }
}
