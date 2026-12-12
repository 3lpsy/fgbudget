use std::future::Future;

use opentelemetry::Context;
use opentelemetry::context::{FutureExt, WithContext};
use tracing::Instrument;
use tracing::instrument::Instrumented;

/// The trace and the `tracing` span a piece of work was handed over in. The task that runs it
/// later runs it inside both, so its units continue that trace and its lines carry the same
/// fields.
#[derive(Clone, Debug)]
pub struct Carried {
    context: Context,
    local: tracing::Span,
}

impl Carried {
    /// The trace and span of the task that hands the work over.
    pub fn current() -> Self {
        Self {
            context: Context::current(),
            local: tracing::Span::current(),
        }
    }

    /// Runs `future` in the carried trace and span.
    pub fn run<F: Future>(self, future: F) -> Instrumented<WithContext<F>> {
        future.with_context(self.context).instrument(self.local)
    }
}

/// Keeps the current trace context and `tracing` span on a future that is spawned or polled
/// elsewhere.
pub fn in_current_context<F: Future>(future: F) -> Instrumented<WithContext<F>> {
    Carried::current().run(future)
}

/// Keeps the current trace context, and the log span that carries its fields, on work handed to
/// a blocking thread (`spawn_blocking`), which inherits neither.
pub fn in_current_context_blocking<F: FnOnce() -> R, R>(work: F) -> impl FnOnce() -> R {
    let context = Context::current();
    let span = tracing::Span::current();
    move || {
        let _attached = context.attach();
        let _entered = span.enter();
        work()
    }
}
