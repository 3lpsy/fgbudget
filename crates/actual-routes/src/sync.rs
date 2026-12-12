use fgbudget_handlers_actual::sync::{
    create_key, delete, download, get_key, info, list, messages, rename, reset, upload,
};

use fgbudget_route_table::{Protocol, Route, Routes};

/// The largest sync request: upstream's `upload.fileSizeSyncLimitMB` default.
pub const SYNC_BODY_BYTES: usize = 20 * 1024 * 1024;
/// The largest uploaded budget file: upstream's `upload.syncEncryptedFileSizeLimitMB` default.
pub const UPLOAD_BODY_BYTES: usize = 50 * 1024 * 1024;

/// Upstream's `/sync` group: the budget files and their message log. The three GETs are what
/// a read-only key may call; `/sync/sync` reads too, but it is a POST that also stores.
pub(crate) fn routes() -> Vec<Route> {
    Routes::new(Protocol::Actual)
        .post("/sync/sync", messages::post)
        .up_to(SYNC_BODY_BYTES)
        .long()
        .post("/sync/upload-user-file", upload::post)
        .up_to(UPLOAD_BODY_BYTES)
        .long()
        .read("/sync/download-user-file", download::get)
        .long()
        .read("/sync/list-user-files", list::get)
        .read("/sync/get-user-file-info", info::get)
        .post("/sync/update-user-filename", rename::post)
        .post("/sync/delete-user-file", delete::post)
        .post("/sync/reset-user-file", reset::post)
        .post("/sync/user-get-key", get_key::post)
        .post("/sync/user-create-key", create_key::post)
        .done()
}
