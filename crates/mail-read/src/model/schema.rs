use serde_json::{Value, json};

pub(crate) const SCHEMA_NAME: &str = "mail_reading";
pub(crate) const MAX_LINES: usize = 30;
pub(crate) const MAX_CHARGES: usize = 10;
pub(crate) const MAX_MERCHANT_CHARS: usize = 120;
pub(crate) const MAX_LINE_CHARS: usize = 120;
pub(crate) const MAX_ORDER_CHARS: usize = 64;

const AMOUNT: &str = r"^-?[0-9]{1,10}(\.[0-9]{1,3})?$";

/// The one shape a reply may have. Every fact may be null: most mail is no receipt. Amounts
/// are strings so that no JSON number, and so no float, ever carries money.
pub(crate) fn schema() -> Value {
    let text = |max: usize| json!({"type": ["string", "null"], "maxLength": max});
    let entries = |most: usize| {
        json!({
            "type": "array",
            "maxItems": most,
            "items": {
                "type": "object",
                "properties": {
                    "text": {"type": "string", "maxLength": MAX_LINE_CHARS},
                    "amount": {"type": "string", "pattern": AMOUNT},
                },
                "required": ["text", "amount"],
                "additionalProperties": false,
            },
        })
    };
    json!({
        "type": "object",
        "properties": {
            "is_purchase": {"type": "boolean"},
            "is_refund": {"type": "boolean"},
            "merchant": text(MAX_MERCHANT_CHARS),
            "total": {"type": ["string", "null"], "pattern": AMOUNT},
            "currency": {"type": ["string", "null"], "pattern": "^[A-Z]{3}$"},
            "date": {"type": ["string", "null"], "pattern": "^[0-9]{4}-[0-9]{2}-[0-9]{2}$"},
            "order_number": text(MAX_ORDER_CHARS),
            "lines": entries(MAX_LINES),
            "charges": entries(MAX_CHARGES),
        },
        "required": [
            "is_purchase", "is_refund", "merchant", "total", "currency", "date", "order_number",
            "lines", "charges",
        ],
        "additionalProperties": false,
    })
}
