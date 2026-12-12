use chrono::{DateTime, Duration, Utc};
use fgbudget_orm::{DbConnection, mcp_grant};
use fgbudget_queries::{issue_mcp_grant, new_uuid};

use crate::tokens::mint;
use crate::{Authorization, AuthorizedIdentity, ExchangeError, granted_scope, is_grant_days};

/// What the person consented to. `Propose` files proposals for approval and writes nothing,
/// so its grant keeps the read scope; the others are direct writes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ConsentAccess {
    Read,
    Propose,
    Transactions,
    Budget,
}

pub async fn authorize(
    db: &DbConnection,
    request: &Authorization,
    identity: &AuthorizedIdentity,
    access: ConsentAccess,
    days: u16,
    now: DateTime<Utc>,
) -> Result<String, ExchangeError> {
    let write = matches!(access, ConsentAccess::Transactions | ConsentAccess::Budget);
    let propose = access == ConsentAccess::Propose;
    if !is_grant_days(days)
        || (write && (!request.is_write_asked() || !identity.rights.may_write))
        || (propose && !identity.rights.may_propose)
    {
        return Err(ExchangeError::Invalid);
    }
    let id = new_uuid()?;
    let expires_at = now + Duration::days(i64::from(days));
    let offline = request.is_refresh_asked() && identity.tokens.refresh_token.is_some();
    let grant = mcp_grant::Model {
        id: id.clone(),
        user_id: identity.user_id.clone(),
        subject: identity.rights.subject.clone(),
        client_id: request.client_id.clone(),
        redirect_uri: request.redirect_uri.clone(),
        resource: request.resource.clone(),
        challenge: request.code_challenge.clone(),
        scope: granted_scope(write, offline),
        may_write: write,
        budget_writes: access == ConsentAccess::Budget,
        may_propose: propose,
        created_at: now,
        expires_at,
        revoked_at: None,
    };
    let plaintext = serde_json::to_string(&identity.tokens).map_err(|_| ExchangeError::Internal)?;
    let (secret, code) = mint(&id, "code", &plaintext, now + Duration::minutes(2))?;
    issue_mcp_grant(db, grant, code).await?;
    Ok(secret)
}
