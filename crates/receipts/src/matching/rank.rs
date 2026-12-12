use std::cmp::Reverse;

use crate::extract::Receipt;
use crate::matching::{AmountMatch, Candidate, MatchSettings, Ranked, similarity};

/// Ranks the receipt's possible payments inside the date window: exact amount, then within the
/// tip tolerance; payee similarity breaks ties, then the nearer date, which alone orders payees
/// unlike the merchant. It decides nothing: the caller judges an empty, single or longer list.
pub fn rank(receipt: &Receipt, candidates: &[Candidate], settings: &MatchSettings) -> Vec<Ranked> {
    let mut ranked: Vec<Ranked> = candidates
        .iter()
        .filter_map(|candidate| consider(receipt, candidate, settings))
        .collect();
    ranked.sort_by(|a, b| order(a).cmp(&order(b)).then_with(|| a.id.cmp(&b.id)));
    ranked
}

fn order(ranked: &Ranked) -> (u8, Reverse<u8>, u64) {
    let tier = match ranked.amount {
        AmountMatch::Exact => 0,
        AmountMatch::WithinTip { .. } => 1,
    };
    let distance = ranked.days_apart.map_or(u64::MAX, i64::unsigned_abs);
    (tier, Reverse(ranked.payee_similarity), distance)
}

fn consider(receipt: &Receipt, candidate: &Candidate, settings: &MatchSettings) -> Option<Ranked> {
    let total = receipt.total_minor;
    // A purchase leaves the account and a refund enters it; the same direction is no match.
    let is_opposite =
        (total > 0 && candidate.amount_minor < 0) || (total < 0 && candidate.amount_minor > 0);
    if !is_opposite {
        return None;
    }
    let days_apart = receipt
        .purchased_on
        .map(|purchased_on| (candidate.date - purchased_on).num_days());
    if days_apart.is_some_and(|days| days.abs() > settings.window_days()) {
        return None;
    }
    let total = total.unsigned_abs();
    let charged = candidate.amount_minor.unsigned_abs();
    let amount = if charged == total {
        AmountMatch::Exact
    } else {
        AmountMatch::WithinTip {
            extra_minor: tip(receipt, total, charged, settings)?,
        }
    };
    // A payee renamed by a person can hide the merchant the bank's text still names.
    let payee_similarity = similarity(&receipt.merchant, &candidate.payee)
        .max(similarity(&receipt.merchant, &candidate.imported_payee));
    Some(Ranked {
        id: candidate.id.clone(),
        amount,
        days_apart,
        payee_similarity,
    })
}

// What the bank charged above the total, when a tip added after the receipt could explain it.
fn tip(receipt: &Receipt, total: u64, charged: u64, settings: &MatchSettings) -> Option<i64> {
    let is_untipped_purchase = receipt.total_minor > 0 && receipt.tip_minor.unwrap_or(0) == 0;
    let extra = charged.checked_sub(total).filter(|extra| *extra > 0)?;
    let is_within = u128::from(extra) * 100 <= u128::from(total) * settings.tip_percent();
    (is_untipped_purchase && is_within)
        .then(|| i64::try_from(extra).ok())
        .flatten()
}
