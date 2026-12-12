use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::Authorization;
use fgbudget_auth::{hash_secret, new_secret};
use fgbudget_oidc::{Grant, OidcClient, ResourceGrant};

const REQUEST_TTL: Duration = Duration::from_secs(600);
const MAX_PENDING: usize = 256;
/// One address's share of the table: its next start pushes out its own oldest flow, so no
/// address alone can fill the table and lock every other CLI out.
const MAX_PENDING_PER_ADDRESS: usize = 8;

/// Only pending interactions live in memory; restarting discards unfinished sign-ins.
pub struct ConsentServer {
    pub upstream: OidcClient,
    pending: Mutex<HashMap<String, Flow>>,
}

pub struct AuthorizedIdentity {
    pub tokens: Grant,
    pub rights: ResourceGrant,
    pub user_id: String,
}

pub struct Flow {
    pub request: Authorization,
    pub verifier: String,
    pub identity: Option<Arc<AuthorizedIdentity>>,
    browser_hash: String,
    client: IpAddr,
    end: Instant,
}

impl ConsentServer {
    pub fn new(upstream: OidcClient) -> Self {
        Self {
            upstream,
            pending: Mutex::default(),
        }
    }
    /// Stores a flow `client` started; `None` when the table is full of other addresses' flows.
    pub fn start(
        &self,
        request: Authorization,
        client: IpAddr,
    ) -> Option<(String, String, String)> {
        let state = new_secret().ok()?;
        let browser = new_secret().ok()?;
        let verifier = new_secret().ok()?;
        let mut rows = self.pending.lock().ok()?;
        let now = Instant::now();
        rows.retain(|_, r| r.end > now);
        let own = rows.values().filter(|r| r.client == client).count();
        if own >= MAX_PENDING_PER_ADDRESS {
            // A flow someone already signed in to goes last.
            let oldest = rows
                .iter()
                .filter(|(_, r)| r.client == client)
                .min_by_key(|(_, r)| (r.identity.is_some(), r.end))
                .map(|(state, _)| state.clone());
            if let Some(oldest) = oldest {
                rows.remove(&oldest);
            }
        }
        if rows.len() >= MAX_PENDING {
            return None;
        }
        rows.insert(
            state.clone(),
            Flow {
                request,
                verifier: verifier.clone(),
                identity: None,
                browser_hash: hash_secret(&browser),
                client,
                end: now + REQUEST_TTL,
            },
        );
        Some((state, browser, verifier))
    }
    pub fn take(&self, state: &str, browser: &str) -> Option<Flow> {
        let mut rows = self.pending.lock().ok()?;
        let row = rows.get(state)?;
        if !row.is_live_for(browser) {
            return None;
        }
        rows.remove(state)
    }
    pub fn identified(
        &self,
        state: String,
        mut row: Flow,
        identity: AuthorizedIdentity,
    ) -> Option<()> {
        if row.end <= Instant::now() {
            return None;
        }
        row.identity = Some(Arc::new(identity));
        self.pending.lock().ok()?.insert(state, row);
        Some(())
    }
    pub fn inspect(
        &self,
        state: &str,
        browser: &str,
    ) -> Option<(Authorization, Arc<AuthorizedIdentity>)> {
        let rows = self.pending.lock().ok()?;
        let row = rows.get(state)?;
        if !row.is_live_for(browser) {
            return None;
        }
        Some((row.request.clone(), row.identity.clone()?))
    }
}
impl Flow {
    fn is_live_for(&self, browser: &str) -> bool {
        self.end > Instant::now()
            && browser.len() == 64
            && self.browser_hash == hash_secret(browser)
    }
}
