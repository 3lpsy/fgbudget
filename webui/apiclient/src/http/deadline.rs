use gloo_timers::callback::Timeout;
use web_sys::{AbortController, AbortSignal};

// Leave time for the server's default 60s and 300s error responses to arrive.
const ORDINARY_MS: u32 = 75_000;
const LONG_MS: u32 = 330_000;

/// Cancels both fetch and body reads on timeout or when their owner is dropped.
pub(super) struct Deadline {
    controller: AbortController,
    timer: Timeout,
    limit_ms: u32,
}

impl Deadline {
    pub fn new(is_long: bool) -> Result<Self, String> {
        let controller = AbortController::new().map_err(|_| "Could not start a request")?;
        let limit_ms = if is_long { LONG_MS } else { ORDINARY_MS };
        let timer = timer(&controller, limit_ms);
        Ok(Self {
            controller,
            timer,
            limit_ms,
        })
    }

    pub fn signal(&self) -> AbortSignal {
        self.controller.signal()
    }

    pub fn restart(&mut self) {
        self.timer = timer(&self.controller, self.limit_ms);
    }
}

fn timer(controller: &AbortController, limit_ms: u32) -> Timeout {
    let controller = controller.clone();
    Timeout::new(limit_ms, move || controller.abort())
}

impl Drop for Deadline {
    fn drop(&mut self) {
        self.controller.abort();
    }
}
