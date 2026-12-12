use fgbudget_actual_file::write_clock;
use fgbudget_hlc::Timestamp;
use sea_orm::ConnectionTrait;

use super::compare::compare;
use super::record::record;
use super::write::{Writer, Written};
use crate::clock::load_clock;
use crate::{Applied, Message, Schema, SyncError};

/// Where a batch comes from, which decides how the clock moves.
pub(crate) enum Origin {
    /// From a peer: the clock merges the batch's latest timestamp at wall time `now`.
    Remote { now: u64 },
    /// The server's own messages: the clock is the last timestamp it gave out.
    Local { clock: Timestamp },
}

/// Applies a batch with upstream's `applyMessages` semantics. Run it inside one transaction:
/// the cells, the log and the stored clock change together or not at all.
pub(crate) async fn apply_in<C: ConnectionTrait>(
    db: &C,
    schema: &Schema,
    messages: &[Message],
    origin: Origin,
) -> Result<Applied, SyncError> {
    let mut applied = Applied::default();
    let Some(latest) = latest(messages) else {
        return Ok(applied);
    };
    let mut clock = load_clock(db).await?;
    let is_remote = match origin {
        Origin::Remote { now } => {
            // A client refuses the whole batch here. The log already holds it, so the live
            // copy takes the data and only the clock stays behind.
            match clock.timestamp.recv(latest, now) {
                Ok(merged) => clock.timestamp = merged,
                Err(error) => applied.clock_refused = Some(error),
            }
            true
        }
        Origin::Local { clock: sent } => {
            clock.timestamp = sent;
            false
        }
    };

    let (fresh, duplicates) = compare(db, messages).await?;
    applied.duplicates = duplicates;
    applied.recorded = fresh.len();
    let mut writer = Writer::new(schema, is_remote);
    let mut log = Vec::with_capacity(fresh.len());
    for fresh in &fresh {
        let message = fresh.message;
        let encoded = message.encoded_value()?;
        if fresh.is_old {
            applied.superseded += 1;
        } else {
            match writer.write(db, message, &encoded).await? {
                Written::Deferred => applied.deferred += 1,
                Written::Pref => applied.set_pref(&message.row, &message.value),
                Written::Cell | Written::Ignored => {}
            }
        }
        // Old and deferred messages count too: the trie is over the log, not over the cells.
        clock.merkle.insert(&message.timestamp);
        log.push((message, encoded));
    }
    record(db, &log).await?;
    clock.merkle.prune();
    write_clock(db, &clock).await?;
    Ok(applied)
}

/// The latest timestamp by time and counter, the one a client hands to `recv`.
fn latest(messages: &[Message]) -> Option<&Timestamp> {
    messages
        .iter()
        .map(|message| &message.timestamp)
        .max_by_key(|timestamp| (timestamp.millis(), timestamp.counter()))
}
