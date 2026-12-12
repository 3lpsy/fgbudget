use chrono_tz::Tz;

use crate::ConfigError;

const MAX_FILE_ID_BYTES: usize = 128;

/// A budget file's id as clients choose them: upstream's `^[a-zA-Z0-9_-]+$`, bounded.
pub(crate) fn ensure_default_budget(value: &str) -> Result<(), ConfigError> {
    let is_id = (1..=MAX_FILE_ID_BYTES).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if is_id {
        Ok(())
    } else {
        Err(ConfigError::new(
            "default_budget must be a budget file id: letters, digits, _ and -",
        ))
    }
}

/// An IANA zone name, such as `America/Chicago`.
pub(crate) fn parse_timezone(value: &str) -> Result<Tz, ConfigError> {
    value.parse().map_err(|_| {
        ConfigError::new("timezone must be an IANA zone name, such as America/Chicago or UTC")
    })
}
