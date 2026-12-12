use fgbudget_actual_math::MAX_AMOUNT;
use fgbudget_pseudo_category::is_free_name;
use fgbudget_utils::is_row_id;

use super::ChangeError;

const MAX_NAME_CHARS: usize = 255;
const MAX_NOTES_CHARS: usize = 10_000;

/// An id as clients write them: UUIDs, and the default budget's fixed ids.
pub(crate) fn ensure_id(id: &str) -> Result<(), ChangeError> {
    if !is_row_id(id) {
        return Err(ChangeError::Invalid(
            "id must be 1 to 128 printable characters",
        ));
    }
    Ok(())
}

/// A name that is not blank, has no control characters and fits a list row.
pub(crate) fn ensure_name(name: &str) -> Result<(), ChangeError> {
    if name.trim().is_empty() || name.chars().count() > MAX_NAME_CHARS {
        return Err(ChangeError::Invalid(
            "name must be 1 to 255 characters, not blank",
        ));
    }
    if name.chars().any(char::is_control) {
        return Err(ChangeError::Invalid(
            "name must not hold control characters",
        ));
    }
    Ok(())
}

/// A stored category or group must not read as a pseudo category shown beside the stored
/// ones. `current` is the name the row has: keeping it is allowed, since a client may have
/// written it.
pub(crate) fn ensure_free_name(name: &str, current: Option<&str>) -> Result<(), ChangeError> {
    if !is_free_name(name, current) {
        return Err(ChangeError::Invalid(
            "this name is reserved for transactions without a category",
        ));
    }
    Ok(())
}

pub(crate) fn ensure_notes(notes: Option<&str>) -> Result<(), ChangeError> {
    if notes.is_some_and(|notes| notes.chars().count() > MAX_NOTES_CHARS) {
        return Err(ChangeError::Invalid(
            "notes must be at most 10000 characters",
        ));
    }
    Ok(())
}

/// Minor units within what the client computes with.
pub(crate) fn ensure_amount(amount: i64) -> Result<(), ChangeError> {
    if !(-MAX_AMOUNT..=MAX_AMOUNT).contains(&amount) {
        return Err(ChangeError::Invalid(
            "amount is outside the range clients compute",
        ));
    }
    Ok(())
}
