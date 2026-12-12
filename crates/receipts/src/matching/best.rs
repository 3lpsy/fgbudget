use crate::matching::{AmountMatch, Ranked};

/// How far ahead in payee similarity (0 to 100) the first of two equal amount matches must be.
const SIMILARITY_LEAD: u8 = 30;

/// The most days from the purchase a candidate may be and still win on its date alone.
const NEAR_DAYS: u64 = 2;

/// How many days further from the purchase the runner-up must be for the date to decide.
const DATE_LEAD: u64 = 4;

/// The candidate a receipt is offered on, when one is clearly best: it is the only one; or
/// it alone matches the total exactly; or the runner-up matches the amount equally well but
/// its payee resembles the merchant far less; or no payee resembles the merchant and it is
/// clearly nearer in date. Anything closer is a tie. Expects the order `rank` gives.
pub fn clearly_best(ranked: &[Ranked]) -> Option<&Ranked> {
    let (best, rest) = ranked.split_first()?;
    let Some(next) = rest.first() else {
        return Some(best);
    };
    let is_exact = |ranked: &Ranked| ranked.amount == AmountMatch::Exact;
    let is_alone_exact = is_exact(best) && !is_exact(next);
    let is_same_tier = is_exact(best) == is_exact(next);
    let leads = best.payee_similarity >= next.payee_similarity.saturating_add(SIMILARITY_LEAD);
    (is_alone_exact || (is_same_tier && leads) || is_clearly_nearer(best, next)).then_some(best)
}

// A wrong match costs more than a tie, so the date decides only between exact amounts whose
// payees say nothing, for a candidate close to the purchase and a runner-up well beyond it.
fn is_clearly_nearer(best: &Ranked, next: &Ranked) -> bool {
    let is_nameless =
        |ranked: &Ranked| ranked.amount == AmountMatch::Exact && ranked.payee_similarity == 0;
    let (Some(near), Some(far)) = (best.days_apart, next.days_apart) else {
        return false;
    };
    let (near, far) = (near.unsigned_abs(), far.unsigned_abs());
    is_nameless(best) && is_nameless(next) && near <= NEAR_DAYS && far >= near + DATE_LEAD
}
