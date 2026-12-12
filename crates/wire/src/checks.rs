//! Field checks the write bodies share, gathered into one `ValidationErrors`.
use validator::ValidationErrors;

use crate::validate::{invalid, validate_id};

/// Control characters other than the line breaks and tabs a pasted text keeps.
fn is_with_control(text: &str) -> bool {
    text.chars()
        .any(|c| c.is_control() && c != '\n' && c != '\t' && c != '\r')
}

/// A long text of at most `max` characters; line breaks and tabs are kept.
pub(crate) fn check_text(
    errors: &mut ValidationErrors,
    field: &'static str,
    text: &str,
    max: usize,
) {
    if text.chars().count() > max || is_with_control(text) {
        errors.add(
            field,
            invalid("The text is too long or holds control characters"),
        );
    }
}

/// A one-line value of at most `max` characters, when given.
pub(crate) fn check_line(
    errors: &mut ValidationErrors,
    field: &'static str,
    text: Option<&str>,
    max: usize,
) {
    let is_bad =
        text.is_some_and(|text| text.chars().count() > max || text.chars().any(char::is_control));
    if is_bad {
        errors.add(
            field,
            invalid("The value is too long or holds control characters"),
        );
    }
}

/// A row id, when given. An empty id clears the field on an update.
pub(crate) fn check_id(errors: &mut ValidationErrors, field: &'static str, id: Option<&str>) {
    if let Some(Err(error)) = id.filter(|id| !id.is_empty()).map(validate_id) {
        errors.add(field, error);
    }
}

/// The gathered errors, or none.
pub(crate) fn done(errors: ValidationErrors) -> Result<(), ValidationErrors> {
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}
