use clap::{Parser, Subcommand};

use crate::ServeArgs;
use crate::backup::BackupArgs;
use crate::config_check::ConfigArgs;
use crate::declared::DeclaredArgs;
use crate::dev_key::DevKeyArgs;

/// A household budget server that Actual Budget clients sync against.
#[derive(Debug, Parser)]
#[command(name = "fgbudget-server", version)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Serve the Actual protocol and the web UI.
    Serve(ServeArgs),
    /// Development only: mint an API key (or a session) for a user, creating the user if absent. Refused
    /// unless the config file sets dev_mode = true.
    DevKey(DevKeyArgs),
    /// Plan or apply the budgets declared in declared_dir, without serving.
    Declared(DeclaredArgs),
    /// Write a snapshot of the data directory into a directory: server.db, every budget's
    /// blob and every budget packed for download. Safe while a server runs on it.
    Backup(BackupArgs),
    /// Check the configuration without serving.
    Config(ConfigArgs),
}

#[cfg(test)]
mod tests {
    use clap::Parser;
    use clap::error::ErrorKind;

    use super::{Cli, Command};
    use crate::declared::DeclaredAction;

    #[test]
    fn the_version_flag_prints_the_name_and_the_version() {
        let error = Cli::try_parse_from(["fgbudget-server", "--version"]).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::DisplayVersion);
        let expected = format!("fgbudget-server {}\n", env!("CARGO_PKG_VERSION"));
        assert_eq!(error.to_string(), expected);
    }

    #[test]
    fn serve_takes_every_setting_as_a_flag() {
        let cli = Cli::try_parse_from([
            "fgbudget-server",
            "serve",
            "--listen",
            "127.0.0.1:9000",
            "--data-dir",
            "/var/lib/fgbudget",
            "--actual-version",
            "26.11.0",
            "--log-format",
            "text",
        ])
        .unwrap();
        let Command::Serve(args) = cli.command else {
            panic!("serve did not parse as serve");
        };
        assert_eq!(args.listen.unwrap().port(), 9000);
        assert_eq!(args.data_dir.unwrap().to_str(), Some("/var/lib/fgbudget"));
        assert_eq!(args.actual_version.as_deref(), Some("26.11.0"));
        assert!(args.log_format.is_some() && args.log_level.is_none());
    }

    #[test]
    fn declared_restore_names_a_budget_and_at_least_one_row() {
        let line = [
            "fgbudget-server",
            "declared",
            "restore",
            "--budget",
            "household",
            "--row",
            "rent",
            "--row",
            "fixed",
        ];
        let Command::Declared(args) = Cli::try_parse_from(line).unwrap().command else {
            panic!("declared did not parse as declared");
        };
        let DeclaredAction::Restore(args) = args.action else {
            panic!("restore did not parse as restore");
        };
        assert_eq!(args.budget, "household");
        assert_eq!(args.rows, ["rent", "fixed"]);
        let rowless = ["fgbudget-server", "declared", "restore", "--budget", "home"];
        let error = Cli::try_parse_from(rowless).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::MissingRequiredArgument);
    }

    #[test]
    fn dev_key_names_its_user_and_takes_no_switch_for_dev_mode() {
        let line = ["fgbudget-server", "dev-key", "--user", "ada", "--read-only"];
        let Command::DevKey(args) = Cli::try_parse_from(line).unwrap().command else {
            panic!("dev-key did not parse as dev-key");
        };
        assert_eq!(args.user, "ada");
        assert!(args.read_only && args.settings.config.is_none());
        let forced = ["fgbudget-server", "dev-key", "--user", "ada", "--dev-mode"];
        let error = Cli::try_parse_from(forced).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::UnknownArgument);
        assert!(Cli::try_parse_from(["fgbudget-server", "dev-key"]).is_err());
    }
}
