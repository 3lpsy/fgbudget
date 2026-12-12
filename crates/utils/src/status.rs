use crate::constants::{
    VALIDATION_BUDGET_REQUIRED_CODE, VALIDATION_BUSY_CODE, VALIDATION_CONFLICT_CODE,
    VALIDATION_EXISTS_CODE, VALIDATION_FEATURE_DISABLED_CODE, VALIDATION_MODEL_UNAVAILABLE_CODE,
    VALIDATION_MODEL_UNUSABLE_CODE, VALIDATION_PANIC_CODE, VALIDATION_RATE_LIMITED_CODE,
    VALIDATION_UNAUTHENTICATED_CODE, VALIDATION_UNAUTHORIZED_CODE, VALIDATION_UNAVAILABLE_CODE,
    VALIDATION_UNIQUE_CODE,
};

/// The status a code stands for, or `None` for a plain 400 code. A client can use it to read an
/// envelope that arrived without its HTTP status.
pub fn status_for_code(code: &str) -> Option<u16> {
    Some(match code {
        VALIDATION_EXISTS_CODE => 404,
        VALIDATION_UNAUTHENTICATED_CODE => 401,
        VALIDATION_UNAUTHORIZED_CODE => 403,
        VALIDATION_UNIQUE_CODE
        | VALIDATION_CONFLICT_CODE
        | VALIDATION_BUDGET_REQUIRED_CODE
        | VALIDATION_FEATURE_DISABLED_CODE => 409,
        VALIDATION_RATE_LIMITED_CODE | VALIDATION_BUSY_CODE => 429,
        VALIDATION_MODEL_UNUSABLE_CODE => 502,
        VALIDATION_UNAVAILABLE_CODE | VALIDATION_MODEL_UNAVAILABLE_CODE => 503,
        VALIDATION_PANIC_CODE => 500,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::status_for_code;

    #[test]
    fn known_codes_map_to_their_status_and_the_rest_are_plain_400s() {
        assert_eq!(status_for_code("exists"), Some(404));
        assert_eq!(status_for_code("unauthenticated"), Some(401));
        assert_eq!(status_for_code("unique"), Some(409));
        assert_eq!(status_for_code("budget-required"), Some(409));
        assert_eq!(status_for_code("feature-disabled"), Some(409));
        assert_eq!(status_for_code("panic"), Some(500));
        assert_eq!(status_for_code("busy"), Some(429));
        assert_eq!(status_for_code("model-unavailable"), Some(503));
        assert_eq!(status_for_code("model-unusable"), Some(502));
        assert_eq!(status_for_code("length"), None);
    }
}
