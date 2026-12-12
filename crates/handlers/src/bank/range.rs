use chrono::{DateTime, NaiveDate, Utc};
use fgbudget_bank_sync_api::{BankSyncError, RangeInput, Returned};
use fgbudget_wire::BankRangeReturnedData;
use fgbudget_wire_meta::ApiError;

use super::data::{bank_error, wait_secs};

fn day(text: &str) -> Result<NaiveDate, ApiError> {
    NaiveDate::parse_from_str(text, "%Y-%m-%d")
        .map_err(|_| ApiError::invalid("A date is written YYYY-MM-DD"))
}

/// The span and the accounts a range request names, its days read as calendar days.
pub(crate) fn range_input(
    from: &str,
    to: &str,
    account_ids: Option<Vec<String>>,
) -> Result<RangeInput, ApiError> {
    Ok(RangeInput {
        from: day(from)?,
        to: day(to)?,
        account_ids,
    })
}

/// A refusal of a range read in words for the person who asked: how long a range may be,
/// and how long until the connection's day of requests has room for this one.
pub(crate) fn range_error(error: BankSyncError, now: DateTime<Utc>) -> ApiError {
    match error {
        BankSyncError::RangeTooLong { max_days } => {
            ApiError::invalid(format!("A range covers at most {max_days} days"))
        }
        BankSyncError::RequestLimit { retry_at } => {
            let wait = (retry_at - now).to_std().unwrap_or_default();
            let minutes = wait_secs(wait).div_ceil(60).max(1);
            ApiError::unavailable(format!(
                "This would pass the bank bridge's daily request limit. Try again in \
                 {minutes} minutes"
            ))
        }
        other => bank_error(other),
    }
}

pub(crate) fn returned_data(returned: Returned) -> BankRangeReturnedData {
    BankRangeReturnedData {
        account_id: returned.account_id,
        reported: returned.is_reported,
        posted: returned.posted,
        pending: returned.pending,
        oldest: returned.oldest.map(|day| day.to_string()),
        newest: returned.newest.map(|day| day.to_string()),
    }
}
