use fgbudget_actual_queries::payees;
use fgbudget_changes::{StoredTransaction, stored_between};
use fgbudget_merge_policy::{
    Limits, is_plain, is_transfer_payee, is_transfer_text, rank, twins, window,
};
use fgbudget_orm::DbConnection;
use fgbudget_orm::transaction_merge::Kind;
use sea_orm::ConnectionTrait;

use crate::load::{Accounts, live_leg};
use crate::twins::rows_around;
use crate::{DistinctPairs, MergeError};

/// The most candidates one answer lists.
const MAX_OFFERS: usize = 20;

/// A transaction offered for merging with the one asked about, or for linking with it as
/// the other half of one transfer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub id: String,
    /// 1 to 100.
    pub score: u8,
    pub amount_off: u64,
    pub days_apart: u32,
    /// It lies in the other account of the asked transfer and may be that side's duplicate.
    pub is_counterpart: bool,
    /// What the two would become: one row, or the two halves of a transfer.
    pub link: Kind,
}

async fn offers<C: ConnectionTrait>(
    budget: &C,
    target: &StoredTransaction,
    distinct: &DistinctPairs,
    limits: &Limits,
    is_counterpart: bool,
) -> Result<Vec<Offer>, MergeError> {
    let account = target.account.as_deref().unwrap_or_default();
    let Some((from, to)) = target
        .date
        .and_then(|date| window(date, limits.window_days))
    else {
        return Ok(Vec::new());
    };
    let rows = stored_between(budget, account, from, to).await?;
    let ranked = rank(target, &rows, |a, b| distinct.is_distinct(a, b), limits);
    Ok(ranked
        .into_iter()
        .map(|candidate| Offer {
            id: candidate.id,
            score: candidate.score,
            amount_off: candidate.amount_off,
            days_apart: candidate.days_apart,
            is_counterpart,
            link: Kind::Merge,
        })
        .collect())
}

/// The rows of other open accounts that may be the other half of one transfer with a plain
/// `target`, scored by its payee and bank text.
async fn transfer_offers<C: ConnectionTrait>(
    budget: &C,
    target: &StoredTransaction,
    distinct: &DistinctPairs,
    limits: &Limits,
    peer_account: Option<&str>,
) -> Result<Vec<Offer>, MergeError> {
    if !is_plain(target) {
        return Ok(Vec::new());
    }
    let accounts = Accounts::load(budget).await?;
    let rows = if let Some(account) = peer_account {
        if !accounts.is_open(Some(account)) || target.account.as_deref() == Some(account) {
            return Ok(Vec::new());
        }
        let Some((from, to)) = target
            .date
            .and_then(|date| window(date, limits.window_days))
        else {
            return Ok(Vec::new());
        };
        stored_between(budget, account, from, to).await?
    } else {
        rows_around(budget, &accounts, target, limits.window_days).await?
    };
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let all = payees(budget).await?;
    let payee = all
        .iter()
        .find(|payee| Some(&payee.id) == target.payee.as_ref());
    // Each text is judged alone: the payee, what the bank called it, and the bank's own text.
    let names = [
        payee.map(|payee| payee.name.as_str()),
        target.imported_payee.as_deref(),
    ];
    let is_named = |name: &&str| is_transfer_payee(name, &accounts.names);
    let named = names.into_iter().flatten().filter(is_named);
    let noted = target
        .notes
        .as_deref()
        .filter(|text| is_transfer_text(text));
    let text = named.chain(noted).collect::<Vec<_>>().join(" ");
    let found = twins(
        target,
        &rows,
        |a, b| distinct.is_distinct(a, b),
        limits,
        &text,
    );
    Ok(found
        .into_iter()
        .map(|candidate| Offer {
            id: candidate.id,
            score: candidate.score,
            amount_off: candidate.amount_off,
            days_apart: candidate.days_apart,
            is_counterpart: false,
            link: Kind::Transfer,
        })
        .collect())
}

/// Exact, eligible peers only. Keep the full list so a write cannot fabricate a second peer
/// when an account has a matching transaction below a display limit.
pub async fn transfer_candidates<C: ConnectionTrait>(
    db: &DbConnection,
    budget: &C,
    file_id: &str,
    id: &str,
    window_days: u32,
    peer_account: Option<&str>,
) -> Result<Vec<Offer>, MergeError> {
    let source = live_leg(budget, id).await?;
    let accounts = Accounts::load(budget).await?;
    accounts.ensure_open(source.rows())?;
    let distinct = DistinctPairs::load(db, file_id).await?;
    transfer_offers(
        budget,
        &source.row,
        &distinct,
        &Limits {
            tolerance_percent: 0,
            window_days,
        },
        peer_account,
    )
    .await
}

/// The transactions that may be the same purchase as `id`, likeliest first: in its account,
/// and for a transfer also in the other account, against its other half. A plain row is
/// also offered the rows of other accounts that may be its other half as a transfer. Pairs a
/// person called different are left out.
pub async fn candidates<C: ConnectionTrait>(
    db: &DbConnection,
    budget: &C,
    file_id: &str,
    id: &str,
    limits: &Limits,
) -> Result<Vec<Offer>, MergeError> {
    let leg = live_leg(budget, id).await?;
    if leg.row.is_child {
        return Err(MergeError::NotFound("transaction"));
    }
    let distinct = DistinctPairs::load(db, file_id).await?;
    let mut found = offers(budget, &leg.row, &distinct, limits, false).await?;
    if let Some(half) = leg.other_half.as_ref().filter(|half| !half.is_child) {
        found.extend(offers(budget, half, &distinct, limits, true).await?);
    }
    found.extend(transfer_offers(budget, &leg.row, &distinct, limits, None).await?);
    found.sort_by(|a, b| (b.score, a.days_apart, &a.id).cmp(&(a.score, b.days_apart, &b.id)));
    found.truncate(MAX_OFFERS);
    Ok(found)
}
