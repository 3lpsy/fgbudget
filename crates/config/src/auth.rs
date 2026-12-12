use std::str::FromStr;

use serde::Deserialize;

use crate::env::Env;
use crate::report::Shown;
use crate::{ConfigError, Overrides};

/// Ten years: a longer session is `never` in all but name.
const MAX_EXPIRATION_SECONDS: u64 = 10 * 365 * 24 * 60 * 60;
const EXPIRATION_RULE: &str =
    "auth.token_expiration must be never, openid-provider or a number of seconds";

/// When a session ends, with upstream's `token_expiration` meanings for an OpenID sign-in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TokenExpiration {
    #[default]
    Never,
    /// When the provider's access token ends; never, if the provider does not say.
    OpenidProvider,
    Seconds(u64),
}

impl TokenExpiration {
    fn seconds(seconds: u64) -> Result<Self, ConfigError> {
        if (1..=MAX_EXPIRATION_SECONDS).contains(&seconds) {
            Ok(Self::Seconds(seconds))
        } else {
            Err(ConfigError::new(EXPIRATION_RULE))
        }
    }
}

impl FromStr for TokenExpiration {
    type Err = ConfigError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "never" => Ok(Self::Never),
            "openid-provider" => Ok(Self::OpenidProvider),
            _ => {
                let seconds = value.parse().map_err(|_| ConfigError::new(EXPIRATION_RULE));
                Self::seconds(seconds?)
            }
        }
    }
}

impl Shown for TokenExpiration {
    fn shown(&self) -> String {
        match self {
            Self::Never => "never".to_owned(),
            Self::OpenidProvider => "openid-provider".to_owned(),
            Self::Seconds(seconds) => seconds.to_string(),
        }
    }
}

/// The file's spelling: a word, or a bare number of seconds.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub(crate) enum TokenExpirationFile {
    Word(String),
    Seconds(u64),
}

/// Who may gain an account by signing in, after the first sign-in made the owner.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UserCreationMode {
    /// Only users an admin already created.
    #[default]
    Manual,
    /// Anyone the provider signs in.
    Login,
}

impl FromStr for UserCreationMode {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "manual" => Ok(Self::Manual),
            "login" => Ok(Self::Login),
            _ => Err(()),
        }
    }
}

impl Shown for UserCreationMode {
    fn shown(&self) -> String {
        match self {
            Self::Manual => "manual",
            Self::Login => "login",
        }
        .to_owned()
    }
}

/// The `[auth]` settings: how long a sign-in lasts and who may sign in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Auth {
    pub token_expiration: TokenExpiration,
    pub user_creation_mode: UserCreationMode,
    /// Failed sign-ins one client address may make in a window before it is refused.
    pub sign_in_max_failures: u32,
    /// How long that window is. The defaults are upstream's: 5 failures in 15 minutes.
    pub sign_in_window_secs: u64,
}

impl Default for Auth {
    fn default() -> Self {
        Self {
            token_expiration: TokenExpiration::default(),
            user_creation_mode: UserCreationMode::default(),
            sign_in_max_failures: 5,
            sign_in_window_secs: 900,
        }
    }
}

/// The `[auth]` table.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct AuthFile {
    pub token_expiration: Option<TokenExpirationFile>,
    pub user_creation_mode: Option<UserCreationMode>,
    pub sign_in_max_failures: Option<u32>,
    pub sign_in_window_secs: Option<u64>,
}

pub(crate) fn resolve(args: &Overrides, file: AuthFile, env: &Env) -> Result<Auth, ConfigError> {
    let from_file = match file.token_expiration {
        Some(TokenExpirationFile::Word(word)) => Some(word.parse()?),
        Some(TokenExpirationFile::Seconds(seconds)) => Some(TokenExpiration::seconds(seconds)?),
        None => None,
    };
    let token_expiration = env
        .choose_or(
            args.auth_token_expiration,
            "FGBUDGET_AUTH_TOKEN_EXPIRATION",
            from_file,
            TokenExpiration::default(),
        )
        .map_err(|_| ConfigError::new(EXPIRATION_RULE))?;
    let user_creation_mode = env
        .choose_or(
            args.auth_user_creation_mode,
            "FGBUDGET_AUTH_USER_CREATION_MODE",
            file.user_creation_mode,
            UserCreationMode::default(),
        )
        .map_err(|_| ConfigError::new("auth.user_creation_mode must be manual or login"))?;
    let defaults = Auth::default();
    Ok(Auth {
        token_expiration,
        user_creation_mode,
        sign_in_max_failures: env.number(
            "FGBUDGET_AUTH_SIGN_IN_MAX_FAILURES",
            file.sign_in_max_failures,
            defaults.sign_in_max_failures,
            1..=100,
        )?,
        sign_in_window_secs: env.number(
            "FGBUDGET_AUTH_SIGN_IN_WINDOW_SECS",
            file.sign_in_window_secs,
            defaults.sign_in_window_secs,
            60..=86_400,
        )?,
    })
}
