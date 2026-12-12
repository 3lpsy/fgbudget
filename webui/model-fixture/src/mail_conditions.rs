//! Whether a mail rule's condition holds for a message, as the server compares: without
//! regard to case. A pattern is read for its literal text, `^`, `$`, `.*` and `|`; the fixture
//! has no regular expressions.
use crate::state::Outcome;
use fgbudget_webui_model::{
    BackendError, MAX_MAIL_CONDITIONS, MailCondition, MailConditionKind, MailMessage,
};

const MOST_VALUE: usize = 200;

fn is_same(text: Option<&str>, value: &str) -> bool {
    text.is_some_and(|text| text.trim().eq_ignore_ascii_case(value))
}

/// The sender's domain is `value` or lies under it.
fn is_under(sender: Option<&str>, value: &str) -> bool {
    let wanted = value.trim_start_matches('@').to_lowercase();
    let domain = sender.and_then(|sender| sender.rsplit_once('@'));
    domain.is_some_and(|(_, domain)| {
        let domain = domain.to_lowercase();
        domain == wanted || domain.ends_with(&format!(".{wanted}"))
    })
}

/// One alternative of a pattern: its pieces in order, held at the start or end when anchored.
fn is_alternative(subject: &str, pattern: &str) -> bool {
    let at_start = pattern.starts_with('^');
    let at_end = pattern.ends_with('$') && !pattern.ends_with("\\$");
    let core = pattern.trim_start_matches('^');
    let core = if at_end {
        &core[..core.len() - 1]
    } else {
        core
    };
    let pieces: Vec<String> = core
        .split(".*")
        .map(|piece| piece.replace('\\', ""))
        .collect();
    let mut rest = subject;
    for (place, piece) in pieces.iter().enumerate() {
        let is_first = place == 0;
        let is_last = place + 1 == pieces.len();
        if is_first && is_last && at_start && at_end {
            return rest == piece.as_str();
        }
        if is_first && at_start && !rest.starts_with(piece.as_str()) {
            return false;
        }
        if is_last && at_end {
            return rest.ends_with(piece.as_str());
        }
        match rest.find(piece.as_str()) {
            Some(at) => rest = &rest[at + piece.len()..],
            None => return false,
        }
    }
    true
}

fn is_pattern_match(subject: &str, pattern: &str) -> bool {
    let (subject, pattern) = (subject.to_lowercase(), pattern.to_lowercase());
    pattern
        .split('|')
        .any(|alternative| is_alternative(&subject, alternative))
}

/// Whether `condition` holds for `message`.
pub(super) fn is_met(condition: &MailCondition, message: &MailMessage) -> bool {
    let value = condition.value.trim();
    let subject = message.subject.to_lowercase();
    match condition.kind {
        MailConditionKind::SenderIs => is_same(message.sender.as_deref(), value),
        MailConditionKind::SenderEndsWith => is_under(message.sender.as_deref(), value),
        MailConditionKind::ForwarderIs => is_same(message.forwarder.as_deref(), value),
        MailConditionKind::RecipientIs => is_same(message.recipient.as_deref(), value),
        MailConditionKind::SubjectContains => value
            .to_lowercase()
            .split_whitespace()
            .all(|word| subject.contains(word)),
        MailConditionKind::SubjectMatches => is_pattern_match(&message.subject, value),
    }
}

/// Whether the brackets of a pattern close, the one check the fixture can make of it.
fn is_balanced(pattern: &str) -> bool {
    let mut open: Vec<char> = Vec::new();
    let mut is_escaped = false;
    for letter in pattern.chars() {
        match (is_escaped, letter) {
            (true, _) => is_escaped = false,
            (false, '\\') => is_escaped = true,
            (false, '(' | '[' | '{') => open.push(letter),
            (false, ')') if open.pop() != Some('(') => return false,
            (false, ']') if open.pop() != Some('[') => return false,
            (false, '}') if open.pop() != Some('{') => return false,
            _ => {}
        }
    }
    open.is_empty() && !is_escaped
}

/// Refuses conditions the server would: 1 to 10, each value 1 to 200 characters without
/// control characters, and a pattern that reads.
pub(super) fn ensure_conditions(conditions: &[MailCondition]) -> Outcome {
    if conditions.is_empty() || conditions.len() > MAX_MAIL_CONDITIONS {
        return Err(BackendError::invalid("A rule has 1 to 10 conditions"));
    }
    for condition in conditions {
        let value = condition.value.trim();
        if value.is_empty()
            || value.chars().count() > MOST_VALUE
            || value.chars().any(char::is_control)
        {
            return Err(BackendError::invalid(
                "A condition's value is 1 to 200 characters without control characters",
            ));
        }
        if condition.kind == MailConditionKind::SubjectMatches && !is_balanced(value) {
            return Err(BackendError::invalid(
                "The pattern is not one the server reads",
            ));
        }
    }
    Ok(())
}
