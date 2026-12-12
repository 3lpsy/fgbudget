//! A requested bank sync: asked for, under way for a few looks, then finished with what it
//! brought.
use crate::seed::clock;
use crate::seed_bank::NEW_BANK;
use crate::state::{InboxRow, InboxRowKind, State, TxRow};
use fgbudget_webui_model::{Id, SyncRequest, SyncRequestState, SyncState};

/// How long the pretend server makes a second sync wait.
const MANUAL_GAP_SECS: u32 = 900;
/// How long a bridge that used its day of requests makes everyone wait.
pub(super) const SPENT_WAIT_SECS: u32 = 3 * 3_600;
/// The requests a connection may make in a day, and how long one counts.
pub(super) const DAILY_REQUESTS: u32 = 20;
pub(super) const DAY_SECS: i64 = 86_400;
/// The reads of the accounts a sync lasts. The clock stands still, so looking is what passes:
/// enough that a page shows the sync under way and that only a page that keeps looking sees
/// it end.
const SYNC_READS: u8 = 6;
/// The purchase every finished sync brings, uncategorized, so the inbox gains an item.
const SYNCED_PAYEE: &str = "Bramble Bakery";
const SYNCED_AMOUNT: i64 = -1_250;

fn waiting(retry_after_secs: u32) -> SyncRequest {
    SyncRequest {
        state: SyncRequestState::Waiting,
        retry_after_secs: Some(retry_after_secs),
    }
}

impl State {
    /// The first request starts a sync; the clock stands still, so every later one waits. A
    /// bridge out of requests starts none.
    pub fn sync_bank(&mut self) -> SyncRequest {
        if self.is_bridge_spent {
            return waiting(SPENT_WAIT_SECS);
        }
        if self.is_sync_asked {
            return waiting(MANUAL_GAP_SECS);
        }
        self.is_sync_asked = true;
        self.sync_reads_left = SYNC_READS;
        for connection in &mut self.connections {
            if connection.state == SyncState::Ok {
                connection.state = SyncState::Syncing;
                connection.requests_used += 1;
                // The oldest request of the day leaves first: a later one moves nothing.
                if connection.request_frees_at.is_none() {
                    connection.request_frees_at = Some(clock().now + DAY_SECS);
                }
            }
        }
        SyncRequest {
            state: SyncRequestState::Started,
            retry_after_secs: None,
        }
    }

    /// One look at the accounts while a sync is under way. The last one finishes it.
    pub fn look_at_sync(&mut self) {
        match self.sync_reads_left {
            0 => {}
            1 => {
                self.sync_reads_left = 0;
                self.finish_sync();
            }
            left => self.sync_reads_left = left - 1,
        }
    }

    fn finish_sync(&mut self) {
        let clock = clock();
        let mut synced: Vec<Id> = Vec::new();
        for connection in &mut self.connections {
            if connection.state != SyncState::Syncing {
                continue;
            }
            connection.state = SyncState::Ok;
            connection.last_sync_at = Some(clock.now);
            // A sync is what reads the bank's own name.
            if connection.institution == "Bank" {
                connection.institution = NEW_BANK.into();
            }
            synced.push(connection.id.clone());
        }
        let fed = self.accounts.iter().find(|account| {
            !account.closed
                && account
                    .connection_id
                    .as_ref()
                    .is_some_and(|id| synced.contains(id))
        });
        let Some(account_id) = fed.map(|account| account.id.clone()) else {
            return;
        };
        let payee_id = self.payee_for(SYNCED_PAYEE);
        let id = self.new_id("tx");
        self.transactions.push(TxRow {
            id: id.clone(),
            date: clock.today,
            account_id,
            payee_id,
            category_id: None,
            amount: SYNCED_AMOUNT,
            notes: String::new(),
            cleared: true,
            reconciled: false,
            pending: false,
            transfer_account_id: None,
            peer_id: None,
            splits: Vec::new(),
        });
        self.imported.insert(id.clone());
        let inbox_id = self.new_id("inbox");
        self.inbox.push(InboxRow {
            id: inbox_id,
            transaction_id: id,
            kind: InboxRowKind::Categorize(None),
        });
    }
}
