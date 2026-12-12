use std::collections::BTreeSet;

use fgbudget_hlc::Timestamp;
use serde::Deserialize;

use crate::key::{key_digits, key_to_millis};
use crate::murmur3::murmur3_32;
use crate::{Trie, timestamp_hash};

// Produced by upstream's own code; see docs/internal/PROTOCOL.md section 14.
const MERKLE: &str = include_str!("../../../tests/vectors/merkle.json");
const TIMESTAMP: &str = include_str!("../../../tests/vectors/timestamp.json");

#[derive(Deserialize)]
struct Vectors {
    keys: Vec<Key>,
    key_to_timestamp: Vec<KeyTime>,
    insert: Vec<Insert>,
    diff: Vec<Diff>,
    server_sync: Vec<Vec<SyncRequest>>,
}

#[derive(Deserialize)]
struct Key {
    millis: u64,
    minutes: u64,
    key: String,
}

#[derive(Deserialize)]
struct KeyTime {
    key: String,
    millis: u64,
}

#[derive(Deserialize)]
struct Insert {
    timestamps: Vec<String>,
    trie: Trie,
    pruned: Trie,
    pruned_json: String,
}

#[derive(Deserialize)]
struct Diff {
    a: Vec<String>,
    b: Vec<String>,
    pruned: bool,
    diff: Option<u64>,
    since: Option<String>,
}

#[derive(Deserialize)]
struct SyncRequest {
    since: String,
    timestamps: Vec<String>,
    returned: Vec<String>,
    merkle: String,
}

#[derive(Deserialize)]
struct TimestampVectors {
    hash: Vec<Hash>,
    clock: Clock,
}

#[derive(Deserialize)]
struct Hash {
    canonical: String,
    hash: u32,
}

#[derive(Deserialize)]
struct Clock {
    serialized: String,
    timestamp: String,
}

#[derive(Deserialize)]
struct StoredClock {
    timestamp: String,
    merkle: Trie,
}

fn vectors() -> Vectors {
    serde_json::from_str(MERKLE).unwrap()
}

fn timestamp_vectors() -> TimestampVectors {
    serde_json::from_str(TIMESTAMP).unwrap()
}

fn parse(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn build(timestamps: &[String]) -> Trie {
    let mut trie = Trie::default();
    for timestamp in timestamps {
        trie.insert(&parse(timestamp));
    }
    trie
}

fn digits(key: &str) -> Vec<u8> {
    key.bytes().map(|digit| digit - b'0').collect()
}

#[test]
fn murmur3_reference_values() {
    assert_eq!(murmur3_32(b"", 0), 0);
    assert_eq!(murmur3_32(b"", 1), 0x514e_28b7);
    assert_eq!(murmur3_32(b"test", 0), 0xba6b_d213);
    assert_eq!(murmur3_32(b"Hello, world!", 0), 0xc036_3e43);
    let fox = b"The quick brown fox jumps over the lazy dog";
    assert_eq!(murmur3_32(fox, 0), 0x2e4f_f723);
}

#[test]
fn hash_vectors() {
    let vectors = timestamp_vectors();
    assert_eq!(vectors.hash.len(), 13);
    for vector in &vectors.hash {
        assert_eq!(timestamp_hash(&parse(&vector.canonical)), vector.hash);
    }
}

#[test]
fn key_vectors() {
    let vectors = vectors();
    assert_eq!(vectors.keys.len(), 12);
    for vector in &vectors.keys {
        assert_eq!(vector.millis / 60_000, vector.minutes);
        assert_eq!(key_digits(vector.millis), digits(&vector.key));
    }
}

#[test]
fn key_to_timestamp_vectors() {
    let vectors = vectors();
    assert_eq!(vectors.key_to_timestamp.len(), 12);
    for vector in &vectors.key_to_timestamp {
        assert_eq!(key_to_millis(&digits(&vector.key)).unwrap(), vector.millis);
    }
}

#[test]
fn insert_and_prune_vectors() {
    let vectors = vectors();
    assert_eq!(vectors.insert.len(), 12);
    for vector in &vectors.insert {
        let mut trie = build(&vector.timestamps);
        assert_eq!(trie, vector.trie);
        trie.prune();
        assert_eq!(trie, vector.pruned);
        assert_eq!(trie.to_json().unwrap(), vector.pruned_json);
        assert_eq!(Trie::from_json(&vector.pruned_json).unwrap(), vector.pruned);
    }
}

#[test]
fn diff_vectors() {
    let vectors = vectors();
    assert_eq!(vectors.diff.len(), 26);
    for vector in &vectors.diff {
        let (mut a, mut b) = (build(&vector.a), build(&vector.b));
        if vector.pruned {
            a.prune();
            b.prune();
        }
        let since = a.diff(&b).unwrap();
        assert_eq!(since.map(|since| since.millis()), vector.diff);
        assert_eq!(since.map(|since| since.to_string()), vector.since);
    }
}

// The server's steps 8 and 9: read what is later than `since` by plain string comparison,
// insert only timestamps not stored before, prune, store the JSON.
#[test]
fn server_sync_sequence() {
    let vectors = vectors();
    let [sequence] = vectors.server_sync.as_slice() else {
        panic!("one sequence");
    };
    assert_eq!(sequence.len(), 6);
    let mut stored: BTreeSet<String> = BTreeSet::new();
    let mut stored_trie: Option<String> = None;
    for request in sequence {
        let returned: Vec<&String> = stored
            .iter()
            .filter(|timestamp| timestamp.as_str() > request.since.as_str())
            .collect();
        assert_eq!(returned, request.returned.iter().collect::<Vec<_>>());

        let mut trie = match &stored_trie {
            Some(json) => Trie::from_json(json).unwrap(),
            None => Trie::default(),
        };
        for timestamp in &request.timestamps {
            if stored.insert(timestamp.clone()) {
                trie.insert(&parse(timestamp));
            }
        }
        trie.prune();
        let json = trie.to_json().unwrap();
        assert_eq!(json, request.merkle);
        stored_trie = Some(json);
    }
}

#[test]
fn the_stored_clock_round_trips() {
    let clock = timestamp_vectors().clock;
    let stored: StoredClock = serde_json::from_str(&clock.serialized).unwrap();
    assert_eq!(stored.timestamp, clock.timestamp);
    let again = format!(
        r#"{{"timestamp":"{}","merkle":{}}}"#,
        stored.timestamp,
        stored.merkle.to_json().unwrap()
    );
    assert_eq!(again, clock.serialized);
}

#[test]
fn an_absent_hash_is_not_a_zero_hash() {
    let (server, client) = (Trie::default(), Trie::zeroed());
    assert_eq!(server.to_json().unwrap(), "{}");
    assert_eq!(client.to_json().unwrap(), r#"{"hash":0}"#);
    assert_eq!(server.diff(&server).unwrap(), None);
    assert_eq!(server.diff(&client).unwrap(), Some(Timestamp::ZERO));
}

#[test]
fn only_the_trie_shape_parses() {
    assert_eq!(
        Trie::from_json(r#" { "hash" : 0 } "#).unwrap(),
        Trie::zeroed()
    );
    for json in [
        r#"{"3":{}}"#,
        r#"{"hash":2147483648}"#,
        r#"{"hash":1.5}"#,
        r#"{"hash":"1"}"#,
        "[]",
        "",
    ] {
        assert!(Trie::from_json(json).is_err(), "{json}");
    }
}

#[test]
fn a_key_too_deep_for_a_time_is_an_error() {
    assert!(key_to_millis(&[2; 64]).is_err());
}
