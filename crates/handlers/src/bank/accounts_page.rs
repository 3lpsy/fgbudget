use std::sync::Arc;

use fgbudget_auth::Actor;
use fgbudget_orm::file;
use fgbudget_wire::{ProviderAccountData, ProviderAccountsPageData, ScopedPageQuery};
use fgbudget_wire_meta::{ApiError, Cursor, CursorPage, PageLimits, ResponseData};
use fgbudget_worker_api::WorkerControl;

use super::accounts::{Offered, offered};
use super::data::ensure_manager;
use crate::paging::Paging;

fn answer(
    enabled: bool,
    wait: Option<u32>,
    page: CursorPage<ProviderAccountData>,
) -> ProviderAccountsPageData {
    ProviderAccountsPageData {
        enabled,
        waiting: wait.is_some(),
        retry_after_secs: wait,
        items: page.items,
        next: page.next,
    }
}

/// One page of the accounts a bank offers, by name without regard to case and then by the
/// bank's id. Every page is cut from the list the service remembers for a few minutes, so
/// walking the pages asks the bridge once at most. The manager's to read.
pub async fn handle(
    bridge: Option<&Arc<dyn WorkerControl>>,
    actor: &Actor,
    file: &file::Model,
    id: &str,
    pages: &PageLimits,
    query: ScopedPageQuery,
) -> Result<ResponseData<ProviderAccountsPageData>, ApiError> {
    ensure_manager(actor, file)?;
    let paging = Paging::of(pages, query.size, query.after.as_deref())?;
    let Some(bank) = bridge.and_then(|worker| worker.bank()) else {
        return Ok(ResponseData::from_data(answer(
            false,
            None,
            CursorPage::empty(),
        )));
    };
    let accounts = match offered(bank, file, id).await? {
        Offered::Waiting(secs) => {
            let nothing = answer(true, Some(secs), CursorPage::empty());
            return Ok(ResponseData::from_data(nothing));
        }
        Offered::Accounts(accounts) => accounts,
    };
    let mut keyed: Vec<(String, ProviderAccountData)> = accounts
        .into_iter()
        .map(|account| (account.name.to_lowercase(), account))
        .collect();
    keyed.sort_by(|a, b| (&a.0, &a.1.external_id).cmp(&(&b.0, &b.1.external_id)));
    let after = paging.after.as_ref();
    let later = keyed.into_iter().filter(|(name, account)| {
        after.is_none_or(|after| {
            (name.as_str(), account.external_id.as_str()) > (after.key.as_str(), after.id.as_str())
        })
    });
    let limit = usize::try_from(paging.size).unwrap_or(usize::MAX);
    let rows: Vec<_> = later.take(limit.saturating_add(1)).collect();
    let page = CursorPage::cut(
        rows,
        paging.size,
        |(name, account)| Cursor::new(name, &account.external_id),
        |(_, account)| account,
    );
    Ok(ResponseData::from_data(answer(true, None, page)))
}
