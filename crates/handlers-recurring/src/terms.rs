use chrono::{NaiveDate, Utc};
use fgbudget_activity_log::{Entry, record};
use fgbudget_actual_math::MAX_AMOUNT;
use fgbudget_auth::Actor;
use fgbudget_orm::recurring_item::Status;
use fgbudget_queries::RecurringItemSet;
use fgbudget_recurring::{Amount, Item, ItemStatus};
use fgbudget_wire_meta::ApiError;
use serde_json::json;

use fgbudget_handlers::AppState;
use fgbudget_handlers::lookup::Lookup;

/// A day a person wrote, `YYYY-MM-DD`.
pub fn day(text: &str) -> Result<NaiveDate, ApiError> {
    let parsed = NaiveDate::parse_from_str(text, "%Y-%m-%d");
    parsed.map_err(|_| ApiError::invalid("A day is written YYYY-MM-DD"))
}

/// The expected amount from what was given: one figure, or both ends of a range. A payment
/// is negative, and both ends of a range are on one side of zero.
pub(crate) fn amount(
    one: Option<i64>,
    range: (Option<i64>, Option<i64>),
) -> Result<Option<Amount>, ApiError> {
    let found = match (one, range) {
        (Some(amount), _) => Amount::About(amount),
        (None, (Some(low), Some(high))) => Amount::Between(low.min(high), low.max(high)),
        _ => return Ok(None),
    };
    let (low, high) = found.range();
    let is_sided = (low < 0) == (high < 0) && low != 0 && high != 0;
    let is_sized = low.unsigned_abs() <= MAX_AMOUNT.unsigned_abs()
        && high.unsigned_abs() <= MAX_AMOUNT.unsigned_abs();
    if is_sided && is_sized {
        Ok(Some(found))
    } else {
        Err(ApiError::invalid(
            "An amount is not zero, and a range stays on one side of zero",
        ))
    }
}

/// Refuses an id that names nothing live in the budget.
pub(crate) fn ensure_known(lookup: &Lookup, item: &ItemIds<'_>) -> Result<(), ApiError> {
    let payee = item.payee.is_none_or(|id| lookup.payees.contains_key(id));
    let account = item
        .account
        .is_none_or(|id| lookup.accounts.contains_key(id));
    let category = item
        .category
        .is_none_or(|id| lookup.categories.contains_key(id));
    match (payee, account, category) {
        (false, _, _) => Err(ApiError::not_found("Payee not found")),
        (_, false, _) => Err(ApiError::not_found("Account not found")),
        (_, _, false) => Err(ApiError::not_found("Category not found")),
        _ => Ok(()),
    }
}

pub(crate) struct ItemIds<'a> {
    pub payee: Option<&'a str>,
    pub account: Option<&'a str>,
    pub category: Option<&'a str>,
}

/// What the server keeps beside a schedule, as the item now stands.
pub(crate) fn kept(item: &Item) -> RecurringItemSet {
    RecurringItemSet {
        status: match item.status {
            ItemStatus::Paused => Status::Paused,
            ItemStatus::Cancelled => Status::Cancelled,
            ItemStatus::Active | ItemStatus::Ended => Status::Active,
        },
        origin: item.origin.clone(),
        category_id: item.category.clone(),
        is_set_aside: item.is_set_aside,
        any_date: item.any_date,
    }
}

/// One line of the activity log: who did what to which item or how many. Ids and counts only.
pub(crate) async fn log(
    state: &AppState,
    actor: &Actor,
    file_id: &str,
    (code, subject, count): (&'static str, &str, usize),
) {
    let who = fgbudget_handlers::filing::actor_of(actor);
    let entry = Entry::new(file_id, who, code, subject)
        .by(Some(&actor.user_id))
        .with_detail(json!({ "count": count }));
    record(&state.db, entry, Utc::now()).await;
}
