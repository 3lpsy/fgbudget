use serde::{Deserialize, Serialize};

/// The one way to sign in to fgbudget, under upstream's name for it.
pub const LOGIN_METHOD_OPENID: &str = "openid";
const OPENID_DISPLAY_NAME: &str = "OpenID";

/// One row of upstream's `auth` table as clients list it. `active` is the stored integer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoginMethod {
    pub method: String,
    pub active: u8,
    #[serde(rename = "displayName")]
    pub display_name: String,
}

impl LoginMethod {
    /// What a server whose only, active method is OpenID lists.
    pub fn openid() -> Self {
        Self {
            method: LOGIN_METHOD_OPENID.to_owned(),
            active: 1,
            display_name: OPENID_DISPLAY_NAME.to_owned(),
        }
    }
}

/// The answer of `GET /account/login-methods`: `methods` sits beside `status`, not under `data`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoginMethodsReply {
    pub status: String,
    pub methods: Vec<LoginMethod>,
}

/// The `data` of `GET /account/needs-bootstrap`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NeedsBootstrap {
    pub bootstrapped: bool,
    pub login_method: String,
    pub available_login_methods: Vec<LoginMethod>,
    pub multiuser: bool,
}

/// The body of `POST /account/login`. Every field is optional on the wire.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LoginRequest {
    pub login_method: Option<String>,
    /// Where the client wants its session token sent once the provider is done.
    pub return_url: Option<String>,
}

/// The `data` of an OpenID login: the field is `returnUrl` but holds the provider's URL.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginRedirect {
    pub return_url: String,
}

/// The `data` of `GET /account/validate`. `prefs` holds upstream's server preferences.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Validated {
    pub validated: bool,
    pub user_name: String,
    /// The user's role, `ADMIN` or `BASIC`.
    pub permission: String,
    pub user_id: String,
    pub display_name: Option<String>,
    pub login_method: String,
    pub prefs: serde_json::Map<String, serde_json::Value>,
}

/// The query of `GET /openid/callback`, as the provider redirects the browser back.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CallbackQuery {
    pub code: Option<String>,
    pub state: Option<String>,
    pub iss: Option<String>,
}
