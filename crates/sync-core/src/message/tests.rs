use fgbudget_sync_proto::{MessageEnvelope, encode};
use fgbudget_sync_values::Value;

use crate::{Message, SyncError};

const TIMESTAMP: &str = "2026-03-05T14:22:07.123Z-002A-8b2c4d6e0f1a3b5c";

fn envelope(value: &str) -> MessageEnvelope {
    MessageEnvelope {
        timestamp: TIMESTAMP.to_owned(),
        is_encrypted: false,
        content: encode(&fgbudget_sync_proto::Message {
            dataset: "accounts".to_owned(),
            row: "a-1".to_owned(),
            column: "name".to_owned(),
            value: value.to_owned(),
        }),
    }
}

#[test]
fn an_envelope_round_trips() {
    let sent = envelope("S:Everyday");
    let message = Message::from_envelope(&sent).unwrap();
    assert_eq!(message.timestamp.to_string(), TIMESTAMP);
    assert_eq!(message.value, Value::String("Everyday".to_owned()));
    assert_eq!(message.to_envelope().unwrap(), sent);
    assert_eq!(message.to_log().unwrap().value, "S:Everyday");
}

#[test]
fn a_value_is_logged_as_upstream_re_encodes_it() {
    for (sent, logged) in [
        ("N:12abc", "N:12"),
        ("N:", "N:NaN"),
        ("N:Infinity", "N:Infinity"),
        ("N:-Infinity", "N:-Infinity"),
        ("0:ignored", "0:"),
        ("N16:ff", "N16:ff"),
        ("", ""),
    ] {
        let message = Message::from_envelope(&envelope(sent)).unwrap();
        assert_eq!(message.encoded_value().unwrap(), logged, "{sent}");
    }
}

#[test]
fn what_cannot_be_read_is_refused() {
    let mut encrypted = envelope("S:x");
    encrypted.is_encrypted = true;
    assert!(matches!(
        Message::from_envelope(&encrypted),
        Err(SyncError::Encrypted)
    ));

    let mut loose = envelope("S:x");
    loose.timestamp = "2026-03-05T14:22:07.123Z-2a-8b2c".to_owned();
    assert!(matches!(
        Message::from_envelope(&loose),
        Err(SyncError::Timestamp(_))
    ));

    let mut garbled = envelope("S:x");
    garbled.content = vec![0xff, 0xff, 0xff];
    assert!(matches!(
        Message::from_envelope(&garbled),
        Err(SyncError::Decode(_))
    ));
}
