use crate::ConfigError;

/// Upstream numbers a release year.month.patch; five digits a part is already generous.
const MAX_PART_DIGITS: usize = 5;

/// Refuses anything but three dot-separated numbers, as upstream's releases are written.
pub(crate) fn ensure_actual_version(version: &str) -> Result<(), ConfigError> {
    let is_number = |part: &str| {
        (1..=MAX_PART_DIGITS).contains(&part.len())
            && part.bytes().all(|byte| byte.is_ascii_digit())
    };
    let parts: Vec<&str> = version.split('.').collect();
    if parts.len() == 3 && parts.into_iter().all(is_number) {
        Ok(())
    } else {
        Err(ConfigError::new(
            "actual_version must be three numbers joined by dots, such as 26.10.0",
        ))
    }
}
