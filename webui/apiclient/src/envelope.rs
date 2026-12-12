use std::collections::BTreeMap;

use fgbudget_webui_model::BackendError;
use serde::Deserialize;
use serde::de::DeserializeOwned;

#[derive(Deserialize)]
struct FieldError {
    code: String,
    message: Option<String>,
}

/// The `fgbudget-wire-meta` envelope as a client reads it: lenient about what it does not use.
#[derive(Deserialize)]
#[serde(bound = "T: DeserializeOwned")]
struct Envelope<T> {
    data: Option<T>,
    errors: Option<BTreeMap<String, Vec<FieldError>>>,
}

/// A success answer: its data, if it carried any.
pub(crate) struct Answer<T> {
    pub data: Option<T>,
}

/// The fields an error is filed under when no part of the input is at fault.
const WHOLE_REQUEST: [&str; 5] = ["request", "data", "id", "params", "database"];

/// The first error of a failure envelope: its field, its code, and its message falling back
/// to the code.
pub(crate) fn first_error(body: &str) -> Option<(String, String, String)> {
    let envelope: Envelope<serde_json::Value> = serde_json::from_str(body).ok()?;
    let (field, errors) = envelope.errors?.into_iter().next()?;
    let error = errors.into_iter().next()?;
    let message = error.message.unwrap_or_else(|| error.code.clone());
    Some((field, error.code, message))
}

/// The part of the input a refusal names, for the few calls that show it beside that part.
/// Every other call reads a refusal as `failure` sorts it, whatever field it is filed under.
pub(crate) fn refused_field(status: u16, body: &str) -> Option<String> {
    let (field, _, _) = first_error(body)?;
    (matches!(status, 400 | 422) && !WHOLE_REQUEST.contains(&field.as_str())).then_some(field)
}

/// The code of a 409 that means an optional feature is switched off, not a lost race.
const FEATURE_DISABLED: &str = "feature-disabled";

/// A failure status as the pages sort it (the table in `API.md`).
pub(crate) fn failure(status: u16, body: &str) -> BackendError {
    let (code, message) = first_error(body)
        .map(|(_, code, message)| (code, message))
        .unzip();
    let said = |fallback: &str| message.clone().unwrap_or_else(|| fallback.to_owned());
    match status {
        401 => BackendError::Unauthenticated,
        403 => BackendError::Forbidden,
        404 => BackendError::NotFound,
        409 if code.as_deref() == Some(FEATURE_DISABLED) => BackendError::FeatureDisabled,
        409 => BackendError::Conflict(said("That conflicts with what is stored")),
        400 | 422 => BackendError::Invalid(said("The server refused that")),
        429 => BackendError::Unavailable(said("Too many requests. Try again in a moment")),
        _ => BackendError::Unavailable(said(&format!(
            "The server could not do that (error {status}). Try again"
        ))),
    }
}

/// Reads an answer by its status: the envelope's data, or the failure it stands for.
pub(crate) fn read<T: DeserializeOwned>(
    status: u16,
    body: &str,
) -> Result<Answer<T>, BackendError> {
    if !(200..300).contains(&status) {
        return Err(failure(status, body));
    }
    // No Content is the whole answer: it has no envelope to read.
    if status == 204 {
        return Ok(Answer { data: None });
    }
    // A 2xx that is not the envelope came from something in between, such as a sign-in portal.
    let envelope: Envelope<T> = serde_json::from_str(body).map_err(|_| {
        BackendError::Unavailable(
            "Could not read the server's answer. Reload the page and try again".to_owned(),
        )
    })?;
    Ok(Answer {
        data: envelope.data,
    })
}
