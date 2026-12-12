use std::collections::VecDeque;
use std::sync::Mutex;

use serde_json::{Map, Value};

use crate::Level;
use crate::query::{LogOrder, LogQuery};
use crate::record::Record;

/// What a record costs beyond its text: the fixed parts and the queue's own bookkeeping.
const OVERHEAD_BYTES: usize = 96;

/// One buffered record. `seq` rises by one per record, so a reader can tell what is new.
#[derive(Debug, Clone, PartialEq)]
pub struct LogEntry {
    pub seq: u64,
    pub at_ms: i64,
    pub level: Level,
    pub target: String,
    pub message: String,
    pub fields: Map<String, Value>,
}

impl LogEntry {
    pub(crate) fn of(seq: u64, record: &Record) -> Self {
        Self {
            seq,
            at_ms: record.at_ms,
            level: record.level,
            target: record.target.clone(),
            message: record.message.clone(),
            fields: record.fields.clone(),
        }
    }
}

struct Inner {
    entries: VecDeque<(usize, LogEntry)>,
    bytes: usize,
    next_seq: u64,
    max_events: usize,
    max_bytes: usize,
}

impl Inner {
    fn trim(&mut self) {
        while self.entries.len() > self.max_events || self.bytes > self.max_bytes {
            match self.entries.pop_front() {
                Some((size, _)) => self.bytes = self.bytes.saturating_sub(size),
                None => break,
            }
        }
    }
}

/// The most recent records, bounded by count and by bytes: the oldest go first. It lives in
/// memory only and is empty after a restart.
pub struct LogBuffer(Mutex<Inner>);

impl LogBuffer {
    pub fn new(max_events: usize, max_bytes: usize) -> Self {
        Self(Mutex::new(Inner {
            entries: VecDeque::new(),
            bytes: 0,
            next_seq: 1,
            max_events,
            max_bytes,
        }))
    }

    /// Changes the bounds and drops what no longer fits.
    pub fn set_limits(&self, max_events: usize, max_bytes: usize) {
        if let Ok(mut inner) = self.0.lock() {
            inner.max_events = max_events;
            inner.max_bytes = max_bytes;
            inner.trim();
        }
    }

    /// Keeps one record. One that alone is larger than the buffer is not kept at all.
    pub(crate) fn push(&self, record: &Record) {
        let Ok(mut inner) = self.0.lock() else {
            return;
        };
        if inner.max_events == 0 {
            return;
        }
        let size = size_of_record(record);
        let seq = inner.next_seq;
        inner.next_seq += 1;
        if size > inner.max_bytes {
            return;
        }
        let entry = LogEntry::of(seq, record);
        inner.entries.push_back((size, entry));
        inner.bytes += size;
        inner.trim();
    }

    /// One page of the matching records, newest first, and how many match in all.
    pub fn search(&self, query: &LogQuery, page: usize, size: usize) -> (Vec<LogEntry>, usize) {
        self.search_in(query, LogOrder::NewestFirst, page, size)
    }

    /// As `search`, in the order asked for.
    pub fn search_in(
        &self,
        query: &LogQuery,
        order: LogOrder,
        page: usize,
        size: usize,
    ) -> (Vec<LogEntry>, usize) {
        let Ok(inner) = self.0.lock() else {
            return (Vec::new(), 0);
        };
        let matching: Vec<&LogEntry> = inner
            .entries
            .iter()
            .map(|(_, entry)| entry)
            .filter(|entry| query.is_match(entry))
            .collect();
        let total = matching.len();
        let skipped = page.saturating_mul(size);
        let entries = match order {
            LogOrder::NewestFirst => {
                let newest = matching.into_iter().rev();
                newest.skip(skipped).take(size).cloned().collect()
            }
            LogOrder::OldestFirst => {
                let oldest = matching.into_iter();
                oldest.skip(skipped).take(size).cloned().collect()
            }
        };
        (entries, total)
    }

    /// The matching records older than `before` (a record's `seq`), newest first, read one
    /// past `limit` so the caller knows whether more follow. Records arrive in `seq` order, so
    /// the page starts at its place and costs the same however deep it is.
    pub fn page(&self, query: &LogQuery, before: Option<u64>, limit: usize) -> Vec<LogEntry> {
        self.page_in(query, LogOrder::NewestFirst, before, limit)
    }

    /// As `page`, in the order asked for: `cursor` is the `seq` the page before ended on, so
    /// oldest first reads on with the records after it.
    pub fn page_in(
        &self,
        query: &LogQuery,
        order: LogOrder,
        cursor: Option<u64>,
        limit: usize,
    ) -> Vec<LogEntry> {
        let Ok(inner) = self.0.lock() else {
            return Vec::new();
        };
        let entries = &inner.entries;
        let wanted = limit.saturating_add(1);
        let matching = |entry: &&LogEntry| query.is_match(entry);
        match order {
            LogOrder::NewestFirst => {
                let end = match cursor {
                    Some(seq) => entries.partition_point(|(_, entry)| entry.seq < seq),
                    None => entries.len(),
                };
                let older = entries.range(..end).rev().map(|(_, entry)| entry);
                older.filter(matching).take(wanted).cloned().collect()
            }
            LogOrder::OldestFirst => {
                let start = match cursor {
                    Some(seq) => entries.partition_point(|(_, entry)| entry.seq <= seq),
                    None => 0,
                };
                let newer = entries.range(start..).map(|(_, entry)| entry);
                newer.filter(matching).take(wanted).cloned().collect()
            }
        }
    }

    /// How many records are held and the bytes they are counted as.
    pub fn usage(&self) -> (usize, usize) {
        self.0
            .lock()
            .map_or((0, 0), |inner| (inner.entries.len(), inner.bytes))
    }
}

fn size_of_record(record: &Record) -> usize {
    let fields: usize = record
        .fields
        .iter()
        .map(|(name, value)| name.len() + value.to_string().len())
        .sum();
    OVERHEAD_BYTES + record.target.len() + record.message.len() + fields
}
