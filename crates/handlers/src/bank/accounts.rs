use std::collections::HashMap;
use std::sync::Arc;

use chrono::Utc;
use fgbudget_auth::Actor;
use fgbudget_bank_sync_api::{BankService, BankSyncError, LinkView};
use fgbudget_orm::file;
use fgbudget_wire::{ProviderAccountData, ProviderAccountsData};
use fgbudget_wire_meta::{ApiError, ResponseData};
use fgbudget_worker_api::WorkerControl;

use super::data::{bank_error, ensure_manager, wait_secs};

fn answer(enabled: bool, accounts: Vec<ProviderAccountData>) -> ProviderAccountsData {
    ProviderAccountsData {
        enabled,
        accounts,
        waiting: false,
        retry_after_secs: None,
    }
}

/// What a connection offers right now.
pub(crate) enum Offered {
    /// The connection used its day of requests: seconds until one fits again.
    Waiting(u32),
    Accounts(Vec<ProviderAccountData>),
}

/// The accounts the bank offers through one connection, each with its link, in the bridge's
/// order. At most one request to the bridge, none inside the service's few minutes of memory.
pub(crate) async fn offered(
    bank: &dyn BankService,
    file: &file::Model,
    id: &str,
) -> Result<Offered, ApiError> {
    let now = Utc::now();
    let offered = match bank.provider_accounts(&file.id, id, now).await {
        Ok(offered) => offered,
        Err(BankSyncError::RequestLimit { retry_at }) => {
            let wait = (retry_at - now).to_std().unwrap_or_default();
            return Ok(Offered::Waiting(wait_secs(wait)));
        }
        Err(error) => return Err(bank_error(error)),
    };
    let views = bank.connections(&file.id).await.map_err(bank_error)?;
    let links: HashMap<String, LinkView> = views
        .into_iter()
        .filter(|view| view.id == id)
        .flat_map(|view| view.links)
        .map(|link| (link.external_id.clone(), link))
        .collect();
    let accounts = offered.into_iter().map(|account| {
        let link = links.get(&account.external_id);
        let (institution, institution_domain) = match account.institution {
            Some(found) => (Some(found.name), found.domain),
            None => (None, None),
        };
        ProviderAccountData {
            account_id: link.map(|link| link.account_id.clone()),
            sync_start: link.map(|link| link.sync_start.clone()),
            external_id: account.external_id,
            name: account.name,
            institution,
            institution_domain,
            currency: account.currency,
            balance: account.balance,
        }
    });
    Ok(Offered::Accounts(accounts.collect()))
}

/// The accounts the bank offers through one connection, each with its link. `waiting` when
/// the connection used its day of requests. It lists accounts the budget does not hold, so it
/// is the manager's to read.
pub async fn handle(
    bridge: Option<&Arc<dyn WorkerControl>>,
    actor: &Actor,
    file: &file::Model,
    id: &str,
) -> Result<ResponseData<ProviderAccountsData>, ApiError> {
    ensure_manager(actor, file)?;
    let Some(bank) = bridge.and_then(|worker| worker.bank()) else {
        return Ok(ResponseData::from_data(answer(false, Vec::new())));
    };
    Ok(ResponseData::from_data(
        match offered(bank, file, id).await? {
            Offered::Waiting(secs) => ProviderAccountsData {
                waiting: true,
                retry_after_secs: Some(secs),
                ..answer(true, Vec::new())
            },
            Offered::Accounts(accounts) => answer(true, accounts),
        },
    ))
}
