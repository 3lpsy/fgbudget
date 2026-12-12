use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use crate::buffer::LogBuffer;
use crate::feed::{Feed, FeedSender};
use crate::record::Record;
use crate::render::{Format, render};

/// Where every record goes: a line on standard error.
pub(crate) struct Output {
    is_text: AtomicBool,
    /// Standard error is a terminal, the one reader that wants color.
    is_terminal: bool,
    /// Off in tests, which read `captured` instead.
    is_printing: bool,
    captured: Mutex<Vec<Record>>,
    /// The recent records the Logs page reads. Holds nothing until it is given room.
    buffer: Arc<LogBuffer>,
    /// Where every record is also queued once something keeps them past a restart.
    feed: OnceLock<FeedSender>,
}

impl Output {
    pub(crate) fn new(is_terminal: bool, is_printing: bool) -> Self {
        Self::with_buffer(is_terminal, is_printing, Arc::new(LogBuffer::new(0, 0)))
    }

    pub(crate) fn with_buffer(
        is_terminal: bool,
        is_printing: bool,
        buffer: Arc<LogBuffer>,
    ) -> Self {
        Self {
            buffer,
            feed: OnceLock::new(),
            is_text: AtomicBool::new(false),
            is_terminal,
            is_printing,
            captured: Mutex::new(Vec::new()),
        }
    }

    pub(crate) fn set_format(&self, format: Format) {
        self.is_text
            .store(format == Format::Text, Ordering::Relaxed);
    }

    fn format(&self) -> Format {
        if self.is_text.load(Ordering::Relaxed) {
            Format::Text
        } else {
            Format::Json
        }
    }

    pub(crate) fn buffer(&self) -> Arc<LogBuffer> {
        self.buffer.clone()
    }

    /// Starts queueing every record, `capacity` at most. `None` when a feed exists already:
    /// it has one reader.
    pub(crate) fn feed(&self, capacity: usize) -> Option<Feed> {
        let (sender, feed) = Feed::new(capacity);
        self.feed.set(sender).is_ok().then_some(feed)
    }

    pub(crate) fn emit(&self, record: Record) {
        self.buffer.push(&record);
        if let Some(feed) = self.feed.get() {
            feed.offer(&record);
        }
        if self.is_printing {
            let line = render(&record, self.format(), self.is_terminal);
            // A closed standard error must not take the server down with it.
            let _ = std::io::stderr().lock().write_all(line.as_bytes());
        } else if let Ok(mut captured) = self.captured.lock() {
            captured.push(record);
        }
    }

    /// What a test's events became, oldest first.
    #[cfg(test)]
    pub(crate) fn take(&self) -> Vec<Record> {
        std::mem::take(&mut *self.captured.lock().unwrap())
    }
}
