use clap::{Args, Subcommand};
use fgbudget_config::{ConfigError, check_files, load_with_report};

use crate::ServeArgs;

#[derive(Debug, Args)]
pub struct ConfigArgs {
    #[command(subcommand)]
    pub action: ConfigAction,
}

#[derive(Debug, Subcommand)]
pub enum ConfigAction {
    /// Validate the settings as serve would, then print each one in effect with where it came
    /// from: default, file, env or flag. Secrets and the paths of secret files are not printed.
    Check(CheckArgs),
}

#[derive(Debug, Default, Args)]
pub struct CheckArgs {
    #[command(flatten)]
    pub settings: ServeArgs,
    /// Also open every configured secret and CA file, and fail naming each setting whose
    /// file is missing, unreadable or not what it should be. No content is printed.
    #[arg(long)]
    pub files: bool,
}

/// `fgbudget-server config check`: one sorted `key = value  (source)` line per setting from
/// `serve`'s own load, so it refuses what `serve` refuses. It contacts and writes nothing;
/// `--files` also reads the secret and CA files and names every unusable one by setting.
pub fn check_config(
    args: CheckArgs,
    lookup: impl Fn(&str) -> Option<String>,
) -> Result<String, ConfigError> {
    let (config, report) = load_with_report(args.settings.into_overrides(), lookup)?;
    if args.files {
        check_files(&config)?;
    }
    Ok(report.to_string())
}
