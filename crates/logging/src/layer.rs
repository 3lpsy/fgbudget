use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value};
use tracing::span::{Attributes, Id, Record as SpanValues};
use tracing::{Event, Metadata, Subscriber};
use tracing_subscriber::Layer;
use tracing_subscriber::layer::Context;
use tracing_subscriber::registry::LookupSpan;

use crate::Level;
use crate::buffer::LogBuffer;
use crate::feed::Feed;
use crate::output::Output;
use crate::record::Record;
use crate::visit::FieldMap;

const MESSAGE_FIELD: &str = "message";

/// Turns every event into one record: its own fields over those of the spans it happened in,
/// so a line inside a request carries the request's correlation id.
pub(crate) struct CaptureLayer {
    output: Arc<Output>,
}

impl CaptureLayer {
    pub(crate) fn new(output: Arc<Output>) -> Self {
        Self { output }
    }

    /// A layer that prints nothing and keeps its records in `buffer`: what a test reads back.
    pub(crate) fn buffering(buffer: Arc<LogBuffer>) -> Self {
        Self::new(Arc::new(Output::with_buffer(false, false, buffer)))
    }

    /// A layer that prints nothing and queues its records in a feed.
    pub(crate) fn feeding(capacity: usize) -> (Self, Feed) {
        let output = Output::with_buffer(false, false, Arc::new(LogBuffer::new(0, 0)));
        let feed = output.feed(capacity);
        // A new output has no feed yet, so one is always handed out.
        let feed = feed.unwrap_or_else(|| Feed::new(capacity).1);
        (Self::new(Arc::new(output)), feed)
    }
}

/// A span's fields, kept with the span for the events inside it.
struct SpanFields(Map<String, Value>);

impl<S> Layer<S> for CaptureLayer
where
    S: Subscriber + for<'a> LookupSpan<'a>,
{
    fn on_new_span(&self, attributes: &Attributes<'_>, id: &Id, context: Context<'_, S>) {
        let Some(span) = context.span(id) else {
            return;
        };
        let mut fields = Map::new();
        attributes.record(&mut FieldMap(&mut fields));
        span.extensions_mut().insert(SpanFields(fields));
    }

    fn on_record(&self, id: &Id, values: &SpanValues<'_>, context: Context<'_, S>) {
        let Some(span) = context.span(id) else {
            return;
        };
        let mut extensions = span.extensions_mut();
        if let Some(SpanFields(fields)) = extensions.get_mut::<SpanFields>() {
            values.record(&mut FieldMap(fields));
        }
    }

    fn on_event(&self, event: &Event<'_>, context: Context<'_, S>) {
        let mut fields = Map::new();
        if let Some(scope) = context.event_scope(event) {
            for span in scope.from_root() {
                let extensions = span.extensions();
                if let Some(SpanFields(inherited)) = extensions.get::<SpanFields>() {
                    fields.extend(
                        inherited
                            .iter()
                            .map(|(key, value)| (key.clone(), value.clone())),
                    );
                }
            }
        }
        event.record(&mut FieldMap(&mut fields));
        self.output.emit(record(event.metadata(), fields));
    }
}

/// The record of one event.
fn record(metadata: &Metadata<'_>, mut fields: Map<String, Value>) -> Record {
    crate::redact::redact(&mut fields);
    let message = match fields.remove(MESSAGE_FIELD) {
        Some(Value::String(message)) => message,
        Some(other) => other.to_string(),
        None => String::new(),
    };
    Record {
        at_ms: now_ms(),
        level: level(metadata.level()),
        target: metadata.target().to_owned(),
        message,
        fields,
    }
}

fn level(level: &tracing::Level) -> Level {
    match *level {
        tracing::Level::TRACE => Level::Trace,
        tracing::Level::DEBUG => Level::Debug,
        tracing::Level::INFO => Level::Info,
        tracing::Level::WARN => Level::Warn,
        tracing::Level::ERROR => Level::Error,
    }
}

fn now_ms() -> i64 {
    let since_epoch = SystemTime::now().duration_since(UNIX_EPOCH);
    since_epoch.map_or(0, |elapsed| elapsed.as_millis() as i64)
}
