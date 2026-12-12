use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The JSON body of the file routes that take one. `fileId` and `name` are kept as sent:
/// upstream answers a value that is not a string with its own reason, so the handler must see it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FileRequest {
    pub file_id: Option<Value>,
    pub name: Option<Value>,
}

impl FileRequest {
    /// The file id when it is a string, whatever it holds.
    pub fn file_id(&self) -> Option<&str> {
        self.file_id.as_ref().and_then(Value::as_str)
    }
}

/// A user who may open a file, as the file routes list one. `owner` marks the file's owner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileUser {
    pub user_id: String,
    pub display_name: Option<String>,
    pub user_name: String,
    pub owner: bool,
}

/// A file as `GET /sync/list-user-files` lists one. `deleted` is the integer 0 or 1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedFile {
    pub deleted: u8,
    pub file_id: String,
    pub group_id: Option<String>,
    pub name: String,
    pub encrypt_key_id: Option<String>,
    /// The owner's user id.
    pub owner: String,
    pub users_with_access: Vec<FileUser>,
}

/// The `data` of `GET /sync/get-user-file-info`. `encryptMeta` is null for an unencrypted file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileInfo {
    pub deleted: u8,
    pub file_id: String,
    pub group_id: Option<String>,
    pub name: String,
    pub encrypt_meta: Option<Value>,
    pub users_with_access: Vec<FileUser>,
}

/// The answer of `POST /sync/upload-user-file`: `groupId` sits beside `status`, not in `data`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Uploaded {
    pub status: String,
    pub group_id: String,
}

impl Uploaded {
    pub fn new(group_id: impl Into<String>) -> Self {
        Self {
            status: "ok".to_owned(),
            group_id: group_id.into(),
        }
    }
}

/// `{"status":"ok"}`, the whole answer of the file routes that return nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OkStatus {
    pub status: String,
}

impl OkStatus {
    pub fn new() -> Self {
        Self {
            status: "ok".to_owned(),
        }
    }
}

impl Default for OkStatus {
    fn default() -> Self {
        Self::new()
    }
}

/// The `data` of `POST /sync/user-get-key`: all null for a file without a key, which is every
/// file here.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileKey {
    pub id: Option<String>,
    pub salt: Option<String>,
    pub test: Option<String>,
}
