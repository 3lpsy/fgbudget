use fgbudget_utils::is_row_id;
use serde_json::{Map, Value as Json};

use super::{Format, Prop, Value};

/// Why arguments do not fit a tool's schema, in words that name the field by the schema's
/// path and never repeat what was sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mismatch(pub String);

/// Checks a call's arguments against the props of its tool: the check behind the schema the
/// tool shows, so one never says what the other does not hold.
pub fn check_object(arguments: &Json, props: &[Prop]) -> Result<(), Mismatch> {
    object(arguments, props, "arguments")
}

fn object(value: &Json, props: &[Prop], path: &str) -> Result<(), Mismatch> {
    let Json::Object(map) = value else {
        return Err(Mismatch(format!("{path} must be an object")));
    };
    let is_known = |name: &str| props.iter().any(|prop| prop.name == name);
    if !map.keys().all(|name| is_known(name)) {
        let names: Vec<&str> = props.iter().map(|prop| prop.name).collect();
        let message = format!("{path} takes only these fields: {}", names.join(", "));
        return Err(Mismatch(message));
    }
    props.iter().try_for_each(|prop| field(map, prop, path))
}

fn field(map: &Map<String, Json>, prop: &Prop, path: &str) -> Result<(), Mismatch> {
    let at = if path == "arguments" {
        prop.name.to_owned()
    } else {
        format!("{path}.{}", prop.name)
    };
    match map.get(prop.name) {
        None if prop.required => Err(Mismatch(format!("{at} is required"))),
        None => Ok(()),
        Some(Json::Null) if prop.nullable => Ok(()),
        Some(value) => self::value(value, &prop.value, &at),
    }
}

fn value(value: &Json, expected: &Value, at: &str) -> Result<(), Mismatch> {
    let wrong = |what: &str| Err(Mismatch(format!("{at} must be {what}")));
    match expected {
        Value::Text { min, max, format } => {
            let Json::String(text) = value else {
                return wrong("a string");
            };
            let length = text.chars().count();
            if length < *min || length > *max {
                return wrong(&format!("{min} to {max} characters"));
            }
            if !is_formatted(text, *format) {
                return wrong(formatted(*format));
            }
            Ok(())
        }
        Value::Choice(words) => match value {
            Json::String(word) if words.contains(&word.as_str()) => Ok(()),
            _ => wrong(&format!("one of: {}", words.join(", "))),
        },
        // A float, even a whole one, is not an integer here: `as_i64` reads only integers.
        Value::Integer { min, max } => match value.as_i64() {
            Some(number) if (*min..=*max).contains(&number) => Ok(()),
            _ => wrong(&format!("an integer from {min} to {max}")),
        },
        Value::Boolean if value.is_boolean() => Ok(()),
        Value::Boolean => wrong("true or false"),
        Value::List { item, min, max } => {
            let Json::Array(items) = value else {
                return wrong("an array");
            };
            if items.len() < *min || items.len() > *max {
                return wrong(&format!("{min} to {max} items"));
            }
            for (index, each) in items.iter().enumerate() {
                self::value(each, item, &format!("{at}[{index}]"))?;
            }
            Ok(())
        }
        Value::Wire { accepts, .. } => {
            if accepts(value) {
                Ok(())
            } else {
                wrong("valid input for this operation")
            }
        }
        Value::Object(props) => object(value, props, at),
    }
}

fn is_formatted(text: &str, format: Format) -> bool {
    let is_digits = |part: &str, width: usize| {
        part.len() == width && part.bytes().all(|byte| byte.is_ascii_digit())
    };
    match format {
        Format::Plain => !text
            .chars()
            .any(|letter| letter.is_control() && !matches!(letter, '\n' | '\t')),
        Format::Id => is_row_id(text),
        Format::Date => {
            let parts: Vec<&str> = text.split('-').collect();
            matches!(parts.as_slice(), [year, month, day]
                if is_digits(year, 4) && is_digits(month, 2) && is_digits(day, 2))
        }
        Format::Month => {
            let parts: Vec<&str> = text.split('-').collect();
            matches!(parts.as_slice(), [year, month] if is_digits(year, 4) && is_digits(month, 2))
        }
    }
}

fn formatted(format: Format) -> &'static str {
    match format {
        Format::Plain => "text without control characters",
        Format::Id => "an id without control characters",
        Format::Date => "a date written YYYY-MM-DD",
        Format::Month => "a month written YYYY-MM",
    }
}
