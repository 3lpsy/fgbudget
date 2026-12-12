use serde::Deserialize;

use crate::{EncryptedData, Message, MessageEnvelope, SyncRequest, SyncResponse, decode, encode};

// Produced by upstream's own code; see docs/internal/PROTOCOL.md section 14.
const VECTORS: &str = include_str!("../../../tests/vectors/sync_proto.json");

#[derive(Deserialize)]
struct Vectors {
    messages: Vec<MessageVector>,
    requests: Vec<RequestVector>,
    responses: Vec<ResponseVector>,
    encrypted_data: Vec<EncryptedVector>,
}

#[derive(Deserialize)]
struct MessageVector {
    dataset: String,
    row: String,
    column: String,
    value: String,
    hex: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RequestVector {
    file_id: String,
    group_id: String,
    key_id: String,
    since: String,
    messages: Vec<EnvelopeVector>,
    hex: String,
}

#[derive(Deserialize)]
struct ResponseVector {
    merkle: String,
    messages: Vec<EnvelopeVector>,
    hex: String,
}

#[derive(Deserialize)]
struct EnvelopeVector {
    timestamp: String,
    #[serde(rename = "isEncrypted")]
    is_encrypted: bool,
    content_hex: String,
}

#[derive(Deserialize)]
struct EncryptedVector {
    iv_hex: String,
    #[serde(rename = "authTag_hex")]
    auth_tag_hex: String,
    data_hex: String,
    hex: String,
}

fn vectors() -> Vectors {
    serde_json::from_str(VECTORS).unwrap()
}

fn unhex(hex: &str) -> Vec<u8> {
    assert_eq!(hex.len() % 2, 0);
    (0..hex.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).unwrap())
        .collect()
}

fn envelopes(vectors: &[EnvelopeVector]) -> Vec<MessageEnvelope> {
    vectors
        .iter()
        .map(|vector| MessageEnvelope {
            timestamp: vector.timestamp.clone(),
            is_encrypted: vector.is_encrypted,
            content: unhex(&vector.content_hex),
        })
        .collect()
}

/// Both directions, byte for byte: the value encodes to upstream's bytes and they decode to it.
fn assert_round_trip<M>(message: &M, hex: &str)
where
    M: prost::Message + Default + PartialEq + std::fmt::Debug,
{
    let bytes = unhex(hex);
    assert_eq!(encode(message), bytes);
    let decoded: M = decode(&bytes).unwrap();
    assert_eq!(&decoded, message);
    assert_eq!(encode(&decoded), bytes);
}

#[test]
fn message_vectors() {
    let vectors = vectors();
    assert_eq!(vectors.messages.len(), 3);
    for vector in vectors.messages {
        let message = Message {
            dataset: vector.dataset,
            row: vector.row,
            column: vector.column,
            value: vector.value,
        };
        assert_round_trip(&message, &vector.hex);
    }
}

#[test]
fn request_vectors() {
    let vectors = vectors();
    assert_eq!(vectors.requests.len(), 3);
    for vector in vectors.requests {
        let request = SyncRequest {
            messages: envelopes(&vector.messages),
            file_id: vector.file_id,
            group_id: vector.group_id,
            key_id: vector.key_id,
            since: vector.since,
        };
        assert_round_trip(&request, &vector.hex);
    }
}

#[test]
fn response_vectors() {
    let vectors = vectors();
    assert_eq!(vectors.responses.len(), 3);
    for vector in vectors.responses {
        let response = SyncResponse {
            messages: envelopes(&vector.messages),
            merkle: vector.merkle,
        };
        assert_round_trip(&response, &vector.hex);
    }
}

#[test]
fn encrypted_data_vectors() {
    let vectors = vectors();
    assert_eq!(vectors.encrypted_data.len(), 1);
    for vector in vectors.encrypted_data {
        let data = EncryptedData {
            iv: unhex(&vector.iv_hex),
            auth_tag: unhex(&vector.auth_tag_hex),
            data: unhex(&vector.data_hex),
        };
        assert_round_trip(&data, &vector.hex);
    }
}

// The envelope's content is itself one of the message vectors, as the server stores it.
#[test]
fn an_envelope_carries_an_encoded_message() {
    let vectors = vectors();
    let envelope = &vectors.requests[1].messages[0];
    let message: Message = decode(&unhex(&envelope.content_hex)).unwrap();
    assert_eq!(message.dataset, vectors.messages[0].dataset);
    assert_eq!(message.value, vectors.messages[0].value);
}

#[test]
fn bytes_that_are_not_the_message_are_an_error() {
    assert!(decode::<SyncRequest>(&[0x0a, 0x05, 0x01]).is_err());
    assert!(decode::<SyncRequest>(b"{\"since\":\"x\"}").is_err());
    // A string field must be UTF-8.
    assert!(decode::<Message>(&[0x0a, 0x01, 0xff]).is_err());
}

#[test]
fn an_empty_body_is_an_empty_request() {
    let request: SyncRequest = decode(&[]).unwrap();
    assert_eq!(request, SyncRequest::default());
    assert!(encode(&request).is_empty());
}
