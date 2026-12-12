use chrono::{DateTime, Days, NaiveDate, NaiveTime, Utc};
use fgbudget_orm::{bank_account_link, bank_connection};
use fgbudget_queries::list_bank_account_links;
use fgbudget_simplefin::{AccessUrl, AccountSet, AccountsQuery, DateRange};
use fgbudget_writes::local_day;

use crate::requests::{AskError, Share};
use crate::sync::{Read, log_read};
use crate::{BankSync, BankSyncError};

pub use fgbudget_bank_sync_api::RangeInput;

/// The most budget accounts one range read may name.
const MAX_CHOSEN: usize = 200;
const OUTSIDE: &str = "the range is outside the calendar";

/// The read of `from` to `to`, both inclusive, as the bridge counts: UTC midnights, the end
/// exclusive. At most `max_days` days, and never past `today`'s tomorrow.
pub(crate) fn date_range(
    from: NaiveDate,
    to: NaiveDate,
    today: NaiveDate,
    max_days: u32,
) -> Result<DateRange, BankSyncError> {
    if from > to {
        return Err(BankSyncError::Invalid("the range ends before it starts"));
    }
    let next = |day: NaiveDate| {
        day.checked_add_days(Days::new(1))
            .ok_or(BankSyncError::Invalid(OUTSIDE))
    };
    if to > next(today)? {
        return Err(BankSyncError::Invalid("the range ends after tomorrow"));
    }
    if (to - from).num_days() + 1 > i64::from(max_days) {
        return Err(BankSyncError::RangeTooLong { max_days });
    }
    let seconds = |day: NaiveDate| day.and_time(NaiveTime::MIN).and_utc().timestamp();
    DateRange::new(seconds(from), seconds(next(to)?)).map_err(|_| BankSyncError::Invalid(OUTSIDE))
}

impl BankSync {
    /// The longest range one read may name, in days: what the client may split into windows.
    pub fn max_range_days(&self) -> u32 {
        self.max_range_days
    }

    pub(crate) fn range_of(
        &self,
        input: &RangeInput,
        at: DateTime<Utc>,
    ) -> Result<DateRange, BankSyncError> {
        let today = local_day(self.settings.timezone, at);
        date_range(input.from, input.to, today, self.max_range_days)
    }

    /// The connection's links a range read is for: all of them, or the chosen budget
    /// accounts, each of which the connection must feed.
    pub(crate) async fn chosen_links(
        &self,
        connection: &bank_connection::Model,
        account_ids: Option<&[String]>,
    ) -> Result<Vec<bank_account_link::Model>, BankSyncError> {
        let links = list_bank_account_links(&self.db, std::slice::from_ref(&connection.id)).await?;
        if links.is_empty() {
            return Err(BankSyncError::Invalid(
                "the connection has no linked accounts",
            ));
        }
        let Some(wanted) = account_ids else {
            return Ok(links);
        };
        if wanted.is_empty() || wanted.len() > MAX_CHOSEN {
            return Err(BankSyncError::Invalid("choose 1 to 200 accounts"));
        }
        let is_fed = |id: &String| links.iter().any(|link| &link.account_id == id);
        if !wanted.iter().all(is_fed) {
            return Err(BankSyncError::Invalid(
                "an account is not linked to this connection",
            ));
        }
        let chosen = links.into_iter();
        Ok(chosen
            .filter(|link| wanted.contains(&link.account_id))
            .collect())
    }

    /// One counted read of the bridge for a range, logged. A bridge that fails is an error
    /// here and leaves the connection's own status and schedule alone.
    pub(crate) async fn read_range(
        &self,
        read: Read,
        connection: &bank_connection::Model,
        access: &AccessUrl,
        query: &AccountsQuery,
        links: &[bank_account_link::Model],
        at: DateTime<Utc>,
    ) -> Result<AccountSet, BankSyncError> {
        let asked = self.ask(&connection.id, access, query, Share::Whole, None, at);
        let set = match asked.await {
            Ok(set) => set,
            Err(AskError::Server(error)) => return Err(*error),
            Err(AskError::Bridge(error)) => {
                tracing::warn!(
                    read = read.as_str(),
                    connection_id = %connection.id,
                    %error,
                    "a range read of the bank bridge failed"
                );
                return Err(BankSyncError::Unreachable(error.to_string()));
            }
        };
        log_read(read, &connection.id, query, links, &set);
        Ok(set)
    }
}
