use fgbudget_categorizer::clean;
use mail_parser::{HeaderName, Message, MessageParser};

use crate::message::{Mailbox, MessageError, MessageLimits, Verdicts};
use crate::message::{address, verdict};

const MAX_NAME_CHARS: usize = 120;

/// A message's own headers, all that `admit` judges. They are read before anything else, so
/// mail from a stranger is never parsed past them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Head {
    /// The From header, when it is there once and names one address.
    pub from: Option<Mailbox>,
    /// The envelope sender the receiving server recorded as Return-Path, lower-cased.
    pub envelope_from: Option<String>,
    pub verdicts: Verdicts,
}

/// Reads the headers above the first blank line, after the message and that block are held
/// to their limits. Nothing below them is parsed.
pub fn head(raw: &[u8], limits: &MessageLimits) -> Result<Head, MessageError> {
    let block = header_block(raw, limits)?;
    let parsed = MessageParser::default()
        .parse_headers(block)
        .filter(|parsed| !parsed.parts.is_empty())
        .ok_or(MessageError::NotAMessage)?;
    Ok(Head {
        from: single_from(&parsed),
        envelope_from: parsed
            .headers_raw()
            .find(|(name, _)| name.eq_ignore_ascii_case("return-path"))
            .and_then(|(_, value)| address::find(value)),
        verdicts: verdict::read(parsed.headers_raw()),
    })
}

// The bytes through the first blank line, where the parser ends the headers, or all of them.
fn header_block<'x>(raw: &'x [u8], limits: &MessageLimits) -> Result<&'x [u8], MessageError> {
    limits.ensure_valid()?;
    if raw.is_empty() {
        return Err(MessageError::Empty);
    }
    if raw.len() > limits.max_bytes {
        return Err(MessageError::TooLarge(limits.max_bytes));
    }
    let line_starts = raw
        .iter()
        .enumerate()
        .filter(|(_, byte)| **byte == b'\n')
        .map(|(at, _)| at + 1);
    let end = std::iter::once(0)
        .chain(line_starts)
        .find_map(|start| blank_line_end(raw, start))
        .unwrap_or(raw.len());
    if end > limits.max_header_bytes {
        return Err(MessageError::HeadersTooLarge(limits.max_header_bytes));
    }
    Ok(&raw[..end])
}

// Past the line at `start` when it holds only whitespace. A later line that opens with a space
// or a tab continues the header above it instead.
fn blank_line_end(raw: &[u8], start: usize) -> Option<usize> {
    let line = raw.get(start..)?;
    if start > 0 && matches!(line.first(), Some(b' ' | b'\t')) {
        return None;
    }
    let spaces = line
        .iter()
        .take_while(|byte| byte.is_ascii_whitespace() && **byte != b'\n')
        .count();
    (line.get(spaces) == Some(&b'\n')).then_some(start + spaces + 1)
}

// Two From headers, or two addresses in one, leave no single sender to check.
fn single_from(message: &Message<'_>) -> Option<Mailbox> {
    let headers = message.headers().iter();
    if headers
        .filter(|header| header.name == HeaderName::From)
        .count()
        != 1
    {
        return None;
    }
    let from = message.from()?;
    let mut addresses = from.iter();
    let (only, None) = (addresses.next()?, addresses.next()) else {
        return None;
    };
    Some(Mailbox {
        name: only
            .name()
            .map(|name| clean(name, MAX_NAME_CHARS))
            .filter(|name| !name.is_empty()),
        address: only.address().and_then(address::normalize)?,
    })
}
