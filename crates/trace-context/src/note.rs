use opentelemetry::trace::TraceContextExt;
use opentelemetry::{Context, KeyValue};

/// The user a request acts for: an id, never a name.
pub const ACTOR_ATTRIBUTE: &str = "fgbudget.actor_id";
/// The budget file a request or a unit addresses.
pub const BUDGET_ATTRIBUTE: &str = "fgbudget.budget_id";

/// Whether a value is an id and nothing else: short, and only letters, digits, `.`, `_`, `-`.
/// What does not pass is never attached to a span.
pub fn is_plain_id(value: &str) -> bool {
    (1..=128).contains(&value.len())
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
}

fn note(key: &'static str, value: &str) {
    if is_plain_id(value) {
        let context = Context::current();
        context
            .span()
            .set_attribute(KeyValue::new(key, value.to_owned()));
    }
}

/// Names the actor on the request's span and its log lines. Call it where the request's own
/// `tracing` span is current: the guard.
pub fn note_actor(user_id: &str) {
    tracing::Span::current().record("user_id", user_id);
    note(ACTOR_ATTRIBUTE, user_id);
}

/// Names the budget a request addresses, the same way.
pub fn note_budget(file_id: &str) {
    tracing::Span::current().record("budget_id", file_id);
    note(BUDGET_ATTRIBUTE, file_id);
}
