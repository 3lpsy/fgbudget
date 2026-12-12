use fgbudget_utils::is_denied_field;
use serde_json::{Map, Value};

/// Drops every denied field, before a record reaches standard error or the buffer.
pub(crate) fn redact(fields: &mut Map<String, Value>) {
    fields.retain(|name, _| !is_denied_field(name));
}
