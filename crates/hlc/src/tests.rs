use serde::Deserialize;

use crate::{ClockError, MAX_COUNTER, MAX_DRIFT_MS, MAX_MILLIS, NodeId, Timestamp};

// Produced by upstream's own code; see docs/internal/PROTOCOL.md section 14.
const VECTORS: &str = include_str!("../../../tests/vectors/timestamp.json");

#[derive(Deserialize)]
struct Vectors {
    max_drift_ms: u64,
    max_counter: u16,
    parse: Vec<Parse>,
    hash: Vec<Hash>,
    send: Vec<Step>,
    recv: Vec<Step>,
    clock: Clock,
}

#[derive(Deserialize)]
struct Parse {
    input: String,
    valid: bool,
    canonical: Option<String>,
    millis: Option<u64>,
    counter: Option<u16>,
    node: Option<String>,
}

// The hash itself is checked where it is computed, in fgbudget-merkle.
#[derive(Deserialize)]
struct Hash {
    input: String,
    canonical: String,
}

#[derive(Deserialize)]
struct Step {
    clock: ClockState,
    now: u64,
    msg: Option<String>,
    result: Option<String>,
    error: Option<String>,
    message: Option<String>,
    clock_after: String,
}

#[derive(Deserialize)]
struct ClockState {
    millis: u64,
    counter: u16,
    node: String,
}

#[derive(Deserialize)]
struct Clock {
    serialized: String,
    timestamp: String,
}

fn vectors() -> Vectors {
    serde_json::from_str(VECTORS).unwrap()
}

fn parse(text: &str) -> Timestamp {
    text.parse().unwrap()
}

/// Upstream reads `input` as `canonical`. The strict parser takes it only when the two are equal.
fn assert_strict(input: &str, canonical: &str) -> Timestamp {
    let timestamp = parse(canonical);
    assert_eq!(timestamp.to_string(), canonical);
    assert_eq!(
        input.parse::<Timestamp>().is_ok(),
        input == canonical,
        "{input}"
    );
    timestamp
}

fn assert_step(step: &Step, outcome: Result<Timestamp, ClockError>, clock: Timestamp) {
    match (&step.result, &step.error) {
        (Some(result), None) => {
            let next = outcome.unwrap();
            assert_eq!(&next.to_string(), result);
            assert_eq!(next.to_string(), step.clock_after);
        }
        (None, Some(name)) => {
            let error = outcome.unwrap_err();
            assert_eq!(&error.to_string(), step.message.as_ref().unwrap());
            match name.as_str() {
                "ClockDriftError" => assert!(error.is_drift()),
                "OverflowError" => assert_eq!(error, ClockError::Overflow),
                other => panic!("unknown error {other}"),
            }
            // A refused call returns no clock, so the caller's stays as it was.
            assert_eq!(clock.to_string(), step.clock_after);
        }
        _ => panic!("a step has a result or an error"),
    }
}

fn clock_of(state: &ClockState) -> Timestamp {
    Timestamp::new(
        state.millis,
        state.counter,
        NodeId::new(&state.node).unwrap(),
    )
    .unwrap()
}

#[test]
fn constants_are_upstreams() {
    let vectors = vectors();
    assert_eq!(MAX_DRIFT_MS, vectors.max_drift_ms);
    assert_eq!(MAX_COUNTER, vectors.max_counter);
    assert_eq!(
        Timestamp::ZERO.to_string(),
        "1970-01-01T00:00:00.000Z-0000-0000000000000000"
    );
    assert!(Timestamp::new(MAX_MILLIS + 1, 0, NodeId::ZERO).is_err());
}

