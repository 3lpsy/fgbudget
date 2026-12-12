use chrono::DateTime;
use fgbudget_categorizer::clean;
use mail_parser::{Message, MessageParser, PartType};

use crate::message::{Email, MessageError, MessageLimits, head};
use crate::message::{address, attachment, body, forwarded};

const MAX_SUBJECT_CHARS: usize = 300;
const MAX_ID_CHARS: usize = 300;
const MAX_RECIPIENTS: usize = 20;

/// Parses one raw RFC 5322 message whose `head` `admit` accepted. The input is untrusted: size,
/// the header block, part count and nesting are bounded before anything is read out, no remote
/// content is fetched, and nothing is rendered or run. Parsing judges nothing.
pub fn parse(raw: &[u8], limits: &MessageLimits) -> Result<Email, MessageError> {
    let head = head(raw, limits)?;
    let parsed = MessageParser::default()
        .parse(raw)
        .map(Parsed)
        .filter(|parsed| !parsed.0.parts.is_empty())
        .ok_or(MessageError::NotAMessage)?;
    let message = &parsed.0;
    let mut parts = 0;
    ensure_bounded(message, 0, 1, &mut parts, limits)?;

    let body = body::best(message, limits);
    let forwarded =
        forwarded::find_inline(&body.text).or_else(|| forwarded::find_attached(message));
    Ok(Email {
        head,
        to: message
            .to()
            .into_iter()
            .flat_map(|to| to.iter())
            .filter_map(|to| to.address().and_then(address::normalize))
            .take(MAX_RECIPIENTS)
            .collect(),
        subject: clean(message.subject().unwrap_or_default(), MAX_SUBJECT_CHARS),
        date: message
            .date()
            .filter(|date| date.is_valid())
            .and_then(|date| DateTime::from_timestamp(date.to_timestamp(), 0)),
        message_id: message
            .message_id()
            .map(|id| clean(id, MAX_ID_CHARS))
            .filter(|id| !id.is_empty()),
        forwarded,
        body,
        attachments: message
            .attachments()
            .map(|part| attachment::describe(part, limits))
            .collect(),
    })
}

/// A parsed message, taken apart level by level when dropped. Attached messages nest as deep as
/// the bytes allow, and the derived drop would recurse once per level and overflow the stack.
struct Parsed<'x>(Message<'x>);

impl Drop for Parsed<'_> {
    fn drop(&mut self) {
        let mut pending = vec![std::mem::take(&mut self.0)];
        while let Some(mut message) = pending.pop() {
            for part in &mut message.parts {
                if let PartType::Message(attached) = std::mem::take(&mut part.body) {
                    pending.push(attached);
                }
            }
        }
    }
}

// Walks the part tree. The count stops the walk, so a part list that loops cannot hang it.
fn ensure_bounded(
    message: &Message<'_>,
    id: usize,
    depth: usize,
    parts: &mut usize,
    limits: &MessageLimits,
) -> Result<(), MessageError> {
    if depth > limits.max_depth {
        return Err(MessageError::TooDeep(limits.max_depth));
    }
    *parts += 1;
    if *parts > limits.max_parts {
        return Err(MessageError::TooManyParts(limits.max_parts));
    }
    match message.parts.get(id).map(|part| &part.body) {
        Some(PartType::Multipart(children)) => {
            for child in children {
                let child = usize::try_from(*child).unwrap_or(usize::MAX);
                ensure_bounded(message, child, depth + 1, parts, limits)?;
            }
        }
        Some(PartType::Message(attached)) => {
            ensure_bounded(attached, 0, depth + 1, parts, limits)?;
        }
        _ => {}
    }
    Ok(())
}
