use chrono::{DateTime, Duration, Utc};
use fgbudget_auth::hash_secret;
use fgbudget_oidc::Grant;
use fgbudget_orm::{DbConnection, mcp_credential, mcp_grant};
use fgbudget_queries::{
    claim_mcp_credential, find_mcp_credential, revoke_mcp_grant, rotate_mcp_credentials,
};
use fgbudget_sealed::SealKey;

use crate::tokens::{key, mint};
use crate::{ConsentServer, ExchangeError, Tokens, is_valid_verifier};

const ACCESS_LIFETIME: i64 = 3600;

pub struct Presented {
    row: mcp_credential::Model,
    pub grant: mcp_grant::Model,
    key: SealKey,
}

impl Presented {
    pub async fn load(
        db: &DbConnection,
        token: &str,
        kind: &str,
        now: DateTime<Utc>,
    ) -> Result<Self, ExchangeError> {
        let key = key(token, kind)?;
        let (row, grant) = find_mcp_credential(db, &hash_secret(token))
            .await?
            .ok_or(ExchangeError::Invalid)?;
        if row.kind != kind
            || grant.revoked_at.is_some()
            || grant.expires_at <= now
            || row.expires_at <= now
        {
            return Err(ExchangeError::Invalid);
        }
        Ok(Self { row, grant, key })
    }

    pub fn open(&self) -> Result<String, ExchangeError> {
        if self.row.spent {
            return Err(ExchangeError::Invalid);
        }
        self.key
            .open(
                &format!("mcp:{}:{}", self.row.kind, self.grant.id),
                &self.row.sealed,
            )
            .map_err(|_| ExchangeError::Invalid)
    }

    pub async fn redeem(
        self,
        db: &DbConnection,
        provider: &ConsentServer,
        request: &Redemption<'_>,
        now: DateTime<Utc>,
    ) -> Result<Tokens, ExchangeError> {
        if self.grant.client_id != request.client
            || request.resource.is_some_and(|r| r != self.grant.resource)
        {
            return Err(ExchangeError::Invalid);
        }
        if self.row.kind == "code"
            && (request.redirect != Some(&self.grant.redirect_uri)
                || !is_valid_verifier(request.verifier.unwrap_or_default(), &self.grant.challenge))
        {
            return Err(ExchangeError::Invalid);
        }
        if !claim_mcp_credential(db, &self.row.hash, now).await? {
            return Err(ExchangeError::Invalid);
        }
        let proof = self.open()?;
        let upstream: Grant = if self.row.kind == "code" {
            serde_json::from_str(&proof).map_err(|_| ExchangeError::Invalid)?
        } else {
            provider.upstream.ensure_consent_provider().await?;
            let mut next = provider.upstream.refresh(&proof).await?;
            if next.refresh_token.is_none() {
                next.refresh_token = Some(proof);
            }
            next
        };
        let identity = provider
            .upstream
            .inspect_resource(
                &upstream.access_token,
                &self.grant.resource,
                request.project,
            )
            .await?;
        let user = fgbudget_queries::find_user_by_name(db, &identity.identity)
            .await?
            .filter(|u| u.enabled && u.id == self.grant.user_id)
            .ok_or(ExchangeError::Invalid)?;
        let is_narrowed = (self.grant.may_write && !identity.may_write)
            || (self.grant.may_propose && !identity.may_propose);
        if identity.subject != self.grant.subject || is_narrowed {
            revoke_mcp_grant(db, &user.id, &self.grant.id, now).await?;
            return Err(ExchangeError::Invalid);
        }
        let now = Utc::now();
        let exp = DateTime::from_timestamp(
            i64::try_from(identity.expires_at).map_err(|_| ExchangeError::Invalid)?,
            0,
        )
        .ok_or(ExchangeError::Invalid)?;
        let end = self
            .grant
            .expires_at
            .min(exp)
            .min(now + Duration::seconds(ACCESS_LIFETIME));
        if end <= now {
            return Err(ExchangeError::Invalid);
        }
        let (access_token, access) = mint(&self.grant.id, "access", &upstream.access_token, end)?;
        let refresh = if self
            .grant
            .scope
            .split_ascii_whitespace()
            .any(|s| s == "offline_access")
        {
            upstream
                .refresh_token
                .as_deref()
                .map(|s| mint(&self.grant.id, "refresh", s, self.grant.expires_at))
                .transpose()?
        } else {
            None
        };
        let (refresh_token, refresh) = refresh.unzip();
        if !rotate_mcp_credentials(db, &self.row, access, refresh, now).await? {
            return Err(ExchangeError::Invalid);
        }
        Ok(Tokens {
            access_token,
            token_type: "Bearer",
            expires_in: (end - now).num_seconds(),
            refresh_token,
            scope: self.grant.scope,
        })
    }
}

pub struct Redemption<'a> {
    pub client: &'a str,
    pub resource: Option<&'a str>,
    pub redirect: Option<&'a str>,
    pub verifier: Option<&'a str>,
    pub project: Option<&'a str>,
}
