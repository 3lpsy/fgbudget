use std::collections::BTreeMap;

use chrono::NaiveDate;

use crate::group;
use crate::model::{Charge, Limits, Settings};
use crate::series::Series;

/// A group keeps its newest charges only, which bounds the work one busy payee can cause.
const GROUP_CAP: usize = 400;

/// The subscriptions and bills in `charges`, best first, at most `max_suggestions`. Only
/// payments count: a refund or an income never forms a series.
pub fn detect(charges: &[Charge], today: NaiveDate, settings: &Settings) -> Vec<Series> {
    detect_where(charges, today, settings, |_| true)
}

/// Applies eligibility before the limit, so already decided or tracked series take no slots.
pub fn detect_where(
    charges: &[Charge],
    today: NaiveDate,
    settings: &Settings,
    is_eligible: impl Fn(&Series) -> bool,
) -> Vec<Series> {
    let limits = Limits::of(settings);
    let mut groups: BTreeMap<(&str, &str), Vec<&Charge>> = BTreeMap::new();
    for charge in charges.iter().filter(|charge| charge.amount < 0) {
        let key = (charge.payee.as_str(), charge.account.as_str());
        groups.entry(key).or_default().push(charge);
    }

    let mut found = Vec::new();
    for payments in groups.values_mut() {
        // The id breaks ties, so the input's order never shows in the answer.
        payments.sort_by(|a, b| (a.date, &a.id, a.amount).cmp(&(b.date, &b.id, b.amount)));
        let newest = payments.len().saturating_sub(GROUP_CAP);
        found.extend(group::series_of(&payments[newest..], today, &limits));
    }

    found.sort_by(|a, b| {
        b.confidence.cmp(&a.confidence).then_with(|| {
            (&a.payee, &a.account, a.cadence, a.typical, &a.charges)
                .cmp(&(&b.payee, &b.account, b.cadence, b.typical, &b.charges))
        })
    });
    found.retain(is_eligible);
    found.truncate(settings.max_suggestions);
    found
}
