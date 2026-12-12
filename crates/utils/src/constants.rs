//! Error envelope vocabulary of fgbudget's own API: `field -> [{ code, message }]`. A field says
//! where the error is, a code says why. The HTTP status derives from the code, so a code is never
//! a status name.

// Fields, most specific first.
pub const VALIDATION_ID_FIELD: &str = "id";
pub const VALIDATION_DATABASE_FIELD: &str = "database";
pub const VALIDATION_DATA_FIELD: &str = "data";
pub const VALIDATION_PARAMS_FIELD: &str = "params";
pub const VALIDATION_REQUEST_FIELD: &str = "request";

// Codes, most specific first.
pub const VALIDATION_EXISTS_CODE: &str = "exists";
pub const VALIDATION_UNAUTHENTICATED_CODE: &str = "unauthenticated";
pub const VALIDATION_UNAUTHORIZED_CODE: &str = "unauthorized";
pub const VALIDATION_UNIQUE_CODE: &str = "unique";
pub const VALIDATION_CONFLICT_CODE: &str = "conflict";
/// The actor may open several budgets and the request names none (409).
pub const VALIDATION_BUDGET_REQUIRED_CODE: &str = "budget-required";
/// The server has the optional feature this request acts on switched off (409).
pub const VALIDATION_FEATURE_DISABLED_CODE: &str = "feature-disabled";
pub const VALIDATION_RATE_LIMITED_CODE: &str = "rate_limited";
/// Another request of the same kind is still being answered; the same one may pass soon (429).
pub const VALIDATION_BUSY_CODE: &str = "busy";
/// The model a request asks did not answer: a timeout, no connection, an error status (503).
pub const VALIDATION_MODEL_UNAVAILABLE_CODE: &str = "model-unavailable";
/// The model answered and its reply could not be used (502).
pub const VALIDATION_MODEL_UNUSABLE_CODE: &str = "model-unusable";
pub const VALIDATION_UNAVAILABLE_CODE: &str = "unavailable";
pub const VALIDATION_PANIC_CODE: &str = "panic";
pub const VALIDATION_PARSING_CODE: &str = "parsing";
pub const VALIDATION_INVALID_CODE: &str = "invalid";
