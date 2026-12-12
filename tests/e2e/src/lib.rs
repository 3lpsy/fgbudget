//! Browser journeys over the exact UI bundle and server. Chrome runs under chromedriver and
//! the journeys drive it over CDP.
mod app;
mod browser;
mod check;
mod compat;
mod fit;
mod inputs;
mod live;
mod server;
mod spawning;
mod tls;

pub use app::{App, DESKTOP, PHONE, TABLET, Viewport};
pub use browser::{Browser, Page};
pub use check::{Outcome, ensure, same};
pub use compat::{client_version, client_work, upstream_check};
pub use inputs::{is_required, server_binary, skip, ui_dir};
pub use live::{Reader, real_ui_dir};
pub use server::Server;
pub use tls::{IGNORE_CERTIFICATE_ERRORS, TlsFront};

#[cfg(test)]
extern crate self as fgbudget_e2e;

#[cfg(test)]
#[path = "../journeys/suite.rs"]
mod suite;
