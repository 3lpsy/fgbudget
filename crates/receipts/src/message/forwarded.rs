use chrono::NaiveDate;
use fgbudget_categorizer::clean;
use mail_parser::{Message, PartType};

use crate::message::address;
use crate::text::find_dates;

const MAX_NAME_CHARS: usize = 120;
const MAX_SUBJECT_CHARS: usize = 300;
// The quoted header block of a forward is a handful of lines.
const MAX_HEADER_LINES: usize = 10;

/// The original message inside a forward: who sent it and when, as far as the forwarding
/// client wrote that down. Sender-controlled text, for display and as a hint, never for trust.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Forwarded {
    pub sender: Option<String>,
    pub sender_name: Option<String>,
    pub date: Option<NaiveDate>,
    pub subject: Option<String>,
}

/// The quoted header block that mail clients put above a forwarded message: after a
/// `Forwarded message` or `Original Message` line, or a bare `From:` followed by `Sent:`.
pub(crate) fn find_inline(text: &str) -> Option<Forwarded> {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.iter().enumerate().find_map(|(index, line)| {
        let lower = line.to_ascii_lowercase();
        let is_marker = lower.contains("forwarded message") || lower.contains("original message");
        let is_bare_block = || {
            field(line).is_some_and(|(name, _)| name == "from")
                && lines
                    .get(index + 1)
                    .and_then(|next| field(next))
                    .is_some_and(|(name, _)| name == "sent")
        };
        if is_marker {
            Some(index + 1)
        } else if is_bare_block() {
            Some(index)
        } else {
            None
        }
    })?;
    let mut forwarded = Forwarded {
        sender: None,
        sender_name: None,
        date: None,
        subject: None,
    };
    let block = lines.iter().skip(start).take(MAX_HEADER_LINES);
    for (name, value) in block.map_while(|line| field(line)) {
        match name.as_str() {
            "from" => {
                forwarded.sender = address::find(value);
                let name = value.split(['<', '[']).next().unwrap_or(value);
                let name = clean(name.trim_matches(['"', '\'', '*', ' ']), MAX_NAME_CHARS);
                forwarded.sender_name = Some(name).filter(|name| !name.is_empty());
            }
            "date" | "sent" => forwarded.date = find_dates(value, 1).into_iter().next(),
            "subject" => forwarded.subject = Some(clean(value, MAX_SUBJECT_CHARS)),
            _ => {}
        }
    }
    (forwarded.sender.is_some() || forwarded.date.is_some()).then_some(forwarded)
}

/// The headers of the first attached message: a forward-as-attachment.
pub(crate) fn find_attached(message: &Message<'_>) -> Option<Forwarded> {
    let attached = message.parts.iter().find_map(|part| match &part.body {
        PartType::Message(attached) => Some(attached),
        _ => None,
    })?;
    let from = attached.from().and_then(|from| from.first());
    Some(Forwarded {
        sender: from
            .and_then(|from| from.address())
            .and_then(address::normalize),
        sender_name: from
            .and_then(|from| from.name())
            .map(|name| clean(name, MAX_NAME_CHARS))
            .filter(|name| !name.is_empty()),
        date: attached.date().and_then(|date| {
            NaiveDate::from_ymd_opt(i32::from(date.year), date.month.into(), date.day.into())
        }),
        subject: attached
            .subject()
            .map(|subject| clean(subject, MAX_SUBJECT_CHARS)),
    })
}

// `From: value`, also quoted (`> From:`) or emphasised (`*From:*`), as a known field name
// and its value.
fn field(line: &str) -> Option<(String, &str)> {
    let line = line.trim_start_matches(['>', ' ', '*']);
    let (name, value) = line.split_once(':')?;
    let name = name.trim().to_ascii_lowercase();
    let is_known = matches!(
        name.as_str(),
        "from" | "date" | "sent" | "subject" | "to" | "cc" | "reply-to"
    );
    is_known.then(|| (name, value.trim_start_matches('*').trim()))
}
