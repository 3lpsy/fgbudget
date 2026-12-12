//! Sync range and Export range: a span of days read from the pretend bridge again.
use crate::seed::clock;
use crate::state::{Outcome, State, TxRow};
use crate::sync::{DAY_SECS, SPENT_WAIT_SECS};
use fgbudget_webui_model::{
    BackendError, BankRangeAccount, BankRangeExport, BankRangeExportInput, BankRangeInput,
    BankRangeReturned, BankRangeSync, BankSkip, Date, Id,
};

/// The longest span the pretend bridge reads, as the real one's limits allow.
const MAX_RANGE_DAYS: i64 = 720;
/// The purchase a range holds that no sync brought, and the hold beside it.
const LATE_PAYEE: &str = "Heron Hardware";
const LATE_AMOUNT: i64 = -700;
const HOLD_PAYEE: &str = "Lantern Coffee";
const CSV_HEADER: &str = "account_id,account_name,institution,conn_id,currency,transaction_id,\
                          posted,posted_date,transacted_at,transacted_date,amount,description,\
                          payee,memo,pending,extra";

/// The id of the row a range sync adds to an account: the second sync finds it there.
fn late_id(account_id: &str) -> Id {
    format!("tx-range-{account_id}")
}

impl State {
    /// The budget accounts a range read is for, after the checks the server makes, with the
    /// read counted against the connection's day.
    fn ranged_accounts(
        &mut self,
        connection_id: &str,
        (from, to): (Date, Date),
        account_ids: Option<&[Id]>,
    ) -> Outcome<Vec<Id>> {
        if !self.connections.iter().any(|row| row.id == connection_id) {
            return Err(BackendError::NotFound);
        }
        if from > to {
            return Err(BackendError::invalid("the range ends before it starts"));
        }
        if to.days() - from.days() + 1 > MAX_RANGE_DAYS {
            return Err(BackendError::invalid("A range covers at most 720 days"));
        }
        let fed = self.accounts.iter().filter(|account| {
            !account.closed && account.connection_id.as_deref() == Some(connection_id)
        });
        let fed: Vec<Id> = fed.map(|account| account.id.clone()).collect();
        if fed.is_empty() {
            return Err(BackendError::invalid(
                "the connection has no linked accounts",
            ));
        }
        let chosen = match account_ids {
            None => fed,
            Some(ids) if ids.is_empty() || !ids.iter().all(|id| fed.contains(id)) => {
                return Err(BackendError::invalid(
                    "an account is not linked to this connection",
                ));
            }
            Some(ids) => fed.into_iter().filter(|id| ids.contains(id)).collect(),
        };
        if self.is_bridge_spent {
            let minutes = SPENT_WAIT_SECS / 60;
            return Err(BackendError::Unavailable(format!(
                "This would pass the bank bridge's daily request limit. Try again in {minutes} \
                 minutes"
            )));
        }
        let now = clock().now;
        for connection in &mut self.connections {
            if connection.id == connection_id {
                connection.requests_used += 1;
                if connection.request_frees_at.is_none() {
                    connection.request_frees_at = Some(now + DAY_SECS);
                }
            }
        }
        Ok(chosen)
    }

    /// The first sync of a range adds the one row it holds that the budget lacks; any later
    /// one finds all three there. A hold the bank has not posted is always left out.
    pub fn sync_bank_range(
        &mut self,
        connection_id: &str,
        input: BankRangeInput,
    ) -> Outcome<BankRangeSync> {
        let span = (input.from, input.to);
        let chosen = self.ranged_accounts(connection_id, span, input.account_ids.as_deref())?;
        let mut accounts = Vec::new();
        for account_id in chosen {
            let id = late_id(&account_id);
            let is_new = !self.transactions.iter().any(|row| row.id == id);
            if is_new {
                let payee_id = self.payee_for(LATE_PAYEE);
                self.transactions.push(TxRow {
                    id: id.clone(),
                    date: input.from,
                    account_id: account_id.clone(),
                    payee_id,
                    category_id: None,
                    amount: LATE_AMOUNT,
                    notes: String::new(),
                    cleared: true,
                    reconciled: false,
                    pending: false,
                    transfer_account_id: None,
                    peer_id: None,
                    splits: Vec::new(),
                });
                self.imported.insert(id);
            }
            accounts.push(BankRangeAccount {
                returned: returned(account_id, span, 1),
                added: u32::from(is_new),
                updated: 0,
                unchanged: 3 - u32::from(is_new),
                skipped: 1,
                skipped_reasons: vec![BankSkip {
                    reason: "pending".into(),
                    count: 1,
                }],
                imported: true,
            });
        }
        Ok(BankRangeSync {
            from: input.from,
            to: input.to,
            accounts,
            transfers: 0,
            duplicates: 0,
            notices: Vec::new(),
        })
    }

    /// Three posted rows an account, and the hold when pending rows are asked for.
    pub fn export_bank_range(
        &mut self,
        connection_id: &str,
        input: BankRangeExportInput,
    ) -> Outcome<BankRangeExport> {
        let span = (input.from, input.to);
        let chosen = self.ranged_accounts(connection_id, span, input.account_ids.as_deref())?;
        let include_pending = input.include_pending.unwrap_or(false);
        let mut csv = format!("{CSV_HEADER}\r\n");
        let mut accounts = Vec::new();
        for account_id in chosen {
            let name = self.account_name(&account_id).unwrap_or_default();
            let (day, posted) = (input.from, input.from.unix() + 43_200);
            for n in 1..=3 {
                csv.push_str(&format!(
                    "{account_id},{name},,,USD,{account_id}-T{n},{posted},{day},,,-7.00,\
                     {LATE_PAYEE},{LATE_PAYEE},,false,\r\n"
                ));
            }
            if include_pending {
                csv.push_str(&format!(
                    "{account_id},{name},,,USD,{account_id}-T4,0,,{posted},{day},-3.00,\
                     {HOLD_PAYEE},{HOLD_PAYEE},,true,\r\n"
                ));
            }
            accounts.push(returned(account_id, span, u32::from(include_pending)));
        }
        Ok(BankRangeExport {
            file_name: format!("simplefin-{}-to-{}.csv", input.from, input.to),
            from: input.from,
            to: input.to,
            include_pending,
            accounts,
            csv,
            notices: Vec::new(),
        })
    }
}

fn returned(account_id: Id, (from, to): (Date, Date), pending: u32) -> BankRangeReturned {
    BankRangeReturned {
        account_id,
        reported: true,
        posted: 3,
        pending,
        oldest: Some(from),
        newest: Some(to),
    }
}
