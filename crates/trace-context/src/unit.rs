use std::fmt::Display;
use std::future::Future;
use std::sync::Arc;

use opentelemetry::context::FutureExt;
use opentelemetry::trace::{SpanKind, TraceContextExt, Tracer};
use opentelemetry::{Context, KeyValue, global};
use tracing::Instrument;

use crate::closing::Completion;
use crate::note::{BUDGET_ATTRIBUTE, is_plain_id};
use crate::operation::{Operation, SCOPE};
use crate::outbound::{DESTINATION_ATTRIBUTE, ITEMS_ATTRIBUTE, MAX_ITEMS, Noted, NotedHandle};
use crate::statements::count_statements;

/// The model a chat completion was asked of.
pub const MODEL_ATTRIBUTE: &str = "gen_ai.request.model";
/// The worker job a unit ran for.
pub const JOB_ATTRIBUTE: &str = "fgbudget.job";

/// One traced unit of work: a span named by its `Operation`, with at most the attributes
/// below. A value that is not a plain id or name is left out.
#[derive(Debug, Clone)]
pub struct Unit {
    operation: Operation,
    attributes: Vec<KeyValue>,
    /// What the unit's log lines carry besides `op`.
    budget_id: Option<String>,
    model: Option<String>,
    run_id: Option<String>,
}

/// A model's name: what a plain id allows plus `/` and `:`, as registries write them.
fn is_model_name(value: &str) -> bool {
    (1..=128).contains(&value.len())
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-/:".contains(&byte))
}

impl Unit {
    pub fn new(operation: Operation) -> Self {
        Self {
            operation,
            attributes: Vec::new(),
            budget_id: None,
            model: None,
            run_id: None,
        }
    }

    fn with(mut self, key: &'static str, value: &str, is_allowed: bool) -> Self {
        if is_allowed {
            self.attributes.push(KeyValue::new(key, value.to_owned()));
        }
        self
    }

    pub fn with_model(mut self, model: &str) -> Self {
        let is_allowed = is_model_name(model);
        if is_allowed {
            self.model = Some(model.to_owned());
        }
        self.with(MODEL_ATTRIBUTE, model, is_allowed)
    }

    pub fn with_budget(mut self, file_id: &str) -> Self {
        let is_allowed = is_plain_id(file_id);
        if is_allowed {
            self.budget_id = Some(file_id.to_owned());
        }
        self.with(BUDGET_ATTRIBUTE, file_id, is_allowed)
    }

    pub fn with_job(self, job: &'static str) -> Self {
        self.with(JOB_ATTRIBUTE, job, is_plain_id(job))
    }

    /// Names one run of background work on its log lines (`run_id`), so they can be found
    /// together with trace export off. It rides on no span.
    pub fn with_run(mut self, run_id: &str) -> Self {
        if is_plain_id(run_id) {
            self.run_id = Some(run_id.to_owned());
        }
        self
    }

    /// How many things the unit carries, such as the transactions of one model question.
    pub fn with_items(mut self, count: usize) -> Self {
        let count = i64::try_from(count).unwrap_or(MAX_ITEMS).min(MAX_ITEMS);
        self.attributes.push(KeyValue::new(ITEMS_ATTRIBUTE, count));
        self
    }

    /// The `tracing` span every line inside the unit inherits its fields from.
    fn local_span(&self, context: &Context) -> tracing::Span {
        let local = tracing::info_span!(
            "operation",
            op = self.operation.name(),
            trace_id = tracing::field::Empty,
            run_id = tracing::field::Empty,
            budget_id = tracing::field::Empty,
            model = tracing::field::Empty,
        );
        let span = context.span();
        let ids = span.span_context();
        if ids.is_valid() {
            local.record("trace_id", ids.trace_id().to_string().as_str());
        }
        if let Some(run_id) = &self.run_id {
            local.record("run_id", run_id.as_str());
        }
        if let Some(budget_id) = &self.budget_id {
            local.record("budget_id", budget_id.as_str());
        }
        if let Some(model) = &self.model {
            local.record("model", model.as_str());
        }
        local
    }

    fn start(&self) -> Completion {
        let tracer = global::tracer(SCOPE);
        let kind = if self.operation.is_outbound() {
            SpanKind::Client
        } else {
            SpanKind::Internal
        };
        let mut attributes = self.attributes.clone();
        if let Some(destination) = self.operation.destination() {
            attributes.push(KeyValue::new(DESTINATION_ATTRIBUTE, destination));
        }
        let span = tracer
            .span_builder(self.operation.name())
            .with_kind(kind)
            .with_attributes(attributes)
            .start(&tracer);
        let mut context = Context::current_with_span(span);
        let noted = self
            .operation
            .is_outbound()
            .then(|| Arc::new(Noted::default()));
        if let Some(noted) = &noted {
            context = context.with_value(NotedHandle(Arc::clone(noted)));
        }
        let local = self.local_span(&context);
        Completion::new(self.operation, context, local, noted)
    }

    /// Runs a unit that cannot fail. The work is boxed at once: wrapped by value, a large
    /// future would be carried several times over in its caller's.
    pub fn run<F: Future>(self, future: F) -> impl Future<Output = F::Output> {
        let future = Box::pin(future);
        async move {
            let completion = self.start();
            let counted = count_statements(future).with_context(completion.context.clone());
            let (output, db) = counted.instrument(completion.local.clone()).await;
            completion.finish(None, db);
            output
        }
    }

    /// Runs a unit whose `Err` marks the span failed and is said on the unit's line. Boxed
    /// as `run` boxes.
    pub fn run_result<F, T, E>(self, future: F) -> impl Future<Output = Result<T, E>>
    where
        F: Future<Output = Result<T, E>>,
        E: Display,
    {
        let future = Box::pin(future);
        async move {
            let completion = self.start();
            let counted = count_statements(future).with_context(completion.context.clone());
            let (result, db) = counted.instrument(completion.local.clone()).await;
            // The alternate form keeps the causes of an error type that prints them.
            let error = result.as_ref().err().map(|error| format!("{error:#}"));
            completion.finish(error.as_deref(), db);
            result
        }
    }

    /// As `run_result`, but the closing line says only `reason(&error)`: for an error whose
    /// text can hold a path, an address or a peer's own words.
    pub fn run_reported<F, T, E>(
        self,
        future: F,
        reason: fn(&E) -> &'static str,
    ) -> impl Future<Output = Result<T, E>>
    where
        F: Future<Output = Result<T, E>>,
    {
        let future = Box::pin(future);
        async move {
            let completion = self.start();
            let counted = count_statements(future).with_context(completion.context.clone());
            let (result, db) = counted.instrument(completion.local.clone()).await;
            completion.finish(result.as_ref().err().map(reason), db);
            result
        }
    }
}

/// A span around a unit that cannot fail.
pub fn operation<F: Future>(name: Operation, future: F) -> impl Future<Output = F::Output> {
    Unit::new(name).run(future)
}

/// A span around a unit; `Err` marks it failed.
pub fn operation_result<F, T, E>(name: Operation, future: F) -> impl Future<Output = Result<T, E>>
where
    F: Future<Output = Result<T, E>>,
    E: Display,
{
    Unit::new(name).run_result(future)
}
