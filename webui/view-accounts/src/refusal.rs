//! A refused call in words that say what to do.
use dioxus::prelude::*;
use fgbudget_webui_model::BackendError;
use fgbudget_webui_provider_backend::Api;

use crate::write::put;

/// What a 409 means when an account is added or renamed.
pub(crate) const NAME_TAKEN: &str =
    "Another account already has that name. Choose a different one.";
/// What a 409 means when an account is closed.
pub(crate) const STILL_HOLDS: &str =
    "This account still holds money. Choose an account to move it to.";

/// A refused account write in words that say what to do, for `Write` or a toast to show. A
/// conflict keeps the server's words for `Write::on_conflict` to replace; being signed out and
/// a switched-off feature pass through, as the app answers those itself.
pub(crate) fn account_refusal(error: BackendError) -> BackendError {
    let said = match error {
        BackendError::Forbidden => "This sign-in can only read, so nothing was changed.".to_owned(),
        BackendError::NotFound => {
            "This account is no longer there. Close this and check the list.".to_owned()
        }
        BackendError::Unavailable(said) => format!(
            "{}. Nothing was changed: try again in a moment.",
            said.trim_end_matches('.')
        ),
        other => return other,
    };
    BackendError::Unavailable(said)
}

/// How a refused bank call reads. The flag is true for something to mend (a token the bridge
/// refused, a bridge that did not answer) and false for a calm fact about who or where.
pub(crate) fn bank_refusal(error: &BackendError) -> (String, bool) {
    match error {
        BackendError::Forbidden => (
            "Only the budget's owner or an admin can manage banks.".to_owned(),
            false,
        ),
        BackendError::FeatureDisabled => ("Bank sync is off on this server.".to_owned(), false),
        BackendError::NotFound => (
            "This bank is no longer connected. Close this and check the list.".to_owned(),
            true,
        ),
        BackendError::Unavailable(said) => (
            format!("{}. Try again in a moment.", said.trim_end_matches('.')),
            true,
        ),
        other => (other.to_string(), true),
    }
}

/// What a sheet shows for a refused bank call. A spent session ends the session instead.
pub(crate) fn refused(api: Api, error: &BackendError) -> Option<(String, bool)> {
    if *error == BackendError::Unauthenticated {
        api.handle_error(error);
        return None;
    }
    Some(bank_refusal(error))
}

/// Says a refused bank call in the sheet that asked, or in a toast when that sheet has gone.
pub(crate) fn say_refusal(api: Api, refusal: Signal<Option<(String, bool)>>, error: &BackendError) {
    if let Some(said) = refused(api, error)
        && !put(refusal, Some(said))
    {
        api.handle_error(error);
    }
}

/// Says a refused account write in a toast, for a write no sheet is open for.
pub(crate) fn toast_refusal(api: Api, error: &BackendError) {
    api.handle_error(&account_refusal(error.clone()));
}
