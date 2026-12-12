//! Spending a setup token. The bridge gives a token's access URL once, so the claim and the
//! store are one step no caller can part, and a token sent a second time finds what the
//! first made of it.

use std::sync::Arc;

use chrono::{DateTime, Utc};
use fgbudget_orm::{bank_connection, begin_write};
use fgbudget_queries::{
    NewBankConnection, QueryError, find_token_claim, insert_bank_connection, list_bank_connections,
    new_uuid, record_token_claim, replace_bank_access, reserve_bank_requests,
};
use fgbudget_simplefin::{AccessUrl, SetupToken, SimplefinError};
use fgbudget_trace_context::in_current_context;
use fgbudget_writes::live_file;
use sha2::{Digest, Sha256};

use crate::{BankSync, BankSyncError};

const MAX_TOKEN_BYTES: usize = 4096;

/// A setup token as it was sent and as its record names it. The token itself is never kept.
struct Sent {
    token: SetupToken,
    hash: String,
}

fn parse_token(setup_token: &str) -> Result<Sent, BankSyncError> {
    let text = setup_token.trim();
    if text.is_empty() || text.len() > MAX_TOKEN_BYTES {
        return Err(BankSyncError::Invalid(
            "setup token must be 1 to 4096 characters",
        ));
    }
    let token =
        SetupToken::parse(text).map_err(|error| BankSyncError::Refused(error.to_string()))?;
    Ok(Sent {
        token,
        hash: token_hash(text),
    })
}

/// SHA-256 of a setup token in lowercase hex: how a token is remembered.
pub(crate) fn token_hash(setup_token: &str) -> String {
    hex::encode(Sha256::digest(setup_token.trim().as_bytes()))
}

impl BankSync {
    /// Runs `step` in a task of its own and waits for it. A caller that goes away (a client
    /// that hung up, a route past its deadline) no longer waits, and the step still ends.
    pub(crate) async fn unparted<T, F>(
        self: &Arc<Self>,
        step: impl FnOnce(Arc<Self>) -> F,
    ) -> Result<T, BankSyncError>
    where
        T: Send + 'static,
        F: Future<Output = Result<T, BankSyncError>> + Send + 'static,
    {
        let task = tokio::spawn(in_current_context(step(Arc::clone(self))));
        task.await.unwrap_or_else(|error| {
            tracing::error!(%error, "a setup token's claim did not end");
            Err(BankSyncError::Unreachable(
                "the claim did not end".to_owned(),
            ))
        })
    }

    /// The connection this file already got from this token, if it is still there.
    async fn claimed_before(
        &self,
        file_id: &str,
        hash: &str,
    ) -> Result<Option<bank_connection::Model>, BankSyncError> {
        let Some(claim) = find_token_claim(&self.db, hash, file_id).await? else {
            return Ok(None);
        };
        Ok(self.connection_of(file_id, &claim.connection_id).await.ok())
    }

    /// `connect`, in the caller's own task: one claim at a time, so the same token sent
    /// twice at once is claimed once and answered twice.
    pub(crate) async fn connect_here(
        &self,
        file_id: &str,
        setup_token: &str,
        at: DateTime<Utc>,
    ) -> Result<bank_connection::Model, BankSyncError> {
        let (file, _) = live_file(&self.db, file_id).await?;
        let sent = parse_token(setup_token)?;
        let _one = self.claiming.lock().await;
        if let Some(row) = self.claimed_before(&file.id, &sent.hash).await? {
            tracing::info!(connection_id = %row.id, "setup token sent again; its connection stands");
            return Ok(row);
        }
        let most = usize::try_from(self.settings.max_connections).unwrap_or(usize::MAX);
        if list_bank_connections(&self.db, &file.id).await?.len() >= most {
            return Err(BankSyncError::Invalid(
                "this budget holds as many bank connections as the server allows",
            ));
        }
        let id = new_uuid()?;
        let access = self.claim(&sent.token).await?;
        let sealed = self.key.seal(&id, access.expose_secret())?;
        let new = NewBankConnection {
            id,
            file_id: file.id,
            access_url_sealed: sealed,
        };
        // The access and the token's record are stored together or not at all.
        let txn = begin_write(&self.db).await.map_err(QueryError::from)?;
        let row = insert_bank_connection(&txn, new, at).await?;
        record_token_claim(&txn, &sent.hash, &row.file_id, &row.id, at).await?;
        txn.commit().await.map_err(QueryError::from)?;
        // The connection is stored and its token spent: a claim that cannot be counted now
        // must not read as a failed link.
        if let Err(error) = self.count_claim(&row.id, at).await {
            tracing::warn!(connection_id = %row.id, %error, "a claim was not counted");
        }
        tracing::info!(connection_id = %row.id, "bank connection linked");
        Ok(row)
    }

    /// `reconnect`, in the caller's own task. The claim is counted against the connection's
    /// day before it is sent, so past the ceiling the one-time token is not spent.
    pub(crate) async fn reconnect_here(
        &self,
        file_id: &str,
        connection_id: &str,
        setup_token: &str,
        at: DateTime<Utc>,
    ) -> Result<bank_connection::Model, BankSyncError> {
        let row = self.connection_of(file_id, connection_id).await?;
        let sent = parse_token(setup_token)?;
        let _one = self.claiming.lock().await;
        // Only a token this connection was linked again with: the token it was made with is
        // spent on an access that may be the broken one, and the bridge must say so.
        let before = find_token_claim(&self.db, &sent.hash, file_id).await?;
        let is_repeat = before.is_some_and(|claim| {
            claim.connection_id == row.id && claim.created_at > row.created_at
        });
        if is_repeat {
            tracing::info!(connection_id = %row.id, "setup token sent again; its access stands");
            return self.connection_of(file_id, connection_id).await;
        }
        self.count_claim(&row.id, at).await?;
        let access = self.claim(&sent.token).await?;
        let sealed = self.key.seal(&row.id, access.expose_secret())?;
        let txn = begin_write(&self.db).await.map_err(QueryError::from)?;
        let row = replace_bank_access(&txn, row, sealed, at).await?;
        record_token_claim(&txn, &sent.hash, &row.file_id, &row.id, at).await?;
        txn.commit().await.map_err(QueryError::from)?;
        self.offers.forget(&row.id);
        tracing::info!(connection_id = %row.id, "bank connection linked again");
        Ok(row)
    }

    /// Counts one claim against a connection's rolling day, or refuses it with the moment
    /// it fits. A claim the bridge then refuses stays counted, as any request does.
    async fn count_claim(
        &self,
        connection_id: &str,
        at: DateTime<Utc>,
    ) -> Result<(), BankSyncError> {
        let limit = self.settings.max_daily_requests;
        match reserve_bank_requests(&self.db, connection_id, 1, limit, at).await? {
            None => Ok(()),
            Some(retry_at) => Err(BankSyncError::RequestLimit { retry_at }),
        }
    }

    async fn claim(&self, token: &SetupToken) -> Result<AccessUrl, BankSyncError> {
        self.client.claim(token).await.map_err(|error| match error {
            SimplefinError::Input(_)
            | SimplefinError::ClaimRefused
            | SimplefinError::BadAccessUrl(_) => BankSyncError::Refused(error.to_string()),
            other => BankSyncError::Unreachable(other.to_string()),
        })
    }
}
