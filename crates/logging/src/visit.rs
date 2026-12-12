use std::error::Error;
use std::fmt;

use fgbudget_utils::error_chain;
use serde_json::{Map, Value};
use tracing::field::{Field, Visit};

/// Collects an event's or a span's fields, typed as they were logged.
pub(crate) struct FieldMap<'a>(pub &'a mut Map<String, Value>);

impl FieldMap<'_> {
    fn put(&mut self, field: &Field, value: Value) {
        self.0.insert(field.name().to_owned(), value);
    }
}

impl Visit for FieldMap<'_> {
    fn record_str(&mut self, field: &Field, value: &str) {
        self.put(field, Value::String(value.to_owned()));
    }

    fn record_i64(&mut self, field: &Field, value: i64) {
        self.put(field, Value::from(value));
    }

    fn record_u64(&mut self, field: &Field, value: u64) {
        self.put(field, Value::from(value));
    }

    fn record_bool(&mut self, field: &Field, value: bool) {
        self.put(field, Value::Bool(value));
    }

    fn record_f64(&mut self, field: &Field, value: f64) {
        // A number JSON cannot hold (NaN, an infinity) is kept as its text.
        let number = serde_json::Number::from_f64(value).map(Value::Number);
        self.put(
            field,
            number.unwrap_or_else(|| Value::String(value.to_string())),
        );
    }

    /// An error logged as an error keeps every cause behind it.
    fn record_error(&mut self, field: &Field, value: &(dyn Error + 'static)) {
        self.put(field, Value::String(error_chain(value)));
    }

    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        self.put(field, Value::String(format!("{value:?}")));
    }
}
