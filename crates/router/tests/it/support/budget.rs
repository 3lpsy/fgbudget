//! Real budget files and real sync requests, built with the crates the server itself uses.

use axum::body::Body;
use axum::http::Request;
use fgbudget_actual_file::{
    Clock, DB_FILE, Limits, Metadata, OpenMode, create, open, pack_dir, read_clock, unpack,
};
use fgbudget_actual_orm::{account, message_crdt};
use fgbudget_merkle::Trie;
use fgbudget_sync_proto::{Message, MessageEnvelope, SyncRequest, SyncResponse, decode, encode};
use sea_orm::{DatabaseConnection, EntityTrait, PaginatorTrait};

use super::{RawReply, TestApp};

pub const SYNC_TYPE: &str = "application/actual-sync";
pub const FILE_TYPE: &str = "application/encrypted-file";
/// Two clients' node ids.
pub const NODE_A: &str = "aaaa1111bbbb2222";
pub const NODE_B: &str = "cccc3333dddd4444";
/// Earlier than every message of these tests: a client that has synced nothing.
pub const SINCE: &str = "2024-03-05T14:00:00.000Z-0000-0000000000000000";

/// A canonical timestamp at the given second, well in the past of any wall clock.
pub fn timestamp(second: u8, node: &str) -> String {
    format!("2024-03-05T14:22:{second:02}.000Z-0000-{node}")
}

/// A new, empty budget as the zip a client uploads.
pub async fn budget_zip() -> Vec<u8> {
    zip_with(Metadata::new("invented-budget-1a2b3c4", "Invented")).await
}

pub async fn zip_with(metadata: Metadata) -> Vec<u8> {
    let dir = tempfile::tempdir().unwrap();
    let db = create(dir.path(), &metadata).await.unwrap();
    db.close().await.unwrap();
    pack_dir(dir.path()).await.unwrap()
}

/// One message as a client sends it: set a column of a row.
pub fn envelope(
    timestamp: &str,
    dataset: &str,
    row: &str,
    column: &str,
    value: &str,
) -> MessageEnvelope {
    let content = Message {
        dataset: dataset.to_owned(),
        row: row.to_owned(),
        column: column.to_owned(),
        value: value.to_owned(),
    };
    MessageEnvelope {
        timestamp: timestamp.to_owned(),
        is_encrypted: false,
        content: encode(&content),
    }
}

/// The message that creates an account with this name.
pub fn account_named(timestamp: &str, id: &str, name: &str) -> MessageEnvelope {
    envelope(timestamp, "accounts", id, "name", &format!("S:{name}"))
}

/// The messages by which a client creates a rule with these two JSON columns.
pub fn rule_messages(
    second: u8,
    rule: &str,
    conditions: &serde_json::Value,
    actions: &serde_json::Value,
) -> Vec<MessageEnvelope> {
    let columns = [
        ("conditions_op", "S:and".to_owned()),
        ("conditions", format!("S:{conditions}")),
        ("actions", format!("S:{actions}")),
    ];
    let messages = columns
        .into_iter()
        .enumerate()
        .map(|(index, (column, value))| {
            let at = timestamp(second + index as u8, NODE_A);
            envelope(&at, "rules", rule, column, &value)
        });
    messages.collect()
}

pub fn sync_request(file_id: &str, group_id: &str, messages: Vec<MessageEnvelope>) -> SyncRequest {
    SyncRequest {
        messages,
        file_id: file_id.to_owned(),
        group_id: group_id.to_owned(),
        key_id: String::new(),
        since: SINCE.to_owned(),
    }
}

/// A downloaded zip, unpacked and open for reading.
pub struct Downloaded {
    pub db: DatabaseConnection,
    pub metadata: Metadata,
    _dir: tempfile::TempDir,
}

impl Downloaded {
    pub async fn open(zip: &[u8]) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let unpacked = unpack(zip, &Limits::default(), dir.path()).await.unwrap();
        let path = dir.path().join(DB_FILE);
        let db = open(&path, OpenMode::ReadOnly).await.unwrap();
        Self {
            db,
            metadata: unpacked.metadata,
            _dir: dir,
        }
    }

    pub async fn account_name(&self, id: &str) -> Option<String> {
        let found = account::Entity::find_by_id(id).one(&self.db).await.unwrap();
        found.and_then(|account| account.name)
    }

    /// How many messages the file's own log holds.
    pub async fn logged(&self) -> u64 {
        message_crdt::Entity::find().count(&self.db).await.unwrap()
    }

    pub async fn clock(&self) -> Clock {
        read_clock(&self.db).await.unwrap().unwrap()
    }
}

/// The root hash of the trie a sync response carries.
pub fn root_hash(response: &SyncResponse) -> i32 {
    Trie::from_json(&response.merkle).unwrap().root_hash()
}

impl TestApp {
    /// An upload as the client sends one. `group` is the group id it holds, if any.
    pub async fn upload(
        &self,
        token: &str,
        file_id: &str,
        name: &str,
        group: Option<&str>,
        zip: Vec<u8>,
    ) -> RawReply {
        let mut request = Request::post("/sync/upload-user-file")
            .header("x-actual-token", token)
            .header("x-actual-file-id", file_id)
            .header("x-actual-name", name)
            .header("x-actual-format", "2")
            .header("content-type", FILE_TYPE);
        if let Some(group) = group {
            request = request.header("x-actual-group-id", group);
        }
        self.send_raw(request.body(Body::from(zip)).unwrap()).await
    }

    /// Uploads a new, empty budget and returns the zip and the group it was given.
    pub async fn uploaded(&self, token: &str, file_id: &str) -> (Vec<u8>, String) {
        let zip = budget_zip().await;
        let reply = self.upload(token, file_id, "Household", None, zip.clone());
        let reply = reply.await;
        assert_eq!(reply.status.as_u16(), 200, "{}", reply.text());
        let group_id = reply.json()["groupId"].as_str().unwrap().to_owned();
        (zip, group_id)
    }

    /// A GET that names its file in `x-actual-file-id`.
    pub async fn file_get(&self, path: &str, token: &str, file_id: &str) -> RawReply {
        let request = Request::get(path)
            .header("x-actual-token", token)
            .header("x-actual-file-id", file_id);
        self.send_raw(request.body(Body::empty()).unwrap()).await
    }

    pub async fn download(&self, token: &str, file_id: &str) -> RawReply {
        self.file_get("/sync/download-user-file", token, file_id)
            .await
    }

    pub async fn sync_bytes(&self, token: &str, body: Vec<u8>) -> RawReply {
        let request = Request::post("/sync/sync")
            .header("x-actual-token", token)
            .header("content-type", SYNC_TYPE);
        self.send_raw(request.body(Body::from(body)).unwrap()).await
    }

    pub async fn sync(&self, token: &str, request: &SyncRequest) -> RawReply {
        self.sync_bytes(token, encode(request)).await
    }

    /// A sync that must succeed, decoded.
    pub async fn synced(&self, token: &str, request: &SyncRequest) -> SyncResponse {
        let reply = self.sync(token, request).await;
        assert_eq!(reply.status.as_u16(), 200, "{}", reply.text());
        assert_eq!(reply.headers["content-type"], SYNC_TYPE);
        assert_eq!(reply.headers["x-actual-sync-method"], "simple");
        decode(&reply.body).unwrap()
    }
}
