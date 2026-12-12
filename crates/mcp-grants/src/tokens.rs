use chrono::{DateTime, Utc};
use fgbudget_auth::{hash_secret, new_secret};
use fgbudget_oidc::OidcError;
use fgbudget_orm::mcp_credential;
use fgbudget_queries::QueryError;
use fgbudget_sealed::SealKey;
use serde::Serialize;

#[derive(Debug, thiserror::Error)]
pub enum ExchangeError {
    #[error("invalid grant")]
    Invalid,
    #[error("credential service unavailable")]
    Internal,
}
impl From<QueryError> for ExchangeError {
    fn from(_: QueryError) -> Self {
        Self::Internal
    }
}
impl From<OidcError> for ExchangeError {
    fn from(error: OidcError) -> Self {
        match error {
            OidcError::Refused(_)
            | OidcError::NoIdentity
            | OidcError::NotBearer
            | OidcError::InsufficientScope => Self::Invalid,
            _ => Self::Internal,
        }
    }
}

#[derive(Serialize)]
pub struct Tokens {
    pub access_token: String,
    pub token_type: &'static str,
    pub expires_in: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refresh_token: Option<String>,
    pub scope: String,
}

fn prefix(kind: &str) -> &'static str {
    match kind {
        "code" => "fgmc_",
        "refresh" => "fgmr_",
        _ => "fgma_",
    }
}

pub(crate) fn key(token: &str, kind: &str) -> Result<SealKey, ExchangeError> {
    let secret = token
        .strip_prefix(prefix(kind))
        .filter(|s| s.len() == 64)
        .ok_or(ExchangeError::Invalid)?;
    SealKey::from_hex(secret).map_err(|_| ExchangeError::Invalid)
}

pub(crate) fn mint(
    id: &str,
    kind: &str,
    value: &str,
    end: DateTime<Utc>,
) -> Result<(String, mcp_credential::Model), ExchangeError> {
    let token = format!(
        "{}{}",
        prefix(kind),
        new_secret().map_err(|_| ExchangeError::Internal)?
    );
    let sealed = key(&token, kind)?
        .seal_bounded(&format!("mcp:{kind}:{id}"), value, 65_536)
        .map_err(|_| ExchangeError::Internal)?;
    let record = mcp_credential::Model {
        hash: hash_secret(&token),
        grant_id: id.into(),
        kind: kind.into(),
        sealed,
        expires_at: end,
        spent: false,
    };
    Ok((token, record))
}
