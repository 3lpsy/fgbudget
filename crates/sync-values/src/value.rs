/// A cell value as it travels in a message. Booleans and JSON are not values: callers send
/// `1`/`0` and JSON text.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    /// An IEEE double, as in JavaScript. Decoding can yield NaN or an infinity.
    Number(f64),
    String(String),
    /// A tag this version does not know, kept as received so the message can be logged and
    /// deferred unchanged. Upstream's `unknown-format` value.
    Unknown(String),
}
