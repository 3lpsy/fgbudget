use std::collections::HashMap;

use chrono::{DateTime, Utc};
use fgbudget_actual_queries::accounts;
use fgbudget_orm::bank_account_link;
use fgbudget_queries::{
    is_setup_token_tried, list_bank_account_links, list_bank_connections, record_setup_attempt,
};
use fgbudget_writes::{live_file, millis_of};

use crate::claim::token_hash;
use crate::requests::Share;
use crate::{BankSync, BankSyncError, LinkInput, ProviderAccount};

/// What seeding a connection from configuration did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SeededConnection {
    /// The token was claimed; the id of the new connection.
    Connected(String),
    /// The file has a connection already: the token is left alone.
    AlreadyConnected,
    /// This token was sent to the bridge before, whatever came of it.
    AlreadyTried,
    /// The bridge refused the token or it is not one. It will not be sent again.
    Refused(String),
}

/// What seeding account links from configuration did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SeededLinks {
    pub linked: u32,
    /// Links that were there already.
    pub kept: u32,
    /// Links whose bank account or budget account is not there yet, or not just once.
    pub waiting: u32,
    /// Set when a connection had used its share of the day's requests and was not asked:
    /// its pairs wait for a start after this moment.
    pub limited_until: Option<DateTime<Utc>>,
}

/// The one thing with this name, when exactly one has it.
fn only<'a, T>(mut found: impl Iterator<Item = &'a T>) -> Option<&'a T> {
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

fn is_linked(links: &[bank_account_link::Model], bank: &str, account_id: &str) -> bool {
    links.iter().any(|link| {
        (link.external_id == bank || link.external_name == bank) && link.account_id == account_id
    })
}

fn offered<'a>(accounts: &'a [ProviderAccount], bank: &str) -> Option<&'a ProviderAccount> {
    let by_id = accounts.iter().find(|account| account.external_id == bank);
    by_id.or_else(|| only(accounts.iter().filter(|account| account.name == bank)))
}

impl BankSync {
    /// Gives a budget file without a connection one from a configured setup token. The
    /// token's hash is remembered once the bridge answered, so a dead token is sent once;
    /// a bridge that could not be reached is an error and the next start tries again.
    pub async fn seed_connection(
        &self,
        file_id: &str,
        setup_token: &str,
        at: DateTime<Utc>,
    ) -> Result<SeededConnection, BankSyncError> {
        let (file, _) = live_file(&self.db, file_id).await?;
        if !list_bank_connections(&self.db, &file.id).await?.is_empty() {
            return Ok(SeededConnection::AlreadyConnected);
        }
        let hash = token_hash(setup_token);
        if is_setup_token_tried(&self.db, &hash).await? {
            return Ok(SeededConnection::AlreadyTried);
        }
        // The worker is not a request that may go away: the claim runs in this task.
        let (is_claimed, seeded) = match self.connect_here(&file.id, setup_token, at).await {
            Ok(row) => (true, SeededConnection::Connected(row.id)),
            Err(error @ (BankSyncError::Refused(_) | BankSyncError::Invalid(_))) => {
                (false, SeededConnection::Refused(error.to_string()))
            }
            Err(error) => return Err(error),
        };
        record_setup_attempt(&self.db, &hash, &file.id, is_claimed, at).await?;
        Ok(seeded)
    }

    /// The open budget accounts of a file, by name.
    async fn open_accounts(
        &self,
        file_id: &str,
        at: DateTime<Utc>,
    ) -> Result<Vec<(String, String)>, BankSyncError> {
        let (file, id) = live_file(&self.db, file_id).await?;
        let mut lease = self.budgets.lock(&id).await;
        let budget = lease.budget(&file, millis_of(at)).await?;
        let open = accounts(budget.db()).await?;
        Ok(open
            .into_iter()
            .filter(|account| !account.closed)
            .map(|account| (account.name, account.id))
            .collect())
    }

    /// Links configured pairs of bank account (its id or name at the bridge) and budget
    /// account name, where both exist exactly once. A pair already linked costs nothing; the
    /// others cost one request to the bridge per connection, from half of its day of
    /// requests. Past that the pairs are left waiting, which is not an error.
    pub async fn seed_links(
        &self,
        file_id: &str,
        pairs: &[(String, String)],
        at: DateTime<Utc>,
    ) -> Result<SeededLinks, BankSyncError> {
        let mut seeded = SeededLinks::default();
        if pairs.is_empty() {
            return Ok(seeded);
        }
        let connections = list_bank_connections(&self.db, file_id).await?;
        let ids: Vec<String> = connections.iter().map(|row| row.id.clone()).collect();
        let links = list_bank_account_links(&self.db, &ids).await?;
        let open = self.open_accounts(file_id, at).await?;
        // Bank account to budget account id, for the pairs still to link.
        let mut wanted: HashMap<&str, &str> = HashMap::new();
        for (bank, name) in pairs {
            match only(open.iter().filter(|(open_name, _)| open_name == name)) {
                Some((_, id)) if is_linked(&links, bank, id) => seeded.kept += 1,
                Some((_, id)) => {
                    wanted.insert(bank, id);
                }
                None => seeded.waiting += 1,
            }
        }
        for connection in &ids {
            if wanted.is_empty() {
                break;
            }
            let listed = self
                .offered(file_id, connection, Share::Half, None, at)
                .await;
            let accounts = match listed {
                Ok(accounts) => accounts,
                Err(BankSyncError::RequestLimit { retry_at }) => {
                    seeded.limited_until = Some(retry_at);
                    continue;
                }
                Err(error) => return Err(error),
            };
            let found: Vec<(&str, &ProviderAccount)> = wanted
                .keys()
                .filter_map(|bank| Some((*bank, offered(&accounts, bank)?)))
                .collect();
            for (bank, account) in found {
                let Some(account_id) = wanted.remove(bank) else {
                    continue;
                };
                let input = LinkInput {
                    external_id: account.external_id.clone(),
                    external_name: account.name.clone(),
                    account_id: account_id.to_owned(),
                    sync_start: None,
                };
                match self.link_account(file_id, connection, input, at).await {
                    Ok(()) => seeded.linked += 1,
                    Err(BankSyncError::Invalid(_) | BankSyncError::NotFound(_)) => {
                        seeded.waiting += 1;
                    }
                    Err(error) => return Err(error),
                }
            }
        }
        seeded.waiting += u32::try_from(wanted.len()).unwrap_or(u32::MAX);
        Ok(seeded)
    }
}
