use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use chrono::{DateTime, TimeDelta, Utc};
use tokio::sync::OwnedMutexGuard;

use super::AskError;

const WINDOW_SECS: i64 = 60;

#[derive(Default)]
struct FileAsks {
    /// Held by the one request of this file that is asking the model.
    turn: Arc<tokio::sync::Mutex<()>>,
    /// When each question of the last minute was asked, oldest first.
    asked: VecDeque<DateTime<Utc>>,
}

/// What keeps people's requests from flooding the model: per budget file, one request at a
/// time and a number of questions a minute. Held in memory, so a restart forgets it.
pub(crate) struct AskLimit {
    per_minute: u32,
    wait: Duration,
    files: Mutex<HashMap<String, FileAsks>>,
}

impl AskLimit {
    pub(crate) fn new(per_minute: u32, wait: Duration) -> Self {
        Self {
            per_minute,
            wait,
            files: Mutex::default(),
        }
    }

    fn files(&self) -> MutexGuard<'_, HashMap<String, FileAsks>> {
        self.files.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits for this file's turn at the model, at most the configured wait, then gives up
    /// as `Busy`. The turn ends when the guard drops.
    pub(crate) async fn enter(&self, file_id: &str) -> Result<OwnedMutexGuard<()>, AskError> {
        let turn = Arc::clone(&self.files().entry(file_id.to_owned()).or_default().turn);
        let entered = tokio::time::timeout(self.wait, turn.lock_owned()).await;
        entered.map_err(|_| AskError::Busy)
    }

    /// Counts `questions` against the file's minute, all of them or none.
    pub(crate) fn spend(
        &self,
        file_id: &str,
        questions: usize,
        at: DateTime<Utc>,
    ) -> Result<(), AskError> {
        let window = TimeDelta::seconds(WINDOW_SECS);
        let mut files = self.files();
        let asked = &mut files.entry(file_id.to_owned()).or_default().asked;
        while asked.front().is_some_and(|first| *first + window <= at) {
            asked.pop_front();
        }
        let over = (asked.len() + questions).saturating_sub(self.per_minute as usize);
        if over == 0 {
            asked.extend(std::iter::repeat_n(at, questions));
            return Ok(());
        }
        // Room for all of them opens when the last of the surplus leaves the window.
        let left = asked
            .get(over - 1)
            .map_or(window, |last| *last + window - at);
        let wait = left.to_std().unwrap_or_default();
        Err(AskError::RateLimited(wait.max(Duration::from_secs(1))))
    }
}
