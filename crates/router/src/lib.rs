//! The app's router: every route, authentication, time limits, compression, the request log
//! and panic catching.

mod deadline;
mod delivery;
mod guard;
mod not_found;
mod panics;
mod register;
mod request_log;

pub use delivery::{compressed, is_compressible_type};
pub use panics::catch_panics;
pub use register::{router, routes};
