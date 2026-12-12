use axum::Json;
use axum::body::Bytes;
use axum::extract::State;
use axum::extract::rejection::BytesRejection;
use axum::http::{HeaderMap, StatusCode};
use fgbudget_actual_file::UnpackError;
use fgbudget_actual_wire::Uploaded;
use fgbudget_extractors::{Actor, ActualError};
use fgbudget_file_store::FileId;
use fgbudget_handlers::AppState;
use fgbudget_open_budgets::RegistryError;
use fgbudget_orm::file;
use fgbudget_queries::{
    NewFile, find_file, insert_file, is_file_name, is_id, new_uuid, update_uploaded_file,
};
use fgbudget_utils::error_chain;
use percent_encoding::percent_decode_str;

use super::file::{ensure_reader, now_ms};
use super::headers::{FILE_ID, Sent, sent};
use super::refusal::{SyncRefusal, internal, no_encryption, query, text, too_large};

const NAME: &str = "x-actual-name";
const GROUP_ID: &str = "x-actual-group-id";
const ENCRYPT_META: &str = "x-actual-encrypt-meta";
const FORMAT: &str = "x-actual-format";

/// What the headers of an upload say, validated in upstream's order.
struct Upload<'a> {
    file_id: &'a str,
    name: String,
    group_id: Option<&'a str>,
    sync_version: Option<i16>,
    is_encrypted: bool,
}

impl<'a> Upload<'a> {
    fn read(headers: &'a HeaderMap) -> Result<Self, SyncRefusal> {
        let Sent::Once(name) = sent(headers, NAME) else {
            return Err(text("single x-actual-name is required"));
        };
        // The client sends `encodeURIComponent(name)`.
        let name = percent_decode_str(name).decode_utf8();
        let name = name
            .map_err(|_| text("invalid x-actual-name"))?
            .into_owned();
        if !is_file_name(&name) {
            return Err(text("invalid x-actual-name"));
        }
        let file_id = match sent(headers, FILE_ID) {
            Sent::Once(file_id) if !file_id.is_empty() => file_id,
            _ => return Err(text("fileId is required")),
        };
        if !is_id(file_id) {
            return Err(text("invalid fileId"));
        }
        let is_encrypted = match sent(headers, ENCRYPT_META) {
            Sent::Absent => false,
            Sent::Once(meta) => !meta.is_empty(),
            Sent::Unusable => {
                return Err(text(
                    "Duplicate headers encountered for key x-actual-encrypt-meta",
                ));
            }
        };
        let sync_version = match sent(headers, FORMAT) {
            Sent::Absent | Sent::Once("") => None,
            Sent::Once(format) => {
                let version = format.parse::<i16>();
                Some(version.map_err(|_| text("invalid x-actual-format"))?)
            }
            Sent::Unusable => {
                return Err(text(
                    "Duplicate headers encountered for key x-actual-format",
                ));
            }
        };
        let group_id = match sent(headers, GROUP_ID) {
            Sent::Absent | Sent::Once("") => None,
            Sent::Once(group_id) if is_id(group_id) => Some(group_id),
            _ => return Err(text("invalid groupId")),
        };
        Ok(Self {
            file_id,
            name,
            group_id,
            sync_version,
            is_encrypted,
        })
    }
}

/// Why a zip was not accepted as a budget file.
fn refused(error: &RegistryError) -> SyncRefusal {
    match error.as_unpack() {
        Some(UnpackError::Encrypted) => no_encryption(),
        Some(_) => text("invalid-budget-file"),
        None => internal(error),
    }
}

/// The blob could not be written. Upstream answers 500 here too, without a reason.
fn unstored(error: &RegistryError) -> SyncRefusal {
    tracing::error!(error = %error_chain(error), "an uploaded blob could not be stored");
    ActualError::new(StatusCode::INTERNAL_SERVER_ERROR, "internal-error").into()
}

/// A tombstoned id is not reused: upstream fails on it with a 500, and reviving the row would
/// hand a deleted file's sharing to whoever uploads under its id.
fn usable(found: Option<file::Model>) -> Result<Option<file::Model>, SyncRefusal> {
    match found {
        Some(file) if file.deleted => Err(text("file-not-found")),
        found => Ok(found),
    }
}

/// `POST /sync/upload-user-file`: stores the zip a client uploads as the file's blob and makes
/// it the base of the server's live copy. The first upload creates the file, owned by the
/// caller, in a new sync group; an upload after a reset starts a new group. The zip is opened
/// and refused if it is not a sound, unencrypted budget file, before anything is replaced.
pub async fn post(
    State(state): State<AppState>,
    actor: Actor,
    headers: HeaderMap,
    body: Result<Bytes, BytesRejection>,
) -> Result<Json<Uploaded>, SyncRefusal> {
    let body = body.map_err(|_| too_large())?;
    let upload = Upload::read(&headers)?;
    let id = FileId::parse(upload.file_id).map_err(|_| text("invalid fileId"))?;
    let found = find_file(&state.db, upload.file_id).await.map_err(query)?;
    if let Some(file) = usable(found)? {
        ensure_reader(&state, &actor, &file).await?;
    }
    // Read again under the lease: the row decides the group, and one upload runs at a time.
    let mut lease = state.budgets.lock(&id).await;
    let found = find_file(&state.db, upload.file_id).await.map_err(query)?;
    let found = usable(found)?;
    if let Some(file) = &found
        && upload.group_id != file.group_id.as_deref()
    {
        return Err(text("file-has-reset"));
    }
    if upload.is_encrypted {
        return Err(no_encryption());
    }
    let staged = lease.stage(&body).await.map_err(|error| refused(&error))?;
    let stored = lease.store_blob(&body).await;
    stored.map_err(|error| unstored(&error))?;
    let file = match found {
        Some(file) => {
            let group_id = match file.group_id {
                Some(_) => None,
                None => Some(new_uuid().map_err(query)?),
            };
            let (name, version) = (upload.name, upload.sync_version);
            update_uploaded_file(&state.db, file, name, version, group_id).await
        }
        None => {
            let new = NewFile {
                id: upload.file_id.to_owned(),
                group_id: new_uuid().map_err(query)?,
                sync_version: upload.sync_version,
                name: upload.name,
                owner_id: actor.user_id.clone(),
            };
            insert_file(&state.db, new).await
        }
    };
    let file = file.map_err(query)?;
    let group_id = file.group_id.clone().unwrap_or_default();
    // The blob and the row are stored, which is all upstream does. A copy that cannot be
    // built now is built from them when it is next needed.
    match lease.install(staged, &group_id, now_ms()).await {
        Ok(rebuilt) => tracing::info!(
            budget_id = %file.id,
            unsynced = rebuilt.blob_only,
            from_log = rebuilt.applied.recorded,
            "file uploaded"
        ),
        Err(error) => {
            let error = error_chain(&error);
            tracing::error!(budget_id = %file.id, %error, "an upload's live copy was not built");
        }
    }
    Ok(Json(Uploaded::new(group_id)))
}