#[test]
fn parse_vectors() {
    let vectors = vectors();
    assert_eq!(vectors.parse.len(), 18);
    let mut lenient_only = 0;
    for vector in &vectors.parse {
        if !vector.valid {
            assert!(
                vector.input.parse::<Timestamp>().is_err(),
                "{}",
                vector.input
            );
            continue;
        }
        let canonical = vector.canonical.as_ref().unwrap();
        let timestamp = assert_strict(&vector.input, canonical);
        assert_eq!(timestamp.millis(), vector.millis.unwrap());
        assert_eq!(timestamp.counter(), vector.counter.unwrap());
        // Upstream keeps the node as sent and pads only when it prints.
        let padded = format!("{:0>16}", vector.node.as_ref().unwrap());
        assert_eq!(timestamp.node().to_string(), padded);
        lenient_only += usize::from(&vector.input != canonical);
    }
    // A lower-case counter, a short counter and node, an empty node: refused by choice.
    assert_eq!(lenient_only, 3);
}

#[test]
fn hash_vector_inputs_follow_the_same_rule() {
    let vectors = vectors();
    assert_eq!(vectors.hash.len(), 13);
    for vector in &vectors.hash {
        assert_strict(&vector.input, &vector.canonical);
    }
}

#[test]
fn send_vectors() {
    let vectors = vectors();
    assert_eq!(vectors.send.len(), 12);
    for step in &vectors.send {
        let clock = clock_of(&step.clock);
        assert_step(step, clock.send(step.now), clock);
    }
}

#[test]
fn recv_vectors() {
    let vectors = vectors();
    assert_eq!(vectors.recv.len(), 12);
    for step in &vectors.recv {
        let clock = clock_of(&step.clock);
        let message = parse(step.msg.as_ref().unwrap());
        assert_step(step, clock.recv(&message, step.now), clock);
    }
}

#[test]
fn the_stored_clock_holds_a_canonical_timestamp() {
    let clock = vectors().clock;
    let stored: serde_json::Value = serde_json::from_str(&clock.serialized).unwrap();
    assert_eq!(stored["timestamp"], clock.timestamp.as_str());
    assert_eq!(parse(&clock.timestamp).to_string(), clock.timestamp);
}

#[test]
fn ordering_is_the_ordering_of_the_strings() {
    let vectors = vectors();
    let mut strings: Vec<String> = vectors
        .parse
        .iter()
        .filter_map(|vector| vector.canonical.clone())
        .chain(vectors.hash.iter().map(|vector| vector.canonical.clone()))
        .chain(vectors.send.iter().map(|step| step.clock_after.clone()))
        .chain(vectors.recv.iter().map(|step| step.clock_after.clone()))
        .collect();
    strings.sort();
    strings.dedup();
    let mut timestamps: Vec<Timestamp> = strings.iter().map(|text| parse(text)).collect();
    timestamps.reverse();
    timestamps.sort();
    let sorted: Vec<String> = timestamps.iter().map(Timestamp::to_string).collect();
    assert_eq!(sorted, strings);
}

#[test]
fn only_real_calendar_times_parse() {
    for text in [
        "2023-02-29T00:00:00.000Z-0000-0123456789abcdef",
        "2024-04-31T00:00:00.000Z-0000-0123456789abcdef",
        "2024-03-05T24:00:00.000Z-0000-0123456789abcdef",
        "2024-03-05T14:22:07.123Z-0000-0123456789abcdeg",
        "2024-03-05T14:22:07.123Z-+0FF-0123456789abcdef",
        "2024-03-05 14:22:07.123Z-0000-0123456789abcdef",
    ] {
        assert!(text.parse::<Timestamp>().is_err(), "{text}");
    }
    assert!(
        "2024-02-29T23:59:59.999Z-0000-0123456789abcdef"
            .parse::<Timestamp>()
            .is_ok()
    );
}

#[test]
fn wall_time_past_the_printable_range_is_refused() {
    let clock = Timestamp::ZERO;
    assert_eq!(clock.send(MAX_MILLIS + 1), Err(ClockError::WallRange));
    assert_eq!(
        clock.recv(&clock, MAX_MILLIS + 1),
        Err(ClockError::WallRange)
    );
    assert_eq!(clock.send(MAX_MILLIS).unwrap().millis(), MAX_MILLIS);
}
