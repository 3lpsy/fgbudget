use serde::Deserialize;
use serde_json::Value as Json;

use crate::number_format::js_number_to_string;
use crate::parse_float::js_parse_float;
use crate::{Value, ValueError, deserialize, deserialize_safe, serialize};

// Produced by upstream's own code; see docs/internal/PROTOCOL.md section 14.
const VECTORS: &str = include_str!("../../../tests/vectors/values.json");

#[derive(Deserialize)]
struct Vectors {
    serialize: Vec<Serialize>,
    deserialize: Vec<Deserialized>,
}

#[derive(Deserialize)]
struct Serialize {
    value: Json,
    encoded: String,
}

#[derive(Deserialize)]
struct Deserialized {
    encoded: String,
    ok: bool,
    #[serde(default)]
    value: Json,
    #[serde(default)]
    non_finite: bool,
    error: Option<String>,
    safe: Option<Json>,
}

fn vectors() -> Vectors {
    serde_json::from_str(VECTORS).unwrap()
}

/// A vector's JSON value: null, a number, a string, or upstream's unknown-format object.
fn value_of(json: &Json) -> Value {
    match json {
        Json::Null => Value::Null,
        Json::Number(number) => Value::Number(number.as_f64().unwrap()),
        Json::String(text) => Value::String(text.clone()),
        Json::Object(object) => {
            assert_eq!(object["kind"], "unknown-format");
            Value::Unknown(object["raw"].as_str().unwrap().to_owned())
        }
        other => panic!("not a value: {other}"),
    }
}

#[test]
fn serialize_vectors() {
    let vectors = vectors();
    assert_eq!(vectors.serialize.len(), 23);
    for vector in &vectors.serialize {
        assert_eq!(serialize(&value_of(&vector.value)).unwrap(), vector.encoded);
    }
}

#[test]
fn deserialize_vectors() {
    let vectors = vectors();
    assert_eq!(vectors.deserialize.len(), 25);
    for vector in &vectors.deserialize {
        let decoded = deserialize(&vector.encoded);
        if !vector.ok {
            let error = decoded.unwrap_err();
            assert_eq!(&error.to_string(), vector.error.as_ref().unwrap());
            let safe = value_of(vector.safe.as_ref().unwrap());
            assert_eq!(deserialize_safe(&vector.encoded), safe);
            continue;
        }
        let decoded = decoded.unwrap();
        if vector.non_finite {
            // JSON has no NaN, so the vector spells it as a string.
            assert_eq!(vector.value, "NaN");
            assert!(matches!(decoded, Value::Number(number) if number.is_nan()));
        } else {
            assert_eq!(decoded, value_of(&vector.value));
            assert_eq!(deserialize_safe(&vector.encoded), decoded);
        }
    }
}

// Not upstream vectors: worked from ECMAScript's Number::toString, at the edges of each layout.
#[test]
fn number_layouts_follow_the_specification() {
    for (number, text) in [
        (-0.0, "0"),
        (100.0, "100"),
        (-12.5, "-12.5"),
        (9_007_199_254_740_992.0, "9007199254740992"),
        (123_456_789_012_345_680_000.0, "123456789012345680000"),
        (1e21, "1e+21"),
        (1.234e25, "1.234e+25"),
        (0.000_001, "0.000001"),
        (0.000_001_5, "0.0000015"),
        (1e-7, "1e-7"),
        (0.1 + 0.2, "0.30000000000000004"),
        (f64::MAX, "1.7976931348623157e+308"),
        (5e-324, "5e-324"),
    ] {
        assert_eq!(js_number_to_string(number).unwrap(), text);
    }
}

#[test]
fn a_number_that_is_not_finite_is_not_written() {
    for number in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            serialize(&Value::Number(number)),
            Err(ValueError::NonFinite)
        );
    }
}

// Not upstream vectors: parseFloat's prefix rule from the specification.
#[test]
fn parse_float_reads_the_longest_literal() {
    for (text, number) in [
        ("1.", 1.0),
        (".5", 0.5),
        ("-.5e1x", -5.0),
        ("+3", 3.0),
        ("1e", 1.0),
        ("1e+", 1.0),
        ("1E3", 1000.0),
        ("1.2.3", 1.2),
        ("0x10", 0.0),
        ("\u{feff}\n 42", 42.0),
        ("Infinityx", f64::INFINITY),
        ("-Infinity", f64::NEG_INFINITY),
    ] {
        assert_eq!(js_parse_float(text), number, "{text}");
    }
    for text in ["", ".", "-", "e5", "infinity", "\u{85}1"] {
        assert!(js_parse_float(text).is_nan(), "{text}");
    }
}

#[test]
fn a_multibyte_first_character_is_an_invalid_tag() {
    assert_eq!(deserialize_safe("é:1"), Value::Unknown("é:1".to_owned()));
    assert_eq!(deserialize_safe("Sé"), Value::Unknown("Sé".to_owned()));
}
