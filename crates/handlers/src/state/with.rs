use std::sync::Arc;
use std::time::Duration;

use fgbudget_assistant::Assistant;
use fgbudget_config::Http;
use fgbudget_extractors::{ScopeSettings, SessionCookie};
use fgbudget_merge::Limits;
use fgbudget_open_budgets::Registry;
use fgbudget_proposals::{ProposalSettings, Proposals};
use fgbudget_recurring::RecurringSettings;
use fgbudget_recurring_upkeep::Upkeep;
use fgbudget_wire_meta::PageLimits;
use fgbudget_worker_api::WorkerControl;

use super::AppState;
use crate::McpGate;

/// Each replaces one of `AppState::new`'s defaults.
impl AppState {
    /// Replaces the default scope: no default budget, days taken in UTC.
    pub fn with_scope(mut self, scope: ScopeSettings) -> Self {
        self.scope = Arc::new(scope);
        self
    }

    pub fn with_dev_mode(mut self, dev_mode: bool) -> Self {
        self.dev_mode = dev_mode;
        self
    }

    /// Replaces the session cookie: a server with a `public_url` and no provider still has
    /// an origin to name it by.
    pub fn with_session_cookie(mut self, cookie: SessionCookie) -> Self {
        self.session_cookie = Arc::new(cookie);
        self
    }

    /// Replaces the default page sizes: 50 rows, 500 at most.
    pub fn with_pages(mut self, pages: PageLimits) -> Self {
        self.pages = Arc::new(pages);
        self
    }

    /// Replaces how many budgets stay open between requests, and for how long unused.
    pub fn with_open_budgets(mut self, capacity: usize, idle_close: Option<Duration>) -> Self {
        let registry = Registry::new(self.budgets.data_dir(), self.db.clone());
        self.budgets = Arc::new(registry.with_capacity(capacity).with_idle_close(idle_close));
        self
    }

    /// Replaces the default delivery settings.
    pub fn with_http(mut self, http: Http) -> Self {
        self.http = http;
        self
    }

    /// Replaces the default merge limits: 20 percent and 5 days.
    pub fn with_merge(mut self, limits: Limits) -> Self {
        self.merge = limits;
        self
    }

    /// Replaces the default bound of a bulk request: 500 rows.
    pub fn with_bulk_max_items(mut self, max_items: u32) -> Self {
        self.bulk_max_items = max_items;
        self
    }

    /// Replaces the default recurring settings: off.
    pub fn with_recurring(mut self, settings: RecurringSettings) -> Self {
        self.recurring = Arc::new(Upkeep::new(settings));
        self
    }

    /// Replaces the default MCP settings: off.
    pub fn with_mcp(mut self, settings: fgbudget_config::Mcp) -> Self {
        self.mcp = Arc::new(McpGate::new(settings));
        self
    }

    pub fn with_consent(mut self, provider: Option<fgbudget_mcp_grants::ConsentServer>) -> Self {
        let mut gate = McpGate::new(self.mcp.settings.clone());
        gate.consent = provider;
        self.mcp = Arc::new(gate);
        self
    }

    /// Replaces the default proposal settings: off.
    pub fn with_proposals(mut self, settings: ProposalSettings) -> Self {
        self.proposals = Proposals::new(self.db.clone(), settings);
        self
    }

    /// Switches the assistant on, with its model and limits.
    pub fn with_assistant(mut self, assistant: Arc<Assistant>) -> Self {
        self.assistant = Some(assistant);
        self
    }

    /// Gives the handlers the services the worker runs.
    pub fn with_bridge(mut self, worker: Arc<dyn WorkerControl>) -> Self {
        self.bridge = Some(worker);
        self
    }
}
