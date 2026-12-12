use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static SEED: OnceLock<u64> = OnceLock::new();
static COUNT: AtomicU64 = AtomicU64::new(0);

/// A correlation id for one request: 16 hex digits, unique within the process. The count starts
/// at the process's start time, so a restart does not repeat the ids of the run before it.
pub fn next_request_id() -> String {
    let seed = *SEED.get_or_init(|| {
        let since_epoch = SystemTime::now().duration_since(UNIX_EPOCH);
        since_epoch.map_or(0, |elapsed| elapsed.as_micros() as u64)
    });
    let id = seed.wrapping_add(COUNT.fetch_add(1, Ordering::Relaxed));
    format!("{id:016x}")
}

#[cfg(test)]
mod tests {
    use super::next_request_id;

    #[test]
    fn ids_are_sixteen_hex_digits_and_differ() {
        let first = next_request_id();
        let second = next_request_id();
        assert_eq!(first.len(), 16);
        assert!(first.bytes().all(|byte| byte.is_ascii_hexdigit()));
        assert_ne!(first, second);
    }
}
