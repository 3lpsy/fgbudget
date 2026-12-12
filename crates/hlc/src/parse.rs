use std::str::FromStr;

use crate::date::{DAY_MS, days_from_civil};
use crate::{InvalidTimestamp, NodeId, Timestamp};

const LEN: usize = 46;

/// Strict: only the string `Display` prints is accepted. Upstream's parser also takes short
/// counters and nodes, lower-case counters and other date spellings; no client sends those.
impl FromStr for Timestamp {
    type Err = InvalidTimestamp;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let parsed = parse_fields(text).ok_or(InvalidTimestamp)?;
        // Printing back rejects everything the field reads let through: a 31st of February,
        // a lower-case counter, a sign, a misplaced separator.
        if parsed.to_string() == text {
            Ok(parsed)
        } else {
            Err(InvalidTimestamp)
        }
    }
}

fn parse_fields(text: &str) -> Option<Timestamp> {
    if text.len() != LEN || !text.is_ascii() {
        return None;
    }
    let number = |from: usize, to: usize| text.get(from..to)?.parse::<u64>().ok();
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    let (hour, minute, second) = (number(11, 13)?, number(14, 16)?, number(17, 19)?);
    let milli = number(20, 23)?;
    if !(1..=12).contains(&month) || hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    let days = days_from_civil(year, month, day)?;
    let millis = days * DAY_MS + hour * 3_600_000 + minute * 60_000 + second * 1000 + milli;
    let counter = u16::from_str_radix(text.get(25..29)?, 16).ok()?;
    let node = NodeId::new(text.get(30..)?).ok()?;
    Timestamp::new(millis, counter, node).ok()
}
