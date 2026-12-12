//! The `fgbudget-server` binary's parts: the CLI, the wiring of `serve` and the embedded web UI.

mod app;
mod assets;
mod assistant;
mod backup;
mod cli;
mod config_check;
mod declared;
mod dev_key;
mod lock;
mod logs;
mod mail;
mod observe;
mod observe_args;
mod proposals;
mod recurring;
mod reference;
mod serve;
mod serve_args;
mod shutdown;
mod state;
#[cfg(test)]
mod tests;

pub use app::app;
pub use backup::{BackupArgs, run_backup};
pub use cli::{Cli, Command};
pub use config_check::{CheckArgs, ConfigAction, ConfigArgs, check_config};
pub use declared::{
    DeclaredAction, DeclaredArgs, DeclaredMode, RestoreArgs, run_declared, run_restore,
};
pub use dev_key::{DevKeyArgs, mint_dev_key, mint_dev_session};
pub use lock::{DataDirLock, lock_data_dir};
pub use observe_args::ObserveArgs;
pub use serve::{run, serve, served_state};
pub use serve_args::ServeArgs;
