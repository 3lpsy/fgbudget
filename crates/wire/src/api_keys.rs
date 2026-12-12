use fgbudget_wire_meta::ResponsableData;
use serde::{Deserialize, Serialize};
use validator::Validate;

use crate::validate::validate_name;

/// Mints a key. `read_only` has no default: full access is never granted by leaving it out.
#[derive(Debug, Clone, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApiKeyStoreData {
    #[validate(custom(function = "validate_name"))]
    pub name: String,
    pub read_only: bool,
}

/// A key as the list shows it. Neither the key nor its hash is ever part of it. Times are Unix
/// seconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiKeyData {
    pub id: i64,
    pub name: String,
    /// The start of the key, to tell keys apart.
    pub prefix: String,
    pub read_only: bool,
    pub created_at: i64,
    pub last_used_at: Option<i64>,
    /// Set once the key was revoked; a revoked key is refused.
    pub revoked_at: Option<i64>,
}

impl ResponsableData for ApiKeyData {}

/// The answer to a mint: the one time the key itself leaves the server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiKeyCreatedData {
    pub key: ApiKeyData,
    pub secret: String,
}

impl ResponsableData for ApiKeyCreatedData {}

/// The key register includes revoked keys unless the caller asks for active ones only.
#[derive(Debug, Clone, Default, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApiKeyPageQuery {
    #[serde(default)]
    #[validate(range(min = 1, message = "size is at least 1"))]
    pub size: Option<u32>,
    #[serde(default)]
    #[validate(length(min = 1, max = 2048, message = "after is a page's next"))]
    pub after: Option<String>,
    #[serde(default)]
    pub active: bool,
}
