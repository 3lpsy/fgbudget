//! The JSON shapes of the Actual protocol, exactly as clients send and expect them.

mod account;
mod admin;
mod error;
mod info;
mod reply;
mod sync;

pub use account::{
    CallbackQuery, LOGIN_METHOD_OPENID, LoginMethod, LoginMethodsReply, LoginRedirect,
    LoginRequest, NeedsBootstrap, Validated,
};
pub use admin::{
    AccessCandidate, AccessRequest, Deletions, FileQuery, IdsRequest, TransferRequest, User,
    UserAccess, UserId, UserRequest,
};
pub use error::ErrorReply;
pub use info::{BUILD_DESCRIPTION, BUILD_NAME, Build, Info};
pub use reply::{Empty, OkReply};
pub use sync::{FileInfo, FileKey, FileRequest, FileUser, ListedFile, OkStatus, Uploaded};
