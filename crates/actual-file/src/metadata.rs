use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::BudgetFileError;
use crate::layout::METADATA_FILE;

/// `metadata.json`: what a client knows about a budget file besides its database. Only `id` is
/// required. A field holding `null` reads as absent and is written back absent.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Metadata {
    /// The client's local budget id, which it uses as a directory name.
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget_name: Option<String>,
    /// The server's file id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloud_file_id: Option<String>,
    /// The sync group the file's message log belongs to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_id: Option<String>,
    /// `yyyy-MM-dd` of the last upload.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_uploaded: Option<String>,
    /// Set only on an end-to-end encrypted file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encrypt_key_id: Option<String>,
    /// A timestamp string: the `since` of the client's next sync.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_synced_timestamp: Option<String>,
    /// True in every file that travels: the client then takes a new node id on load.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reset_clock: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_schedule_run: Option<String>,
    /// Unused upstream; a client fills it with its session token.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    /// Every other key, kept with its value. Old files hold settings here that later moved to
    /// the `preferences` table.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Metadata {
    /// What a brand-new budget holds: its id and name.
    pub fn new(id: impl Into<String>, budget_name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            budget_name: Some(budget_name.into()),
            ..Self::default()
        }
    }

    pub fn from_slice(bytes: &[u8]) -> Result<Self, BudgetFileError> {
        serde_json::from_slice::<Self>(bytes)
            .ok()
            .filter(|metadata| !metadata.id.is_empty())
            .ok_or(BudgetFileError::InvalidMetadata)
    }

    /// Compact JSON, as the client writes it.
    pub fn to_vec(&self) -> Result<Vec<u8>, BudgetFileError> {
        serde_json::to_vec(self).map_err(|_| BudgetFileError::InvalidMetadata)
    }

    pub(crate) fn to_value(&self) -> Result<Value, BudgetFileError> {
        serde_json::to_value(self).map_err(|_| BudgetFileError::InvalidMetadata)
    }

    /// Reads `metadata.json` from a budget directory.
    pub async fn read(dir: &Path) -> Result<Self, BudgetFileError> {
        Self::from_slice(&tokio::fs::read(dir.join(METADATA_FILE)).await?)
    }

    /// Writes `metadata.json` into a budget directory.
    pub async fn write(&self, dir: &Path) -> Result<(), BudgetFileError> {
        Ok(tokio::fs::write(dir.join(METADATA_FILE), self.to_vec()?).await?)
    }
}
