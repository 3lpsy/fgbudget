use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

/// Past this many keys with a running window, a key not yet counted is refused.
const MAX_TRACKED_KEYS: usize = 4096;
const WINDOW_SECONDS: i64 = 60;

struct Window {
    started: i64,
    count: u32,
}

/// Calls per API key, in memory, by fixed one-minute windows: what an outside client such as
/// an MCP one may ask of the server before it is told to wait.
pub struct CallLimiter {
    per_minute: u32,
    windows: Mutex<HashMap<String, Window>>,
}

impl CallLimiter {
    pub fn per_minute(per_minute: u32) -> Self {
        Self {
            per_minute,
            windows: Mutex::new(HashMap::new()),
        }
    }

    /// Counts one call of the key at `now` (Unix seconds) and says whether it is within the
    /// limit. A refused call counts too, so a client that keeps asking stays refused.
    pub fn is_allowed(&self, key_id: impl ToString, now: i64) -> bool {
        let key_id = key_id.to_string();
        let mut windows = self.windows.lock().unwrap_or_else(PoisonError::into_inner);
        if windows.len() >= MAX_TRACKED_KEYS {
            windows.retain(|_, window| now - window.started < WINDOW_SECONDS);
        }
        // Full of keys still counting: a new one waits for a window to end rather than grow the map.
        if windows.len() >= MAX_TRACKED_KEYS && !windows.contains_key(&key_id) {
            return false;
        }
        let window = windows.entry(key_id).or_insert(Window {
            started: now,
            count: 0,
        });
        if now - window.started >= WINDOW_SECONDS {
            *window = Window {
                started: now,
                count: 0,
            };
        }
        window.count = window.count.saturating_add(1);
        window.count <= self.per_minute
    }
}

#[cfg(test)]
mod tests {
    use super::CallLimiter;

    #[test]
    fn call_limiter_counts_each_key_alone_and_starts_again_each_minute() {
        let limiter = CallLimiter::per_minute(2);
        assert!(limiter.is_allowed(1, 1_000));
        assert!(limiter.is_allowed(1, 1_010));
        assert!(!limiter.is_allowed(1, 1_059));
        assert!(
            limiter.is_allowed(2, 1_059),
            "another key has its own count"
        );
        assert!(limiter.is_allowed(1, 1_060), "a new window");
    }
}
