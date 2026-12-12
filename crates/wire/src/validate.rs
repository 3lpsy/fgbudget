use fgbudget_utils::constants::VALIDATION_INVALID_CODE;
use fgbudget_utils::is_row_id;
use validator::ValidationError;

const MAX_NAME_CHARS: usize = 64;
const MAX_PAYEE_CHARS: usize = 255;
const MAX_NOTES_CHARS: usize = 10_000;
const MAX_SEARCH_CHARS: usize = 200;

pub(crate) fn invalid(message: &'static str) -> ValidationError {
    ValidationError::new(VALIDATION_INVALID_CODE).with_message(message.into())
}

pub(crate) fn validate_name(name: &str) -> Result<(), ValidationError> {
    let is_name = !name.trim().is_empty()
        && name.trim().chars().count() <= MAX_NAME_CHARS
        && !name.chars().any(char::is_control);
    if is_name {
        Ok(())
    } else {
        Err(invalid(
            "Name must be 1 to 64 characters without control characters",
        ))
    }
}

/// A budget row's id, as its clients made it.
pub(crate) fn validate_id(id: &str) -> Result<(), ValidationError> {
    if is_row_id(id) {
        Ok(())
    } else {
        Err(invalid("An id is 1 to 128 printable characters"))
    }
}

pub(crate) fn validate_ids(ids: &[String]) -> Result<(), ValidationError> {
    ids.iter().try_for_each(|id| validate_id(id))
}

pub(crate) fn validate_notes(notes: &str) -> Result<(), ValidationError> {
    if notes.chars().count() <= MAX_NOTES_CHARS {
        Ok(())
    } else {
        Err(invalid("Notes are at most 10000 characters"))
    }
}

/// A payee's name: longer than other names, since banks write them.
pub(crate) fn validate_payee_name(name: &str) -> Result<(), ValidationError> {
    let is_name = !name.trim().is_empty()
        && name.trim().chars().count() <= MAX_PAYEE_CHARS
        && !name.chars().any(char::is_control);
    if is_name {
        Ok(())
    } else {
        Err(invalid(
            "A payee name is 1 to 255 characters without control characters",
        ))
    }
}

/// A payee's name as typed on a transaction: empty for none.
pub(crate) fn validate_typed_payee(name: &str) -> Result<(), ValidationError> {
    if name.trim().is_empty() {
        Ok(())
    } else {
        validate_payee_name(name)
    }
}

pub(crate) fn validate_search(text: &str) -> Result<(), ValidationError> {
    if text.chars().count() <= MAX_SEARCH_CHARS {
        Ok(())
    } else {
        Err(invalid("A search is at most 200 characters"))
    }
}

/// A rule's value: an id, text or an amount, never blank.
pub(crate) fn validate_rule_value(value: &str) -> Result<(), ValidationError> {
    let is_value = !value.trim().is_empty()
        && value.chars().count() <= MAX_NOTES_CHARS
        && !value.chars().any(char::is_control);
    if is_value {
        Ok(())
    } else {
        Err(invalid("Every condition and action needs a value"))
    }
}

const MAX_TOKEN_CHARS: usize = 4096;

/// A bank setup token as pasted. The message never repeats it.
pub(crate) fn validate_setup_token(token: &str) -> Result<(), ValidationError> {
    let text = token.trim();
    let is_token = !text.is_empty()
        && text.chars().count() <= MAX_TOKEN_CHARS
        && !text.chars().any(char::is_control);
    if is_token {
        Ok(())
    } else {
        Err(invalid("A setup token is 1 to 4096 characters"))
    }
}

/// A bank's own name for one of its accounts.
pub(crate) fn validate_bank_name(name: &str) -> Result<(), ValidationError> {
    let is_name = !name.trim().is_empty()
        && name.chars().count() <= MAX_PAYEE_CHARS
        && !name.chars().any(char::is_control);
    if is_name {
        Ok(())
    } else {
        Err(invalid(
            "A bank account name is 1 to 255 characters without control characters",
        ))
    }
}

/// A calendar day as `YYYY-MM-DD`; whether the day exists is the handler's to say.
pub(crate) fn validate_day(day: &str) -> Result<(), ValidationError> {
    let is_digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    let parts: Vec<&str> = day.split('-').collect();
    let is_day = day.len() == 10
        && parts.len() == 3
        && [4, 2, 2] == [parts[0].len(), parts[1].len(), parts[2].len()]
        && parts.iter().all(|part| is_digits(part));
    if is_day {
        Ok(())
    } else {
        Err(invalid("A date is written YYYY-MM-DD"))
    }
}
