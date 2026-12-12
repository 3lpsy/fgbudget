//! The Actual protocol's paths wired to handlers, one file per upstream group.

mod account;
mod admin;
mod info;
mod openid;
mod routes;
mod sync;

pub use routes::routes;
pub use sync::{SYNC_BODY_BYTES, UPLOAD_BODY_BYTES};
