use serde::{Deserialize, Deserializer, Serialize};

/// A user as `GET /admin/users/` lists one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub id: String,
    pub user_name: String,
    pub display_name: Option<String>,
    pub enabled: bool,
    pub owner: bool,
    pub role: String,
}

/// The body of `POST` and `PATCH /admin/users`. Clients send the whole user back on an edit, so
/// unknown keys are ignored; a missing one is the handler's to refuse with upstream's reason.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UserRequest {
    pub id: Option<String>,
    pub user_name: Option<String>,
    pub role: Option<String>,
    pub display_name: Option<String>,
    #[serde(deserialize_with = "truthy")]
    pub enabled: bool,
}

/// `{"id": ...}`, the `data` of a created or updated user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserId {
    pub id: String,
}

/// The body of the two bulk deletes: user ids.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct IdsRequest {
    pub ids: Vec<String>,
}

/// The `data` of a bulk delete in which every id was deleted.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Deletions {
    pub some_deletions_failed: bool,
}

/// The `fileId` query of the access routes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FileQuery {
    pub file_id: Option<String>,
}

/// A user a file was given to, as `GET /admin/access` lists one. `owner` is the id of the
/// file's owner, the same on every row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserAccess {
    pub user_id: String,
    pub user_name: String,
    pub owner: String,
    pub display_name: Option<String>,
}

/// A user a file could be shared with, as `GET /admin/access/users` lists one. The two flags
/// are the integers 0 and 1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccessCandidate {
    pub user_id: String,
    pub user_name: String,
    pub display_name: Option<String>,
    pub have_access: u8,
    pub owner: u8,
}

/// The body of `POST /admin/access`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AccessRequest {
    pub file_id: Option<String>,
    pub user_id: Option<String>,
}

/// The body of `POST /admin/access/transfer-ownership/`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TransferRequest {
    pub file_id: Option<String>,
    pub new_user_id: Option<String>,
}

/// Upstream reads `enabled` by truthiness: clients send a boolean, older ones 0 or 1.
fn truthy<'de, D: Deserializer<'de>>(deserializer: D) -> Result<bool, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Flag {
        Bool(bool),
        Number(f64),
        Null,
    }
    Ok(match Flag::deserialize(deserializer)? {
        Flag::Bool(flag) => flag,
        Flag::Number(number) => number != 0.0,
        Flag::Null => false,
    })
}
