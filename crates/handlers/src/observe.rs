use std::sync::Arc;

use fgbudget_activity::Activity;
use fgbudget_config::Rum;
use fgbudget_log_store::LogStore;
use fgbudget_logging::LogBuffer;

use crate::AppState;

/// What the server shows of itself: its recent log, what its jobs are doing, and the browser
/// monitoring the web UI is told about. The default shows nothing and monitors nothing.
pub struct Observe {
    /// The ring of recent log records `GET /api/v1/logs` reads.
    pub logs: Arc<LogBuffer>,
    /// The log kept past a restart (`log.store_enabled`); the log is read from it when set.
    pub log_store: Option<Arc<LogStore>>,
    /// Job state and the uptime, for `GET /api/v1/status`.
    pub activity: Arc<Activity>,
    /// `None`: `GET /api/v1/rum-config` answers `rum: null` and the UI loads nothing.
    pub rum: Option<Rum>,
    /// Traces are exported (`telemetry.tracing.enabled`): requests are then given spans.
    pub tracing_enabled: bool,
    /// A request slower than this is warned about (`log.slow_request_ms`); 0 never warns.
    pub slow_request_ms: u64,
}

impl Default for Observe {
    fn default() -> Self {
        Self {
            logs: Arc::new(LogBuffer::new(0, 0)),
            log_store: None,
            activity: Arc::default(),
            rum: None,
            tracing_enabled: false,
            slow_request_ms: 0,
        }
    }
}

impl AppState {
    pub fn with_observe(mut self, observe: Observe) -> Self {
        self.observe = Arc::new(observe);
        self
    }
}
