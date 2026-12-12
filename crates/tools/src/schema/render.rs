use serde_json::{Map, Value as Json, json};

use super::{Format, Prop, Value};

/// The JSON Schema (2020-12) of a tool's arguments: an object of `props` and nothing else.
pub fn object_schema(props: &[Prop]) -> Json {
    let mut schema = object(props);
    if let Json::Object(map) = &mut schema {
        map.insert(
            "$schema".to_owned(),
            json!("https://json-schema.org/draft/2020-12/schema"),
        );
    }
    schema
}

fn object(props: &[Prop]) -> Json {
    let mut properties = Map::new();
    for prop in props {
        let mut schema = value(&prop.value, prop.nullable);
        if let Json::Object(map) = &mut schema {
            map.insert("description".to_owned(), json!(prop.description));
        }
        properties.insert(prop.name.to_owned(), schema);
    }
    let required: Vec<&str> = props
        .iter()
        .filter(|prop| prop.required)
        .map(|prop| prop.name)
        .collect();
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    })
}

// A nullable value names `null` beside its own type, as 2020-12 writes a union.
fn typed(name: &str, nullable: bool) -> Json {
    if nullable {
        json!([name, "null"])
    } else {
        json!(name)
    }
}

fn value(value: &Value, nullable: bool) -> Json {
    match value {
        Value::Text { min, max, format } => {
            let mut schema = json!({
                "type": typed("string", nullable),
                "minLength": min,
                "maxLength": max,
            });
            if let (Json::Object(map), Some(pattern)) = (&mut schema, pattern(*format)) {
                map.insert("pattern".to_owned(), json!(pattern));
            }
            schema
        }
        Value::Choice(words) => {
            let mut choices: Vec<Json> = words.iter().map(|word| json!(word)).collect();
            if nullable {
                choices.push(Json::Null);
            }
            json!({ "enum": choices })
        }
        Value::Integer { min, max } => json!({
            "type": typed("integer", nullable),
            "minimum": min,
            "maximum": max,
        }),
        Value::Boolean => json!({ "type": typed("boolean", nullable) }),
        Value::List { item, min, max } => json!({
            "type": typed("array", nullable),
            "items": self::value(item, false),
            "minItems": min,
            "maxItems": max,
        }),
        Value::Wire { schema, .. } => schema(),
        Value::Object(props) => {
            let mut schema = object(props);
            if let (Json::Object(map), true) = (&mut schema, nullable) {
                map.insert("type".to_owned(), typed("object", true));
            }
            schema
        }
    }
}

/// The pattern a client can check before it calls; the server checks the same shape.
pub(super) fn pattern(format: Format) -> Option<&'static str> {
    match format {
        Format::Plain | Format::Id => None,
        Format::Date => Some("^[0-9]{4}-[0-9]{2}-[0-9]{2}$"),
        Format::Month => Some("^[0-9]{4}-[0-9]{2}$"),
    }
}
