use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Mutex, PoisonError};

/// Past this many addresses with a running window, a new one is not counted.
const MAX_TRACKED_ADDRESSES: usize = 4096;

struct Window {
    started: i64,
    count: u32,
}

/// Attempts per client address, in memory, by fixed windows. The sign-in limit counts only
/// failures, so someone who signs in correctly is never slowed by it.
pub struct FailureLimiter {
    window_seconds: i64,
    max_failures: u32,
    windows: Mutex<HashMap<IpAddr, Window>>,
}

impl FailureLimiter {
    pub fn new(window_seconds: i64, max_failures: u32) -> Self {
        Self {
            window_seconds,
            max_failures,
            windows: Mutex::new(HashMap::new()),
        }
    }

    /// Upstream's limit on signing in: 5 failures per 15 minutes per address.
    pub fn sign_in() -> Self {
        Self::new(15 * 60, 5)
    }

    /// Sign-in starts, successful ones included: 30 per 15 minutes per address. Each leaves a
    /// pending sign-in until it ends, so one client cannot fill their table.
    pub fn sign_in_starts() -> Self {
        Self::new(15 * 60, 30)
    }
}

/// Upstream's sign-in limit, for a server whose settings name none.
impl Default for FailureLimiter {
    fn default() -> Self {
        Self::sign_in()
    }
}

impl FailureLimiter {
    /// Whether the address has used up its failures for the window running at `now`.
    pub fn is_limited(&self, client: IpAddr, now: i64) -> bool {
        let windows = self.windows.lock().unwrap_or_else(PoisonError::into_inner);
        windows.get(&client.to_canonical()).is_some_and(|window| {
            now - window.started < self.window_seconds && window.count >= self.max_failures
        })
    }

    /// Counts one failed attempt and returns how many the address has made this window.
    pub fn record(&self, client: IpAddr, now: i64) -> u32 {
        // A dual-stack listener reports an IPv4 peer as `::ffff:a.b.c.d`: one address, one count.
        let client = client.to_canonical();
        let mut windows = self.windows.lock().unwrap_or_else(PoisonError::into_inner);
        if windows.len() >= MAX_TRACKED_ADDRESSES {
            windows.retain(|_, window| now - window.started < self.window_seconds);
        }
        if windows.len() >= MAX_TRACKED_ADDRESSES && !windows.contains_key(&client) {
            return 1;
        }
        let window = windows.entry(client).or_insert(Window {
            started: now,
            count: 0,
        });
        if now - window.started >= self.window_seconds {
            *window = Window {
                started: now,
                count: 0,
            };
        }
        window.count = window.count.saturating_add(1);
        window.count
    }
}
