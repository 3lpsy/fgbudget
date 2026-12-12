use std::net::SocketAddr;
use std::path::PathBuf;

use clap::Args;

use fgbudget_config::{LogFormat, LogLevel, Overrides, TokenExpiration, UserCreationMode};

use crate::observe_args::ObserveArgs;

/// One flag per setting. A flag wins over its `FGBUDGET_*` variable and the config file.
#[derive(Debug, Clone, Default, Args)]
pub struct ServeArgs {
    /// The config file. Default: `FGBUDGET_CONFIG`, then `config.toml` when it exists.
    #[arg(long, value_name = "PATH")]
    pub config: Option<PathBuf>,
    /// Address of the Actual protocol, the API and the web UI, plain HTTP for a TLS front.
    #[arg(long, value_name = "ADDR")]
    pub listen: Option<SocketAddr>,
    /// Where the server database and the budget files are kept.
    #[arg(long, value_name = "DIR")]
    pub data_dir: Option<PathBuf>,
    /// The Actual release advertised to clients, such as 26.10.0.
    #[arg(long, value_name = "VERSION")]
    pub actual_version: Option<String>,
    /// Serve the web UI from this directory instead of the embedded bundle.
    #[arg(long, value_name = "DIR")]
    pub ui_dir: Option<PathBuf>,
    /// How a line on standard error is written.
    #[arg(long, value_name = "FORMAT", value_parser = parse_format)]
    pub log_format: Option<LogFormat>,
    /// The least level logged.
    #[arg(long, value_name = "LEVEL", value_parser = parse_level)]
    pub log_level: Option<LogLevel>,
    /// The origin clients reach the server at, such as https://budget.example.com.
    #[arg(long, value_name = "URL")]
    pub public_url: Option<String>,
    /// The header a front on loopback writes the client's address into, such as X-Real-IP.
    #[arg(long, value_name = "NAME")]
    pub client_address_header: Option<String>,
    /// The budget file fgbudget's own API addresses when a request names none.
    #[arg(long, value_name = "FILE_ID")]
    pub default_budget: Option<String>,
    /// The IANA zone the server takes today's date in, such as America/Chicago.
    #[arg(long, value_name = "ZONE")]
    pub timezone: Option<String>,
    /// A directory of *.toml files, one declared budget each, reconciled at start.
    #[arg(long, value_name = "DIR")]
    pub declared_dir: Option<PathBuf>,
    /// The amounts of the declared budgets: budget key, category key, minor units.
    #[arg(long, value_name = "PATH")]
    pub declared_amounts_file: Option<PathBuf>,
    /// The people of the declared budgets: budget key, then owner, members and users.
    #[arg(long, value_name = "PATH")]
    pub declared_people_file: Option<PathBuf>,
    /// When a session ends: never, openid-provider or a number of seconds.
    #[arg(long, value_name = "WHEN")]
    pub auth_token_expiration: Option<TokenExpiration>,
    /// Who may gain an account by signing in, after the owner.
    #[arg(long, value_name = "MODE", value_parser = parse_creation_mode)]
    pub auth_user_creation_mode: Option<UserCreationMode>,
    /// The OpenID provider's issuer or discovery URL.
    #[arg(long, value_name = "URL")]
    pub openid_issuer: Option<String>,
    #[arg(long, value_name = "ID")]
    pub openid_client_id: Option<String>,
    /// A file holding the OpenID client secret.
    #[arg(long, value_name = "PATH")]
    pub openid_client_secret_file: Option<PathBuf>,
    /// A PEM file of the only authorities trusted to sign the provider's certificate.
    #[arg(long, value_name = "PATH")]
    pub openid_ca_file: Option<PathBuf>,
    #[command(flatten)]
    pub observe: ObserveArgs,
}

fn parse_format(value: &str) -> Result<LogFormat, &'static str> {
    value.parse().map_err(|()| "expected `text` or `json`")
}

fn parse_level(value: &str) -> Result<LogLevel, &'static str> {
    let expected = "expected `trace`, `debug`, `info`, `warn` or `error`";
    value.parse().map_err(|()| expected)
}

fn parse_creation_mode(value: &str) -> Result<UserCreationMode, &'static str> {
    value.parse().map_err(|()| "expected `manual` or `login`")
}

impl ServeArgs {
    pub fn into_overrides(self) -> Overrides {
        Overrides {
            config: self.config,
            listen: self.listen,
            data_dir: self.data_dir,
            actual_version: self.actual_version,
            ui_dir: self.ui_dir,
            log_format: self.log_format,
            log_level: self.log_level,
            public_url: self.public_url,
            client_address_header: self.client_address_header,
            default_budget: self.default_budget,
            timezone: self.timezone,
            declared_dir: self.declared_dir,
            declared_amounts_file: self.declared_amounts_file,
            declared_people_file: self.declared_people_file,
            auth_token_expiration: self.auth_token_expiration,
            auth_user_creation_mode: self.auth_user_creation_mode,
            openid_issuer: self.openid_issuer,
            openid_client_id: self.openid_client_id,
            openid_client_secret_file: self.openid_client_secret_file,
            openid_ca_file: self.openid_ca_file,
            observe: self.observe.into_overrides(),
        }
    }
}
