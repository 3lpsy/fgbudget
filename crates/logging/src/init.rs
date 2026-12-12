use std::backtrace::Backtrace;
use std::io::IsTerminal;
use std::sync::{Arc, OnceLock};

use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, Registry, reload};

use crate::Level;
use crate::buffer::LogBuffer;
use crate::feed::Feed;
use crate::filter::directives;
use crate::layer::CaptureLayer;
use crate::output::Output;
use crate::render::Format;

/// What `configure` reaches after `init` installed the subscriber.
struct Logging {
    output: Arc<Output>,
    filter: reload::Handle<EnvFilter, Registry>,
}

static LOGGING: OnceLock<Logging> = OnceLock::new();

fn env_filter(level: Level) -> EnvFilter {
    EnvFilter::new(directives(std::env::var("RUST_LOG").ok().as_deref(), level))
}

/// Installs the global subscriber and the panic hook: JSON at info on standard error, until
/// `configure` says otherwise. A second call changes nothing.
pub fn init() {
    let output = Arc::new(Output::new(std::io::stderr().is_terminal(), true));
    let (filter, handle) = reload::Layer::new(env_filter(Level::Info));
    let installed = tracing_subscriber::registry()
        .with(filter)
        .with(CaptureLayer::new(output.clone()))
        .try_init()
        .is_ok();
    if installed {
        let filter = handle;
        let _ = LOGGING.set(Logging { output, filter });
        install_panic_hook();
    }
}

/// The buffer of recent records, once `init` ran. The Logs page reads it.
pub fn buffer() -> Option<Arc<LogBuffer>> {
    LOGGING.get().map(|logging| logging.output.buffer())
}

/// Queues every record from here on for one reader, `capacity` at most, once `init` ran.
/// `None` without `init` or when the feed was taken before.
pub fn feed(capacity: usize) -> Option<Feed> {
    LOGGING.get()?.output.feed(capacity)
}

// While one subscriber exists, tracing settles a callsite's interest from the calling thread
// alone, so a thread without one would switch the callsite off for a capturing thread. A
// second, idle subscriber makes tracing ask every subscriber instead.
static WITNESS: OnceLock<tracing::Dispatch> = OnceLock::new();

/// Sends this thread's events into `buffer` until the guard is dropped, printing nothing: how a
/// test reads back what a request logged.
pub fn capture(buffer: Arc<LogBuffer>) -> tracing::subscriber::DefaultGuard {
    WITNESS.get_or_init(|| tracing::Dispatch::new(tracing_subscriber::registry()));
    let subscriber = tracing_subscriber::registry().with(CaptureLayer::buffering(buffer));
    tracing::subscriber::set_default(subscriber)
}

/// As `capture`, with this thread's events queued in a feed of `capacity` as well: how a test
/// reads what a store would be handed.
pub fn capture_feed(capacity: usize) -> (tracing::subscriber::DefaultGuard, Feed) {
    WITNESS.get_or_init(|| tracing::Dispatch::new(tracing_subscriber::registry()));
    let (layer, feed) = CaptureLayer::feeding(capacity);
    let subscriber = tracing_subscriber::registry().with(layer);
    (tracing::subscriber::set_default(subscriber), feed)
}

/// Applies the configured format and level. `RUST_LOG`, when set, still replaces the level.
pub fn configure(format: Format, level: Level) {
    if let Some(logging) = LOGGING.get() {
        logging.output.set_format(format);
        if logging.filter.reload(env_filter(level)).is_err() {
            tracing::warn!("the log level could not be changed");
        }
    }
}

// The default hook prints no backtrace unless RUST_BACKTRACE is set and bypasses the subscriber.
fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let payload = info.payload();
        let message = payload
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
            .unwrap_or("<non-string panic payload>");
        let location = info
            .location()
            .map(ToString::to_string)
            .unwrap_or_else(|| "<unknown>".into());
        let backtrace = Backtrace::force_capture();
        tracing::error!(%location, "panic: {message}\n{backtrace}");
    }));
}
